//! What the hourly cleanup goes by. The loop itself, its lock and its rounds are in dashboard/tests/real/sweep_loop.rs, with real processes.

use super::logic::{recent, Holder, Times, Who};
use std::time::Duration;

/// Loops of an older Heel, a script then, hold the same lock.
#[test]
fn the_lock_says_whose_it_is() {
    let who = |pid, began: &str| Who { pid, began: began.to_owned() };
    let holder = Holder { its_loop: who(12, "Tue Mar 10 00:00:00 2026"), session: who(7, "123|4") };
    let text = "12|Tue Mar 10 00:00:00 2026|7|123|4";
    assert_eq!(holder.text(), text);
    assert_eq!(Holder::read(text), Some(holder));
    for odd in ["", "12", "12|a|7", "x|a|7|b", "12|a|y|b"] {
        assert_eq!(Holder::read(odd), None, "{odd}");
    }
}

#[test]
fn it_waits_an_hour_if_nothing_else_is_said() {
    let times = |every, tick, limit| {
        let times = Times::read(every, tick, limit);
        (times.every, times.tick, times.limit)
    };
    let usual = (3600.0, Duration::from_secs(15), 900.0);
    assert_eq!(times(None, None, None), usual);
    assert_eq!(times(Some("1"), Some("0.2"), Some("3")), (1.0, Duration::from_millis(200), 3.0));
    // A round without a pause, or none ever, is never what somebody wants.
    assert_eq!(times(Some("0"), Some("-1"), Some("inf")), usual);
    assert_eq!(times(Some("soon"), Some("NaN"), Some("1e300")), usual);
}

#[test]
fn a_long_log_keeps_its_end() {
    let lines = |from: usize, to: usize| (from..=to).map(|n| format!("line {n}\n")).collect::<String>();
    assert_eq!(recent(&lines(1, 500)), None);
    assert_eq!(recent(&lines(1, 501)), Some(lines(302, 501)));
}
