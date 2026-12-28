use super::constants::{MAX_NAME_CHARS, MAX_TEXT_CHARS};
use super::{AppError, AppResult};

/// Names of folders, tables and fields: trimmed, 1..=255 chars, no control characters.
pub fn name(raw: &str) -> AppResult<String> {
    let n = raw.trim();
    if n.is_empty() {
        return Err(AppError::Invalid("Name can't be empty".into()));
    }
    if n.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::Invalid(format!("Name is longer than {MAX_NAME_CHARS} characters")));
    }
    if n.chars().any(char::is_control) {
        return Err(AppError::Invalid("Name can't contain control characters".into()));
    }
    Ok(n.to_string())
}

/// Single-line text cell: capped length, line breaks become spaces.
pub fn single_line_text(raw: &str) -> AppResult<String> {
    if raw.chars().count() > MAX_TEXT_CHARS {
        return Err(AppError::Invalid(format!("Text is longer than {MAX_TEXT_CHARS} characters")));
    }
    Ok(raw.replace(['\r', '\n'], " "))
}
