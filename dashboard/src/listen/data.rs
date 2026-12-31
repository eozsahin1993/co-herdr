//! What is asked for it: herdr for the leads, their notes, GitHub for the CI, and the file that says what was told.

use super::logic::{is_over, needs_screen, Ci, Lead, News};
use crate::agents;
use crate::ask::lock::{alone, locked, repo_number};
use crate::ask::turns::{self, Places};
use crate::ask::{git, herdr, pause, Failed, Result, Why};
use crate::hourly::data::{lives, session};
use crate::hourly::logic::Who;
use crate::quiet::data::watched;
use crate::shared::agent::Agent;
use crate::shared::heard::{Asked, Heard, Last, Of, GONE};
use crate::shared::kept::One;
use crate::shared::topic::Branch;
use crate::system::{load, save};
use crate::time::{self, now};
use crate::wait_agent::logic::Seen;
use crate::watch_ci::data::Wait;
use crate::watch_ci::logic::Next;
use serde_json::json;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{Read, Seek, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;
use std::{fs, io};

const VERSION: i64 = 1;

/// Between two looks.
pub fn rest() -> Duration {
    time::pause("LISTEN_EVERY", 5)
}

/// For how long what isn't sure has to look the same.
pub fn hold() -> f64 {
    time::pause("LISTEN_HOLD", 30).as_secs_f64()
}

/// Where it listens, and for which session.
pub struct Place {
    common: PathBuf,
    here: String,
    session: Option<Who>,
}

impl Place {
    pub fn find() -> Result<Self> {
        let common = PathBuf::from(OsStr::from_bytes(&git::common()?));
        let here = git::run(&["rev-parse", "--show-toplevel"])?.trim_end_matches('\n').to_owned();
        Ok(Place { common, here, session: session() })
    }

    /// Whether somebody is woken when this ends. If nobody has said for whom it is, it's for whoever sees it.
    pub fn is_heard(&self) -> bool {
        self.session.as_ref().is_none_or(lives)
    }

    fn me(&self) -> String {
        self.session.as_ref().map_or_else(String::new, |who| format!("{} {}", who.pid, who.began))
    }

    // --- One at a time ---

    /// The lock, as long as the file is open: it's the system's own, so it's free as soon as its process ends, however that ends. Or which
    /// session has it, and whether that is this one. One whose session is gone sees that at its next look, and ends.
    pub fn alone(&self) -> Result<std::result::Result<fs::File, (String, bool)>> {
        let path = self.common.join("heel-listen.lock");
        let failed = |error: io::Error| Failed::new(path.to_string_lossy(), Why::Broken(error.to_string()));
        for tries in 0.. {
            let (mut lock, is_free) = alone(&path).map_err(failed)?;
            if is_free {
                let written = lock.set_len(0).and_then(|()| lock.write_all(self.me().as_bytes()));
                return written.map(|()| Ok(lock)).map_err(failed);
            }
            let mut its = String::new();
            lock.rewind().and_then(|()| lock.read_to_string(&mut its)).map_err(failed)?;
            let is_mine = its == self.me();
            // One that was just killed can seem to have it for a moment more.
            if is_mine && tries < 30 {
                sleep(Duration::from_millis(10));
                continue;
            }
            // One whose session is gone ends after its look, and that can take as long as git and GitHub do.
            let patience = if has_ended(&its) { 300 } else { 15 };
            if is_mine || tries >= patience {
                return Ok(Err((its, is_mine)));
            }
            pause(Duration::from_secs(1));
        }
        unreachable!("it returns after some tries")
    }

    // --- What was told ---

    fn file(&self) -> PathBuf {
        self.common.join("heel-listen.json")
    }

    /// Nothing without the file, and for one that can't be read or that has another version: then all is told once more.
    pub fn heard(&self) -> Heard {
        let file = load(&self.file());
        Some(file).filter(|file| file["version"] == VERSION).and_then(|file| Heard::read(&file)).unwrap_or_default()
    }

    pub fn change(&self, change: impl FnOnce(&mut Heard)) -> Result<()> {
        let file = self.file();
        let done = locked(&format!("listen.{}", repo_number()?), || {
            let before = self.heard();
            let mut heard = before.clone();
            change(&mut heard);
            if heard == before {
                return Ok(());
            }
            let mut new = heard.written();
            new["version"] = json!(VERSION);
            save(&file, &new)
        })?;
        done.map_err(|error| Failed::new(file.to_string_lossy(), Why::Broken(error.to_string())))
    }

    /// What was told to a session that is gone: so nobody knows whether that was read. What was told to this one was, as it begins anew.
    pub fn lost(&self) -> Option<Last> {
        self.heard().last.filter(|last| last.to.as_deref().is_some_and(has_ended))
    }

    /// All that was told now, to this session.
    pub fn is_told(&self, news: &[(Lead, News)], ended: &[Ci], lines: Vec<String>) -> Result<()> {
        self.change(|heard| {
            for (lead, news) in news {
                heard.is_told(&lead.name, &[std::slice::from_ref(&news.mark), &news.along].concat());
            }
            heard.branches.retain(|asked| !ended.iter().any(|its| its.asked == *asked));
            heard.last = Some(Last { to: Some(self.me()), at: Some(now()), lines, ..Last::default() });
        })?;
        // The same mark as wait-agent.sh leaves, for that and for the one that hands over.
        for (lead, news) in news.iter().filter(|(_, news)| news.what.frees()) {
            if let Some(ended) = lead.seen.ended().filter(|_| news.mark.starts_with("ended") || news.mark == GONE) {
                let _ = turns::change(Path::new(&lead.file), |record| record.told = Some(ended));
            }
        }
        Ok(())
    }

    // --- The leads ---

    /// All that are there, and those that were and whose worktree still is.
    pub fn look(&self, heard: &Heard, places: &mut Places) -> Result<Vec<Lead>> {
        let herd = herdr::herd()?;
        let repo = self.common.to_string_lossy();
        let topics = herd.topics(Some(&repo), |_| Branch::default());
        let mut all: Vec<Lead> = vec![];
        // Whose lead is there, or was: its workers are its own to watch, also while herdr doesn't list it for a moment.
        let mut led = HashMap::new();
        for topic in topics.iter().filter(|topic| topic.path != self.here) {
            let its = topic.lead_name();
            let was_there = |of: &Of| of.name.as_deref() == Some(its) && of.tree.as_deref() == Some(topic.path);
            let there = watched(topic, &herd.agents);
            if there.iter().any(|agent| agent.name.as_deref() == Some(its)) || heard.leads.iter().any(was_there) {
                led.insert(topic.path, its);
            }
            for agent in there {
                let Some(name) = agent.name.as_deref().filter(|name| !name.is_empty()) else { continue };
                if led.get(topic.path).is_some_and(|its| *its != name) {
                    continue;
                }
                all.push(Lead::seen(name, topic.path, Some(agent), heard, places));
            }
        }
        for of in &heard.leads {
            let (Some(name), Some(tree)) = (of.name.as_deref(), of.tree.as_deref()) else { continue };
            let is_worker = led.get(tree).is_some_and(|its| *its != name);
            if !is_worker && !all.iter().any(|lead| lead.name == name) && Path::new(tree).is_dir() {
                let agent = herd.agents.iter().find(|agent| agent.name.as_deref() == Some(name));
                all.push(Lead::seen(name, tree, agent, heard, places));
            }
        }
        Ok(all)
    }
}

/// Whether that session, as it's written down, is gone. One that isn't in Claude Code has no process that could be.
fn has_ended(its: &str) -> bool {
    let who = its.split_once(' ').and_then(|(pid, began)| Some(Who { pid: pid.parse().ok()?, began: began.to_owned() }));
    who.is_some_and(|who| !lives(&who))
}

impl Lead {
    fn seen(name: &str, tree: &str, agent: Option<&Agent>, heard: &Heard, places: &mut Places) -> Self {
        let status = agent.map(|agent| agent.status.clone().unwrap_or_default());
        let file = places.file(name, tree);
        let seen = Seen { notes: turns::notes(&file), head: String::new() };
        let may_be_over = status.as_deref().is_none_or(is_over);
        let hooks = may_be_over && turns::last_known(&file).record().is_some_and(turns::has_hooks);
        let mut lead = Lead {
            name: name.to_owned(),
            tree: tree.to_owned(),
            changes: agent.map(|agent| agent.changes.to_string()).unwrap_or_default(),
            file: file.to_string_lossy().into_owned(),
            status,
            seen,
            hooks,
            job: false,
        };
        // Git and the screen are only asked if it matters. Most have nothing new at most looks, and neither of the two makes any news.
        if !may_be_over || lead.news(heard.told(name)).is_none() {
            return lead;
        }
        lead.seen.head = git::at(tree).1;
        if lead.status.as_deref().is_some_and(|status| needs_screen(status, hooks, &lead.seen)) {
            let screen = agent.and_then(|agent| herdr::screen(agent.pane.as_deref()?).ok()).unwrap_or_default();
            lead.job = agents::seen(agent.and_then(|agent| agent.kind.as_deref())).shows_job(&screen);
        }
        lead
    }
}

/// The waits for CI, a branch each, and when each has looked last.
#[derive(Default)]
pub struct Runs(Vec<(Asked, Wait, f64)>);

impl Runs {
    /// What has ended on these, if a look is due.
    pub fn look(&mut self, branches: &[Asked]) -> Vec<Ci> {
        self.0.retain(|(asked, ..)| branches.contains(asked));
        let mut all = vec![];
        for asked in branches {
            if !self.0.iter().any(|(one, ..)| one == asked) {
                self.0.push((asked.clone(), Wait::later(&[asked.name.as_deref().unwrap_or_default()]), now()));
            }
        }
        for (asked, wait, last) in &mut self.0 {
            *last = last.min(now()); // the clock can be set back
            if now() - *last < wait.rest.as_secs_f64() {
                continue;
            }
            (*last, wait.rest) = (now(), wait.every);
            let ends = match wait.looks() {
                Next::Again => continue,
                Next::Ended(ends) => ends,
                Next::GivesUp => vec![],
            };
            all.push(Ci { asked: asked.clone(), ends, failed: wait.failed.as_ref().map(ToString::to_string) });
        }
        all
    }
}
