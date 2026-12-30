//! What `heel init` and `heel <name>` say.

use super::logic::{By, New, Wrong};
use crate::resume::logic::No;
use crate::settings::logic::catalog::Key;

/// With which status it ends then too.
pub fn wrong(by: By, what: &Wrong) -> (String, i32) {
    let about = if by == By::Init { " init" } else { " name" };
    let (what, about, status) = match what {
        Wrong::NoValue(flag) => (format!("{flag} needs a value"), about, 2),
        Wrong::NoFlag(flag) => (format!("there is no flag {flag}"), about, 2),
        Wrong::SecondFolder(folder) => (format!("init takes one folder, not also {folder}"), about, 2),
        Wrong::NoName => ("a name for the coordinator is missing".to_owned(), about, 2),
        Wrong::TooMany(word) => (format!("a name and one folder is all it takes, not also {word}"), about, 2),
        Wrong::OnlyForInit => ("--general goes with init".to_owned(), about, 1),
        Wrong::Value(flag, key) => (format!("{flag} is {}", values(*key)), about, 1),
        Wrong::Model(flag, why) => (format!("{flag}: {why}"), about, 1),
        Wrong::NoCommand(word) => {
            (format!("there is no command {word}, and as a coordinator's name it must match [a-z][a-z0-9_-]{{0,31}}"), "", 1)
        }
        Wrong::NoCommandHere(word) => {
            (format!("there is no command {word}, and to start a coordinator of that name, {NOT_IN_HERDR}"), "", 1)
        }
        Wrong::NotAName => ("name must match [a-z][a-z0-9_-]{0,31}".to_owned(), about, 1),
        Wrong::NotInHerdr => return (NOT_IN_HERDR.to_owned(), 1),
    };
    (format!("{what}. See: heel help{about}"), status)
}

const NOT_IN_HERDR: &str = "run this in a terminal inside herdr";

fn values(key: Key) -> &'static str {
    match key {
        Key::Review => "none, skim or thorough",
        Key::Merge => "you or coordinator: who merges",
        Key::PRs => "single (one per task) or stacked (small ones, each on the last)",
        Key::Permissions => "auto, manual or acceptEdits; skipping the checks is left out on purpose",
        Key::Workers => "how many leads and their workers may be busy at once: a number, 1 or more, or none for no limit",
        Key::CompactAt => "a number of tokens, 100000 or more, such as 200k or 300k",
        Key::Animations => "on or off: whether the report and usage panes move",
        Key::MessageColor => "off or theme",
        _ => "a model and, after it, an effort",
    }
}

/// What is to know about the model in that flag.
pub fn about_model(flag: &str, note: &str) -> String {
    format!("heel: {flag}: {note}")
}

// --- Where it can't start ---

pub fn cant_open(folder: &str) -> String {
    format!("can't open the folder {folder}")
}

pub fn too_long(who: &str) -> String {
    format!("{who} is too long for a herdr name (32 characters at most)")
}

pub fn no_role(file: &str) -> String {
    format!("missing {file}")
}

pub fn no_folder(folder: &str) -> String {
    format!("{folder} is not a directory")
}

pub fn no_repo(folder: &str) -> String {
    format!("{folder} is not a git repository (use --no-repo for a plain folder)")
}

pub fn logged_out(agent: &str) -> String {
    format!("{agent} isn't logged in, so nothing was started: in a terminal, run claude and log in, then type /exit and run this again")
}

pub fn is_taken(who: &str) -> String {
    format!("a live herdr agent is already named {who}")
}

pub fn has_branch(who: &str, folder: &str) -> String {
    format!("branch {who} already exists in {folder}")
}

/// Behind what is only in the way of the general session.
pub fn without_general(why: &str) -> String {
    format!("{why} (--no-general starts just the coordinator)")
}

pub fn unread(file: &str) -> String {
    format!("can't read {file}, so nothing was started")
}

/// "" if it's said already.
pub fn no_options(no: &No, project: &str) -> String {
    match no {
        No::Setting => String::new(),
        No::Mode(mode) => {
            format!(
                "Permissions in the settings of {project} is auto, manual or acceptEdits, and not {mode}, so nothing was started"
            )
        }
        No::File(file) => unread(file),
        No::Project(why) => why.clone(),
    }
}

// --- What is there before herdr is ---

pub fn not_met(agent: &str) -> String {
    format!("nothing was started: {agent} needs an answer to that first. To answer it after all, run this again")
}

