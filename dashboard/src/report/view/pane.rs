//! The report in its pane: a row for each topic, and what was merged last.

use super::{color, dot, mark, need_you, quoted, troubles, why, word, AROUND};
use crate::report::logic::facts::Stage::{self, Bad, Finished, Later, Now, Unknown, Unrun};
use crate::report::logic::facts::{Facts, Row, Step, Why};
use crate::ui::draw::{first, fit, length, mix, pill, plain, s, span, Line};
use crate::ui::live::Beat;
use crate::ui::mouse::{page, Target};
use crate::ui::theme::Palette;

const SPIN: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn of_step(step: Step) -> &'static str {
    match step {
        Step::Work => "work",
        Step::Pull => "PR",
        Step::Ci => "CI",
        Step::Review => "review",
        Step::Merged => "merged",
    }
}

/// Whether a topic got to that stage.
fn reached(stage: Stage) -> bool {
    matches!(stage, Finished | Now | Bad | Unrun)
}

pub fn frame(facts: &Facts, (cols, rows): (i64, i64), now: f64, p: &Palette, beat: Option<Beat>) -> Vec<Line> {
    let (topics, recent, open) = (&facts.topics, &facts.merged, facts.open);
    let (count, need) = (topics.len() as i64, need_you(facts));
    let recently = if recent.is_empty() { String::new() } else { format!(" · {} recently merged", recent.len()) };
    let mut note = format!(" {open} open{recently}{}", troubles(facts));
    if cols < length(facts.project) + length(&note) + if need.is_some() { 17 } else { 0 } {
        note = format!(" {open} open{}", troubles(facts)); // the merged ones give way
    }
    // What needs the user stays in sight in a narrow pane too.
    let mut head = vec![plain(facts.project).bold(), s(note, p.dim)];
    if let Some(need) = need {
        let at = if cols >= 100 { 2 } else { 1 };
        head.splice(at..at, [plain("  "), pill(p.of_status(Some("blocked")), &need, p.ink)]);
    }
    let mut out = vec![head, vec![]];
    if facts.herdr.is_none() {
        out.push(vec![s("  waiting for herdr", p.dim)]);
    } else if topics.is_empty() {
        let none = if facts.repo { "  nothing open" } else { "  no other agents here, and no repository to report on" };
        out.push(vec![s(none, p.dim)]);
    }
    // One row per topic under one row of stage names, then a count of what's left out.
    let longest = topics.iter().map(|topic| length(topic.name)).max().unwrap_or(0).max(12);
    let steps = facts.steps;
    let bar = |gap: i64| (steps.len() as i64 - 1).max(0) * gap + 1;
    let name_width = longest.min((cols - 32 - bar(2)).max(12)).min(28);
    let gap = if cols >= name_width + 39 + bar(8) { 8 } else { 2 };
    let mut names: Vec<Line> = Vec::new();
    if facts.repo && gap == 8 {
        let stages: String = steps.iter().map(|&step| format!("{:8}", of_step(step))).collect();
        names.push(vec![s(format!("{}{stages}", " ".repeat(name_width as usize + 19)), p.dim)]);
    }
    let lines = rows - 1; // the last row stays free
    let left = |out: &[Line], names: &[Line]| lines - out.len() as i64 - names.len() as i64;
    if count > 0 && count > left(&out, &names) {
        out.truncate(1); // no empty line under the title
        if left(&out, &names) < 2 {
            names.clear();
        }
    }
    let space = left(&out, &names);
    let shown = if count <= space { count } else { (space - 1).max(0) };
    let (show, hidden) = topics.split_at(shown as usize);
    if !show.is_empty() {
        out.append(&mut names);
    }
    // What each is doing goes under it, if there's room for all of them.
    let room = (cols - 5).max(1);
    let says = |topic: &Row| match &topic.why {
        Why::Gave(gave) => quoted(&gave.words, room - AROUND), // so that it has its last mark in a narrow pane too
        other => why(other),
    };
    let below: Vec<String> = topics.iter().map(says).collect();
    let tell = count + below.iter().filter(|text| !text.is_empty()).count() as i64 <= space;
    for (topic, text) in show.iter().zip(&below) {
        out.push(row(topic, name_width, gap, now, p, beat));
        if tell && !text.is_empty() {
            let mut doing = fit(text, room).0.to_owned();
            if doing != *text {
                doing = format!("{}…", doing.trim_end());
            }
            // No mark here: many terminals leave a gap between two, and one topic would look like two.
            // A lead's words are never in the color of what the row says, as that is Heel's.
            let is_ours = topic.on_user && !matches!(topic.why, Why::Gave(_));
            out.push(vec![s(format!("    {doing}"), if is_ours { color(&topic.at, p) } else { p.dim }).to(goes(topic))]);
        }
    }
    if !hidden.is_empty() {
        let waiting: Vec<_> = hidden.iter().filter(|topic| topic.on_user).collect();
        let color = match waiting.is_empty() {
            true => p.dim,
            false if waiting.iter().any(|topic| topic.is_blocked()) => p.of_status(Some("blocked")),
            false => p.of_status(Some("done")),
        };
        let wait = if waiting.is_empty() { String::new() } else { format!(", {} waiting on you", waiting.len()) };
        out.push(vec![s(format!("  +{} more{wait}: make this pane taller, or zoom it", hidden.len()), color)]);
    }
    if !topics.is_empty() || !recent.is_empty() {
        out.push(vec![]);
    }
    let room = rows - 2 - out.len() as i64;
    if !recent.is_empty() && room > 0 {
        out.push(vec![plain("merged").bold()]);
        for (i, pull) in recent.iter().take(room as usize).enumerate() {
            let fade = |from, to, by: f64| mix(from, to, (i as f64 / by).min(1.0));
            let page = pull.number.and_then(|number| page(pull.url, number));
            let mut line = vec![plain("  ").to(page.clone()), s("✓", fade(p.of_status(Some("done")), p.off, 6.0)), plain(" ")];
            if let Some(number) = pull.number {
                line.push(s(format!("#{number}"), p.dim).link(page));
                line.push(s(" ".repeat(4usize.saturating_sub(number.to_string().len())), p.dim));
            }
            line.push(s(pull.title, fade(p.text, p.dim, 5.0)));
            out.push(line);
        }
    }
    out.truncate(lines.max(1) as usize);
    out
}

