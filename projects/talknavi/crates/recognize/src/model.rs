//! The model's files: where they come from, their checksums, and their download
//! (specs/014-talknavi-transcript/research.md, R6; data-model.md, "Model").
//!
//! A file is written under a temporary name and gets its final name only after its SHA-256 matched
//! the value written here, so a partial or altered model is never loaded.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilePin {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// One model at one revision of its repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelPin {
    pub name: &'static str,
    pub repository: &'static str,
    pub revision: &'static str,
    pub files: [FilePin; 3],
}

/// The state of a model on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    /// Bytes already on disk, of `ModelPin::total_size`.
    Partial(u64),
    /// All files present under their final names (checksums were verified at download).
    Ready,
}

const TOKENIZER: FilePin = FilePin {
    name: "tokenizer.json",
    size: 2_480_466,
    sha256: "27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566",
};

/// Read from huggingface.co on 2026-12-18. `model.safetensors`' checksum is the one the site
/// publishes for the file; the others were computed from the files at the revision.
pub const MODELS: [ModelPin; 4] = [
    ModelPin {
        name: "tiny",
        repository: "openai/whisper-tiny",
        revision: "169d4a4341b33bc18d8881c4b69c2e104e1cc0af",
        files: [
            FilePin {
                name: "config.json",
                size: 1983,
                sha256: "ffdccec4f3211f4c63310f2b7098f309fe70f3952cedc5e4d11e43f5b2379b98",
            },
            TOKENIZER,
            FilePin {
                name: "model.safetensors",
                size: 151_061_672,
                sha256: "7ebd0e69e78190ffe1438491fa05cc1f5c1aa3a4c4db3bc1723adbb551ea2395",
            },
        ],
    },
    ModelPin {
        name: "base",
        repository: "openai/whisper-base",
        revision: "e37978b90ca9030d5170a5c07aadb050351a65bb",
        files: [
            FilePin {
                name: "config.json",
                size: 1983,
                sha256: "a153c53883a6799b6f056b4a8d1a515c9926d03994682ba88a7616618d7da0c1",
            },
            TOKENIZER,
            FilePin {
                name: "model.safetensors",
                size: 290_403_936,
                sha256: "07cadb9f25677c8d50df603e66a98fbd842cce45047139baeb16e6219a1e807b",
            },
        ],
    },
    ModelPin {
        name: "small",
        repository: "openai/whisper-small",
        revision: "973afd24965f72e36ca33b3055d56a652f456b4d",
        files: [
            FilePin {
                name: "config.json",
                size: 1967,
                sha256: "e6a2b489da1b5aed65a8eb8d1e7466fa867ad5643a8bc138ba708bd56b2875c4",
            },
            TOKENIZER,
            FilePin {
                name: "model.safetensors",
                size: 966_995_080,
                sha256: "1d7734884874f1a1513ed9aa760a4f8e97aaa02fd6d93a3a85d27b2ae9ca596b",
            },
        ],
    },
    ModelPin {
        name: "large-v3-turbo",
        repository: "openai/whisper-large-v3-turbo",
        revision: "41f01f3fe87f28c78e2fbf8b568835947dd65ed9",
        files: [
            FilePin {
                name: "config.json",
                size: 1256,
                sha256: "c5b526b3e3cd64cd8940dabb45e8ba726629e22d8ed389c29b552f9140daf04a",
            },
            FilePin {
                name: "tokenizer.json",
                size: 2_710_337,
                sha256: "297b13372ac43916285644fb9687add3cc62ee2a1adb60da3dc25cc94c1871fd",
            },
            FilePin {
                name: "model.safetensors",
                size: 1_617_824_864,
                sha256: "542566a422ae4f3fd23f1ba11add198fca01bbf82e66e6a2857b3f608b1eb9d1",
            },
        ],
    },
];

pub fn find(name: &str) -> Option<&'static ModelPin> {
    MODELS.iter().find(|model| model.name == name)
}

