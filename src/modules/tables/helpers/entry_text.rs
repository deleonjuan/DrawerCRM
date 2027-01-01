//! How a note reads in the activity chat: old separate titles fold into the text, and its time says
//! "Today", "Yesterday" or "Tomorrow" when it can. Times are local `YYYY-MM-DDTHH:MM` strings.
use crate::models::EntryDto;

/// The note's text: an old separate title goes back on the first line.
pub fn note_text(e: &EntryDto) -> String {
    match e.title.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("{t}\n{}", e.body),
        None => e.body.clone(),
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
pub(crate) fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn parse_date(s: &str) -> Option<(i64, i64, i64)> {
    let y = s.get(0..4)?.parse().ok()?;
    let m = s.get(5..7)?.parse().ok()?;
    let d = s.get(8..10)?.parse().ok()?;
    Some((y, m, d))
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "Today · 10:30", "Yesterday · 09:00", "Tomorrow · 14:00", "Mar 5 · 10:30", "Mar 5, 2023 · 10:30".
pub fn when_label(occurred: &str, now: &str) -> String {
    let time = occurred.get(11..16).unwrap_or("");
    let Some((y, m, d)) = parse_date(occurred).filter(|(_, m, _)| (1..=12).contains(m)) else { return occurred.replace('T', " ") };
    let day = match parse_date(now) {
        Some((ny, nm, nd)) => match days(y, m, d) - days(ny, nm, nd) {
            0 => "Today".to_string(),
            -1 => "Yesterday".to_string(),
            1 => "Tomorrow".to_string(),
            _ if y == ny => format!("{} {d}", MONTHS[(m - 1) as usize]),
            _ => format!("{} {d}, {y}", MONTHS[(m - 1) as usize]),
        },
        None => format!("{} {d}, {y}", MONTHS[(m - 1) as usize]),
    };
    if time.is_empty() { day } else { format!("{day} · {time}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EntryKind;

    fn entry(title: Option<&str>, body: &str) -> EntryDto {
        EntryDto {
            id: "e".into(),
            record_id: "r".into(),
            kind: EntryKind::Note,
            title: title.map(Into::into),
            body: body.into(),
            occurred_time: "2024-03-05T10:30".into(),
            created_time: String::new(),
            edited: false,
        }
    }

    #[test]
    fn old_titles_fold_into_the_text() {
        assert_eq!(note_text(&entry(Some("Kickoff"), "On site")), "Kickoff\nOn site");
        assert_eq!(note_text(&entry(None, "Just text")), "Just text");
    }

    #[test]
    fn friendly_times() {
        let now = "2024-03-01T12:00";
        assert_eq!(when_label("2024-03-01T09:15", now), "Today · 09:15");
        assert_eq!(when_label("2024-02-29T18:00", now), "Yesterday · 18:00"); // leap day
        assert_eq!(when_label("2024-03-02T08:00", now), "Tomorrow · 08:00");
        assert_eq!(when_label("2024-07-04T10:00", now), "Jul 4 · 10:00");
        assert_eq!(when_label("2023-12-31T23:59", now), "Dec 31, 2023 · 23:59");
        assert_eq!(when_label("2024-12-31T10:00", "2025-01-01T09:00"), "Yesterday · 10:00"); // across a year
    }
}
