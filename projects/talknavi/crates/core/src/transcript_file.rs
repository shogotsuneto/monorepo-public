//! The transcript file of one session (specs/014-talknavi-transcript/contracts/transcript-file.md).

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use time::OffsetDateTime;
use time::macros::format_description;

use crate::line::TranscriptLine;

/// `talknavi transcript — started 2026-12-18 14:00`
pub fn heading(started: OffsetDateTime) -> String {
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]");
    format!(
        "talknavi transcript — started {}",
        started.format(format).expect("a date formats")
    )
}

/// `[14:00:12] me: The release is next week.`
pub fn format_line(line: &TranscriptLine) -> String {
    format!(
        "[{}] {}: {}",
        clock_time(line.started),
        line.speaker.label(),
        line.text
    )
}

/// `14:00:12`
pub fn clock_time(time: OffsetDateTime) -> String {
    time.format(format_description!("[hour]:[minute]:[second]"))
        .expect("a time formats")
}

/// Appends each line as it arrives and flushes it. The file is created at the first line, under a
/// name no existing file has. When writing fails, the lines wait and are written first when it
/// works again, so the file has no gap.
pub struct TranscriptWriter {
    directory: PathBuf,
    started: OffsetDateTime,
    file: Option<(PathBuf, File)>,
    waiting: VecDeque<String>,
}

impl TranscriptWriter {
    pub fn new(directory: impl Into<PathBuf>, started: OffsetDateTime) -> Self {
        Self {
            directory: directory.into(),
            started,
            file: None,
            waiting: VecDeque::new(),
        }
    }

    /// The file, once its first line has been written.
    pub fn path(&self) -> Option<&Path> {
        self.file.as_ref().map(|(path, _)| path.as_path())
    }

    /// Lines not yet in the file because writing failed.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    pub fn write(&mut self, line: &TranscriptLine) -> io::Result<()> {
        self.waiting.push_back(format_line(line));
        self.retry()
    }

    /// Writes what is waiting. Called by `write`; also usable on its own after a failure.
    pub fn retry(&mut self) -> io::Result<()> {
        if self.waiting.is_empty() {
            return Ok(());
        }
        if self.file.is_none() {
            self.file = Some(self.create()?);
        }
        let (_, file) = self.file.as_mut().expect("the file was just created");
        while let Some(text) = self.waiting.front() {
            writeln!(file, "{text}")?;
            file.flush()?;
            self.waiting.pop_front();
        }
        Ok(())
    }

    fn create(&self) -> io::Result<(PathBuf, File)> {
        std::fs::create_dir_all(&self.directory)?;
        let format = format_description!("[year]-[month]-[day]-[hour][minute][second]");
        let stem = format!(
            "talknavi-{}",
            self.started.format(format).expect("a date formats")
        );
        for n in 1..1000 {
            let name = if n == 1 {
                format!("{stem}.txt")
            } else {
                format!("{stem}-{n}.txt")
            };
            let path = self.directory.join(name);
            // create_new: an existing file is never opened for writing.
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    writeln!(file, "{}", heading(self.started))?;
                    return Ok((path, file));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free name for the transcript file",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Speaker;
    use time::macros::datetime;

    fn temp(name: &str) -> PathBuf {
        let base = std::env::var_os("TEST_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("talknavi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn line(second: u8, speaker: Speaker, text: &str, n: u64) -> TranscriptLine {
        let started = datetime!(2026-12-18 14:00:00 +9)
            .replace_second(second)
            .unwrap();
        TranscriptLine::new(started, speaker, text, n).unwrap()
    }

    #[test]
    fn the_file_has_the_heading_and_one_line_per_line() {
        let dir = temp("format");
        let mut writer = TranscriptWriter::new(&dir, datetime!(2026-12-18 14:00:05 +9));
        writer
            .write(&line(12, Speaker::Me, "The release is next week.", 1))
            .unwrap();
        writer
            .write(&line(
                19,
                Speaker::Other,
                "鍵のローテーションは済みましたか",
                2,
            ))
            .unwrap();
        let path = writer.path().unwrap().to_path_buf();
        assert_eq!(path.file_name().unwrap(), "talknavi-2026-12-18-140005.txt");
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "talknavi transcript — started 2026-12-18 14:00\n\
             [14:00:12] me: The release is next week.\n\
             [14:00:19] other: 鍵のローテーションは済みましたか\n"
        );
    }

    #[test]
    fn each_line_is_on_disk_as_soon_as_it_is_written() {
        let dir = temp("flush");
        let mut writer = TranscriptWriter::new(&dir, datetime!(2026-12-18 14:00:05 +9));
        writer.write(&line(1, Speaker::Me, "one", 1)).unwrap();
        // Read while the writer still holds the file open.
        let text = std::fs::read_to_string(writer.path().unwrap()).unwrap();
        assert!(text.ends_with("[14:00:01] me: one\n"));
    }

    #[test]
    fn no_line_no_file() {
        let dir = temp("empty");
        let writer = TranscriptWriter::new(&dir, datetime!(2026-12-18 14:00:05 +9));
        assert!(writer.path().is_none());
        assert!(!dir.exists());
    }

    #[test]
    fn a_taken_name_gets_a_number_and_the_earlier_file_is_untouched() {
        let dir = temp("taken");
        let started = datetime!(2026-12-18 14:00:05 +9);
        let mut first = TranscriptWriter::new(&dir, started);
        first
            .write(&line(1, Speaker::Me, "first session", 1))
            .unwrap();
        let mut second = TranscriptWriter::new(&dir, started);
        second
            .write(&line(2, Speaker::Me, "second session", 1))
            .unwrap();
        assert_eq!(
            second.path().unwrap().file_name().unwrap(),
            "talknavi-2026-12-18-140005-2.txt"
        );
        assert!(
            std::fs::read_to_string(first.path().unwrap())
                .unwrap()
                .ends_with("me: first session\n")
        );
    }

    #[test]
    fn lines_missed_while_writing_failed_are_written_first() {
        // A file where the folder should be makes creating it fail.
        let dir = temp("blocked");
        std::fs::write(&dir, "in the way").unwrap();
        let mut writer = TranscriptWriter::new(&dir, datetime!(2026-12-18 14:00:05 +9));
        assert!(writer.write(&line(1, Speaker::Me, "one", 1)).is_err());
        assert!(writer.write(&line(2, Speaker::Other, "two", 2)).is_err());
        assert_eq!(writer.waiting(), 2);
        std::fs::remove_file(&dir).unwrap();
        writer.write(&line(3, Speaker::Me, "three", 3)).unwrap();
        assert_eq!(writer.waiting(), 0);
        let text = std::fs::read_to_string(writer.path().unwrap()).unwrap();
        assert!(
            text.ends_with("[14:00:01] me: one\n[14:00:02] other: two\n[14:00:03] me: three\n"),
            "{text}"
        );
    }
}