impl ModelPin {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    pub fn url(&self, file: &FilePin) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repository, self.revision, file.name
        )
    }

    /// Where this model's files are, under the folder for all models. The revision is in the name,
    /// so a later pin never reads an earlier pin's files.
    pub fn directory(&self, models: &Path) -> PathBuf {
        models.join(format!(
            "{}-{}",
            self.name,
            &self.revision[..12.min(self.revision.len())]
        ))
    }

    pub fn state(&self, models: &Path) -> State {
        let directory = self.directory(models);
        let length = |path: PathBuf| fs::metadata(path).map(|m| m.len()).ok();
        let mut bytes = 0;
        let mut ready = true;
        for file in &self.files {
            match length(directory.join(file.name)) {
                Some(n) if n == file.size => bytes += n,
                _ => {
                    ready = false;
                    bytes += length(part(&directory, file)).unwrap_or(0).min(file.size);
                }
            }
        }
        match (ready, bytes) {
            (true, _) => State::Ready,
            (false, 0) => State::Missing,
            (false, n) => State::Partial(n),
        }
    }
}

fn part(directory: &Path, file: &FilePin) -> PathBuf {
    directory.join(format!("{}.part", file.name))
}

/// Reads a file from an address, from a byte offset on.
pub trait Fetch {
    /// Passes the bytes to `sink` as they arrive. Returns the offset the bytes started at: `from`,
    /// or 0 when the server sent the whole file instead.
    fn fetch(
        &self,
        url: &str,
        from: u64,
        sink: &mut dyn FnMut(&[u8]) -> io::Result<()>,
    ) -> anyhow::Result<u64>;
}

/// What a download reports and is told while it runs.
pub trait Progress {
    /// Bytes on disk so far, of the model's total. Return false to stop; what was received stays
    /// and the next download resumes from it.
    fn advance(&mut self, done: u64, total: u64) -> bool;
}

impl<F: FnMut(u64, u64) -> bool> Progress for F {
    fn advance(&mut self, done: u64, total: u64) -> bool {
        self(done, total)
    }
}

/// Downloads what is missing of the model and returns its directory.
pub fn download(
    pin: &ModelPin,
    models: &Path,
    fetch: &dyn Fetch,
    progress: &mut dyn Progress,
) -> anyhow::Result<PathBuf> {
    let directory = pin.directory(models);
    fs::create_dir_all(&directory).with_context(|| format!("creating {}", directory.display()))?;
    let total = pin.total_size();
    // Bytes of the files before the current one.
    let mut before = 0;
    for file in &pin.files {
        let name = directory.join(file.name);
        if fs::metadata(&name).is_ok_and(|m| m.len() == file.size) {
            before += file.size;
            continue;
        }
        let part = part(&directory, file);
        let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have > file.size {
            have = 0; // not a part of this file
        }
        if have < file.size {
            let mut out = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&part)?;
            out.set_len(have)?;
            let mut written = have;
            // Until the first bytes arrive it is not known whether the server resumed.
            let mut positioned = false;
            let mut stopped = false;
            let url = pin.url(file);
            let mut sink = |bytes: &[u8]| -> io::Result<()> {
                if !positioned {
                    // Appending is right for a resumed transfer; see below for the other case.
                    io::Seek::seek(&mut out, io::SeekFrom::Start(written))?;
                    positioned = true;
                }
                out.write_all(bytes)?;
                written += bytes.len() as u64;
                if !progress.advance(before + written.min(file.size), total) {
                    stopped = true;
                    return Err(io::Error::other("stopped"));
                }
                Ok(())
            };
            let fetched = fetch.fetch(&url, have, &mut sink);
            out.flush()?;
            drop(out);
            if stopped {
                bail!("the download was stopped");
            }
            match fetched {
                // The server sent the whole file: what was there before is not part of it.
                Ok(0) if have > 0 => {
                    let all = fs::read(&part)?;
                    fs::write(&part, &all[have as usize..])?;
                }
                Ok(_) => {}
                Err(error) => return Err(error.context(format!("downloading {}", file.name))),
            }
        }
        let size = fs::metadata(&part)?.len();
        if size != file.size {
            if size > file.size {
                fs::remove_file(&part)?;
            }
            bail!("{}: received {size} bytes of {}", file.name, file.size);
        }
        if checksum(&part)? != file.sha256 {
            fs::remove_file(&part)?;
            bail!(
                "{}: the checksum does not match; the file was deleted",
                file.name
            );
        }
        fs::rename(&part, &name)?;
        before += file.size;
        progress.advance(before, total);
    }
    Ok(directory)
}

