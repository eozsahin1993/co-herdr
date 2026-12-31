//! What listen.sh prints, for a coordinator to read: of each lead in the words of wait-agent.sh, and of CI in those of watch-ci.sh.

use super::logic::{Ci, Lead, News, What};
use crate::wait_agent::view::{blocked, died, died_there, gone, gone_since, hook_is_late, nobody_knows, renamed, Told};
use crate::watch_ci::view::{line, none};

pub const USAGE: &str = "usage: listen.sh [<branch>...]";
pub const NOT_FOR_A_LEAD: &str = "it's for a coordinator. For a worker there is wait-agent.sh, and for CI watch-ci.sh";

/// The lead's name and a word for it come first, and what goes with that is below.
pub fn news(lead: &Lead, news: &News, now: f64) -> Vec<String> {
    let name = lead.name.as_str();
    let told = Told { name, file: lead.file.clone(), seen: lead.seen.clone(), now };
    let with = |line: String| [vec![line], told.wrote()].concat();
    let record = lead.seen.record();
    match news.what {
        What::Blocked => with(blocked(name)),
        What::Over => told.all(),
        What::Late => with(hook_is_late(name, "")),
        What::Settled => with(nobody_knows(name, "")),
        What::Idle => with(format!("{name} idle: it has never begun a turn, so look whether its brief is in its pane")),
        What::Unread => record.iter().flat_map(|record| record.unread_lines(now)).map(|line| format!("{name}: {line}")).collect(),
        What::Wrote => record.and_then(|record| record.word(now)).iter().map(|word| format!("{name}: {word}")).collect(),
        What::Died => with(died_there(name, &lead.tree)),
        What::Gone if lead.hooks => with(renamed(name, None)),
        What::Gone if lead.seen.is_unfinished() => with(died(name, &lead.tree)),
        What::Gone => match lead.seen.since() {
            Some(since) => [vec![gone_since(name, &since)], told.all()].concat(),
            None => with(gone(name)),
        },
    }
}

pub fn ended(its: &Ci) -> Vec<String> {
    let mut lines: Vec<String> = its.ends.iter().map(line).collect();
    if lines.is_empty() {
        let branch = its.asked.name.as_deref().unwrap_or_default();
        lines.push(its.failed.as_ref().map_or_else(|| none(&[branch]), |why| nobody_knows_ci(branch, why)));
    }
    lines
}

fn nobody_knows_ci(branch: &str, why: &str) -> String {
    format!("nobody knows how CI ended on {branch}, after a few looks: {why}. Once that is over, run listen.sh {branch}")
}

/// Before what was told then.
pub fn again(at: &str) -> String {
    format!("Told at {at} to a session that has ended since, so here once more, as it may not have read it:")
}

pub fn listens_already(branches: &[&str]) -> String {
    let more = if branches.is_empty() { String::new() } else { format!(", now also for {}", branches.join(" ")) };
    format!("one listens for this session already{more}: that one will wake you")
}

pub fn others(session: &str) -> String {
    let pid = session.split(' ').next().unwrap_or_default();
    format!("another session of this repository listens, process {pid}")
}

/// Behind why nothing can be written down.
pub const NOT_KEPT: &str = "don't start it again until that is fixed, as each one would tell the same and end like this";

pub const ONLY_ONE: &str = "there can be only one, as each thing is told once. Wait for a lead of your own with wait-agent.sh";
