//! Size limits on what a user can store or send to the embedder.
//!
//! Every surface (MCP, web, CLI) writes through `hepta-core`, so the limits
//! live here and are checked before anything is embedded or written. Their
//! job is to bound what one account can cost: storage, and embedder CPU per
//! call. They are generous for real material: a two-minute spoken answer is
//! around 2,000 characters in English, a long Japanese one about the same.
//!
//! Lengths count characters (Unicode scalar values), not bytes, so the limit
//! means the same in every language.
//!
//! A breach is a [`LimitError`] inside the returned `anyhow::Error`. Surfaces
//! can find it with `downcast_ref::<LimitError>()` and show its message to the
//! caller, which is written to be acted on, instead of reporting an internal
//! error.

use std::fmt;

/// Longest story or prompt text, in characters.
pub const MAX_TEXT_CHARS: usize = 10_000;
/// Longest search query, in characters.
pub const MAX_QUERY_CHARS: usize = 2_000;
/// Most tags on one story or prompt.
pub const MAX_TAGS: usize = 32;
/// Longest single tag, in characters.
pub const MAX_TAG_CHARS: usize = 64;
/// Longest language code, in characters ("en", "ja", "pt-BR", …).
pub const MAX_LANGUAGE_CHARS: usize = 16;
/// Longest note on a prompt–story link, in characters.
pub const MAX_NOTES_CHARS: usize = 2_000;

/// A value over one of this module's limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitError {
    /// What was too large, e.g. "text" or "tag \"leadership…\"".
    pub field: String,
    /// The limit, in the unit [`LimitError::unit`] names.
    pub max: usize,
    /// How large it was.
    pub actual: usize,
    /// "characters" or "tags".
    pub unit: &'static str,
}

impl fmt::Display for LimitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is too long: {} {}, and the limit is {}",
            self.field, self.actual, self.unit, self.max
        )
    }
}

impl std::error::Error for LimitError {}

fn chars(field: impl Into<String>, value: &str, max: usize) -> Result<(), LimitError> {
    let actual = value.chars().count();
    if actual > max {
        return Err(LimitError {
            field: field.into(),
            max,
            actual,
            unit: "characters",
        });
    }
    Ok(())
}

/// Check a story's or prompt's text.
pub fn check_text(text: &str) -> Result<(), LimitError> {
    chars("text", text, MAX_TEXT_CHARS)
}

/// Check a search query.
pub fn check_query(query: &str) -> Result<(), LimitError> {
    chars("query", query, MAX_QUERY_CHARS)
}

/// Check a language code.
pub fn check_language(language: &str) -> Result<(), LimitError> {
    chars("language", language, MAX_LANGUAGE_CHARS)
}

/// Check a set of tags: how many, and each one's length.
pub fn check_tags(tags: &[String]) -> Result<(), LimitError> {
    if tags.len() > MAX_TAGS {
        return Err(LimitError {
            field: "tags".into(),
            max: MAX_TAGS,
            actual: tags.len(),
            unit: "tags",
        });
    }
    for tag in tags {
        let shown: String = tag.chars().take(20).collect();
        let ellipsis = if tag.chars().count() > 20 { "…" } else { "" };
        chars(format!("tag \"{shown}{ellipsis}\""), tag, MAX_TAG_CHARS)?;
    }
    Ok(())
}

/// Check a link's note.
pub fn check_notes(notes: &str) -> Result<(), LimitError> {
    chars("notes", notes, MAX_NOTES_CHARS)
}

/// Check every field of a new or edited entry that is present.
pub fn check_entry(
    text: Option<&str>,
    language: Option<&str>,
    tags: Option<&[String]>,
) -> Result<(), LimitError> {
    if let Some(text) = text {
        check_text(text)?;
    }
    if let Some(language) = language {
        check_language(language)?;
    }
    if let Some(tags) = tags {
        check_tags(tags)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_characters_not_bytes() {
        // 10,000 Japanese characters are 30,000 bytes, and still allowed.
        assert!(check_text(&"話".repeat(MAX_TEXT_CHARS)).is_ok());
        let err = check_text(&"話".repeat(MAX_TEXT_CHARS + 1)).unwrap_err();
        assert_eq!(err.actual, MAX_TEXT_CHARS + 1);
        assert_eq!(
            err.to_string(),
            "text is too long: 10001 characters, and the limit is 10000"
        );
    }

    #[test]
    fn tags_are_limited_in_number_and_length() {
        let many: Vec<String> = (0..=MAX_TAGS).map(|i| format!("t{i}")).collect();
        assert_eq!(check_tags(&many).unwrap_err().field, "tags");
        assert!(check_tags(&many[..MAX_TAGS]).is_ok());

        let long = vec!["x".repeat(MAX_TAG_CHARS + 1)];
        let err = check_tags(&long).unwrap_err();
        assert_eq!(err.field, format!("tag \"{}…\"", "x".repeat(20)));
    }

    #[test]
    fn check_entry_skips_absent_fields() {
        assert!(check_entry(None, None, None).is_ok());
        let long = "x".repeat(MAX_LANGUAGE_CHARS + 1);
        assert_eq!(
            check_entry(Some("fine"), Some(&long), None)
                .unwrap_err()
                .field,
            "language"
        );
    }

    #[test]
    fn the_error_survives_anyhow() {
        let e: anyhow::Error = check_query(&"q".repeat(MAX_QUERY_CHARS + 1))
            .unwrap_err()
            .into();
        assert!(e.downcast_ref::<LimitError>().is_some());
    }
}
