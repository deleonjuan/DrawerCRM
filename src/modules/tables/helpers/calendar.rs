//! Month grids and day moves for the calendar view. Dates are ISO `YYYY-MM-DD` strings.
use super::entry_text::{days, parse_date};

pub const MONTH_NAMES: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The civil date of a day count since 1970-01-01 (inverse of `days`).
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn iso(n: i64) -> String {
    let (y, m, d) = civil(n);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `(year, month)` of an ISO date, or of today's month when it can't be read.
pub fn month_of(date: &str) -> (i64, i64) {
    parse_date(date).map(|(y, m, _)| (y, m)).unwrap_or((1970, 1))
}

/// `delta` months after `(y, m)`.
pub fn add_months((y, m): (i64, i64), delta: i64) -> (i64, i64) {
    let n = y * 12 + (m - 1) + delta;
    (n.div_euclid(12), n.rem_euclid(12) + 1)
}

/// Every day shown for a month: whole weeks from the Monday on or before the 1st to the Sunday on
/// or after its last day (4 to 6 weeks).
pub fn month_grid((y, m): (i64, i64)) -> Vec<String> {
    let first = days(y, m, 1);
    let (ny, nm) = add_months((y, m), 1);
    let last = days(ny, nm, 1) - 1;
    // 1970-01-01 was a Thursday: Monday-based weekday is (n + 3) mod 7.
    let start = first - (first + 3).rem_euclid(7);
    let end = last + (6 - (last + 3).rem_euclid(7));
    (start..=end).map(iso).collect()
}

/// The day part of a stored date or datetime.
pub fn day_of(value: &str) -> &str {
    value.get(..10).unwrap_or(value)
}

/// A date moved to `day`, keeping its time of day: "2027-01-05T10:30" on the 8th is "2027-01-08T10:30".
pub fn move_to_day(value: &str, day: &str) -> String {
    format!("{day}{}", value.get(10..).unwrap_or(""))
}

/// "Wed, Dec 30" for a day.
pub fn day_label(day: &str) -> String {
    let Some((y, m, d)) = parse_date(day) else { return day.to_string() };
    let weekday = WEEKDAYS[(days(y, m, d) + 3).rem_euclid(7) as usize];
    format!("{weekday}, {} {d}", &MONTH_NAMES[(m - 1) as usize][..3])
}

/// The day `delta` days after `day`.
pub fn add_days(day: &str, delta: i64) -> String {
    match parse_date(day) {
        Some((y, m, d)) => iso(days(y, m, d) + delta),
        None => day.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_grids_start_on_monday() {
        let jan = month_grid((2027, 1)); // Jan 1 2027 is a Friday
        assert_eq!((jan[0].as_str(), jan.last().unwrap().as_str(), jan.len()), ("2026-12-28", "2027-01-31", 35));
        let feb = month_grid((2027, 2)); // starts on a Monday, ends on a Sunday: 4 weeks
        assert_eq!((feb[0].as_str(), feb.len()), ("2027-02-01", 28));
        let leap = month_grid((2028, 2));
        assert!(leap.contains(&"2028-02-29".to_string()));
        assert_eq!(month_grid((2026, 8)).len(), 42); // Aug 2026 spans six weeks
    }

    #[test]
    fn months_and_days_move() {
        assert_eq!(add_months((2027, 1), -1), (2026, 12));
        assert_eq!(add_months((2027, 12), 1), (2028, 1));
        assert_eq!(move_to_day("2027-01-05T10:30", "2027-01-08"), "2027-01-08T10:30");
        assert_eq!(move_to_day("2027-01-05", "2027-01-08"), "2027-01-08");
        assert_eq!(add_days("2028-02-28", 1), "2028-02-29");
        assert_eq!(add_days("2027-01-01", -1), "2026-12-31");
        assert_eq!(day_of("2027-01-05T10:30"), "2027-01-05");
        assert_eq!(day_label("2026-12-30"), "Wed, Dec 30");
    }
}
