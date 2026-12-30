//! What is asked for it: herdr for the agent and its state, git for its commits, and what its hook wrote down.

use super::logic::{is_worker_of, Seen};
use crate::agents;
use crate::ask::{git, herdr, set, turns, Result};
use crate::shared::turn::{How, Notes, Turn};
use crate::time::{now, pause};
use std::path::PathBuf;
use std::time::Duration;

/// Before it asks once more, as herdr takes a moment to see that one is gone, or is there again.
pub fn moment() -> Duration {
    pause("WAIT_DEAD", 1)
}

/// How often it looks whether a hook that is late has written down the end of a turn, and how long it waits in between.
pub fn hook_looks() -> u32 {
    set("WAIT_HOOK_LOOKS").and_then(|looks| looks.parse().ok()).unwrap_or(20)
}
pub const HOOK_PAUSE: Duration = Duration::from_millis(500);

/// The agent that is waited for.
pub struct Its {
    name: String,
    /// Its pane, once herdr has said it.
    pub pane: Option<String>,
    /// Its worktree, or "".
    pub tree: String,
    kind: Option<String>,
    /// Where its turns are written down.
    pub file: Option<PathBuf>,
    /// The commit that it was at as the wait began, or "".
    start: String,
}

/// What an agent is called now that has its pane.
pub enum Called {
    Name(String),
    /// By nothing but its pane.
    Pane(String),
}

impl Its {
    pub fn new(name: &str) -> Self {
        Its { name: name.to_owned(), pane: None, tree: String::new(), kind: None, file: None, start: String::new() }
    }

    /// Whether herdr knows it. Else what its hook wrote down is still there.
    pub fn is_found(&mut self) -> bool {
        match herdr::agent(&self.name) {
            Ok(agent) => {
                self.start = git::at(&agent.cwd).1;
                self.file = Some(turns::file(&self.name, &agent.cwd));
                (self.pane, self.kind, self.tree) = (agent.pane, agent.kind, agent.cwd);
                true
            }
            Err(_) => {
                self.file = turns::of(&self.name);
                let tree = self.file.as_deref().and_then(turns::tree_of);
                self.tree = tree.map(|tree| tree.to_string_lossy().into_owned()).unwrap_or_default();
                false
            }
        }
    }

    pub fn seen(&self) -> Seen {
        let Some(file) = &self.file else { return Seen { notes: Notes::None, head: String::new() } };
        let head = turns::tree_of(file).map(|tree| git::at(&tree.to_string_lossy()).1).unwrap_or_default();
        Seen { notes: turns::notes(file), head }
    }

    /// Its state in herdr, if that has it.
    pub fn state(&self) -> Option<String> {
        herdr::agent(&self.name).ok()?.status.filter(|status| !status.is_empty())
    }

    pub fn has_hooks(&self) -> bool {
        self.file.as_deref().is_some_and(|file| turns::last_known(file).record().is_some_and(turns::has_hooks))
    }

    /// Whether they ever wrote for one.
    pub fn had_hooks(&self) -> bool {
        self.file.as_deref().is_some_and(|file| turns::notes(file).record().is_some_and(|record| record.pid.is_some()))
    }

    /// Whether something other than the shell runs in its pane.
    pub fn goes_on(&self) -> bool {
        let front = self.pane.as_deref().and_then(herdr::front);
        front.is_some_and(|front| front["foreground_process_group_id"] != front["shell_pid"])
    }

    /// Whether herdr lists it, or else what it calls the one in its pane now, if there is one. Fails if herdr doesn't answer.
    pub fn listed(&self) -> Result<std::result::Result<(), Option<Called>>> {
        let all = herdr::agents()?;
        if all.iter().any(|agent| agent.name.as_ref() == Some(&self.name)) {
            return Ok(Ok(()));
        }
        let its = self.pane.as_ref().and_then(|pane| all.into_iter().find(|agent| agent.pane.as_ref() == Some(pane)));
        let called = its.map(|its| match its.name.filter(|name| !name.is_empty()) {
            Some(name) => Called::Name(name),
            None => Called::Pane(its.pane.unwrap_or_default()),
        });
        Ok(Err(called))
    }

    /// Writes down that its process ended in the middle of its work. If that can't be, the next one finds it out again.
    pub fn died(&self) {
        let Some(file) = &self.file else { return };
        let _ = turns::change(file, |record| {
            let turn = record.turn.get_or_insert_with(Turn::default);
            (turn.ended, turn.how) = (Some(now()), Some(How::Died));
        });
    }

    /// Writes down that somebody was told how the turn went that ended then.
    pub fn is_told(&self, ended: f64) {
        if let Some(file) = &self.file {
            let _ = turns::change(file, |record| record.told = Some(ended));
        }
    }

    /// Waits until it's in one of these states, or if there are none, until its turn is over. False if herdr can't do that.
    pub fn comes_to(&self, states: &[&str]) -> bool {
        herdr::waits(&self.name, states, None)
    }

    /// The same for a minute at most: herdr can miss a short turn, and then only the hook has it.
    pub fn comes_soon_to(&self, states: &[&str]) -> bool {
        herdr::waits(&self.name, states, Some(&set("WAIT_LOOK_MS").unwrap_or("60000".to_owned())))
    }

    /// Gives it time to begin a turn.
    pub fn may_begin(&self) {
        herdr::until_busy(&self.name, &set("WAIT_START_MS").unwrap_or("30000".to_owned()));
    }

    /// Whether its screen shows a job of its own that still runs.
    pub fn shows_job(&self) -> bool {
        let screen = herdr::read(&self.name, &["--source", "visible"]).unwrap_or_default();
        agents::seen(self.kind.as_deref()).shows_job(&screen)
    }

    /// The end of what it showed last.
    pub fn screen(&self) -> Option<String> {
        let all = herdr::read(&self.name, &["--source", "recent-unwrapped", "--lines", "40"]);
        all.or_else(|_| herdr::read(&self.name, &["--source", "visible"])).ok()
    }

    /// Its commits since the wait began, if nothing is left that isn't committed.
    pub fn commits(&self) -> Vec<String> {
        // One without a folder would be asked for where this runs.
        let (tree, head) = (git::At(&self.tree), git::at(&self.tree).1);
        if self.tree.is_empty()
            || head.is_empty()
            || head == self.start
            || self.start.is_empty()
            || tree.changed().ok() != Some(0)
        {
            return vec![];
        }
        tree.commits_beyond(&[&self.start], &[&head]).unwrap_or_default()
    }
}

/// The worktree that this is asked from, or "".
pub fn here() -> String {
    git::run(&["rev-parse", "--show-toplevel"]).unwrap_or_default().trim_end_matches('\n').to_owned()
}

impl Its {
    /// Whether its end is for a coordinator, who starts the topics. A lead that waits for a worker in its own worktree mostly goes on
    /// itself now, in the place that its worker had: nobody is to be told that it's free.
    pub fn is_a_coordinators(&self) -> bool {
        let here = here();
        let its = || git::At(&self.tree).run(&["rev-parse", "--show-toplevel"]).unwrap_or_default();
        !here.is_empty()
            && if self.tree.is_empty() { !is_worker_of(&self.name, &here) } else { its().trim_end_matches('\n') != here }
    }
}
