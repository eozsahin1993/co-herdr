//! What Heel knows about each kind of agent. All that is special about one is in its own file here, and nowhere else: README.md
//! says how to add one. The scripts that haven't moved into the program have the same from claude.sh, by load.sh.

pub mod claude;
#[path = "claude-logs.rs"]
pub mod claude_logs;
#[path = "claude-meets.rs"]
#[cfg_attr(not(test), allow(dead_code, reason = "for bin/heel and bin/init.sh, once they have moved"))]
pub mod claude_meets;
#[path = "claude-starts.rs"]
#[cfg_attr(not(test), allow(dead_code, reason = "for start-agent.sh, bin/heel and bin/resume.sh, once they have moved"))]
pub mod claude_starts;
#[path = "claude-talks.rs"]
#[cfg_attr(not(test), allow(dead_code, reason = "for queue.sh, sweep.sh and bin/resume.sh, once they have moved"))]
pub mod claude_talks;
#[path = "claude-theme.rs"]
pub mod claude_theme;

use crate::ask::{Group, Result};
use crate::settings::logic::catalog::DEFAULT;
use crate::shared::turn::Role;
use std::collections::BTreeSet;
use std::path::Path;

/// A pull request at GitHub: its repository, as in owner/repo, and its number.
pub type Pull = (String, i64);

/// Every kind there is. A new one gets a file here, its `mod` above, and its place in this list.
const ALL: &[&dyn Agent] = &[&claude::Claude];

/// What Heel has to know about one kind of agent. What has an answer here can be left out.
pub trait Agent: Sync {
    /// What herdr's `agent start --kind` and the setting `Agent` call it.
    fn kind(&self) -> &'static str;

    /// What messages call it.
    #[cfg_attr(not(test), expect(dead_code, reason = "start-agent.sh is the first that needs it, once that has moved"))]
    fn name(&self) -> &'static str;

    // --- Its models, for the settings ---

    /// The models that the table of `heel settings` offers: the short names that stay current. Any other one can be typed there.
    fn models(&self) -> &'static [&'static str] {
        &[]
    }

    /// The same for the efforts.
    fn efforts(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether it can run with that model and that effort, each "" for none: the agent's own words, as the user wrote them. Ask the
    /// agent itself, in that process group and without a prompt, rather than keep a list here. Fails if it doesn't answer.
    fn check(&self, group: Group, model: &str, effort: &str) -> Result<Runs>;

    /// The model and the effort that it would run with now, given that model, or "" for none of its own, as the user has set the
    /// agent up. What it doesn't say is "". None if there is no way to find out.
    fn runs_as(&self, _group: Group, _model: &str) -> Result<Option<(String, String)>> {
        Ok(None)
    }

    /// The fewest tokens that it takes as the size to compact at. Only what a coordinator runs on needs it.
    fn least_compact(&self) -> Option<u64> {
        None
    }

    // --- How it's started ---

    /// What it's started with for a lead or a worker. If it has no such permission mode, fail and say so: never start it with fewer
    /// checks than asked for.
    #[cfg_attr(not(test), expect(dead_code, reason = "start-agent.sh is the first that needs it, once that has moved"))]
    fn starts(&self, topic: &Topic) -> std::result::Result<Start, String>;

    /// The same to go on with a conversation of its own: what comes before the rest then. None if it can't.
    #[cfg_attr(not(test), expect(dead_code, reason = "start-agent.sh is the first that needs it, once that has moved"))]
    fn resumes(&self, _talk: &str) -> Option<Vec<String>> {
        None
    }

    /// The names in the environment that are only for a coordinator that runs on it. They are taken out before one starts another.
    #[cfg_attr(not(test), expect(dead_code, reason = "start-agent.sh is the first that needs it, once that has moved"))]
    fn not_for_others(&self) -> &'static [&'static str] {
        &[]
    }

    // --- Its screen ---

    /// Whether that screen shows a background job that still runs: an agent can be idle meanwhile. In doubt it does, as a job that
    /// is missed can get its worktree removed.
    fn shows_job(&self, screen: &str) -> bool;

    /// The question with its options that the screen shows. None if it's anything else, such as an approval.
    #[cfg_attr(not(test), expect(dead_code, reason = "answer.sh is the first that needs it, once that has moved"))]
    fn question(&self, screen: &str) -> Option<String>;

    /// The key that closes a question without an answer, as herdr calls it.
    #[cfg_attr(not(test), expect(dead_code, reason = "answer.sh is the first that needs it, once that has moved"))]
    fn closes_question(&self) -> &'static str;

    // --- Its conversations ---

    /// Whether a session in that folder was given the text, at that time or later, in seconds, by the agent's own record of its
    /// conversations. A start that was killed right after it sent the brief goes by this. In doubt no: then it's sent again.
    #[cfg_attr(not(test), expect(dead_code, reason = "queue.sh is the first that needs it, once that has moved"))]
    fn was_told(&self, _folder: &str, _since: f64, _text: &str) -> bool {
        false
    }

    /// The pull requests that were opened or worked with in the conversation with that id. None if the agent doesn't note them. Fails if
    /// that can't be told, as when the conversation isn't there: then the worktree stays, as one of them may still be open.
    #[cfg_attr(not(test), expect(dead_code, reason = "sweep.sh is the first that needs it, once that has moved"))]
    fn pulls(&self, _talk: &str) -> Result<BTreeSet<Pull>> {
        Ok(BTreeSet::new())
    }
}

