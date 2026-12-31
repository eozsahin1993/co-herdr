//! What it says, to the coordinator that starts one.

use super::logic::{Full, No};
use crate::start::view::all_are_busy;
use crate::text::quoted;

pub const USAGE: &str = "usage: start-lead.sh <type>/<slug> --brief <file> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>], or start-lead.sh <type>/<slug> --again <pane> [--model <model>] [--effort <effort>]";

pub fn no_topic(no: &No) -> String {
    match no {
        No::Branch => "branch must look like <type>/<slug>, e.g. fix/login-timeout".to_owned(),
        No::Try => {
            "no topic can be called try/...: a push is tried on branches of that name, where CI never fails. Pick another type"
                .to_owned()
        }
        No::Name(name) => format!("{name} is too long for a herdr name (32 characters at most) or has other characters"),
        No::Coordinators(name) => {
            format!("a name ending in -coord is a coordinator's, and {name} would be taken for one: pick another slug")
        }
    }
}

// --- One that goes on ---

pub fn no_worktree(path: &str) -> String {
    format!("there is no worktree {path}")
}

pub fn no_talk(name: &str) -> String {
    format!("nothing says which conversation was {name}'s: it was started before that was written down. Look in its pane")
}

pub fn never_goes_on(agent: &str) -> String {
    format!("{agent} can't go on with a conversation. Nothing was started")
}

pub fn is_elsewhere(pane: &str, folder: Option<&str>, path: &str) -> String {
    format!("pane {pane} is in {}, not in {path}. Nothing was started", folder.unwrap_or("no folder that herdr knows"))
}

pub fn still_runs(pane: &str) -> String {
    format!("something still runs in pane {pane}. Nothing was started")
}

pub fn stays_open(pane: &str) -> String {
    format!("pane {pane}, opened to see how an empty prompt looks here, stays open, as something may be in it")
}

/// For a pane that herdr hasn't opened in time, below that one.
pub fn opens_late(pane: &str) -> String {
    format!("a new pane can still open below pane {pane}: close it then")
}

pub fn has_text(pane: &str) -> String {
    let doubt = "or it can't be told that nothing is: look there, and send it or delete it";
    format!("something may be typed in pane {pane}, {doubt}. Nothing was started")
}

pub fn goes_on(its: &Lead) -> String {
    let Lead { name, pane, path, mode, model } = its;
    let how = "Prompt it to go on. Only one that had ended by itself in the middle of its work does without";
    format!("lead {name}: continued in pane {pane}, {path}, permissions {mode}, model {model}. {how}")
}

// --- Its brief ---

pub fn no_brief(file: &str) -> String {
    format!("can't read the brief in {file}. Nothing was started")
}

pub fn empty_brief(file: &str) -> String {
    format!("there is nothing in {file}, which should be the brief. Nothing was started")
}

pub fn long_brief(branch: &str, has: usize, most: usize) -> String {
    let why = format!("the brief for {branch} has {has} bytes, and it can have {most} at most");
    format!("{why}. Nothing was started. Put the rest into a file that it names")
}

/// How a brief gets to a lead that runs without it, for whoever is told of an error.
pub struct Unsent<'a> {
    pub branch: &'a str,
    pub name: &'a str,
    /// The file that it was given in now.
    pub file: Option<&'a str>,
    /// Whether the queue keeps it.
    pub is_queued: bool,
}

impl Unsent<'_> {
    /// "" if there is none.
    pub fn by_hand(&self) -> String {
        let Some(file) = self.file else { return String::new() };
        let command = format!("tell-agent.sh {} - < {}", self.name, quoted(file));
        format!("This brief wasn't sent. If it needs it, once it's ready: {command}")
    }

    pub fn how(&self) -> String {
        if !self.is_queued {
            return self.by_hand();
        }
        let Unsent { branch, name, .. } = self;
        let file = self.file.map(|file| format!(" --brief {}", quoted(file))).unwrap_or_default();
        format!("{branch} stays queued with its brief, which wasn't sent. Once {name} is ready: start-lead.sh {branch}{file}")
    }
}

/// That, and then the other sentence, if there is one.
pub fn and(text: String, more: &str) -> String {
    if more.is_empty() {
        text
    } else {
        format!("{text}. {more}")
    }
}

// --- One that runs, or was cut off ---

pub fn is_starting(branch: &str) -> String {
    format!("{branch} is being started already")
}

