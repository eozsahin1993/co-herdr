//! What it asks of herdr, of Claude Code and of git: who is open there, what runs in their panes, and which conversation is theirs.
//! And what it keeps while it's at it.

pub mod moves;
pub mod options;

use super::logic::{is_name, is_theirs, Note, Resume, Session};
use crate::agents::claude_talks::{has_open, talk_of, Process, Talk};
use crate::agents::COORDINATORS;
use crate::ask::beside::outlives;
use crate::ask::{self, git, herdr, lock, processes, prompt, Failed, Result, Why};
use crate::settings::logic::catalog::Key;
use crate::shared::pane::Pane;
use crate::shared::topic::{Space, Tab};
use options::Settings;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

/// Between two looks at something that takes a moment.
pub const MOMENT: Duration = Duration::from_millis(250);

/// Every coordinator and general session that is open in herdr.
pub fn sessions() -> Result<Vec<Session>> {
    let of = |space: Space| {
        let place = space.path.filter(|_| space.linked);
        // In a worktree the branch has the name, as the label can be plain "coordinator".
        let who = match &place {
            Some(path) => git::At(path).branch().ok().flatten()?,
            None => space.label,
        };
        is_name(&who).then_some(Session { space: space.id?, who, place })
    };
    Ok(herdr::spaces()?.into_iter().filter(is_theirs).filter_map(of).collect())
}

/// Whether its workspace is still there. It is while herdr runs and can't say: it can be slow just after it has started.
pub fn is_open(session: &Session) -> bool {
    match herdr::spaces() {
        Ok(spaces) => spaces.iter().any(|space| space.id.as_ref() == Some(&session.space)),
        Err(failed) => matches!(failed.why, Why::TooLong(_) | Why::Refused(..) | Why::Odd),
    }
}

/// Whether it still ran when herdr's server stopped. herdr then still has its name or its conversation, and neither of one that the
/// user has ended. If that can't be told, it did.
pub fn was_running(session: &Session) -> bool {
    let (Ok(agents), Ok(panes)) = (herdr::agents(), herdr::panes(&session.space)) else { return true };
    let is_it = |name: &Option<String>, space: &Option<String>| {
        name.as_ref() == Some(&session.who) && space.as_ref() == Some(&session.space)
    };
    agents.iter().any(|agent| is_it(&agent.name, &agent.space)) || with_its_talk(&panes, &session.who).is_some()
}

/// The pane that herdr knows a conversation of, which had that name.
pub fn with_its_talk<'a>(panes: &'a [Pane], who: &str) -> Option<&'a Pane> {
    let its = |pane: &&Pane| {
        let (kind, id) = pane.talk.as_ref()?;
        Some(kind == COORDINATORS && Talk::of(id)?.is_of(who))
    };
    panes.iter().find(|pane| its(pane) == Some(true))
}

/// Whether the sessions of the project in that folder come back by themselves, and what there is to know about that setting.
pub fn resume(folder: &str, in_repo: bool) -> (Resume, Vec<Note>) {
    match Settings::of(folder, in_repo).map(|settings| settings.get(Key::Resume)) {
        Ok(Ok((value, notes))) => (Resume::of(&value), notes),
        Ok(Err(why)) => (Resume::Unknown, vec![Note::Said(format!("settings.sh: {why}"))]),
        Err(failed) => (Resume::Unknown, vec![Note::Said(format!("heel: {failed}"))]),
    }
}

/// The name of the project in that folder.
pub fn project_of(folder: &str, in_repo: bool) -> Result<String> {
    let name = |path: &str| path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_owned();
    if !in_repo {
        return Ok(name(folder));
    }
    let common = git::At(folder).common()?;
    Ok(name(common.rsplit_once('/').map_or("", |(checkout, _)| checkout)))
}

// --- What runs in a pane ---

/// What is in front in a pane.
pub struct Front {
    its: Value,
    pub claude: Option<Process>,
}

