//! What `heel resume` says. A line about a session has its name in front.

use super::logic::{is_open_somewhere, Cant, Elsewhere, No, Note, Resume, Typed, Where, Wrong};
use crate::settings::logic::catalog::{Key, Role};
use std::fmt::Display;

/// What a coordinator is told when it's back.
pub const RESTARTED: &str = "You have just been restarted, with this conversation, and the user hasn't written since. Your background jobs and waits ended with the restart. Do now what your role says to do at each restart. Then wait for the user.";
/// The same with a new conversation: bin/heel has it too.
pub const STARTED: &str = "You have just been started, and the user hasn't written yet. Do now what your role says to do at each start: read the project's settings, and if this is a repo, start the hourly cleanup, sweep once, and check on any leads already there. Then greet the user, as your role says under 'Your first message', and wait for them.";

pub fn line(who: &str, text: &str) -> String {
    format!("{who}: {text}")
}

/// With which status it ends then too.
pub fn wrong(what: &Wrong) -> (String, i32) {
    let (what, status) = match what {
        Wrong::NoValue(flag) => (format!("{flag} needs a value"), 2),
        Wrong::Unknown(flag) => (format!("resume doesn't know {flag}"), 2),
        Wrong::Second(name) => (format!("resume takes one name, not also {name}"), 2),
        Wrong::FreshForAll => ("--fresh needs a name, as in heel resume <name> --fresh".to_owned(), 1),
        Wrong::RestartForOne => ("--after-restart is for all of them, so it takes no name".to_owned(), 1),
        Wrong::OnlyOurs => ("--pane is only for what heel resume leaves behind".to_owned(), 1),
        Wrong::NotASession => ("--back and --settle are only for herdr and its sessions".to_owned(), 1),
    };
    (format!("{what}. See: heel help resume"), status)
}

pub const NO_HERDR: &str = "run this in a terminal inside herdr";
pub const NO_SPACES: &str = "herdr didn't list its workspaces";

pub fn nobody(typed: &Typed) -> String {
    let named = typed.wanted.map(|name| format!(" named {name}")).unwrap_or_default();
    format!("no coordinator or general session{named} is open in herdr")
}

// --- What leaves it as it is ---

pub const COMPLETE: &str = "already complete, left alone";
pub const ELSEWHERE: &str = "another workspace has an agent of that name: left alone";
pub const TWO_SHELLS: &str = "more than one shell in its workspace could be its pane: type heel resume in the one you want it in";
pub const NO_PANE: &str = "nothing in its workspace is free for it: open a new pane there, and type heel resume in that one";
pub const NOT_YET: &str = "herdr hasn't started its pane yet: run heel resume again in a terminal in a moment";
pub const NO_FOLDER: &str = "can't tell which folder it works in: left alone";
pub const TYPED: &str = "you typed something there that isn't sent yet, so it was left alone: send it or delete it, then run heel resume again in a terminal";
pub const HAD_ENDED: &str = "left as it is, as it had ended before";
pub const BUSY: &str = "is being brought back already";

pub fn not_listed(what: &str, why: &impl Display) -> String {
    format!("herdr didn't list its {what}, so it was left alone: {why}")
}

pub fn inside(agent: &str) -> String {
    format!("this runs inside its {agent}, which has to end first: type /exit there, then heel resume in the same pane")
}

pub fn no_talk(who: &str) -> String {
    format!("its conversation can't be found, so nothing was changed. To start a new one there, run in a terminal: heel resume {who} --fresh")
}

pub fn no_role(file: &str) -> String {
    format!("missing {file}: in a terminal, run Heel's install.sh again")
}

fn again(who: &str) -> String {
    format!("run heel resume {who} again in a terminal")
}

pub fn something_else(who: &str, pane: &str) -> String {
    format!(
        "something else runs in its pane {pane}, so it was left alone: if it isn't back in a moment, end that, then {}",
        again(who)
    )
}

