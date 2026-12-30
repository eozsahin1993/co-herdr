//! How the usage looks: in its pane, in the chat, and in herdr's own bar.

use super::logic::{Facts, Length, Limits, Total, Used, Window};
use crate::ui::draw::{first, mix, plain, s, span, Line};
use crate::ui::live::Beat;
use crate::ui::theme::{light, Palette, WHITE};
use std::collections::HashMap;

const BROKE: &str = "the last look broke off, so this can be old";
const SIDE: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

fn short(count: f64) -> String {
    match count {
        1e6.. => format!("{:.1}M", count / 1e6),
        1e3.. => format!("{:.0}k", count / 1e3),
        _ => format!("{}", count as i64),
    }
}

fn name(length: Length) -> &'static str {
    match length {
        Length::FiveHours => "5 hours",
        Length::Week => "week",
    }
}

/// Why there's no percentage.
fn why_none(used: &Used) -> String {
    match used {
        Used::Reset(ago) => format!("reset {} ago, and no new number since", span(*ago)),
        _ => "not reported by Claude Code".to_owned(),
    }
}

/// Where each bar is on its way to its length, by what it shows.
#[derive(Default)]
pub struct Bars(HashMap<String, f64>);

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

/// Some of them as one, named "3 others".
fn together(rest: &[Total]) -> Total {
    Total {
        topic: format!("{} others", rest.len()),
        again: rest.iter().map(|total| total.again).sum(),
        new: rest.iter().map(|total| total.new).sum(),
        last: rest.iter().map(|total| total.last).fold(0.0, f64::max),
    }
}

pub fn chat(facts: &Facts, now: f64) -> Vec<String> {
    let note = facts.limits.at.map_or("no numbers yet".to_owned(), |at| format!("updated {} ago", span(now - at)));
    let broke = if facts.broke { format!(" · {BROKE}") } else { String::new() };
    let mut out = vec![format!("**Claude limits** · {note}{broke}"), String::new()];
    if facts.limits.at.is_some() {
        for window in &facts.limits.windows {
            let resets = window.resets.map_or(String::new(), |resets| format!(", resets in {}", span(resets - now)));
            let what = match window.used(now) {
                Used::Percent(used) => format!("{used:.0}%{resets}"),
                used => why_none(&used),
            };
            out.push(format!("- {}: {what}", name(window.length)));
        }
    } else {
        out.push("They come with a session's first reply, on a Claude subscription. An API key has no plan limits.".to_owned());
    }
    let mut totals = facts.totals.clone().unwrap_or_default();
    out.extend([String::new(), format!("**Tokens today**{}", if totals.is_empty() { ": none yet" } else { "" })]);
    if totals.len() > 10 {
        let rest = together(&totals[9..]);
        totals.truncate(9);
        totals.push(rest);
    }
    out.extend(totals.iter().map(|total| format!("- {}: {}", total.topic, short(total.all()))));
    out
}

pub fn frame(facts: &Facts, (cols, rows): (i64, i64), now: f64, p: &Palette, beat: Option<Beat>, bars: &mut Bars) -> Vec<Line> {
    if !facts.broke {
        return numbers(facts, (cols, rows), now, p, beat, bars);
    }
    let mut lines = vec![vec![s(BROKE, p.dim)]];
    lines.extend(numbers(facts, (cols, rows - 1), now, p, beat, bars));
    lines
}

/// The limits always, then the biggest topics that fit, then the rest as one line.
fn numbers(facts: &Facts, (cols, rows): (i64, i64), now: f64, p: &Palette, beat: Option<Beat>, bars: &mut Bars) -> Vec<Line> {
    let (space, totals) = (rows - 1, facts.totals.as_deref());
    let topics = totals.map_or(0, <[Total]>::len).max(1) as i64;
    let in_bar = facts.in_bar && facts.limits.at.is_some();
    let mut lines = if in_bar { vec![] } else { limit_lines(&facts.limits, cols, now, p, beat, bars) };
    if lines.len() as i64 + 4 + topics <= space {
        lines.extend(token_lines(totals, cols, topics, now, p, beat, bars));
        return lines;
    }
    lines.retain(|line| !line.is_empty()); // a small pane: no empty lines
    let left = space - lines.len() as i64;
    if left >= 4 || left == 2 + topics {
        let tokens = token_lines(totals, cols, left - 2, now, p, beat, bars);
        lines.extend(tokens.into_iter().filter(|line| !line.is_empty()));
        return lines;
    }
    let total: f64 = totals.unwrap_or_default().iter().map(Total::all).sum();
    lines.push(vec![plain("tokens today").bold(), s(format!(" {}, all topics together", short(total)), p.dim)]);
    lines.truncate(space.max(1) as usize);
    lines
}

