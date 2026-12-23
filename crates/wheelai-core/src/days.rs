//! Calendar days as the usage file keys them, `YYYY-MM-DD`, counted as days since 1970-01-01 so
//! spans, streaks and the calendar are plain arithmetic. The app works out today's local date;
//! nothing here reads a clock or a time zone.

/// The day number of a `YYYY-MM-DD` key, or `None` when it isn't exactly a real date.
pub fn day_number(key: &str) -> Option<i64> {
    let b = key.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let s = key.get(r)?;
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if !(1..=12).contains(&m) || d == 0 || d > month_days(y as i64, m) {
        return None;
    }
    Some(from_civil(y as i64, m, d))
}
/// The key of a day number.
pub fn day_key(n: i64) -> String {
    let (y, m, d) = to_civil(n);
    format!("{y:04}-{m:02}-{d:02}")
}
/// The days as [`weekday`] numbers them.
pub const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// The name of the weekday a day falls on.
pub fn day_name(n: i64) -> &'static str {
    DAYS[weekday(n) as usize]
}
/// A month's name (1–12).
pub fn month_name(month: u32) -> &'static str {
    MONTHS[(month as usize + 11) % 12]
}
/// A month's name in three letters.
pub fn month_short(month: u32) -> &'static str {
    &month_name(month)[..3]
}
/// The key of a calendar date, or `None` when it isn't a real one.
pub fn date_key(year: i32, month: u32, day: u32) -> Option<String> {
    let key = format!("{year:04}-{month:02}-{day:02}");
    day_number(&key).map(|_| key)
}
/// 0 for Monday through 6 for Sunday.
pub fn weekday(n: i64) -> u32 {
    // 1970-01-01 was a Thursday.
    (n + 3).rem_euclid(7) as u32
}
/// The month (1–12) a day falls in.
pub fn month_of(n: i64) -> u32 {
    to_civil(n).1
}
fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn month_days(y: i64, m: u32) -> u32 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
// Howard Hinnant's `days_from_civil` and `civil_from_days`, exact for the proleptic Gregorian
// calendar.
fn from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
fn to_civil(n: i64) -> (i64, u32, u32) {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_round_trip_and_refuse_non_dates() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_key(0), "1970-01-01");
        for n in -1000..30_000 {
            assert_eq!(day_number(&day_key(n)), Some(n));
        }
        for bad in [
            "2026-02-29",
            "2025-13-01",
            "2025-00-10",
            "2025-1-01",
            "2025/01/01",
            "+025-01-01",
            "2025-01-1x",
            "",
        ] {
            assert_eq!(day_number(bad), None, "{bad}");
        }
        assert!(day_number("2028-02-29").is_some());
        assert_eq!(date_key(2026, 12, 31).as_deref(), Some("2026-12-31"));
        assert_eq!(date_key(2026, 2, 30), None);
    }
    #[test]
    fn weekdays_and_months() {
        // 22 December 2026 is a Tuesday.
        let n = day_number("2026-12-22").unwrap();
        assert_eq!(weekday(n), 1);
        assert_eq!(month_of(n), 12);
        assert_eq!((day_name(n), day_name(n + 5)), ("Tuesday", "Sunday"));
        assert_eq!((month_name(12), month_short(1)), ("December", "Jan"));
        assert_eq!(day_key(n + 10), "2027-01-01");
    }
}