fn checksum(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Downloads over HTTPS. The only code in talknavi that opens a network connection.
pub struct Http;

impl Fetch for Http {
    fn fetch(
        &self,
        url: &str,
        from: u64,
        sink: &mut dyn FnMut(&[u8]) -> io::Result<()>,
    ) -> anyhow::Result<u64> {
        // No overall timeout: the file is large. Keep-alive probes end a connection that died.
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(30))
            .timeout(None)
            .tcp_keepalive(std::time::Duration::from_secs(30))
            .build()?;
        let mut request = client.get(url);
        if from > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={from}-"));
        }
        let mut response = request.send()?;
        let start = match response.status() {
            reqwest::StatusCode::PARTIAL_CONTENT => from,
            reqwest::StatusCode::OK => 0,
            status => bail!("the server answered {status}"),
        };
        let mut buffer = vec![0; 1 << 16];
        loop {
            let n = response.read(&mut buffer)?;
            if n == 0 {
                return Ok(start);
            }
            sink(&buffer[..n])?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    fn sha256(bytes: &[u8]) -> &'static str {
        leak(
            Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
        )
    }

    /// Serves files from memory and records each request's offset.
    struct Served {
        files: HashMap<String, Vec<u8>>,
        requests: RefCell<Vec<(String, u64)>>,
        ranges: bool,
        /// Stop each transfer after this many bytes, as a lost connection would.
        cut_after: Option<usize>,
    }

    impl Fetch for Served {
        fn fetch(
            &self,
            url: &str,
            from: u64,
            sink: &mut dyn FnMut(&[u8]) -> io::Result<()>,
        ) -> anyhow::Result<u64> {
            self.requests.borrow_mut().push((url.to_string(), from));
            let bytes = self.files.get(url).with_context(|| format!("404 {url}"))?;
            let start = if self.ranges { from as usize } else { 0 };
            let rest = &bytes[start.min(bytes.len())..];
            let sent = &rest[..self.cut_after.unwrap_or(rest.len()).min(rest.len())];
            for chunk in sent.chunks(7) {
                sink(chunk)?;
            }
            if sent.len() < rest.len() {
                bail!("connection lost");
            }
            Ok(start as u64)
        }
    }

    struct Fixture {
        pin: ModelPin,
        models: PathBuf,
        contents: [Vec<u8>; 3],
    }

    fn fixture(name: &str) -> Fixture {
        let base = std::env::var_os("TEST_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let models = base.join(format!("talknavi-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&models);
        let contents = [
            b"{\"config\": true}".to_vec(),
            b"tokens".repeat(10),
            (0..=255u8).cycle().take(1000).collect(),
        ];
        let file = |n: usize, name| FilePin {
            name,
            size: contents[n].len() as u64,
            sha256: sha256(&contents[n]),
        };
        let pin = ModelPin {
            name: "test",
            repository: "someone/some-model",
            revision: "0123456789abcdef0123",
            files: [
                file(0, "config.json"),
                file(1, "tokenizer.json"),
                file(2, "model.safetensors"),
            ],
        };
        Fixture {
            pin,
            models,
            contents,
        }
    }

    fn served(fixture: &Fixture) -> Served {
        let files = fixture
            .pin
            .files
            .iter()
            .zip(&fixture.contents)
            .map(|(f, c)| (fixture.pin.url(f), c.clone()))
            .collect();
        Served {
            files,
            requests: RefCell::new(Vec::new()),
            ranges: true,
            cut_after: None,
        }
    }

    fn go_on() -> impl FnMut(u64, u64) -> bool {
        |_, _| true
    }

    #[test]
    fn the_address_names_the_repository_the_revision_and_the_file() {
        let tiny = find("tiny").unwrap();
        assert_eq!(
            tiny.url(&tiny.files[2]),
            "https://huggingface.co/openai/whisper-tiny/resolve/169d4a4341b33bc18d8881c4b69c2e104e1cc0af/model.safetensors"
        );
        assert!(
            find("large-v3-turbo").is_some() && find("base").is_some() && find("small").is_some()
        );
        assert!(find("huge").is_none());
        for model in &MODELS {
            assert_eq!(model.revision.len(), 40);
            assert!(
                model
                    .files
                    .iter()
                    .all(|f| f.sha256.len() == 64 && f.size > 0)
            );
        }
    }

    #[test]
    fn a_download_leaves_the_files_under_their_names_and_the_model_ready() {
        let f = fixture("whole");
        assert_eq!(f.pin.state(&f.models), State::Missing);
        let mut seen = Vec::new();
        let directory = download(&f.pin, &f.models, &served(&f), &mut |done, total| {
            seen.push((done, total));
            true
        })
        .unwrap();
        assert_eq!(directory, f.models.join("test-0123456789ab"));
        for (file, content) in f.pin.files.iter().zip(&f.contents) {
            assert_eq!(&fs::read(directory.join(file.name)).unwrap(), content);
        }
        assert_eq!(f.pin.state(&f.models), State::Ready);
        // Progress only grows and ends at the total.
        assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
        assert_eq!(seen.last(), Some(&(f.pin.total_size(), f.pin.total_size())));
        assert!(
            fs::read_dir(&directory).unwrap().all(|e| !e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".part"))
        );
    }

    #[test]
    fn a_file_with_a_wrong_checksum_is_refused_and_never_gets_its_name() {
        let f = fixture("altered");
        let mut server = served(&f);
        let url = f.pin.url(&f.pin.files[2]);
        server.files.get_mut(&url).unwrap()[500] ^= 1; // same size, one bit changed
        let error = download(&f.pin, &f.models, &server, &mut go_on()).unwrap_err();
        assert!(format!("{error:#}").contains("checksum"), "{error:#}");
        let directory = f.pin.directory(&f.models);
        assert!(!directory.join("model.safetensors").exists());
        assert!(
            !part(&directory, &f.pin.files[2]).exists(),
            "the altered file is deleted"
        );
        // The two good files stay; the model is not ready.
        assert!(matches!(f.pin.state(&f.models), State::Partial(_)));
    }

    #[test]
    fn a_partial_file_is_resumed_from_where_it_stopped() {
        let f = fixture("resume");
        let mut server = served(&f);
        server.cut_after = Some(300);
        assert!(download(&f.pin, &f.models, &server, &mut go_on()).is_err());
        let config = f.pin.files[0].size + f.pin.files[1].size;
        // The first two files are shorter than the cut; the third stopped at 300 bytes.
        assert_eq!(f.pin.state(&f.models), State::Partial(config + 300));

        server.cut_after = None;
        server.requests.borrow_mut().clear();
        download(&f.pin, &f.models, &server, &mut go_on()).unwrap();
        assert_eq!(
            *server.requests.borrow(),
            vec![(f.pin.url(&f.pin.files[2]), 300)],
            "only the rest is asked for"
        );
        assert_eq!(f.pin.state(&f.models), State::Ready);
        assert_eq!(
            fs::read(f.pin.directory(&f.models).join("model.safetensors")).unwrap(),
            f.contents[2]
        );
    }

    #[test]
    fn a_server_that_sends_the_whole_file_again_is_followed() {
        let f = fixture("norange");
        let mut server = served(&f);
        server.cut_after = Some(300);
        assert!(download(&f.pin, &f.models, &server, &mut go_on()).is_err());
        server.cut_after = None;
        server.ranges = false;
        download(&f.pin, &f.models, &server, &mut go_on()).unwrap();
        assert_eq!(
            fs::read(f.pin.directory(&f.models).join("model.safetensors")).unwrap(),
            f.contents[2]
        );
    }

    #[test]
    fn a_stopped_download_keeps_what_it_received() {
        let f = fixture("stopped");
        let error =
            download(&f.pin, &f.models, &served(&f), &mut |done, _| done < 500).unwrap_err();
        assert!(format!("{error:#}").contains("stopped"), "{error:#}");
        assert!(matches!(f.pin.state(&f.models), State::Partial(n) if n >= 500));
        download(&f.pin, &f.models, &served(&f), &mut go_on()).unwrap();
        assert_eq!(f.pin.state(&f.models), State::Ready);
    }

    #[test]
    fn a_ready_model_asks_for_nothing() {
        let f = fixture("ready");
        download(&f.pin, &f.models, &served(&f), &mut go_on()).unwrap();
        let server = served(&f);
        download(&f.pin, &f.models, &server, &mut go_on()).unwrap();
        assert!(server.requests.borrow().is_empty());
    }
}