/// Animated, a bar grows to its length, and light runs along it.
fn limit_lines(limits: &Limits, cols: i64, now: f64, p: &Palette, beat: Option<Beat>, bars: &mut Bars) -> Vec<Line> {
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
        let mut line = vec![plain(format!(" {:8}", name(window.length))).bold()];
        match window.used(now) {
            Used::Percent(used) => {
                let used = bars.ease(name(window.length).to_owned(), used, beat);
                let color = p.of_limit(used);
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
            used => line.push(s(why_none(&used), p.dim)),
        }
        out.extend([line, vec![]]);
    }
    out
}

/// Animated, as the limits, but the light runs only along the topics that are active, and their dot blinks.
fn token_lines(
    totals: Option<&[Total]>,
    cols: i64,
    room: i64,
    now: f64,
    p: &Palette,
    beat: Option<Beat>,
    bars: &mut Bars,
) -> Vec<Line> {
    let mut out = vec![vec![plain("tokens today").bold()], vec![]];
    let Some(totals) = totals.filter(|totals| !totals.is_empty()) else {
        out.push(vec![s(if totals.is_none() { "  reading today's logs" } else { "  none yet" }, p.dim)]);
        return out;
    };
    let mut show = totals.to_vec();
    if totals.len() as i64 > room {
        let (biggest, rest) = totals.split_at((room - 1).max(0) as usize);
        show = biggest.to_vec();
        show.push(together(rest));
    }
    let name_width = (cols / 3).clamp(14, 28);
    let width = (cols - name_width - 14).max(4);
    let most = show.iter().map(Total::all).fold(0.0, f64::max);
    let columns = |count: f64| count / if most == 0.0 { 1.0 } else { most } * width as f64;
    for total in &show {
        let Total { topic, again, new, .. } = total;
        // On its way down, as after midnight, a bar can be longer than today's longest: it ends at the edge.
        let edge = width as f64;
        let long = columns(bars.ease(format!("again {topic}"), *again, beat)).min(edge);
        let both = (long + columns(bars.ease(format!("new {topic}"), *new, beat))).min(edge);
        let cells = long as i64;
        let eighths = ((both * 8.0).round_ties_even() as i64 - cells * 8).max(0);
        let (full, part) = (eighths / 8, (eighths % 8) as usize);
        let active = total.is_active(now);
        let dark = beat.is_some_and(|beat| beat.step % 10 >= 6);
        let dot = if active { s(if dark { "○" } else { "●" }, p.of_status(Some("working"))) } else { plain(" ") };
        let light = beat.filter(|_| active).map(|beat| (beat.step as f64 * 0.9) % (width as f64 + 14.0));
        let name = first(topic, name_width - 3);
        let mut line = vec![dot, plain(format!(" {name:0$}", name_width as usize - 2))];
        line.extend((0..cells as usize).map(|i| {
            let color = mix(p.blue, p.pink, i as f64 / width as f64);
            s("█", mix(color, WHITE, light.map_or(0.0, |light| glow(i, light, 6.0) * 0.65)))
        }));
        line.push(s("█".repeat(full as usize) + SIDE[part], p.orange));
        let empty = (width - cells - full - i64::from(part > 0)).max(0) as usize;
        line.push(plain(format!("{} {:>6}", " ".repeat(empty), short(total.all()))));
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
            s("●", p.of_status(Some("working"))),
            s(words[2], p.dim),
        ],
    ]);
    out
}

