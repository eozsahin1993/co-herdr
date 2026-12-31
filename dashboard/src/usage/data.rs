//! What the usage asks and reads.

use super::logic::{Length, Limits, Total, Window};
use crate::ask::herdr;
use crate::shared::kept::One;
use crate::shared::limits::{self, Limits as Kept};
use crate::state;
use crate::system::load;
use crate::text::clean;
use serde_json::Number;

/// In a line of herdr's config, if `heel sidebar` put the limits in herdr's own bar. Whatever the command was called then.
const BAR: [&str; 2] = ["/.local/bin/", " bar\""];
const TYPES: [&str; 10] = ["feat-", "fix-", "docs-", "chore-", "test-", "refactor-", "perf-", "ci-", "build-", "style-"];

/// The plan limits, as the status line of a session kept them.
pub fn limits() -> Limits {
    let kept = Kept::read(&load(&state().join("limits.json"))).unwrap_or_default();
    let number = |number: Option<Number>| number.as_ref().and_then(Number::as_f64);
    let set = |at| number(at).filter(|&at| at != 0.0);
    let windows = kept.rate_limits.unwrap_or_default();
    let window = |(window, length): (Option<limits::Window>, _)| {
        let window = window.unwrap_or_default();
        Window { length, told: number(window.used_percentage), resets: set(window.resets_at) }
    };
    let windows = [(windows.five_hour, Length::FiveHours), (windows.seven_day, Length::Week)].map(window);
    Limits { at: set(kept.at), windows: windows.into() }
}

/// Whether herdr's own bar has them.
pub fn in_bar() -> bool {
    herdr::mentions_all(&BAR)
}

/// The counts by topic, without the type in front of its name unless two would be the same.
pub fn named(mut totals: Vec<Total>) -> Vec<Total> {
    let strip = |topic: &str| {
        let bare = TYPES.iter().find_map(|kind| topic.strip_prefix(kind)).filter(|rest| !rest.is_empty());
        bare.unwrap_or(topic).to_owned()
    };
    totals.iter_mut().for_each(|total| total.topic = clean(&total.topic));
    let names: Vec<String> = totals.iter().map(|total| strip(&total.topic)).collect();
    for (total, name) in totals.iter_mut().zip(&names) {
        if names.iter().filter(|other| *other == name).count() == 1 {
            total.topic.clone_from(name);
        }
    }
    totals
}
