//! What `heel open` and /heel say.

use super::logic::{Cant, Open, Project, Wrong};
use crate::ask::Why;
use crate::text::quoted;

// --- What it's called with ---

pub fn wrong(what: &Wrong) -> String {
    let what = match what {
        Wrong::Second(folder) => format!("open takes one folder, not also {folder}"),
        Wrong::Unknown(flag) => format!("there is no flag {flag}"),
    };
    format!("{what}. See: heel help open")
}

pub fn cant_open(folder: &str) -> String {
    format!("can't open the folder {folder}")
}

pub fn cant_tell(folder: &str, why: &Why) -> String {
    format!("git can't tell whether {folder} is in a repository, so nothing was started: {why}")
}

pub const IN_CLAUDE: &str = "Nothing was started: in Claude, type /heel to start the coordinator, /heel report or /heel usage for a pane of its dashboard, /heel settings, /heel kickoff <topic>, /heel cleanup or, to a coordinator, /heel yourself <task>.";
pub const NO_HERDR: &str = "Nothing was started: this session isn't in herdr. Open the project in herdr, start claude in a pane there, and type /heel in Claude.";

// --- What became of the coordinator that is there already ---

pub const NO_SPACES: &str = "herdr didn't list its workspaces, so nothing was started.";
pub const NO_WORKTREES: &str = "git didn't list the worktrees, so nothing was started.";

/// What the spinner stands beside.
pub const WORK: &str = "the coordinator";

pub fn runs(one: &Open) -> String {
    let Open { space, label, who } = one;
    format!("{who} runs in herdr workspace {label} ({space}), and is {} on the phone", who.strip_suffix("-coord").unwrap_or(who))
}

pub fn several(project: &Project, all: &[String]) -> String {
    let folder = quoted(&project.folder);
    let how = |who: &String| {
        format!("\n  herdr worktree open --cwd {folder} --branch {who} --label {who} --no-focus && heel resume {who} --fresh")
    };
    let begin = "Nothing was started: this project has more than one coordinator, and none is open in herdr. Open the one you want, in a terminal:";
    begin.to_owned() + &all.iter().map(how).collect::<String>()
}

pub fn not_opened(who: &str) -> String {
    format!("herdr couldn't open the worktree of {who}, so nothing was started.")
}

pub const NOT_SHOWN: &str = "the coordinator is back, but herdr didn't go to it";

// --- Where there is none yet ---

pub fn nobody_to_ask(folder: &str) -> String {
    format!("no coordinator of {folder} runs. To start or bring back one, type this in a terminal, or /heel in Claude")
}

pub fn cant_start(cant: &Cant, folder: &str) -> String {
    match cant {
        Cant::NoProject => format!("{folder} isn't a project, so nothing was started. Go to your project's folder first, or name it: heel init ~/code/website"),
        Cant::NotInstalled(tool) => format!("{tool} isn't installed, so nothing was started. See https://github.com/eozsahin1993/herdr-heel#install"),
        Cant::NoCommit => format!("the repository in {folder} has no commit yet, and the coordinator's worktree needs one, so nothing was started. Commit something, then run this again"),
    }
}

/// The question before the first start, and whether only Enter means yes. Without a repository it doesn't.
pub fn question(project: &Project) -> (String, bool) {
    let has_repo = project.common.is_some();
    let (what, choice) = if has_repo {
        ("It gets a branch and a folder of its own, and changes nothing in yours.", "[Y/n]")
    } else {
        ("This folder has no repository, so it would work in the folder itself.", "[y/N]")
    };
    (format!("There is no coordinator for {} yet. {what}\n\nStart one? {choice} ", project.name()), has_repo)
}

pub const NOT_STARTED: &str = "Nothing was started.";
/// In the window, which goes when this ends.
pub const TO_CLOSE: &str = "\nPress Enter to close this. ";

/// The same two for /heel, whose user is in Claude.
pub fn no_repo(folder: &str) -> String {
    format!("Nothing was started: {folder} isn't a git repository. For a code project, make it one in a terminal (git init, and a first commit), then type /heel in Claude again. For a folder without code, such as notes, run in a terminal: heel --no-repo <name> {}", quoted(folder))
}

pub fn no_commit(folder: &str) -> String {
    format!("Nothing was started: the repository in {folder} has no commit yet, and the coordinator's worktree needs one. Commit something, then type /heel in Claude again.")
}
