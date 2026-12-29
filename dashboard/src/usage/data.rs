//! What the usage asks and reads.

use super::logic::{Length, Limits, Total, Window};
use crate::system::{load, run_json};
use crate::text::clean;
use crate::{herdr, state};
use serde_json::Value;
use std::env;

/// In a line of herdr's config, if sidebar.sh put the limits in herdr's own bar. Whatever the command was called then.
const BAR: [&str; 2] = ["/.local/bin/", " bar\""];
const TYPES: [&str; 10] = ["feat-", "fix-", "docs-", "chore-", "test-", "refactor-", "perf-", "ci-", "build-", "style-"];

/// The plan limits, as status-line.sh saved them.
pub fn limits() -> Limits {
    let limits = load(&state().join("limits.json"));
    let set = |value: &Value| value.as_f64().filter(|&at| at != 0.0);
    let window = |(key, length)| {
        let window = &limits["rate_limits"][key];
        Window { length, told: window["used_percentage"].as_f64(), resets: set(&window["resets_at"]) }
    };
    Limits { at: set(&limits["at"]), windows: [("five_hour", Length::FiveHours), ("seven_day", Length::Week)].map(window).into() }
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

/// How wide herdr is, for its own bar.
pub fn bar_width() -> Option<f64> {
    let set = |name| env::var(name).ok().filter(|value| !value.is_empty());
    let layout = set("HERDR_ACTIVE_PANE_ID")
        .and_then(|pane| run_json(&set("HERDR_BIN_PATH").unwrap_or("herdr".to_owned()), &["pane", "layout", "--pane", &pane]));
    layout.and_then(|layout| layout.pointer("/result/layout/area/width")?.as_f64())
}