pub fn is_taken_elsewhere(name: &str, branch: &str) -> String {
    let its = format!("a live herdr agent is already named {name}, in another project");
    format!("{its}. {branch} stays queued: start it once that one is gone")
}

pub fn cant_tidy(name: &str) -> String {
    format!("can't read the queue. Nothing was sent to {name}")
}

pub fn has_its_brief(name: &str, branch: &str) -> String {
    format!("the lead {name} runs, and has the brief that was queued. {branch} isn't queued any more")
}

pub fn is_blocked(name: &str) -> String {
    format!("the lead {name} waits for an answer: look at it with herdr agent read {name}")
}

pub fn works(name: &str, branch: &str, unsent: &str) -> String {
    let works = and(format!("the lead {name} works on something else"), unsent);
    format!("{works}. If it has all it needs by now: queue.sh drop {branch}")
}

pub fn is_anothers(path: &str, repo: &str, branch: &str, is_queued: bool) -> String {
    let stays = if is_queued { format!(", and {branch} stays queued") } else { String::new() };
    let its = format!("{path} is another project's, in a folder that is called {repo} too. Nothing was started{stays}");
    format!("{its}: pick another slug, or start it once that one is gone")
}

pub fn is_there(path: &str) -> String {
    format!("{path} already exists")
}

// --- Its place ---

fn full(why: &Full, branch: &str) -> String {
    match why {
        Full::Busy(busy, max) => all_are_busy(*busy, *max),
        Full::After(first) => format!(
            "{first} was queued first, and there's a place for it now: start-lead.sh {first}. Only if the user wants this one before it: queue.sh first {branch}"
        ),
    }
}

pub fn has_branch(why: &Full, branch: &str) -> String {
    format!("{}. It can't be queued, as there is a branch {branch} already", full(why, branch))
}

pub fn is_queued(why: &Full, branch: &str) -> String {
    let why = full(why, branch);
    let then = format!("listen.sh and quiet.sh say when there's a place for it: then run start-lead.sh {branch}");
    format!("queued {branch}, with its brief: {why}. {then}")
}

pub fn is_queued_without(why: &Full, branch: &str) -> String {
    let lost = format!("{branch} is queued, but its brief isn't, and would be lost with your chat");
    format!("{}. {lost}. Keep it now: start-lead.sh {branch} --brief <file>", full(why, branch))
}

pub fn cant_queue(branch: &str) -> String {
    format!("can't keep {branch} in the queue. Nothing was started")
}

// --- Its start ---

pub fn no_main_space(repo: &str) -> String {
    format!("couldn't open a herdr workspace for the main checkout of {repo}")
}

pub fn no_pane(branch: &str) -> String {
    format!("the worktree of {branch} is open in herdr without a pane: close its workspace, and run this again")
}

pub const NO_TAB_NAME: &str = "couldn't name the first tab lead";

/// `log` has all that it printed.
pub fn no_setup(path: &str, log: &str, branch: &str, has_brief: bool, is_queued: bool) -> String {
    let brief = if has_brief { ". The brief wasn't sent" } else { "" };
    let then = match (is_queued, has_brief) {
        (true, _) => format!(". {branch} stays queued: once the setup can work, start-lead.sh {branch} goes on from there"),
        (false, true) => format!(". To start it again, remove that worktree and the branch {branch} first"),
        (false, false) => String::new(),
    };
    format!("the setup failed in {path}; the worktree is there, without a lead. All it printed: {log}{brief}{then}")
}

pub struct Lead<'a> {
    pub name: &'a str,
    pub pane: &'a str,
    pub path: &'a str,
    pub mode: &'a str,
    pub model: &'a str,
}

pub fn started(its: &Lead, branch: &str, base: &str) -> String {
    let Lead { name, pane, path, mode, model } = its;
    format!("lead {name}: branch {branch} from origin/{base}, pane {pane}, {path}, permissions {mode}, model {model}")
}

pub fn runs_already(name: &str) -> String {
    format!("lead {name} runs already, as its start was cut off after that")
}

pub fn didnt_take_it(name: &str) -> String {
    format!("the lead {name} runs, but didn't take its brief: look at it with herdr agent read {name}")
}

pub const HAS_BRIEF: &str =
    "it has its brief. Have the heel-watch skill's listen.sh running in the background: that tells when it's done or needs you";
