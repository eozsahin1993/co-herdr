//! Usage: the plan limits, and the tokens today per topic.

use crate::claude::{Tokens, Total};
use crate::draw::{clean, first, mix, plain, s, Line, Palette, WHITE};
use crate::herdr::Shown;
use crate::live::Beat;
use crate::system::{every, load, run_json};
use crate::time::{midnight, now, span};
use crate::{live, state, theme, Screen};
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const SIDE: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
/// In herdr's config, if sidebar.sh put the limits in herdr's own bar.
const BAR: &str = "coh bar";
const TYPES: [&str; 10] = ["feat-", "fix-", "docs-", "chore-", "test-", "refactor-", "perf-", "ci-", "build-", "style-"];

fn short(count: f64) -> String {
    match count {
        1e6.. => format!("{:.1}M", count / 1e6),
        1e3.. => format!("{:.0}k", count / 1e3),
        _ => format!("{}", count as i64),
    }
}

/// The plan limits, as status-line.sh saved them.
#[derive(Default)]
struct Limits {
    at: Option<f64>,
    windows: Vec<Window>,
}

struct Window {
    name: &'static str,
    used: Option<f64>,
    resets: Option<f64>,
}

impl Limits {
    fn load() -> Self {
        let limits = load(&state().join("limits.json"));
        let set = |value: &Value| value.as_f64().filter(|&at| at != 0.0);
        let window = |(key, name): (&str, &'static str)| {
            let window = &limits["rate_limits"][key];
            Window { name, used: window["used_percentage"].as_f64(), resets: set(&window["resets_at"]) }
        };
        Limits { at: set(&limits["at"]), windows: [("five_hour", "5 hours"), ("seven_day", "week")].map(window).into() }
    }
}

impl Window {
    /// The percentage used, or why there's none.
    fn used(&self, now: f64) -> Result<f64, String> {
        match (self.used, self.resets) {
            (None, _) => Err("not reported by Claude Code".to_owned()),
            (_, Some(resets)) if resets <= now => Err(format!("reset {} ago, and no new number since", span(now - resets))),
            (Some(used), _) => Ok(used.clamp(0.0, 100.0)),
        }
    }
}

#[derive(Default)]
struct Facts {
    limits: Limits,
    /// None until the logs are read.
    totals: Option<Vec<Total>>,
}

/// Where each bar is on its way to its length, by what it shows.
#[derive(Default)]
struct Bars(HashMap<String, f64>);

impl Bars {
    /// The length to draw now: a step closer to `end`, or `end` itself while nothing moves.
    fn ease(&mut self, bar: String, end: f64, beat: Option<Beat>) -> f64 {
        let now = self.0.entry(bar).or_default();
        *now += (end - *now) * 0.18;
        if !beat.is_some_and(|beat| beat.runs) || (end - *now).abs() < end.abs() * 0.002 + 1e-6 {
            *now = end;
        }
        *now
    }
}

/// How much light falls on the cell at `i` from one at `light` that reaches `reach` cells.
fn glow(i: usize, light: f64, reach: f64) -> f64 {
    (1.0 - (i as f64 - light).abs() / reach).max(0.0)
}

pub struct Usage {
    /// Only the thread that reads the logs uses it.
    tokens: Mutex<Tokens>,
    facts: Mutex<Facts>,
    /// Only the drawing uses it.
    bars: Mutex<Bars>,
    /// Whether herdr's own bar has the limits, so that the pane needn't.
    in_bar: AtomicBool,
    shown: Arc<Shown>,
}