/// Where a click on a topic's row goes: to its lead, or without one to its pull request.
fn goes(topic: &Row) -> Option<Target> {
    topic.lead.map(|pane| Target::Agent(pane.to_owned())).or_else(|| its_page(topic))
}

fn its_page(topic: &Row) -> Option<Target> {
    topic.far.pull.and_then(|number| page(topic.far.url, number))
}

/// Mark, name, label, stages, time, pull request and workers, on one line.
fn row(topic: &Row, name_width: i64, gap: usize, now: f64, p: &Palette, beat: Option<Beat>) -> Line {
    let (color, word, far, busy) = (color(&topic.at, p), word(&topic.at), &topic.far, topic.busy);
    // No tick beside CI that runs, failed or never ran, though its lead is done.
    let mut mark = match far.ci {
        _ if busy => mark(Some("working")),
        Now if !topic.is_blocked() => mark(Some("working")),
        Bad | Unrun if !topic.is_blocked() => dot(far.ci),
        _ => mark(topic.status),
    };
    // Only what works moves. What needs the user stands out by its red alone.
    if let Some(beat) = beat.filter(|_| busy) {
        mark = SPIN[(beat.step % 10) as usize];
    }
    let name = if length(topic.name) <= name_width { topic.name.to_owned() } else { first(topic.name, name_width - 1) + "…" };
    let mut row = vec![
        s("▌", color).to(goes(topic)),
        plain(" "),
        s(mark, color),
        plain(format!(" {name:0$} ", name_width as usize)).bold(),
        // The longest word fills it from edge to edge.
        if length(word) > 11 { s(word, p.ink).bold().on(color) } else { pill(color, &format!("{word:11}"), p.ink) },
        plain(" "),
    ];
    row.extend(dots(&far.stages, busy, gap, p, beat));
    row.push(s(format!("  {}", span(now - topic.since)), p.dim));
    if let Some(pull) = far.pull {
        row.push(s("  ", p.dim));
        let number = s(format!("#{pull}"), p.dim).link(its_page(topic));
        row.push(if busy && beat.is_some() { number.moving() } else { number });
    }
    if topic.workers > 0 {
        row.push(s(format!("  +{}", topic.workers), p.dim));
    }
    row
}

/// The stages as dots on a line. The piece a working topic is on is thick, too. Animated, light runs
/// along that piece, and the dot of the stage blinks.
pub fn dots(stages: &[Stage], busy: bool, gap: usize, p: &Palette, beat: Option<Beat>) -> Line {
    let mut out = Vec::new();
    let at = stages.iter().rposition(|&stage| reached(stage)).unwrap_or(0);
    let last = stages.len().saturating_sub(1).max(1) as f64;
    for (i, &stage) in stages.iter().enumerate() {
        let color = match stage {
            Bad => p.red,
            _ if reached(stage) => mix(p.blue, p.pink, i as f64 / last),
            _ => p.off,
        };
        let dim = stage == Now && busy && beat.is_some_and(|beat| !beat.bright());
        out.push(match stage {
            // In the color of the line, nobody sees it, and the others are for a status.
            Unknown => s(dot(stage), p.ink).bold().on(p.text),
            _ => s(dot(if dim { Later } else { stage }), color),
        });
        let Some(&next) = stages.get(i + 1) else { break };
        let (done, here) = (stage == Finished && reached(next), busy && i == at);
        for j in 0..gap - 1 {
            let color = mix(p.blue, p.pink, (i as f64 + j as f64 / gap as f64) / last);
            let color = match (done, here, beat) {
                (true, false, _) | (true, _, None) => color,
                (false, true, None) => mix(p.off, color, 0.4),
                (_, true, Some(beat)) => {
                    let light = (beat.step as f64 * 0.4) % (gap as f64 + 4.0);
                    let glow = (1.0 - (j as f64 - light).abs() / 2.0).max(0.0);
                    mix(if done { color } else { p.off }, mix(p.blue, p.pink, (i as f64 + 0.5) / last), glow)
                }
                _ => p.off,
            };
            out.push(s(if done || here { "━" } else { "─" }, color));
        }
    }
    out
}