pub fn has_met(agent: &str) -> String {
    format!("{agent} knows the project")
}

pub const NOT_ON_GITHUB: &str = "This project isn't on GitHub yet. Pull requests and CI need it there.";
pub const NO_GH: &str =
    "gh isn't installed, and pull requests go through it. See https://github.com/eozsahin1993/herdr-heel#install";

pub fn other_host(host: &str) -> String {
    format!("The project is on {host}. If that's a GitHub of your own, pull requests need you to log in to it: gh auth login --hostname {host}")
}

pub const LOGS_IN: &str =
    "\nYou aren't logged in to GitHub yet, and pull requests go through your account. This is GitHub's own login.\n";
pub const GITHUB: &str = "GitHub";
pub const NOT_LOGGED_IN: &str = "\nGoing on without it. The coordinator can't open pull requests until you run: gh auth login";

pub const STARTS_HERDR: &str = "starting herdr";
pub const HERDR_RUNS: &str = "herdr is running";
pub const NO_HERDR: &str = "herdr didn't start, so nothing else was. Try it by itself: herdr";

/// When Ctrl-C ends it.
pub const STOPPED: &str = "\nStopped. Run the same command again, and it goes on from there.\n";

// --- The first start in a project ---

pub const SETTINGS: &str = "the settings";
pub const NO_TABLE: &str =
    "The table of the settings can't be shown now, so what is set counts, or else the defaults. To see them later: heel settings";
pub const LEFT: &str = "Nothing was started. To start it after all, run the same command again.";

// --- The coordinator that is there already ---

pub const NOT_USED: &str = "heel: this project's coordinator is there already, so the settings in this command weren't used. To change one, tell the coordinator";

// --- How it goes ---

pub fn done(what: &str) -> String {
    format!("✓ {what}")
}

pub const COORDINATOR: &str = "the coordinator";
pub const GENERAL: &str = "general, for questions that aren't tasks";

pub fn cant_open_in_herdr(folder: &str) -> String {
    format!("couldn't open {folder} in herdr")
}

pub fn not_ready(agent: &str, who: &str, pane: &str) -> String {
    format!("{agent} didn't come up ready in pane {pane} (a trust or approval prompt?); check it in a terminal with: herdr agent read {who}")
}

pub fn general_not_ready(who: &str, pane: &str) -> String {
    format!("the general session didn't come up ready in pane {pane}; check it in a terminal with: herdr agent read {who}")
}

pub fn no_dashboard(who: &str) -> String {
    format!("heel: no dashboard beside {who}, as it isn't installed: in a terminal, run Heel's install.sh again")
}

pub fn half_a_dashboard(who: &str) -> String {
    format!("heel: {who} is up, but its dashboard didn't open completely")
}

pub const OPENS_HERDR: &str = "\nOpening herdr. To leave: ctrl+b, then q. Everything keeps running, and herdr brings you back.";
pub const TO_SEE_IT: &str = "To see it, open herdr in a terminal: herdr";

// --- What is there now, for Claude and for other scripts ---

/// Where one has started.
pub struct Up {
    pub space: String,
    pub pane: String,
    /// The folder that it works in.
    pub folder: String,
    /// The branch that its own begins at. None without a repository.
    pub base: Option<String>,
}

fn place(new: &New, up: &Up) -> String {
    let Up { space, pane, folder, base } = up;
    let place = match base {
        Some(base) => format!("branch {} from {base}, {folder}", new.who),
        None => format!("{folder}, in place"),
    };
    format!("workspace {space}, pane {pane}, {place}")
}

pub fn general(new: &New, up: &Up) -> String {
    format!("general {}: {}", new.who, place(new, up))
}

/// With what the coordinator runs.
pub struct With<'a> {
    pub mode: &'a str,
    pub model: &'a str,
    pub effort: &'a str,
    pub compact: Option<u64>,
}

pub fn coordinator(new: &New, up: &Up, with: &With) -> String {
    let some = |what: &str, value: &str| if value.is_empty() { String::new() } else { format!(", {what} {value}") };
    let compact = with.compact.map(|tokens| format!(", compacts at {tokens} tokens")).unwrap_or_default();
    format!(
        "coordinator {} ({} in herdr): {}, permissions {}{}{}{compact}",
        new.name,
        new.who,
        place(new, up),
        with.mode,
        some("model", with.model),
        some("effort", with.effort)
    )
}

pub fn settings(file: &str) -> String {
    format!("settings: {file}")
}
