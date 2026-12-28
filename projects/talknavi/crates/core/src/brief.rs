//! Error texts short enough to show.
//!
//! A library's error can be megabytes long: when the Mac's shader compiler refused the recognition
//! library's kernels, one error carried every diagnostic of the compiler
//! (specs/014-talknavi-transcript/research.md, R3).

/// The longest text shown, in characters.
const LONGEST: usize = 300;

/// The first line of `text` that says something, cut to a length that fits a line or two.
pub fn brief(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if line.chars().count() <= LONGEST {
        return line.to_string();
    }
    let cut: String = line.chars().take(LONGEST).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_is_kept() {
        assert_eq!(brief("no such file"), "no such file");
    }

    #[test]
    fn only_the_first_line_that_says_something_is_kept() {
        assert_eq!(
            brief("\n  Metal error: 318:14: constructor\n  METAL_FUNC BlockMMA(\n     ^\n"),
            "Metal error: 318:14: constructor"
        );
    }

    #[test]
    fn a_long_line_is_cut_and_marked() {
        let long = "é".repeat(5_000);
        let short = brief(&long);
        assert_eq!(short.chars().count(), LONGEST + 1);
        assert!(short.ends_with('…'));
    }

    #[test]
    fn nothing_gives_nothing() {
        assert_eq!(brief(" \n\n"), "");
    }
}
