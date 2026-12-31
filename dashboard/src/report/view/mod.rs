//! How the report looks: the words, signs and colors that its pane, its list for the chat and herdr's own sidebar have in common.
//! Each gets what ../logic/facts.rs has, and gives lines or text.

mod chat;
mod pane;
mod sidebar;

use crate::report::logic::facts::Stage::{self, Bad, Finished, Later, Now, Unknown, Unrun};
use crate::report::logic::facts::{Ask, At, Doing, Facts, Other, Trouble, Turn, Why};
use crate::ui::draw::{fit, Rgb};
use crate::ui::theme::Palette;
pub use chat::chat;
#[cfg(test)]
pub use pane::dots;
pub use pane::frame;
pub use sidebar::side;

fn dot(stage: Stage) -> &'static str {
    match stage {
        Finished => "●",
        Now => "◉",
        Later => "○",
        Bad => "✗",
        Unrun => "⊘",
        Unknown => "?",
    }
}

/// The sign for what herdr says of an agent.
fn mark(status: Option<&str>) -> &'static str {
    match status {
        Some("working") => "▸",
        Some("blocked") => "!",
        Some("done") => "✓",
        _ => "·",
    }
}

fn of_ci(stage: Stage) -> &'static str {
    match stage {
        Finished => "CI passed",
        Now => "CI running",
        Later => "no CI yet",
        Bad => "CI failed",
        Unrun => "CI not run",
        Unknown => "CI can't be read",
    }
}

fn of_turn(turn: Turn) -> &'static str {
    match turn {
        Turn::You => "your review",
        Turn::Check => "to check",
        Turn::Merge => "to merge",
        Turn::Held => "on hold",
        Turn::Waits => "waiting",
        Turn::Queued => "queued",
    }
}

/// The word for what a topic is at.
pub fn word(at: &At) -> &str {
    match at {
        At::Blocked => "needs you",
        At::Reviewing => "reviewing",
        At::FixingCi => "fixing CI",
        At::Testing => "running tests",
        At::Working => "working",
        At::Stuck => "stuck",
        At::Ci(stage) => of_ci(*stage),
        At::Turn(turn) => of_turn(*turn),
        At::NoAgent => "no agent",
        At::Other(status) => status,
    }
}

/// The color for that, which is the one that herdr has for the status it's like. Your review is finished work to look at, as
/// done is.
pub fn color(at: &At, p: &Palette) -> Rgb {
    p.of_status(match at {
        At::Blocked | At::Stuck | At::Ci(Bad) => Some("blocked"),
        At::Reviewing | At::FixingCi | At::Testing | At::Working | At::Ci(Now) => Some("working"),
        At::Turn(Turn::You) => Some("done"),
        At::Other(status) => Some(status),
        At::Ci(_) | At::Turn(_) | At::NoAgent => None, // not finished, or not theirs yet, and nobody is at it
    })
}

/// What a topic's agents say of it, or why it stands still. "" if there's nothing to say.
pub fn why(why: &Why) -> String {
    match why {
        Why::Waits(other, how) => {
            let how = match how {
                Other::Open => "",
                Other::Closed => ", closed without a merge",
                Other::Gone => ", whose branch is gone",
            };
            format!("for {other}{how}")
        }
        Why::GoesOn(other) => format!("{other} is merged, so it can go on"),
        Why::Gave(gave) => said(&gave.words, i64::MAX),
        Why::Doing(Doing::Title(title)) => title.clone(),
        Why::Doing(Doing::Asks(Ask::Question(question))) => format!("asks: {question}"),
        Why::Doing(Doing::Asks(Ask::Tool(tool))) => format!("asks to use {tool}"),
        Why::Doing(Doing::Asks(Ask::Unknown)) => "waits for your answer".to_owned(),
        Why::Doing(Doing::Worker(worker)) => format!("worker {worker} waits for an answer"),
        Why::Doing(Doing::Limited(limit)) => format!("limited by Busy at once ({limit})"),
        Why::Doing(Doing::Placed) => "there's a place for it now: the coordinator starts it".to_owned(),
    }
}

/// A lead's words, as its own, so that they never look like something that Heel says. In so many columns, with its last mark also if they
/// don't fit.
fn said(words: &str, room: i64) -> String {
    const AROUND: i64 = 12;
    format!("its lead: {}", quoted(words, room.saturating_sub(AROUND)))
}

/// In quotes, and no mark in them looks like the end of those. So many columns of them, with what stands for the rest.
fn quoted(words: &str, room: i64) -> String {
    let (start, more) = match fit(words, room).0 {
        all if all == words => (words, ""),
        _ => (fit(words, room.saturating_sub(1)).0.trim_end(), "…"),
    };
    let start: String = start.chars().map(|c| if QUOTES.contains(c) { '\'' } else { c }).collect();
    format!("\"{start}{more}\"")
}

