//! Whether the speech model is ready, and bringing it there: on the first use a download, after
//! the person agrees; on every start of the app, loading it. The user story is "first use"
//! (specs/014-talknavi-transcript/spec.md, User Story 3). Nothing is downloaded before the person
//! agrees (FR-019); with the model on disk nothing is asked and no network call is made (FR-016).
//! The permissions are macOS's to ask, at the first Start; the recorder says what is missing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use talknavi_core::{Recognizer, brief};
use talknavi_recognize::model::{self, Fetch, ModelPin, State};
use talknavi_view::{ModelStatus, ModelView};

use crate::recorder::Recorder;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelState {
    /// The model is not on this machine, or only partly (`have` bytes): the person is asked.
    NeedsModel {
        have: u64,
    },
    Downloading {
        done: u64,
    },
    /// What was received stays; agreeing again continues from it.
    DownloadFailed {
        reason: String,
        have: u64,
    },
    Loading,
    LoadFailed(String),
    Ready {
        /// Why the GPU is not used, when it is not.
        without_gpu: Option<String>,
    },
}

/// The model's state from what is on disk, before anything was asked or done.
pub fn first_state(state: State) -> ModelState {
    match state {
        State::Missing => ModelState::NeedsModel { have: 0 },
        State::Partial(have) => ModelState::NeedsModel { have },
        State::Ready => ModelState::Loading,
    }
}

fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

/// The model's state as the window shows it.
pub fn view(state: &ModelState, pin: &ModelPin) -> ModelView {
    let total = pin.total_size();
    let (status, done, reason) = match state {
        ModelState::NeedsModel { have } => (ModelStatus::NeedsModel, *have, None),
        ModelState::Downloading { done } => (ModelStatus::Downloading, *done, None),
        ModelState::DownloadFailed { reason, have } => {
            (ModelStatus::DownloadFailed, *have, Some(reason.clone()))
        }
        ModelState::Loading => (ModelStatus::Loading, total, None),
        ModelState::LoadFailed(reason) => (ModelStatus::LoadFailed, total, Some(reason.clone())),
        ModelState::Ready { .. } => (ModelStatus::Ready, total, None),
    };
    ModelView {
        state: status,
        name: pin.name.into(),
        from: "huggingface.co".into(),
        megabytes: megabytes(total),
        // Whole megabytes that are there: never "all" before the last byte.
        done_megabytes: if done >= total {
            megabytes(total)
        } else {
            done / 1_000_000
        },
        reason,
        note: match state {
            ModelState::Ready {
                without_gpu: Some(why),
            } => Some(format!(
                "Speech is recognised without the GPU ({why}), so lines may arrive later than \
                 usual."
            )),
            _ => None,
        },
    }
}

/// A loaded model, and why it runs without the GPU when it does: it is then slower, and the
/// window says so (specs/014-talknavi-transcript/research.md, R3).
pub struct Loaded {
    pub recognizer: Box<dyn Recognizer>,
    pub without_gpu: Option<String>,
}

pub type Load = dyn Fn(&Path) -> anyhow::Result<Loaded> + Send + Sync;

/// What the model's setup needs from outside.
pub struct ModelWorld {
    pub pin: &'static ModelPin,
    /// The folder for all models; `None` when there is no home folder.
    pub models: Option<PathBuf>,
    pub fetch: Box<dyn Fetch + Send + Sync>,
    pub load: Box<Load>,
}

/// The model's setup as the app has it: the app's model, from huggingface.co, on the GPU when there is one.
pub fn device_model_world() -> ModelWorld {
    ModelWorld {
        pin: model::find(crate::DEFAULT_MODEL).expect("the app's model is pinned"),
        models: crate::paths::models(),
        fetch: Box::new(model::Http),
        load: Box::new(|directory| {
            let whisper =
                talknavi_recognize::Whisper::load(directory, talknavi_recognize::Compute::Auto)?;
            Ok(Loaded {
                without_gpu: whisper.gpu_refused().map(Into::into),
                recognizer: Box::new(whisper),
            })
        }),
    }
}

/// Brings the recorder from "no model" to "Start works". Cheap to clone.
#[derive(Clone)]
pub struct ModelSetup {
    recorder: Recorder,
    world: Arc<ModelWorld>,
    state: Arc<Mutex<ModelState>>,
    /// True while a download or a load runs.
    busy: Arc<AtomicBool>,
}

