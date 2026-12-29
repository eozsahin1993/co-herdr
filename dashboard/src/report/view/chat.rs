//! The report as a short list, to post in a chat and read on a phone.

use super::{need_you, of_ci, troubles, why, word};
use crate::report::logic::facts::{At, Doing, Listed, Merged, Overview, Review, Row, Stage::Finished, Step, Turn, Why};
use crate::ui::draw::span;

pub fn chat(overview: &Overview, listed: &Listed, now: f64) -> Vec<String> {
    let need = need_you(overview).map_or(String::new(), |need| format!(" · {need}"));
    let mut out = vec![format!("**{}** · {} open{need}{}", overview.project, overview.open, troubles(overview)), String::new()];
    out.extend(overview.topics.iter().map(|topic| item(overview, topic, now)));
    if overview.topics.is_empty() && overview.herdr == Some(true) {
        let none = if overview.repo { "Nothing open." } else { "No other agents here, and no repository to report on." };
        out.push(none.to_owned());
    }
    if !overview.merged.is_empty() {
        out.extend([String::new(), "**Merged**".to_owned()]);
        let number = |pull: &Merged| pull.number.map_or(String::new(), |number| format!("#{number} "));
        out.extend(overview.merged.iter().map(|pull| format!("- {}{}", number(pull), pull.title)));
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
fn item(overview: &Overview, topic: &Row, now: f64) -> String {
    let (word, far, age) = (word(&topic.at), &topic.far, now - topic.since);
    let mut parts = vec![word.to_owned()];
    if age >= 60.0 {
        parts[0] += &format!(" for {}", span(age)); // a new one has no time yet
    }
    // Not what its agents say of it.
    if matches!(topic.why, Why::Waits(..) | Why::GoesOn(_) | Why::Doing(Doing::Limited(_) | Doing::Placed)) {
        parts.push(why(&topic.why));
    }
    let merged = far.stages.last() == Some(&Finished);
    // What the status says already isn't said twice.
    let ci = if overview.ci && !merged { of_ci(far.ci) } else { "" };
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
    } else if overview.steps.contains(&Step::Pull) {
        parts.push(if overview.github_read { "no pull request yet" } else { "pull request unknown" }.to_owned());
    } else if !state.is_empty() {
        parts.push(state);
    }
    if topic.workers > 0 {
        parts.push(format!("+{} worker{}", topic.workers, if topic.workers == 1 { "" } else { "s" }));
    }
    format!("- **{}**: {}", topic.name, parts.join(" · "))
}