pub fn may_be_open(who: &str, why: &impl Display) -> String {
    let again = again(who);
    format!(
        "can't tell whether its conversation is open in another session too, so it was left alone: {why}. In a moment, {again}"
    )
}

/// It is, or is about to be.
pub fn is_open(who: &str, open: &Elsewhere) -> String {
    let again = again(who);
    match open {
        Elsewhere::In(pane) => format!("its conversation is open in pane {pane} too: close that one first, then {again}"),
        Elsewhere::Soon(pane) => {
            format!("its conversation may be about to open in pane {pane} too: if it isn't there in a minute, end what runs there or close that pane, then {again}")
        }
        Elsewhere::Somewhere => is_open_somewhere(who),
    }
}

/// herdr is about to start it itself. `is_typed`: its command is to be seen there. Else the shell is only so new that it may still come.
pub fn comes_up(who: &str, pane: &str, is_typed: bool) -> String {
    let again = again(who);
    if is_typed {
        format!("herdr has typed the command that starts it in pane {pane}, and the shell there hasn't run it yet: if it isn't back in a moment, clear that pane, then {again}")
    } else {
        format!("the shell in pane {pane} has only just started, and herdr may still bring it back there: if it isn't back in a minute, {again}")
    }
}

pub fn another_folder(folder: &str) -> String {
    format!("its conversation belongs to another folder than {folder}: left alone")
}

pub fn shell_elsewhere(folder: &str) -> String {
    format!("the shell in its pane is in another folder: go to {folder} there, and run heel resume again in a terminal")
}

pub fn not_idle(status: &str) -> String {
    format!("it's {status}, not idle, so it was left alone: run heel resume again in a terminal when it's idle")
}

pub fn not_seen(why: &impl Display) -> String {
    format!("can't see whether you typed something there, so it was left alone: {why}")
}

pub fn no_lock(why: &impl Display) -> String {
    format!("couldn't be brought back: {why}")
}

/// None if it comes back by itself.
pub fn stays(resume: &Resume) -> Option<String> {
    let why = match resume {
        Resume::On => return None,
        Resume::Off => return Some("left as it is, as Resume is off in its settings".to_owned()),
        Resume::Unknown => "Resume can't be read in its settings".to_owned(),
        Resume::Neither(value) => {
            let but = if value.is_empty() { String::new() } else { format!(", but: {value}") };
            format!("Resume is neither on nor off in its settings{but}")
        }
    };
    Some(format!("left as it is, as {why}. To bring it back: heel resume"))
}

// --- What there is to know about its settings, where errors go ---

pub fn note(note: &Note, project: &str) -> String {
    let set = |key: &Key| format!("heel: {} in the settings of {project}", key.name());
    let without = "Going without, so your own default decides";
    match note {
        Note::Said(what) => what.clone(),
        Note::Unread(name, why) => format!("settings.sh: {why}\nheel: can't read {name} in the settings of {project}"),
        Note::NoWord(key, value) => {
            let what = if matches!(key, Key::Model(_)) { "a model" } else { "an effort" };
            format!("{} isn't {what}: {value}. {without}", set(key))
        }
        Note::NoEffort(why) => format!("{}: {why}. {without}", set(&Key::Effort(Role::Coordinator))),
        Note::NoSize(least, size) => format!(
            "{} isn't a number of tokens of {least} or more: {size}. Going without, so your own /autocompact decides",
            set(&Key::CompactAt)
        ),
    }
}

/// None if that is said already.
pub fn no_options(no: &No) -> Option<String> {
    match no {
        No::Setting => None,
        No::Mode(mode) => Some(format!("Permissions is wrong in its settings: {mode}. So it was left alone")),
        No::File(file) => Some(format!("can't read {file}, so it was left alone")),
        No::Project(why) => Some(format!("can't tell whose settings count, so it was left alone: {why}")),
    }
}

pub fn no_tab(name: &str) -> String {
    format!("heel: couldn't name the tab {name}")
}

