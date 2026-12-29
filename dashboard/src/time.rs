//! The time: now, today's midnight here, and what a log's timestamp says.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> f64 {
    #[cfg(test)]
    if let Some(now) = crate::world::now() {
        return now;
    }
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

/// When today began, in the user's time zone.
pub fn midnight() -> f64 {
    let seconds = now() as libc::time_t;
    // SAFETY: a tm is plain numbers and a pointer the calls set, and both get valid pointers.
    unsafe {
        let mut day: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut day).is_null() {
            return (seconds - seconds % 86400) as f64;
        }
        (day.tm_hour, day.tm_min, day.tm_sec, day.tm_isdst) = (0, 0, 0, -1);
        libc::mktime(&mut day) as f64
    }
}

/// Seconds of a time such as 2026-03-01T12:00:00.000Z, or with an offset such as +01:00 at its end.
pub fn parse(text: &str) -> Option<f64> {
    let (date, time) = text.split_once('T')?;
    let numbers = |text: &str, by: char| text.split(by).map(|part| part.parse().ok()).collect::<Option<Vec<i64>>>();
    let [year, month, day] = numbers(date, '-')?[..] else { return None };
    let zone = time.find(['Z', '+', '-'])?;
    let (clock, zone) = time.split_at(zone);
    let (clock, part) = clock.split_once('.').unwrap_or((clock, "0"));
    let [hour, minute, second] = numbers(clock, ':')?[..] else { return None };
    let offset = match (zone, zone.get(..1)?) {
        ("Z", _) => 0,
        (_, sign) => {
            let [hours, minutes] = numbers(zone.get(1..)?, ':')?[..] else { return None };
            (hours * 60 + minutes) * if sign == "-" { -60 } else { 60 }
        }
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since 1970, counting years from March, so that a leap day is a year's last.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days =
        year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (month * 153 + 2) / 5 + day - 1 - 719_468;
    Some((days * 86400 + hour * 3600 + minute * 60 + second - offset) as f64 + format!("0.{part}").parse::<f64>().ok()?)
}

/// How long that is, such as 5m, 2h 05m or 3d 4h.
pub fn span(seconds: f64) -> String {
    let m = ((seconds / 60.0) as i64).max(0);
    match m {
        1440.. => format!("{}d {}h", m / 1440, m % 1440 / 60),
        60.. => format!("{}h {:02}m", m / 60, m % 60),
        _ => format!("{m}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_read() {
        assert_eq!(parse("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(parse("2024-02-29T23:59:59.500Z"), Some(1_709_251_199.5));
        assert_eq!(parse("2026-12-26T01:00:00+01:00"), Some(1_798_243_200.0));
        assert_eq!(parse("2000-03-01T00:00:00Z"), Some(951_868_800.0));
        assert_eq!(parse("yesterday"), None);
        assert_eq!(parse("2026-12-26T01:00"), None);
    }

    #[test]
    fn midnight_is_today() {
        let since = now() - midnight();
        assert!((0.0..90_000.0).contains(&since), "{since}");
    }
}
