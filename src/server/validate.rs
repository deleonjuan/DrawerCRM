use super::constants::{MAX_LONG_TEXT_CHARS, MAX_NAME_CHARS, MAX_TEXT_CHARS};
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

/// Long text cell: capped length, line breaks kept.
pub fn long_text(raw: &str) -> AppResult<String> {
    if raw.chars().count() > MAX_LONG_TEXT_CHARS {
        return Err(AppError::Invalid(format!("Text is longer than {MAX_LONG_TEXT_CHARS} characters")));
    }
    Ok(raw.to_string())
}

fn no_space(s: &str, what: &str) -> AppResult<()> {
    if s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::Invalid(format!("{what} can't contain spaces")));
    }
    Ok(())
}

pub fn email(raw: &str) -> AppResult<String> {
    let s = raw.trim();
    no_space(s, "Email")?;
    let ok = s.len() <= 254
        && s.split_once('@').is_some_and(|(l, d)| !l.is_empty() && !d.contains('@') && d.contains('.') && !d.starts_with('.') && !d.ends_with('.'));
    if !ok {
        return Err(AppError::Invalid("That isn't a valid email address".into()));
    }
    Ok(s.to_string())
}

/// Digits with the usual separators: `+1 (555) 123-4567`.
pub fn phone(raw: &str) -> AppResult<String> {
    let s = raw.trim();
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let ok = s.len() <= 30 && (3..=15).contains(&digits) && s.chars().all(|c| c.is_ascii_digit() || " +-().".contains(c));
    if !ok {
        return Err(AppError::Invalid("That isn't a valid phone number".into()));
    }
    Ok(s.to_string())
}

/// Only http(s): the cell renders a link, so `javascript:` and friends must not get in.
pub fn url(raw: &str) -> AppResult<String> {
    let s = raw.trim();
    no_space(s, "URL")?;
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"));
    if s.chars().count() > 2_000 || rest.is_none_or(str::is_empty) {
        return Err(AppError::Invalid("URLs must start with http:// or https://".into()));
    }
    Ok(s.to_string())
}

/// `YYYY-MM-DD`, optionally `THH:MM[:SS[.fff]][Z]`. Returned as written (trimmed).
pub fn iso_date(raw: &str) -> AppResult<String> {
    fn num(s: &str, len: usize) -> Option<u32> {
        (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
    }
    fn time_ok(t: &str) -> Option<()> {
        let mut p = t.strip_suffix('Z').unwrap_or(t).split(':');
        (num(p.next()?, 2)? < 24 && num(p.next()?, 2)? < 60).then_some(())?;
        if let Some(sec) = p.next() {
            let (s, frac) = sec.split_once('.').map_or((sec, None), |(s, f)| (s, Some(f)));
            (num(s, 2)? < 60 && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))).then_some(())?;
        }
        p.next().is_none().then_some(())
    }
    fn date_ok(d: &str) -> Option<()> {
        let mut p = d.split('-');
        let (y, m, day) = (num(p.next()?, 4)?, num(p.next()?, 2)?, num(p.next()?, 2)?);
        let dim = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
            2 => 28,
            _ => return None,
        };
        ((1..=dim).contains(&day) && p.next().is_none()).then_some(())
    }
    let s = raw.trim();
    let (d, t) = s.split_once('T').map_or((s, None), |(d, t)| (d, Some(t)));
    if date_ok(d).is_none() || t.is_some_and(|t| time_ok(t).is_none()) {
        return Err(AppError::Invalid("That isn't a valid date".into()));
    }
    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert!(email("a@b.co").is_ok() && email("a@b").is_err() && email("a b@c.d").is_err());
        assert!(phone("+1 (555) 123-4567").is_ok() && phone("abc").is_err() && phone("12").is_err());
        assert!(url("https://x.io/a?b=1").is_ok() && url("javascript:alert(1)").is_err() && url("http://").is_err());
        for ok in ["2024-02-29", "2024-05-01T10:30", "2024-05-01T10:30:15.5Z"] {
            assert!(iso_date(ok).is_ok(), "{ok}");
        }
        for bad in ["2023-02-29", "2024-13-01", "2024-5-1", "2024-05-01T25:00", "x", "2024-05-01T10"] {
            assert!(iso_date(bad).is_err(), "{bad}");
        }
    }
}
