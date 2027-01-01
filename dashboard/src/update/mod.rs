//! `heel update`: gets the latest version of Heel into its clone, the latest release or the newest commit of main, whichever that clone
//! follows (see version/), and links that in. Nothing is changed where the clone has work of the user's in it, or where the new
//! version's program can't be had yet.
//!
//! This is the program of the version before, and all that is of the new one is done by that itself: which program belongs to it and
//! how it's had (its dashboard/binary.sh and fetch.sh, unpacked beside the clone's own), and what is linked where (its install.sh). So
//! those three have to go on working for each version that updates to theirs. None of them may ask for the clone alone (`clone_alone` in
//! ask/lock.rs), as the update that runs them has it. And its dashboard/settings-program.sh has to be there: a version without counts as
//! one from before the program, here and in 0.4.0. The new program replaces this one while it runs, which goes on from memory to its end.

mod data;
mod logic;
mod view;

use crate::ask::{self, Failed, Halts, Why};
use crate::resume::Said;
use crate::start::Stop;
use crate::version;
use data::Clone;
use logic::{Follow, Got};
use std::process::exit;

/// The status of what Ctrl-C has ended.
const HALTED: i32 = 130;

pub fn run(clone: &str, words: &[&str]) -> ! {
    match update(clone, words, &mut Said::new(true)) {
        Ok(()) => exit(0),
        Err(Stop(why, status)) => {
            if !why.is_empty() {
                crate::warn(&why);
            }
            exit(status)
        }
    }
}

/// Goes wrong with that.
fn dies(why: impl std::fmt::Display) -> Stop {
    Stop(format!("heel: {why}"), 1)
}

/// The newest one that can be had, and how GitHub gets on with the later ones, if that is known.
struct New {
    commit: String,
    is_last: bool,
    how: Option<logic::Builds>,
}

fn update(path: &str, words: &[&str], said: &mut Said) -> Result<(), Stop> {
    let asked = logic::call(words).map_err(|wrong| Stop(view::wrong(&wrong), 2))?;
    let clone = Clone::at(path);
    // Before the first look at it: with another one halfway, its changes would look like the user's.
    let _alone = clone.is_ours().ok_or_else(|| dies(view::is_taken(path)))?;
    if !clone.is_one() {
        return Err(dies(view::no_clone(path)));
    }
    let branch = clone.branch();
    let its = || logic::follows(branch.as_deref(), version::is_at_one(path));
    let follow = asked.or_else(its).ok_or_else(|| dies(view::follows_nothing(path, branch.as_deref())))?;
    // What git can't tell isn't sure to be nothing.
    if clone.has_changes().unwrap_or(true) {
        return Err(dies(view::has_changes(path)));
    }
    if branch.is_none() && !clone.is_kept().unwrap_or(false) {
        return Err(dies(view::on_no_branch(path)));
    }
    let before = version::of(path);
    let mut update = Update { clone, said };
    let (coming, tag) = match follow {
        Follow::Main => (update.goes_to_main(branch.as_deref())?, None),
        Follow::Releases => (None, Some(update.goes_to_release(branch.is_none())?)),
    };
    let linked = update.links_in(follow);
    said.adds(view::done(&before, &version::of(path), coming, tag.as_deref()));
    linked.map_err(|_| dies(view::NOT_LINKED))
}

struct Update<'a> {
    clone: Clone<'a>,
    said: &'a mut Said,
}