const QUOTES: &str = "\"“”„‟″‶〃＂❝❞❠〝〞〟";

fn troubles(facts: &Facts) -> String {
    let word = |trouble: &Trouble| match trouble {
        Trouble::HerdrIsSilent => " · herdr isn't answering".to_owned(),
        Trouble::LookBroke => " · the last look broke off, so this can be old".to_owned(),
        Trouble::SidebarBroke => " · herdr's sidebar gets no lines, as sending them broke off".to_owned(),
        Trouble::NotOnGithub => " · not on GitHub".to_owned(),
        Trouble::GithubCantBeRead => " · gh can't read GitHub".to_owned(),
        Trouble::NoCoordinator => " · no coordinator is running".to_owned(),
        Trouble::NewTheme(name) => format!(" · herdr's theme {name} is new here: heel update"),
    };
    facts.troubles.iter().map(word).collect()
}

/// "2 need you", or nothing for none.
pub fn need_you(facts: &Facts) -> Option<String> {
    match facts.topics.iter().filter(|topic| topic.is_blocked()).count() {
        0 => None,
        1 => Some("1 needs you".to_owned()),
        need => Some(format!("{need} need you")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::logic::facts::{Far, Listed, Merged, Need, Review, Row, Side, Step};
    use crate::ui::draw::paint_plain;
    use crate::ui::theme::OWN;

    const NOW: f64 = 1_800_000_000.0;
    const STEPS: &[Step] = &[Step::Work, Step::Pull, Step::Ci, Step::Review, Step::Merged];

    fn row<'a>(name: &'a str, at: At, doing: &'a Doing, far: Far<'a>) -> Row<'a> {
        let on_user = at == At::Blocked;
        let why = Why::Doing(doing);
        Row { name, lead: None, status: None, at, since: NOW - 125.0, why, far, busy: false, on_user, workers: 0 }
    }

    #[test]
    fn made_up_facts_are_drawn_and_told() {
        let (asks, limited) = (Doing::Asks(Ask::Question("Which one?".to_owned())), Doing::Limited(2));
        let far = Far {
            pull: Some(7),
            url: "",
            stages: vec![Finished, Finished, Bad, Later, Later],
            ci: Bad,
            review: Review::Approved,
            turn: None,
            merged: None,
        };
        let nothing =
            Far { pull: None, url: "", stages: vec![Later; 5], ci: Later, review: Review::None, turn: None, merged: None };
        let facts = Facts {
            project: "app",
            repo: true,
            ci: true,
            steps: STEPS,
            herdr: Some(true),
            github_read: true,
            troubles: vec![Trouble::GithubCantBeRead],
            open: 1,
            topics: vec![
                Row { workers: 1, ..row("feat-a", At::Blocked, &asks, far) },
                row("feat-b", At::Turn(Turn::Queued), &limited, nothing),
            ],
            merged: vec![Merged { number: Some(4), url: "", title: "a title" }],
        };
        let lines = frame(&facts, (113, 30), NOW, &OWN, None);
        let lines: Vec<String> = lines.iter().map(|line| paint_plain(line, 113).trim_end().to_owned()).collect();
        let shown = [
            "app 1 open · 1 recently merged · gh can't read GitHub   1 needs you",
            "",
            "                               work    PR      CI      review  merged",
            "▌ · feat-a        needs you    ●━━━━━━━●━━━━━━━✗───────○───────○  2m  #7  +1",
            "    asks: Which one?",
            "▌ · feat-b        queued       ○───────○───────○───────○───────○  2m",
            "    limited by Busy at once (2)",
            "",
            "merged",
            "  ✓ #4   a title",
        ];
        assert_eq!(lines, shown);
        let listed = Listed { after: vec!["set the key".to_owned()], next: vec![] };
        let told = [
            "**app** · 1 open · 1 needs you · gh can't read GitHub",
            "",
            "- **feat-a**: needs you for 2m · #7 CI failed, approved · +1 worker",
            "- **feat-b**: queued for 2m · limited by Busy at once (2)",
            "",
            "**Merged**",
            "- #4 a title",
            "",
            "**For you, after a merge**",
            "- set the key",
        ];
        assert_eq!(chat(&facts, &listed, NOW), told);
        assert_eq!(side(&Side::Far(Some("blocked"), &facts.topics[0].far)), "! ●─●─✗─○─○");
        assert_eq!(side(&Side::Need(Need::Review(Some(7)))), "#7 for your review");
        assert_eq!(side(&Side::Working(125.0)), "working · 2m");
    }
}
