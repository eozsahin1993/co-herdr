//! `heel wait-agent`, for the heel-watch skill's wait-agent.sh.
//!
//! Wait, with herdr's own event-based wait and no polling, until an agent has finished
//! its turn: blocked on a question, or done/idle with no background job of its
//! own still running. Then say what it handed over. With --commit, also say whether it has made a
//! new commit and left a clean tree, for one whose job ends in a commit.
//!
//!     wait-agent.sh <agent> [--commit] [--next]
//!     wait-agent.sh <agent> --now
//!
//! --next is for one that waits on an answer: it first waits, however long,
//! for it to go on, whoever answers it. Without it, one still blocked
//! returns "blocked" again at once.
//! With the hook below, one that has gone on already, and whose end nobody was told, returns too.
//! --now doesn't wait: what it handed over or said last.
//!
//! The first line it prints is "<agent> <word>", and what the agent said is below it. The words:
//!     blocked                  it waits on an answer or an approval
//!     ready, answered, stuck   a lead handed over: see handover.sh
//!     settled                  its turn is over without that; with --commit it can be "done", and the new commits
//!     failed, stopped          its turn ended by an error, such as a usage limit, or by Esc in its pane
//!     cut off                  it was started again in the middle of its work. The line says if it goes on by itself
//!     died                     its process is gone in the middle of its work: in a turn, or as it waited for a job of
//!                              its own. herdr counts that as done
//!     gone                     it isn't there any more, or not by that name. What it had come to is below it
//! A handover counts for the turn that it ended, and for the commit that the branch is at. After any later turn or
//! commit it's one of the other words, with a line that says what it had handed over.
//!
//! How its turn ended comes from what hook.sh writes down. One that was started without that
//! hook is read by its screen: then it's blocked, settled, done or gone, and nothing about what it said.
//!
//! With a lead whose turn is over, it also prints the settings in force, for its coordinator, who may
//! have forgotten them in a long chat. And below that what else can go on or start now: see waiting.sh. That also
//! after gone and died, as its place is free.
//!
//! Run it in the background and act when it returns. The agent is a lead or a lead's worker.

mod data;
pub mod logic;
pub mod view;

use crate::ask::pause;
use crate::time::now;
use crate::{print, settings, waiting};
use data::{moment, Called, Its};
use logic::{Call, Stands};
use std::process::exit;
use std::time::{Duration, Instant};
use view::Told;

pub fn run(words: &[&str]) -> ! {
    let Some(call) = logic::call(words) else {
        eprintln!("{}", view::USAGE);
        exit(2)
    };
    exit(if waits(call, &mut print).is_ok() { 0 } else { 1 })
}

/// It's gone, or dead, or herdr says nothing about it any more: all is said then.
#[derive(Debug, PartialEq)]
struct Lost;

type Goes<T> = Result<T, Lost>;

fn waits(call: Call, say: &mut dyn FnMut(&str)) -> Goes<()> {
    let mut wait = Wait { call, its: Its::new(call.agent), hooks: false, back: 0, say };
    while !wait.its.is_found() {
        wait.gone()?;
    }
    wait.back = 0;
    wait.hooks = wait.its.has_hooks();
    if !wait.hooks && wait.its.had_hooks() && wait.its.seen().is_unfinished() {
        if wait.lost_hooks() {
            wait.dead(&["working", "blocked"])?;
        } else {
            wait.hooks = true;
        }
    }
    if call.now {
        wait.tells_now()
    } else {
        wait.ends()
    }
}

struct Wait<'a> {
    call: Call<'a>,
    its: Its,
    /// Whether hooks write down its turns. Else it's read by its screen.
    hooks: bool,
    /// How often herdr had it after all, since it last answered something about it.
    back: u32,
    say: &'a mut dyn FnMut(&str),
}