impl Update<'_> {
    /// Unless that works, it ends with this, below what git said, or what is known if it said nothing.
    fn or_dies<T>(&mut self, done: ask::Result<T>, why: impl FnOnce() -> String) -> Result<T, Stop> {
        done.map_err(|failed: Failed| {
            match &failed.why {
                Why::Ended(_, words) if !words.trim().is_empty() => self.said.words_of(&failed),
                _ => self.said.note(failed.to_string()),
            }
            dies(why())
        })
    }

    /// The same for what moves the clone. It can end well and leave a file of the old version, and only git's own words say so.
    fn moved_or_dies(&mut self, done: ask::Result<String>, why: impl FnOnce() -> String) -> Result<(), Stop> {
        let words = self.or_dies(done, why)?;
        self.said.words(&words);
        Ok(())
    }

    /// Gets the program of that version, unless this was ended meanwhile.
    fn gets_program_of(&self, version: &str) -> Result<Got, Stop> {
        let halts = Halts::new();
        let got = self.clone.gets_program_of(version);
        let was_halted = Halts::halted();
        drop(halts);
        if was_halted {
            Err(Stop(String::new(), HALTED))
        } else {
            Ok(got)
        }
    }

    /// The newest commit of main that has its program, once that program is there.
    fn newest_ready(&self) -> Result<Result<String, Got>, Stop> {
        let (commits, stays) = match self.clone.new_on_main() {
            Ok(new) => new,
            Err(failed) => return Ok(Err(Got::Cant(failed.why.to_string()))),
        };
        let mut halted = None;
        let newest = logic::newest_ready(&commits, stays.as_deref(), |commit| {
            self.gets_program_of(commit).unwrap_or_else(|stop| {
                halted = Some(stop);
                Got::Cant(String::new())
            })
        });
        halted.map_or(Ok(newest), Err)
    }

    fn goes_to_main(&mut self, branch: Option<&str>) -> Result<Option<&'static str>, Stop> {
        let path = self.clone.path;
        let fetched = self.clone.fetches();
        self.or_dies(fetched, || view::cant_update_main(path))?;
        let New { commit, is_last, how } = self.newest()?;
        if branch == Some("main") {
            let moved = self.clone.moves_main_to(&commit);
            self.moved_or_dies(moved, || view::cant_update_main(path))?;
        } else {
            if self.clone.is_main_beyond(&commit) {
                let is_own = self.clone.is_main_beyond("origin/main");
                return Err(dies(if is_own { view::has_own_main(path) } else { view::is_main_further(path, how) }));
            }
            let there = self.clone.goes_to_main_at(&commit);
            self.moved_or_dies(there, || view::cant_switch_to_main(path))?;
        }
        Ok((!is_last).then(|| view::coming(how)))
    }

    fn newest(&mut self) -> Result<New, Stop> {
        let mut newest = self.newest_ready()?;
        let is_last = |commit: &str, clone: &Clone| clone.commit("origin/main").as_deref() == Some(commit);
        let after = match &newest {
            Ok(commit) if is_last(commit, &self.clone) => return Ok(New { commit: commit.clone(), is_last: true, how: None }),
            Ok(commit) => Some(commit.as_str()),
            Err(Got::NotYet(_)) => Some("HEAD"),
            Err(_) => None,
        };
        let mut how = after.and_then(|commit| self.clone.builds_after(commit));
        // The build may have ended since the look for its program: then that is there now.
        if matches!(how, Some(logic::Builds::None | logic::Builds::Failed)) {
            match self.newest_ready()? {
                Ok(commit) => newest = Ok(commit),
                Err(Got::NotYet(_)) => {}
                Err(_) => how = None, // it's there now, but can't be had: the next time will tell
            }
        }
        match newest {
            Ok(commit) => {
                let is_last = is_last(&commit, &self.clone);
                Ok(New { commit, is_last, how })
            }
            Err(got) => Err(self.without_program(got, how)),
        }
    }

    /// Below why it isn't there.
    fn without_program(&mut self, got: Got, how: Option<logic::Builds>) -> Stop {
        let (why, then) = match got {
            Got::NotYet(why) => (why, view::no_program(how)),
            Got::Cant(why) => (why, view::NO_PROGRAM.to_owned()),
            Got::It => unreachable!("that one is no reason"),
        };
        if !why.is_empty() {
            self.said.note(why);
        }
        dies(then)
    }

    /// The tag that it's at then. `on_none`: whether it's on no branch now.
    fn goes_to_release(&mut self, on_none: bool) -> Result<String, Stop> {
        let path = self.clone.path;
        let tag = version::data::latest_release().map_err(|_| dies(view::CANT_ASK))?;
        let tag = tag.ok_or_else(|| dies(view::NO_RELEASE))?;
        if on_none {
            let is_kept = self.clone.is_kept_without(&tag);
            if !self.or_dies(is_kept, || view::cant_switch(path, &tag))? {
                return Err(dies(view::on_no_branch(path)));
            }
        }
        let got = self.clone.gets_tag(&tag);
        self.or_dies(got, || view::cant_switch(path, &tag))?;
        let got = self.gets_program_of(&format!("refs/tags/{tag}"))?;
        if got != Got::It {
            return Err(self.without_program(got, None));
        }
        let there = self.clone.goes_to_tag(&tag);
        self.moved_or_dies(there, || view::cant_switch(path, &tag))?;
        Ok(tag)
    }

    /// By the new version's own install.sh, as the links may have changed. What is already right isn't worth a line. With --main, as a
    /// first install would go to the latest release without. If it can't, as without its program, it has said why, and the clone is at the
    /// new version all the same.
    fn links_in(&mut self, follow: Follow) -> ask::Result<()> {
        let script = format!("{}/install.sh", self.clone.path);
        let words: &[&str] = if follow == Follow::Main { &["--main"] } else { &[] };
        let said = &mut *self.said;
        ask::heard(&script, words, |line| {
            if logic::is_news(&line) {
                said.adds(line);
            }
        })
    }
}

#[cfg(test)]
mod tests;