impl ModelSetup {
    pub fn new(recorder: Recorder, world: ModelWorld) -> Self {
        Self {
            recorder,
            world: Arc::new(world),
            state: Arc::new(Mutex::new(ModelState::Loading)),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    /// When the app starts: loads the model if it is there, on a thread of its own; else the
    /// window asks.
    pub fn begin(&self) {
        let this = self.clone();
        std::thread::Builder::new()
            .name("talknavi-model".into())
            .spawn(move || this.begin_now())
            .expect("a thread starts");
    }

    /// The person agreed to the download: downloads what is missing, then loads.
    pub fn agree(&self) {
        let this = self.clone();
        std::thread::Builder::new()
            .name("talknavi-model".into())
            .spawn(move || this.agree_now())
            .expect("a thread starts");
    }

    /// `begin`, on the caller's thread.
    pub fn begin_now(&self) {
        let Some(models) = &self.world.models else {
            return self.set(ModelState::LoadFailed(
                "No home folder: nowhere to keep the model.".into(),
            ));
        };
        let state = first_state(self.world.pin.state(models));
        let there = state == ModelState::Loading;
        self.set(state);
        if there {
            self.once(|| self.load(&self.world.pin.directory(models)));
        }
    }

    /// `agree`, on the caller's thread.
    pub fn agree_now(&self) {
        let asked = matches!(
            *self.state.lock().unwrap_or_else(|e| e.into_inner()),
            ModelState::NeedsModel { .. } | ModelState::DownloadFailed { .. }
        );
        let Some(models) = &self.world.models else {
            return;
        };
        if !asked {
            return;
        }
        self.once(|| {
            let pin = self.world.pin;
            let mut shown = u64::MAX;
            let mut progress = |done: u64, _total: u64| {
                // The window is told once per megabyte, not once per packet.
                if done / 1_000_000 != shown {
                    shown = done / 1_000_000;
                    self.set(ModelState::Downloading { done });
                }
                true
            };
            match model::download(pin, models, &*self.world.fetch, &mut progress) {
                Ok(directory) => self.load(&directory),
                Err(error) => {
                    let have = match pin.state(models) {
                        State::Partial(have) => have,
                        _ => 0,
                    };
                    self.set(ModelState::DownloadFailed {
                        reason: brief(&format!("{error:#}")),
                        have,
                    });
                }
            }
        });
    }

    fn load(&self, directory: &Path) {
        self.set(ModelState::Loading);
        match (self.world.load)(directory) {
            Ok(Loaded {
                recognizer,
                without_gpu,
            }) => {
                self.recorder.set_recognizer(recognizer);
                self.set(ModelState::Ready { without_gpu });
            }
            Err(error) => self.set(ModelState::LoadFailed(brief(&format!("{error:#}")))),
        }
    }

    /// Runs `work` unless a download or a load already runs: a second click changes nothing.
    fn once(&self, work: impl FnOnce()) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        work();
        self.busy.store(false, Ordering::SeqCst);
    }

    fn set(&self, state: ModelState) {
        self.recorder.set_model(view(&state, self.world.pin));
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::tests::{temp, world};
    use std::io;
    use std::sync::Mutex;
    use talknavi_recognize::model::FilePin;
    use talknavi_view::Phase;

    /// A model of 23 bytes, with the checksums of its contents.
    static SMALL: ModelPin = ModelPin {
        name: "small-test",
        repository: "example/whisper",
        revision: "0123456789abcdef",
        files: [
            FilePin {
                name: "config.json",
                size: 6,
                sha256: "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910",
            },
            FilePin {
                name: "tokenizer.json",
                size: 9,
                sha256: "5f97e3774c51edd1d63706c2ec3826c564a067794770cdab0f8c4797971cacf9",
            },
            FilePin {
                name: "model.safetensors",
                size: 8,
                sha256: "fa47a1dc2eaad8414f129b768e1bc3ab746de3ee7d73d82c9356a9ca2ad772f4",
            },
        ],
    };

    /// Serves the model's files and counts the calls; can break off after some.
    struct Served {
        calls: Arc<Mutex<Vec<String>>>,
        fail_after: Arc<Mutex<Option<usize>>>,
    }

    impl Fetch for Served {
        fn fetch(
            &self,
            url: &str,
            from: u64,
            sink: &mut dyn FnMut(&[u8]) -> io::Result<()>,
        ) -> anyhow::Result<u64> {
            let mut calls = self.calls.lock().unwrap();
            if self
                .fail_after
                .lock()
                .unwrap()
                .is_some_and(|n| calls.len() >= n)
            {
                anyhow::bail!("the network is gone");
            }
            calls.push(url.to_string());
            let content: &[u8] = match url.rsplit('/').next().unwrap() {
                "config.json" => b"config",
                "tokenizer.json" => b"tokenizer",
                _ => b"weights!",
            };
            sink(&content[from as usize..])?;
            Ok(from)
        }
    }

    struct Made {
        setup: ModelSetup,
        recorder: Recorder,
        calls: Arc<Mutex<Vec<String>>>,
        fail_after: Arc<Mutex<Option<usize>>>,
        loaded: Arc<Mutex<Vec<PathBuf>>>,
        models: PathBuf,
    }

    fn make(name: &str, load_fails: bool) -> Made {
        make_with(name, load_fails, None)
    }

    fn make_with(name: &str, load_fails: bool, without_gpu: Option<String>) -> Made {
        let dir = temp(name);
        let (world, _) = world(dir.join("transcripts"));
        let recorder = Recorder::new(world);
        let (calls, fail_after, loaded) = (
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(Vec::new())),
        );
        let seen = loaded.clone();
        let setup = ModelWorld {
            pin: &SMALL,
            models: Some(dir.join("models")),
            fetch: Box::new(Served {
                calls: calls.clone(),
                fail_after: fail_after.clone(),
            }),
            load: Box::new(move |directory| {
                seen.lock().unwrap().push(directory.to_path_buf());
                if load_fails {
                    anyhow::bail!("the weights are broken\nat tensor 12")
                }
                Ok(Loaded {
                    recognizer: Box::new(|_: &[f32]| -> anyhow::Result<Option<String>> {
                        Ok(None)
                    }),
                    without_gpu: without_gpu.clone(),
                })
            }),
        };
        Made {
            setup: ModelSetup::new(recorder.clone(), setup),
            recorder,
            calls,
            fail_after,
            loaded,
            models: dir.join("models"),
        }
    }

    fn status(made: &Made) -> ModelStatus {
        made.recorder.view().model.state
    }

    #[test]
    fn each_state_of_the_model_on_disk_has_its_first_state() {
        assert_eq!(
            first_state(State::Missing),
            ModelState::NeedsModel { have: 0 }
        );
        assert_eq!(
            first_state(State::Partial(7)),
            ModelState::NeedsModel { have: 7 }
        );
        assert_eq!(first_state(State::Ready), ModelState::Loading);
    }

    #[test]
    fn the_window_is_told_what_is_downloaded_from_where_and_how_much() {
        let pin = model::find("large-v3-turbo").unwrap();
        let asked = view(&ModelState::NeedsModel { have: 0 }, pin);
        assert_eq!(
            (asked.state, asked.name.as_str(), asked.from.as_str()),
            (ModelStatus::NeedsModel, "large-v3-turbo", "huggingface.co")
        );
        assert_eq!((asked.megabytes, asked.done_megabytes), (1621, 0));
        // A download that was interrupted goes on from what is there.
        assert_eq!(
            view(&ModelState::NeedsModel { have: 500_000_000 }, pin).done_megabytes,
            500
        );
        let failed = view(
            &ModelState::DownloadFailed {
                reason: "the network is gone".into(),
                have: 1_000_000,
            },
            pin,
        );
        assert_eq!(
            (
                failed.state,
                failed.reason.as_deref(),
                failed.done_megabytes
            ),
            (ModelStatus::DownloadFailed, Some("the network is gone"), 1)
        );
        assert_eq!(
            view(&ModelState::Downloading { done: 2_500_000 }, pin).state,
            ModelStatus::Downloading
        );
        assert_eq!(view(&ModelState::Loading, pin).state, ModelStatus::Loading);
        assert_eq!(
            view(&ModelState::LoadFailed("x".into()), pin)
                .reason
                .as_deref(),
            Some("x")
        );
        let ready = view(&ModelState::Ready { without_gpu: None }, pin);
        assert_eq!(
            (ready.state, ready.done_megabytes),
            (ModelStatus::Ready, 1621)
        );
    }

    #[test]
    fn without_the_model_nothing_is_downloaded_until_the_person_agrees() {
        let made = make("ask", false);
        made.setup.begin_now();
        assert_eq!(status(&made), ModelStatus::NeedsModel);
        assert!(made.calls.lock().unwrap().is_empty());
        assert!(made.loaded.lock().unwrap().is_empty());
        // Start does nothing yet.
        assert_eq!(made.recorder.start().phase, Phase::Idle);

        made.setup.agree_now();
        assert_eq!(made.calls.lock().unwrap().len(), 3);
        assert_eq!(
            *made.loaded.lock().unwrap(),
            [SMALL.directory(&made.models)]
        );
        assert_eq!(status(&made), ModelStatus::Ready);
        // Start is available at once.
        assert_eq!(made.recorder.start().phase, Phase::Running);
        made.recorder.stop();
    }

    #[test]
    fn with_the_model_on_disk_nothing_is_asked_and_no_network_call_is_made() {
        let made = make("there", false);
        made.setup.begin_now();
        made.setup.agree_now();
        let calls = made.calls.lock().unwrap().len();

        // The next start of the app.
        let again = ModelSetup::new(
            made.recorder.clone(),
            ModelWorld {
                pin: &SMALL,
                models: Some(made.models.clone()),
                fetch: Box::new(Served {
                    calls: made.calls.clone(),
                    fail_after: made.fail_after.clone(),
                }),
                load: Box::new(|_| {
                    Ok(Loaded {
                        recognizer: Box::new(|_: &[f32]| -> anyhow::Result<Option<String>> {
                            Ok(None)
                        }),
                        without_gpu: None,
                    })
                }),
            },
        );
        again.begin_now();
        assert_eq!(status(&made), ModelStatus::Ready);
        // Agreeing when there is nothing to agree to does nothing either.
        again.agree_now();
        assert_eq!(made.calls.lock().unwrap().len(), calls);
    }

    #[test]
    fn a_failed_download_is_said_and_agreeing_again_continues_it() {
        let made = make("broken", false);
        made.setup.begin_now();
        *made.fail_after.lock().unwrap() = Some(1);
        made.setup.agree_now();
        let view = made.recorder.view().model;
        assert_eq!(view.state, ModelStatus::DownloadFailed);
        assert!(view.reason.unwrap().contains("the network is gone"));
        assert!(made.loaded.lock().unwrap().is_empty());
        assert_eq!(made.recorder.start().phase, Phase::Idle);

        *made.fail_after.lock().unwrap() = None;
        made.setup.agree_now();
        assert_eq!(status(&made), ModelStatus::Ready);
        // The file that had arrived was not fetched again.
        assert_eq!(made.calls.lock().unwrap().len(), 3);
    }

    #[test]
    fn a_model_that_runs_without_the_gpu_is_said() {
        let made = make_with("cpu", false, Some("Metal refused the shaders".into()));
        made.setup.begin_now();
        made.setup.agree_now();
        let view = made.recorder.view().model;
        assert_eq!(view.state, ModelStatus::Ready);
        assert_eq!(
            view.note.as_deref(),
            Some(
                "Speech is recognised without the GPU (Metal refused the shaders), so lines may \
                 arrive later than usual."
            )
        );
        // With the GPU there is nothing to say.
        let made = make("gpu", false);
        made.setup.begin_now();
        made.setup.agree_now();
        assert_eq!(made.recorder.view().model.note, None);
    }

    #[test]
    fn a_model_that_cannot_be_loaded_is_said_in_one_line() {
        let made = make("unloadable", true);
        made.setup.begin_now();
        made.setup.agree_now();
        let view = made.recorder.view().model;
        assert_eq!(view.state, ModelStatus::LoadFailed);
        assert_eq!(view.reason.as_deref(), Some("the weights are broken"));
    }

    #[test]
    fn without_a_home_folder_there_is_nowhere_to_keep_the_model() {
        let mut made = make("homeless", false);
        let setup = ModelWorld {
            pin: &SMALL,
            models: None,
            fetch: Box::new(Served {
                calls: made.calls.clone(),
                fail_after: made.fail_after.clone(),
            }),
            load: Box::new(|_| anyhow::bail!("not reached")),
        };
        made.setup = ModelSetup::new(made.recorder.clone(), setup);
        made.setup.begin_now();
        let view = made.recorder.view().model;
        assert_eq!(view.state, ModelStatus::LoadFailed);
        assert_eq!(
            view.reason.as_deref(),
            Some("No home folder: nowhere to keep the model.")
        );
    }
}