impl Front {
    /// None if herdr can't tell, as before it has started the pane.
    pub fn of(pane: &str) -> Option<Self> {
        let its = herdr::front(pane).filter(Value::is_object)?;
        Some(Front { claude: Process::in_front(&its), its })
    }

    /// Whether a shell, and nothing else, is there.
    pub fn is_prompt(&self) -> bool {
        prompt::is_shell(&self.its)
    }

    /// Whether the shell in that pane has only just started. None if that can't be told.
    pub fn has_new_shell(&self) -> Option<bool> {
        processes::is_new(self.its["shell_pid"].as_i64()?)
    }

    /// Whether what is in front came with the shell, as what it runs while it starts. Then it can still read what was typed. In doubt it did.
    pub fn came_with_shell(&self) -> bool {
        let Some(shell) = self.its["shell_pid"].as_i64() else { return true };
        let came =
            |one: &Value| one["pid"].as_i64().is_none_or(|one| one != shell && processes::came_with(one, shell) != Some(false));
        self.its["foreground_processes"].as_array().is_none_or(|all| all.iter().any(came))
    }

    /// Whether that is this very command, typed in that pane.
    pub fn is_this(&self) -> bool {
        self.its["foreground_process_group_id"] == processes::group()
    }

    /// Whether a `heel resume --back` is at work there, on that conversation.
    pub fn brings_back(&self, talk: &str) -> bool {
        let is_it = |one: &Value| Process::words(one).windows(2).any(|words| words[0] == "--back" && words[1] == talk);
        self.its["foreground_processes"].as_array().is_some_and(|all| all.iter().any(is_it))
    }

    /// Whether a Claude has that conversation open there, under whatever name, by what it has written down. It can also be below what is in
    /// front, as in a script, or in the background. None if one is there, and which it has can't be read.
    pub fn has_open(&self, talk: &str) -> Option<bool> {
        let front = self.its["foreground_processes"].as_array().into_iter().flatten().map(|one| &one["pid"]);
        let all = front.chain([&self.its["shell_pid"]]).filter_map(Value::as_i64).collect();
        let has: Vec<Option<bool>> = processes::with_all_below(all).into_iter().map(|one| has_open(one, talk)).collect();
        if has.contains(&Some(true)) {
            return Some(true);
        }
        (!has.contains(&None)).then_some(false)
    }

    /// Whether what is there was started with that conversation, under whatever name. In doubt it was, as when herdr names nothing there.
    pub fn may_have(&self, talk: &str) -> bool {
        let has = |one: &Value| Process::words(one).iter().any(|word| word.contains(talk));
        self.its["foreground_processes"].as_array().is_none_or(|all| all.is_empty() || all.iter().any(has))
    }

    /// Whether it's a coordinator or general session with all its options.
    pub fn is_complete(&self) -> bool {
        self.claude.as_ref().is_some_and(Process::is_complete)
    }

    /// The folder that it's in.
    pub fn folder(&self) -> Option<String> {
        let first = || self.its["foreground_processes"][0]["cwd"].as_str().unwrap_or_default().to_owned();
        Some(self.claude.as_ref().map_or_else(first, |claude| claude.cwd.clone())).filter(|folder| !folder.is_empty())
    }
}

/// Whether a Claude in that pane works or asks something, and what herdr says of it then.
pub fn not_idle(space: &str, pane: &str) -> Option<String> {
    let status = || herdr::panes(space).ok()?.into_iter().find(|one| one.id == pane)?.status;
    Some(status().unwrap_or("unknown".to_owned())).filter(|status| !["idle", "done"].contains(&status.as_str()))
}

/// Whether text is there that isn't sent yet.
pub fn has_typed(pane: &str) -> Result<bool> {
    herdr::colored_screen(pane).map(|screen| crate::agents::claude::has_typed(&screen))
}