/// One line for herdr's own bar: each limit with the time it has left. herdr takes color codes
/// out and gives the line one color, but a colored dot is a character.
pub fn bar(limits: &Limits, cols: Option<f64>, now: f64) -> String {
    let narrow = cols.is_some_and(|cols| cols < 130.0); // the tabs need the room
    let show = |window: &Window| {
        let Used::Percent(used) = window.used(now) else { return None };
        let full = ((used / 10.0 + 0.5) as usize).min(10);
        let dot = light(used);
        let left = window.resets.map(|resets| span(resets - now));
        Some(if narrow {
            format!("{dot} {used:.0}%{}", left.map_or(String::new(), |left| format!(" {left}")))
        } else {
            let name = if window.length == Length::FiveHours { "5h" } else { name(window.length) };
            let left = left.map_or(String::new(), |left| format!(" · {left} left"));
            format!("{dot} {name} {}{} {used:.0}%{left}", "▰".repeat(full), "▱".repeat(10 - full))
        })
    };
    limits.windows.iter().filter_map(show).collect::<Vec<_>>().join("   ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::draw::paint_plain;
    use crate::ui::theme::OWN;

    const NOW: f64 = 1_800_000_000.0;

    // After midnight the counts start again, and the bars are still on their way down from yesterday's.
    #[test]
    fn a_bar_that_shrinks_never_hides_its_number() {
        let (beat, mut bars) = (Some(Beat { step: 0, runs: true }), Bars::default());
        let day = |again, new| [Total { topic: "x".to_owned(), again, new, last: NOW }];
        for _ in 0..60 {
            token_lines(Some(&day(4e6, 1e6)), 80, 5, NOW, &OWN, beat, &mut bars);
        }
        for _ in 0..60 {
            let row = &token_lines(Some(&day(2e3, 1e3)), 80, 5, NOW, &OWN, beat, &mut bars)[2];
            let row = paint_plain(row, 80);
            assert!(row.ends_with(" 3k"), "{row}");
        }
    }

    fn limits(at: Option<f64>) -> Limits {
        let window = |length, told, left: f64| Window { length, told, resets: Some(NOW + left) };
        Limits { at, windows: vec![window(Length::FiveHours, Some(42.4), 7500.0), window(Length::Week, Some(90.0), -60.0)] }
    }

    fn drawn(facts: &Facts, cols: i64, rows: i64) -> Vec<String> {
        let lines = frame(facts, (cols, rows), NOW, &OWN, None, &mut Bars::default());
        lines.iter().map(|line| paint_plain(line, cols).trim_end().to_owned()).collect()
    }

    #[test]
    fn each_limit_says_what_is_known_of_it() {
        let mut facts = Facts { limits: limits(Some(NOW - 120.0)), ..Facts::default() };
        let lines = drawn(&facts, 80, 24);
        assert_eq!(lines[0], "Claude limits updated 2m ago");
        assert!(lines[2].starts_with(" 5 hours ") && lines[2].ends_with("  42%  resets in 2h 05m"), "{lines:?}");
        assert_eq!(lines[4], " week    reset 1m ago, and no new number since");
        assert_eq!(bar(&facts.limits, None, NOW), "🟢 5h ▰▰▰▰▱▱▱▱▱▱ 42% · 2h 05m left");
        assert_eq!(bar(&facts.limits, Some(100.0), NOW), "🟢 42% 2h 05m");
        facts.in_bar = true;
        assert_eq!(drawn(&facts, 80, 24)[0], "tokens today");
        facts.broke = true;
        assert_eq!(drawn(&facts, 80, 24)[..2], ["the last look broke off, so this can be old", "tokens today"]);
        assert_eq!(chat(&facts, NOW)[0], "**Claude limits** · updated 2m ago · the last look broke off, so this can be old");
    }

    #[test]
    fn topics_without_room_are_told_as_one() {
        let total = |n: u32| Total { topic: format!("t{n}"), again: 1000.0, new: 0.0, last: if n == 1 { NOW } else { 0.0 } };
        let facts = Facts { totals: Some((1..=12).map(total).collect()), in_bar: true, limits: limits(Some(NOW)), broke: false };
        let lines = drawn(&facts, 60, 10);
        assert!(lines[1].starts_with("● t1 ") && lines[2].starts_with("  t2 "), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains(" others ")), "{lines:?}");
        assert_eq!(chat(&facts, NOW).last().unwrap(), "- 3 others: 3k");
    }
}
