//! The report as a short list, to post in a chat and read on a phone.

use super::{need_you, of_ci, troubles, why, word};
use crate::report::logic::facts::{At, Doing, Facts, Listed, Merged, Review, Row, Stage::Finished, Step, Turn, Why};
use crate::ui::draw::span;

pub fn chat(facts: &Facts, listed: &Listed, now: f64) -> Vec<String> {
    let need = need_you(facts).map_or(String::new(), |need| format!(" · {need}"));
    let mut out = vec![format!("**{}** · {} open{need}{}", facts.project, facts.open, troubles(facts)), String::new()];
    out.extend(facts.topics.iter().map(|topic| item(facts, topic, now)));
    if facts.topics.is_empty() && facts.herdr == Some(true) {
        let none = if facts.repo { "Nothing open." } else { "No other agents here, and no repository to report on." };
        out.push(none.to_owned());
    }
    if !facts.merged.is_empty() {
        out.extend([String::new(), "**Merged**".to_owned()]);
        let number = |pull: &Merged| pull.number.map_or(String::new(), |number| format!("#{number} "));
        out.extend(facts.merged.iter().map(|pull| format!("- {}{}", number(pull), pull.title)));
    }
    for (title, some) in [("For you, after a merge", &listed.after), ("Next up", &listed.next)] {
        if !some.is_empty() {
            out.extend([String::new(), format!("**{title}**")]);
            out.extend(some.iter().map(|item| format!("- {item}")));
        }
    }
    out
}

/// A topic as one item of the list: what its row in the pane says, in words.
fn item(facts: &Facts, topic: &Row, now: f64) -> String {
    let (word, far, age) = (word(&topic.at), &topic.far, now - topic.since);
    let mut parts = vec![word.to_owned()];
    if age >= 60.0 {
        parts[0] += &format!(" for {}", span(age)); // a new one has no time yet
    }
    // Not what its agents say of it, but for what a lead handed over: see below.
    if matches!(topic.why, Why::Waits(..) | Why::GoesOn(_) | Why::Doing(Doing::Limited(_) | Doing::Placed)) {
        parts.push(why(&topic.why));
    }
    let merged = far.stages.last() == Some(&Finished);
    // What the status says already isn't said twice.
    let ci = if facts.ci && !merged { of_ci(far.ci) } else { "" };
    let review = match far.review {
        Review::None => "",
        Review::ChangesRequested => "changes requested",
        Review::Approved => "approved",
        Review::Reviewed => "reviewed",
    };
    let states = [if merged { "merged" } else { "" }, ci, review];
    let state = states.into_iter().filter(|state| !state.is_empty() && *state != word).collect::<Vec<_>>().join(", ");
    if let Some(pull) = far.pull {
        parts.push(format!("#{pull} {state}").trim_end().to_owned());
    } else if topic.at == At::Turn(Turn::Queued) {
        // It has none, and nothing else either.
    } else if facts.steps.contains(&Step::Pull) {
        parts.push(if facts.github_read { "no pull request yet" } else { "pull request unknown" }.to_owned());
    } else if !state.is_empty() {
        parts.push(state);
    }
    if topic.workers > 0 {
        parts.push(format!("+{} worker{}", topic.workers, if topic.workers == 1 { "" } else { "s" }));
    }
    // As the last of them, as it's the longest.
    if let Why::Gave(gave) = &topic.why {
        if topic.on_user || topic.at == At::Stuck {
            parts.push(format!("its lead: {}", quoted(&gave.words)));
        }
    }
    format!("- **{}**: {}", topic.name, parts.join(" · "))
}

/// How much of a lead's words there is on a phone, in characters.
const WORDS: usize = 200;

/// The coordinator reads this too, so nothing in it may look like more than a lead's words.
fn quoted(words: &str) -> String {
    let more = if words.chars().count() > WORDS { "…" } else { "" };
    let words: String = words.chars().take(WORDS).map(|c| if c == '"' { '\'' } else { c }).collect();
    format!("\"{}{more}\"", words.trim_end())
}
