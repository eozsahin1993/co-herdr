//! The time: now, today's midnight here, and what a log's timestamp says.

use std::ffi::CStr;
use std::mem::MaybeUninit;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now() -> f64 {
    #[cfg(test)]
    if let Some(now) = crate::world::now() {
        return now;
    }
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

/// Seconds for how long something takes: unlike `now`, nobody sets that clock.
pub fn ticks() -> f64 {
    #[cfg(test)]
    if let Some(now) = crate::world::now() {
        return now;
    }
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64()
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

/// That time in the user's time zone, as 14:05, and with its day, as Mar 09, 14:05, if it was longer than 20 hours ago.
pub fn clock(at: f64, now: f64) -> String {
    here(at, if now - at.floor() > 72000.0 { c"%b %d, %H:%M" } else { c"%H:%M" })
}

/// The same always with its day.
pub fn dated(at: f64) -> String {
    here(at, c"%b %d, %H:%M")
}

/// The same as 2026-03-09 14:05, for a log.
pub fn stamp(at: f64) -> String {
    here(at, c"%Y-%m-%d %H:%M")
}

/// The same as 20260309-140500, for the name of a file.
pub fn in_a_name(at: f64) -> String {
    here(at, c"%Y%m%d-%H%M%S")
}

fn here(at: f64, format: &CStr) -> String {
    let seconds = at.floor() as libc::time_t;
    let (mut day, mut text) = (MaybeUninit::<libc::tm>::uninit(), [0_u8; 32]);
    // SAFETY: each gets valid pointers, and the tm is only read once it's set. The text has room for each format.
    let length = unsafe {
        if libc::localtime_r(&seconds, day.as_mut_ptr()).is_null() {
            return String::new();
        }
        libc::strftime(text.as_mut_ptr().cast(), text.len(), format.as_ptr(), day.as_ptr())
    };
    String::from_utf8_lossy(&text[..length]).into_owned()
}

/// How long to wait: that many seconds, or what this variable says.
pub fn pause(name: &str, seconds: u64) -> Duration {
    let set = std::env::var(name).ok().and_then(|said| Duration::try_from_secs_f64(said.parse().ok()?).ok());
    set.unwrap_or(Duration::from_secs(seconds))
}

/// That time as C has it, in UTC: "Tue Mar 10 00:00:00 2026".
#[cfg(any(target_os = "macos", test))]
pub fn in_utc(seconds: u64) -> Option<String> {
    let seconds = libc::time_t::try_from(seconds).ok()?;
    let (mut day, mut text) = (MaybeUninit::<libc::tm>::uninit(), [0_u8; 32]);
    // SAFETY: each gets valid pointers, and the tm is only read once it's set. The text has room for it.
    let length = unsafe {
        if libc::gmtime_r(&seconds, day.as_mut_ptr()).is_null() {
            return None;
        }
        libc::strftime(text.as_mut_ptr().cast(), text.len(), c"%a %b %e %H:%M:%S %Y".as_ptr(), day.as_ptr())
    };
    (length > 0).then(|| String::from_utf8_lossy(&text[..length]).into_owned())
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
    fn a_time_in_utc_is_as_ps_says_it() {
        assert_eq!(in_utc(0).as_deref(), Some("Thu Jan  1 00:00:00 1970"));
        assert_eq!(in_utc(1_709_251_199).as_deref(), Some("Thu Feb 29 23:59:59 2024"));
    }

    #[test]
    fn a_time_of_another_day_has_its_day() {
        let now = midnight() + 86_300.0; // a day of 23 hours has that too
        let at = clock(midnight() + 60.5, midnight() + 3600.0);
        assert_eq!(at, "00:01");
        let day = clock(midnight() + 60.5, now);
        assert!(day.ends_with(", 00:01") && day.len() == "Mar 09, 00:01".len(), "{day}");
    }

    #[test]
    fn midnight_is_today() {
        let since = now() - midnight();
        assert!((0.0..90_000.0).contains(&since), "{since}");
    }
}