/// A lead or a worker to start.
#[cfg_attr(not(test), allow(dead_code, reason = "for start-agent.sh, once that has moved"))]
pub struct Topic<'a> {
    pub role: Role,
    /// The project's `Permissions`: auto, manual or acceptEdits.
    pub mode: &'a str,
    /// The agent's own words, as the user wrote them, and "" for its default: then leave it out.
    pub model: &'a str,
    pub effort: &'a str,
    pub folder: &'a str,
    /// The project's `Message color`, or "". Ignore it if the agent has nothing like it.
    pub color: &'a str,
    /// The file for its turns, for its hooks, if it has any.
    pub turns: Option<&'a Path>,
}

/// How it's started.
#[derive(Debug, Default, PartialEq)]
pub struct Start {
    pub args: Vec<String>,
    /// What the user should know about that: a line each, as it's said.
    pub notes: Vec<String>,
}

/// What becomes of a model and an effort.
#[derive(Debug, PartialEq)]
pub enum Runs {
    /// It runs with them. With what the user should know about that, or "".
    Yes(String),
    /// It has no such effort, and would start without it. With the words for that.
    No(String),
}

/// All of them. In the tests also those that are made up: they show that Heel goes by what is here, and say nothing about a real one.
pub fn all() -> Vec<&'static dyn Agent> {
    #[cfg(test)]
    return [ALL, crate::world::MADE_UP].concat();
    #[cfg(not(test))]
    ALL.to_vec()
}

/// The one of that kind, or if there is none, the words that say so.
pub fn of(kind: &str) -> std::result::Result<&'static dyn Agent, String> {
    all().into_iter().find(|agent| agent.kind() == kind).ok_or_else(|| {
        let known: Vec<&str> = ALL.iter().map(|agent| agent.kind()).collect();
        format!("Heel doesn't work with the agent {kind} yet, only with: {}", known.join(", "))
    })
}

/// The one of an agent that already runs, by the kind that herdr says it is. herdr knows more than there are here, and knows none of
/// some: those are read as the default one.
pub fn seen(kind: Option<&str>) -> &'static dyn Agent {
    kind.and_then(|kind| of(kind).ok()).or_else(|| of(DEFAULT).ok()).unwrap_or(ALL[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_kind_is_one_that_there_is_a_file_for() {
        for agent in ALL {
            assert_eq!(of(agent.kind()).unwrap().kind(), agent.kind());
        }
        let known = ALL.iter().map(|agent| agent.kind()).collect::<Vec<_>>().join(", ");
        for kind in ["", "load", "nobody", "Claude", "../agents/claude", "claude.sh"] {
            let why = format!("Heel doesn't work with the agent {kind} yet, only with: {known}");
            assert_eq!(of(kind).err(), Some(why));
        }
        assert_eq!(
            [Some("claude"), Some("other"), Some("nobody"), None].map(|kind| seen(kind).kind()),
            ["claude", "other", "claude", "claude"]
        );
    }

    /// The scripts that haven't moved go by the files.
    #[test]
    fn the_shell_knows_the_same_kinds() {
        let files = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../agents")).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut shell: Vec<String> = names.filter_map(|name| Some(name.strip_suffix(".sh")?.to_owned())).collect();
        shell.retain(|name| name != "load");
        let mut here: Vec<&str> = ALL.iter().map(|agent| agent.kind()).collect();
        shell.sort();
        here.sort_unstable();
        assert_eq!(shell, here);
    }
}
