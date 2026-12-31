//! The report as a short list, to post in a chat and read on a phone.

use super::{need_you, of_ci, quoted, troubles, why, word};
use crate::report::logic::facts::{At, Doing, Facts, Listed, Merged, Review, Row, Step, Turn, Why};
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
    let merged = far.is_merged();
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
            parts.push(plain(&quoted(&gave.words, WORDS)));
        }
    }
    format!("- **{}**: {}", topic.name, parts.join(" · "))
}

/// How much of a lead's words there is on a phone, in columns.
const WORDS: i64 = 200;

/// The list is Markdown, and the coordinator reads it too. In a lead's words nothing is bold, a link or a mark by its name, such as
/// `&quot;`: all shows as it was typed, an address too.
fn plain(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut out = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        // These two only make a link of what goes on right behind them.
        let joins = matches!(c, ':' | '.') && chars.peek().is_some_and(|next| next.is_alphanumeric() || *next == '/');
        if joins || r"\`*_~[]<>&@$|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