impl Wait<'_> {
    fn says(&mut self, lines: &[String]) {
        lines.iter().for_each(|line| (self.say)(line));
    }

    fn told(&self) -> Told<'_> {
        let file = self.its.file.as_ref().map(|file| file.to_string_lossy().into_owned()).unwrap_or_default();
        Told { name: self.call.agent, file, seen: self.its.seen(), now: now() }
    }

    /// That, and whether the user wrote to it.
    fn says_and_who_wrote(&mut self, line: String) {
        let lines = [vec![line], self.told().wrote()].concat();
        self.says(&lines);
    }

    /// What it handed over or said, with that along with it. That end of a turn is then told, for --next.
    fn tells(&mut self, more: &str, commits: &[String]) {
        let told = self.told();
        let (ended, lines) = (told.seen.ended(), view::with(told.name, told.all(), more, commits));
        self.says(&lines);
        if let Some(ended) = ended.filter(|_| self.hooks) {
            self.its.is_told(ended);
        }
    }

    // --- When it's gone ---

    /// To be called when herdr doesn't seem to have it. Returns if it does after all, to look again. Else it says what became of the
    /// agent. Only an answer of herdr counts, and nobody is gone or dead whose process lives.
    fn gone(&mut self) -> Goes<()> {
        let name = self.call.agent;
        for tries in 0.. {
            match self.its.listed() {
                Ok(Ok(())) => {
                    // Not without end, if herdr has it and still can't do what it's asked.
                    self.back += 1;
                    if self.back > 60 {
                        return self.lost(view::no_answer_about(name));
                    }
                    pause(moment());
                    return Ok(());
                }
                Ok(Err(called)) => {
                    let by_name = matches!(called, Some(Called::Name(_)));
                    if !self.its.has_hooks() && !by_name && !(called.is_some() && self.its.goes_on()) {
                        break;
                    }
                    // Right after a start, herdr may not know it yet, or not its name.
                    if by_name || tries >= 10 {
                        let called = called.map(|(Called::Name(called) | Called::Pane(called))| called);
                        return self.lost(view::renamed(name, called.as_deref()));
                    }
                }
                Err(_) if tries >= 10 => return self.lost(view::no_answer(name)),
                Err(_) => {}
            }
            pause(moment());
        }
        let seen = self.its.seen();
        if seen.is_unfinished() {
            return self.lost(view::died(name, &self.its.tree));
        }
        if let Some(since) = seen.since() {
            (self.say)(&view::gone_since(name, &since));
            let all = self.told().all();
            self.says(&all);
        } else if self.its.file.is_some() || self.its.pane.is_some() {
            self.says_and_who_wrote(view::gone(name));
        } else {
            eprintln!("{}", view::none(name));
        }
        self.leaves_a_place()
    }

    fn lost<T>(&mut self, why: String) -> Goes<T> {
        self.says_and_who_wrote(why);
        self.leaves_a_place()
    }

    fn leaves_a_place<T>(&mut self) -> Goes<T> {
        if self.its.is_a_coordinators() {
            if !self.its.tree.is_empty() {
                self.says_settings();
            }
            self.says_what_can_go_on();
        }
        Err(Lost)
    }

    fn says_settings(&mut self) {
        (self.say)(settings::line().as_deref().unwrap_or(view::NO_SETTINGS));
    }

    fn says_what_can_go_on(&mut self) {
        if waiting::waiting(false, self.say).is_err() {
            (self.say)(view::NOT_KNOWN);
        }
    }

    /// Says that it died. Not if its process ended with nothing left to do, nor if it was started again without the hook: that was told
    /// once before, as nothing writes down what one like that does, or herdr has it in one of these states.
    fn dead(&mut self, states: &[&str]) -> Goes<()> {
        if !self.its.seen().is_unfinished() {
            return Ok(());
        }
        let state = self.state()?;
        if self.its.seen().has_died() {
            if self.its.goes_on() {
                return Ok(());
            }
        } else {
            self.its.died();
        }
        if states.contains(&state.as_str()) {
            return Ok(());
        }
        self.lost(view::died_there(self.call.agent, &self.its.tree))
    }

    /// Whether the process that its hook knew is gone, for good. herdr takes a moment to see that, and calls it done until then, and one
    /// that is started again takes a moment to say so.
    fn lost_hooks(&self) -> bool {
        !self.its.has_hooks() && {
            pause(moment());
            !self.its.has_hooks()
        }
    }

    // --- The wait ---

    /// Its state, once herdr has answered.
    fn state(&mut self) -> Goes<String> {
        loop {
            match self.its.state() {
                Some(state) => return Ok(state),
                None => self.gone()?,
            }
        }
    }

    /// Whether nobody knows what is so, as its hook couldn't write that down.
    fn is_unsure(&self) -> bool {
        self.hooks && self.its.seen().stands() == Stands::Unknown
    }

    /// Waits until it's in one of these states. With hooks also until another turn has begun or ended: herdr can miss a short one.
    fn until(&mut self, states: &[&str]) -> Goes<()> {
        let was = self.its.seen().turn();
        while self.hooks {
            let began = Instant::now();
            if self.its.comes_soon_to(states) || states.contains(&self.state()?.as_str()) {
                return Ok(());
            }
            // If it can't be waited for at all, this looks once a second.
            if began.elapsed() >= Duration::from_secs(1) {
                self.back = 0;
            } else {
                pause(moment());
            }
            // Its process can be gone, and something else in its pane.
            if self.lost_hooks() {
                self.dead(&[])?;
                self.hooks = false;
            } else if self.its.seen().turn() != was {
                return Ok(());
            }
        }
        while !self.its.comes_to(states) {
            self.gone()?;
        }
        Ok(())
    }

    /// Whether it's for the next turn that this waits first. Not for one that has gone on before this began, or may have: its next turn may
    /// never come. But for one that is blocked in any case, also after its turn, by a subagent of its own: this was called because that
    /// was told.
    fn waits_for_the_next(&self, is_blocked: bool) -> bool {
        is_blocked || !self.is_unsure() && !(self.hooks && self.its.seen().has_news())
    }

    fn ends(mut self) -> Goes<()> {
        let (name, earlier) = (self.call.agent, self.its.seen().handed_over());
        if self.call.next {
            let is_blocked = self.state()? == "blocked";
            if self.waits_for_the_next(is_blocked) {
                // One that is blocked goes on by working, or by ending its turn there.
                self.until(if is_blocked { &["working", "idle", "done"] } else { &["working", "blocked"] })?;
            }
        }
        // A prompt just sent may not have started a turn yet: wait for it to. The same goes for a question just closed, with its answer
        // still to be sent (answer.sh).
        self.its.may_begin();
        let mut looks = 0;
        let stands = loop {
            if !self.its.comes_to(&[]) {
                self.gone()?;
                continue;
            }
            let state = self.state()?;
            self.back = 0;
            if state == "blocked" {
                self.says_and_who_wrote(view::blocked(name));
                return Ok(());
            }
            let mut stands = if self.hooks { self.its.seen().stands() } else { Stands::Over };
            // herdr says it's over, and the hook doesn't. Either it was killed, which herdr finds out in a moment, or the hook is late.
            if stands == Stands::Runs && self.lost_hooks() {
                self.dead(&[])?;
                self.hooks = false;
                continue;
            }
            if stands == Stands::Runs || self.hooks && self.its.seen().has_unread() {
                looks += 1;
                if looks <= data::hook_looks() {
                    pause(data::HOOK_PAUSE);
                    continue;
                }
            }
            if (!self.hooks || stands == Stands::Unknown) && self.its.shows_job() {
                stands = Stands::Waits;
            }
            if stands != Stands::Waits {
                break stands;
            }
            // Idle, but a background job of its own still runs. It takes a new turn when the job ends: wait for that turn to start, then
            // for it to end.
            self.until(&["working", "blocked"])?;
            looks = 0;
        };
        let commits = if self.call.commit { self.its.commits() } else { vec![] };
        // Without a commit its turn is over all the same: it may have ended with a question, and this wait is the only signal.
        let without = if self.call.commit && commits.is_empty() { view::WITHOUT } else { "" };
        if self.hooks && stands == Stands::Unknown {
            self.says_and_who_wrote(view::nobody_knows(name, without));
        } else if self.hooks && stands == Stands::Runs {
            self.says_and_who_wrote(view::hook_is_late(name, without));
        } else if self.hooks || self.its.seen().handed_over() != earlier {
            self.tells(without, &commits);
        } else if commits.is_empty() {
            self.says_and_who_wrote(view::settled(name, without));
        } else {
            let lines = [view::done(name, &commits), self.told().wrote()].concat();
            self.says(&lines);
        }
        if self.its.is_a_coordinators() {
            self.says_settings();
            self.says_what_can_go_on();
        }
        Ok(())
    }

    /// With --now.
    fn tells_now(mut self) -> Goes<()> {
        let name = self.call.agent;
        if self.state()? == "blocked" {
            self.says_and_who_wrote(view::blocked(name));
            return Ok(());
        }
        let stands = self.its.seen().stands();
        if !self.hooks || stands == Stands::Unknown {
            (self.say)(&if self.hooks { view::hook_failed(name) } else { view::no_hook(name) });
            let screen = self.its.screen();
            let lines = match &screen {
                None => vec![view::NO_SCREEN.to_owned()],
                Some(screen) if screen.is_empty() => vec![],
                Some(screen) => view::theirs(screen.strip_suffix('\n').unwrap_or(screen)),
            };
            self.says(&lines);
            // That can be long out of date.
            if let Some(since) = self.its.seen().since() {
                (self.say)(&view::was_so(&since));
                self.tells("", &[]);
            } else {
                let wrote = self.told().wrote();
                self.says(&wrote);
            }
        } else if stands == Stands::Runs {
            self.says_and_who_wrote(view::runs(name));
        } else {
            self.tells("", &[]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