/// The counts by topic, without the type in front of its name unless two would be the same.
fn named(mut totals: Vec<Total>) -> Vec<Total> {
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

/// Some of them as one, named "3 others".
fn together(rest: &[Total]) -> Total {
    Total {
        topic: format!("{} others", rest.len()),
        again: rest.iter().map(|total| total.again).sum(),
        new: rest.iter().map(|total| total.new).sum(),
        last: rest.iter().map(|total| total.last).fold(0.0, f64::max),
    }
}

impl Usage {
    pub fn new(tokens: Tokens, shown: Arc<Shown>) -> Self {
        Usage {
            tokens: Mutex::new(tokens),
            facts: Mutex::default(),
            bars: Mutex::default(),
            in_bar: AtomicBool::new(false),
            shown,
        }
    }

    fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Screen for Usage {
    const RESTS: bool = true;

    fn once(&self) {
        self.facts().limits = Limits::load();
        let totals = named(self.tokens.lock().unwrap_or_else(PoisonError::into_inner).look(midnight()));
        self.facts().totals = Some(totals);
    }

    fn start(self: Arc<Self>) {
        let shown = Arc::clone(&self.shown);
        shown.start();
        every(&shown, 60, 600, move || {
            self.once();
            live::ring();
        });
    }

    fn follow(&self) {
        self.in_bar.store(theme::mentions(BAR), Relaxed);
    }

    fn chat(&self) -> Vec<String> {
        let (now, facts) = (now(), self.facts());
        let note = facts.limits.at.map_or("no numbers yet".to_owned(), |at| format!("updated {} ago", span(now - at)));
        let mut out = vec![format!("**Claude limits** · {note}"), String::new()];
        if facts.limits.at.is_some() {
            for window in &facts.limits.windows {
                let resets = window.resets.map_or(String::new(), |resets| format!(", resets in {}", span(resets - now)));
                let what = window.used(now).map_or_else(|why| why, |used| format!("{used:.0}%{resets}"));
                out.push(format!("- {}: {what}", window.name));
            }
        } else {
            out.push(
                "They come with a session's first reply, on a Claude subscription. An API key has no plan limits.".to_owned(),
            );
        }
        let mut totals = facts.totals.clone().unwrap_or_default();
        out.extend([String::new(), format!("**Tokens today**{}", if totals.is_empty() { ": none yet" } else { "" })]);
        if totals.len() > 10 {
            let rest = together(&totals[9..]);
            totals.truncate(9);
            totals.push(rest);
        }
        out.extend(totals.iter().map(|total| format!("- {}: {}", total.topic, short(total.again + total.new))));
        out
    }

    /// The limits always, then the biggest topics that fit, then the rest as one line.
    fn frame(&self, cols: i64, rows: i64, p: &Palette, beat: Option<Beat>) -> Vec<Line> {
        let facts = self.facts();
        let bars = &mut *self.bars.lock().unwrap_or_else(PoisonError::into_inner);
        let (space, totals) = (rows - 1, facts.totals.as_deref());
        let topics = totals.map_or(0, <[Total]>::len).max(1) as i64;
        let in_bar = self.in_bar.load(Relaxed) && facts.limits.at.is_some();
        let mut lines = if in_bar { vec![] } else { limit_lines(&facts.limits, cols, p, beat, bars) };
        if lines.len() as i64 + 4 + topics <= space {
            lines.extend(token_lines(totals, cols, topics, p, beat, bars));
            return lines;
        }
        lines.retain(|line| !line.is_empty()); // a small pane: no empty lines
        let left = space - lines.len() as i64;
        if left >= 4 || left == 2 + topics {
            let tokens = token_lines(totals, cols, left - 2, p, beat, bars);
            lines.extend(tokens.into_iter().filter(|line| !line.is_empty()));
            return lines;
        }
        let total: f64 = totals.unwrap_or_default().iter().map(|total| total.again + total.new).sum();
        lines.push(vec![plain("tokens today").bold(), s(format!(" {}, all topics together", short(total)), p.dim)]);
        lines.truncate(space.max(1) as usize);
        lines
    }
}

/// Animated, a bar grows to its length, and light runs along it.
fn limit_lines(limits: &Limits, cols: i64, p: &Palette, beat: Option<Beat>, bars: &mut Bars) -> Vec<Line> {
    let now = now();
    let note = limits.at.map_or(" waiting for the first numbers".to_owned(), |at| format!(" updated {} ago", span(now - at)));
    let mut out = vec![vec![plain("Claude limits").bold(), s(note, p.dim)], vec![]];
    if limits.at.is_none() {
        out.push(vec![s(" They come with the first reply of a session started by the coordinator", p.dim)]);
        out.push(vec![s(" or kickoff, on a Claude subscription. An API key has no plan limits.", p.dim)]);
        out.push(vec![]);
        return out;
    }
    let width = (cols - 36).max(6) as usize;
    for window in &limits.windows {
        let mut line = vec![plain(format!(" {:8}", window.name)).bold()];
        match window.used(now) {
            Err(why) => line.push(s(why, p.dim)),
            Ok(used) => {
                let used = bars.ease(window.name.to_owned(), used, beat);
                let color = if used < 60.0 {
                    p.green
                } else if used < 85.0 {
                    p.yellow
                } else {
                    p.red
                };
                let eighths = (used / 100.0 * width as f64 * 8.0) as usize;
                let (full, part) = (eighths / 8, eighths % 8);
                let light = beat.map(|beat| (beat.step as f64 * 0.7) % (width as f64 + 20.0));
                line.extend((0..full).map(|i| s("█", mix(color, WHITE, light.map_or(0.0, |light| glow(i, light, 5.0) * 0.5)))));
                line.push(s(SIDE[part], color).on(p.track));
                line.push(s("█".repeat(width - full - usize::from(part > 0)), p.track));
                line.push(s(format!(" {used:3.0}%"), color).bold());
                if let Some(resets) = window.resets {
                    line.push(s(format!("  resets in {}", span(resets - now)), p.dim));
                }
            }
        }
        out.extend([line, vec![]]);
    }
    out
}

/// Animated, as the limits, but the light runs only along the topics that are active, and their dot blinks.
fn token_lines(totals: Option<&[Total]>, cols: i64, room: i64, p: &Palette, beat: Option<Beat>, bars: &mut Bars) -> Vec<Line> {
    let mut out = vec![vec![plain("tokens today").bold()], vec![]];
    let Some(totals) = totals.filter(|totals| !totals.is_empty()) else {
        out.push(vec![s(if totals.is_none() { "  reading today's logs" } else { "  none yet" }, p.dim)]);
        return out;
    };
    let (now, mut show) = (now(), totals.to_vec());
    if totals.len() as i64 > room {
        let (biggest, rest) = totals.split_at((room - 1).max(0) as usize);
        show = biggest.to_vec();
        show.push(together(rest));
    }
    let name_width = (cols / 3).clamp(14, 28);
    let width = (cols - name_width - 14).max(4);
    let most = show.iter().map(|total| total.again + total.new).fold(0.0, f64::max);
    let columns = |count: f64| count / if most == 0.0 { 1.0 } else { most } * width as f64;
    for Total { topic, again, new, last } in &show {
        // On its way down, as after midnight, a bar can be longer than today's longest: it ends at the edge.
        let edge = width as f64;
        let long = columns(bars.ease(format!("again {topic}"), *again, beat)).min(edge);
        let both = (long + columns(bars.ease(format!("new {topic}"), *new, beat))).min(edge);
        let cells = long as i64;
        let eighths = ((both * 8.0).round_ties_even() as i64 - cells * 8).max(0);
        let (full, part) = (eighths / 8, (eighths % 8) as usize);
        let active = now - last < 90.0;
        let dark = beat.is_some_and(|beat| beat.step % 10 >= 6);
        let dot = if active { s(if dark { "○" } else { "●" }, p.green) } else { plain(" ") };
        let light = beat.filter(|_| active).map(|beat| (beat.step as f64 * 0.9) % (width as f64 + 14.0));
        let name = first(topic, name_width - 3);
        let mut line = vec![dot, plain(format!(" {name:0$}", name_width as usize - 2))];
        line.extend((0..cells as usize).map(|i| {
            let color = mix(p.blue, p.pink, i as f64 / width as f64);
            s("█", mix(color, WHITE, light.map_or(0.0, |light| glow(i, light, 6.0) * 0.65)))
        }));
        line.push(s("█".repeat(full as usize) + SIDE[part], p.orange));
        let empty = (width - cells - full - i64::from(part > 0)).max(0) as usize;
        line.push(plain(format!("{} {:>6}", " ".repeat(empty), short(again + new))));
        out.push(line);
    }
    let words = [" chat re-read (cheap)   ", " new and written   ", " active"];
    let words = if cols < 56 { [" re-read  ", " new  ", " active"] } else { words }; // 56 is all of the long ones
    out.extend([
        vec![],
        vec![
            plain("  "),
            s("█", p.blue),
            s("█", p.pink),
            s(words[0], p.dim),
            s("█", p.orange),
            s(words[1], p.dim),
            s("●", p.green),
            s(words[2], p.dim),
        ],
    ]);
    out
}

/// One line for herdr's own bar: each limit with the time it has left. herdr takes color codes
/// out and gives the line one color, but a colored dot is a character.
pub fn bar() -> String {
    let set = |name| env::var(name).ok().filter(|value| !value.is_empty());
    let layout = set("HERDR_ACTIVE_PANE_ID")
        .and_then(|pane| run_json(&set("HERDR_BIN_PATH").unwrap_or("herdr".to_owned()), &["pane", "layout", "--pane", &pane]));
    let cols = layout.and_then(|layout| layout.pointer("/result/layout/area/width")?.as_f64());
    let narrow = cols.is_some_and(|cols| cols < 130.0); // the tabs need the room
    let now = now();
    let show = |window: &Window| {
        let used = window.used(now).ok()?;
        let full = ((used / 10.0 + 0.5) as usize).min(10);
        let dot = if used < 60.0 {
            "🟢"
        } else if used < 85.0 {
            "🟡"
        } else {
            "🔴"
        }; // as the bars in the pane
        let left = window.resets.map(|resets| span(resets - now));
        Some(if narrow {
            format!("{dot} {used:.0}%{}", left.map_or(String::new(), |left| format!(" {left}")))
        } else {
            let name = if window.name == "5 hours" { "5h" } else { window.name };
            let left = left.map_or(String::new(), |left| format!(" · {left} left"));
            format!("{dot} {name} {}{} {used:.0}%{left}", "▰".repeat(full), "▱".repeat(10 - full))
        })
    };
    Limits::load().windows.iter().filter_map(show).collect::<Vec<_>>().join("   ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{paint_plain, OWN};

    // After midnight the counts start again, and the bars are still on their way down from yesterday's.
    #[test]
    fn a_bar_that_shrinks_never_hides_its_number() {
        let (beat, mut bars) = (Some(Beat { step: 0, runs: true }), Bars::default());
        let day = |again, new| [Total { topic: "x".to_owned(), again, new, last: now() }];
        for _ in 0..60 {
            token_lines(Some(&day(4e6, 1e6)), 80, 5, &OWN, beat, &mut bars);
        }
        for _ in 0..60 {
            let row = &token_lines(Some(&day(2e3, 1e3)), 80, 5, &OWN, beat, &mut bars)[2];
            let row = paint_plain(row, 80);
            assert!(row.ends_with(" 3k"), "{row}");
        }
    }
}