/// Names the tab of that pane, if it still has herdr's default name, its number. One the user named stays. False if herdr doesn't.
pub fn names_tab(pane: &str, name: &str) -> bool {
    let its = || {
        let (tabs, panes) = (herdr::tabs().ok()?, herdr::all_panes().ok()?);
        let tab = panes.into_iter().find(|one| one.id == pane)?.tab?;
        let is_it = |one: &Tab| one.id.as_ref() == Some(&tab) && one.has_no_name();
        tabs.iter().any(is_it).then_some(tab)
    };
    its().is_none_or(|tab| herdr::rename_tab(&tab, name).is_ok())
}

// --- What it keeps ---

/// Of all that wait since herdr has started, only the last one counts: herdr may stop and start again meanwhile. It's in a file named
/// after herdr's socket.
pub struct Turn(PathBuf);

impl Turn {
    pub fn begin() -> Result<Self> {
        let socket = herdr::socket().unwrap_or_default() + "\n";
        let file = crate::state().join(format!("after-restart-{}", lock::checksum(socket.as_bytes())));
        let written = fs::create_dir_all(crate::state()).and_then(|()| fs::write(&file, format!("{}\n", std::process::id())));
        written.map_err(|error| Failed::new(file.to_string_lossy(), Why::Broken(error.to_string())))?;
        Ok(Turn(file))
    }

    pub fn is_ours(&self) -> bool {
        fs::read_to_string(&self.0).is_ok_and(|its| its.trim_end() == std::process::id().to_string())
    }

    pub fn end(&self) {
        if self.is_ours() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

/// A file for each session that came back in its own pane, named after its process, until its hook has asked for the rest.
fn marks() -> PathBuf {
    crate::state().join("back")
}

/// Notes that this process is about to be one. Those of processes that are gone go.
pub fn marks_back() -> io::Result<()> {
    fs::create_dir_all(marks())?;
    for mark in fs::read_dir(marks())?.flatten() {
        let process = mark.file_name().to_str().and_then(|name| name.parse().ok());
        if !process.is_some_and(processes::is_there) {
            let _ = fs::remove_file(mark.path());
        }
    }
    fs::write(marks().join(std::process::id().to_string()), "")
}

/// Takes that conversation for this process, which is about to be the Claude that has it. False if another process has done that, and
/// still has it: that one is known here before herdr or Claude Code say anything of it. Without a file for that, nobody else is known.
pub fn takes_talk(id: &str) -> bool {
    lock::keep("back-", id, |other| talk_of(other).is_none_or(|its| its == id)).unwrap_or(true)
}

/// Whether that process is one, and nobody has asked for the rest yet.
pub fn takes_mark(process: &str) -> bool {
    let is_number = !process.is_empty() && process.bytes().all(|digit| digit.is_ascii_digit());
    is_number && fs::remove_file(marks().join(process)).is_ok()
}

/// How long one that is in use is waited for, in seconds. The tests have a time of their own for that.
pub fn patience() -> f64 {
    ask::set("HEEL_IN_USE_SECONDS").and_then(|seconds| seconds.parse().ok()).unwrap_or(120.0)
}

/// Tells the user in herdr, for what nobody sees printed. It's no failure if that can't be.
pub fn tells(title: &str, text: &str) {
    let _: std::result::Result<(), Failed> = herdr::notify(title, text);
}

/// Leaves a `heel resume` with those words behind, which goes on when this one and its terminal are gone. What it doesn't know is the
/// pane: by then this one's has a prompt again.
pub fn leaves(words: &[String]) -> Result<()> {
    ask::enter(&crate::home().to_string_lossy())?;
    let heel = crate::clone().join("bin/heel").to_string_lossy().into_owned();
    let mut args = vec!["-u", "HERDR_PANE_ID", &heel, "resume"];
    args.extend(words.iter().map(String::as_str));
    outlives(Path::new("/dev/null"), "env", &args).map(drop)
}