pub fn not_told(who: &str) -> String {
    format!("heel: {who} is up, but its first prompt may not have gone through: if it sits idle, write to it to get it started; check it in a terminal with: herdr agent read {who}")
}

// --- Its panes ---

pub const NO_ROOM: &str = "herdr opened no new pane beside its own, so nothing was changed: is there room for one?";

pub const NEW_PANE_IS_LATE: &str = "herdr took too long to open a new pane beside its own, so nothing was changed. It may still open: close it then, and run heel resume again in a terminal";

pub fn no_new_pane(why: &str) -> String {
    format!("herdr opened no new pane beside its own, so nothing was changed: {why}")
}

pub fn probe_stays(pane: &str) -> String {
    format!("pane {pane}, opened to see how an empty prompt looks here, stays open, as something may be in it")
}

pub fn new_stays(pane: &str) -> String {
    format!("pane {pane}, opened for it, stays open, as something may be in it")
}

pub fn no_place(agent: &str) -> String {
    format!("no new pane beside its own is surely free for another {agent}, so this one was left as it is: run heel resume again in a terminal")
}

pub fn didnt_end(agent: &str, pane: &str) -> String {
    format!("its {agent} didn't end, so no other one was started: look at pane {pane}")
}

/// Why it isn't there now. `ended`: its Claude had to end for it.
pub fn not_started(cant: &Cant, agent: &str, who: &str, ended: bool, fresh: bool) -> String {
    let again = format!("run heel resume {who}{} again in a terminal", if fresh { " --fresh" } else { "" });
    let ended = if ended { format!("its {agent} has ended, and ") } else { String::new() };
    match cant {
        Cant::NameLost(new) => format!("{ended}herdr still has its name, although the pane with it is closed, so it couldn't be started. Pane {new} is open for it: {again}"),
        Cant::NameTaken(old) => format!("{ended}herdr still has its name on pane {old}, so it couldn't be started. There may be something of yours in that pane, so it's still open: close it, then {again}"),
        Cant::Typed(pane) => format!("{ended}something may be typed in pane {pane} too, so it wasn't started there: send it or delete it, then {again}"),
        Cant::NoRoom(old) => format!("{ended}something may be typed in pane {old}, and there was no room for another one: make some, then {again}"),
        Cant::ComesUp(pane) => format!("{ended}something has started in pane {pane} meanwhile, so it wasn't started beside that: if it isn't back in a moment, {again}"),
        Cant::IsOpen(open) => format!("{ended}{}", is_open(who, open)),
        Cant::MayBeOpen(why) => format!("{ended}it wasn't started, as its conversation may be open in another session too: {why}. If it isn't back in a moment, {again}"),
        Cant::NotReady(pane) => format!("{agent} didn't come up ready in pane {pane}. If it asks something there, answer it; if there's only a shell, run heel resume again in a terminal"),
    }
}

// --- That it's back ---

pub fn soon(with_talk: bool) -> String {
    format!("comes back in this pane in a moment{}", if with_talk { ", with its conversation" } else { "" })
}

pub fn back(with_talk: bool, name: &str, model: &str, effort: &str, at: Where) -> String {
    let back = if with_talk { "back, with its conversation" } else { "started with a new conversation" };
    let on = |what: &str, value: &str| if value.is_empty() { String::new() } else { format!(", {what} {value}") };
    let beside = match at {
        Where::Beside => ". The pane it had is still open beside it, as something may be typed there",
        Where::There | Where::Instead => "",
    };
    format!("{back}, as {name} on the phone{}{}{beside}", on("model", model), on("effort", effort))
}

pub const NO_DASHBOARD: &str = "its dashboard didn't open completely";

/// The title of what herdr shows then.
pub fn isnt_back(who: &str) -> String {
    format!("{who} isn't back yet")
}

pub fn cant_enter(folder: &str) -> String {
    format!("the folder of its conversation can't be opened: {folder}")
}
