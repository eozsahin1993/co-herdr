//! `heel start-lead`, for the heel-kickoff skill's start-lead.sh. What it has in common with the start of a worker is in ../start/.
//!
//! Start the lead of one topic: a new herdr worktree on branch <type>/<slug> from
//! the latest default branch, the project's setup run in it, and the lead
//! in its first tab, "lead", named <type>-<slug>, which then gets its brief.
//!
//!     start-lead.sh <type>/<slug> --brief <file> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>]
//!     start-lead.sh <type>/<slug> --again <pane> [--model <model>] [--effort <effort>]
//!
//! If the project's limit on leads and workers at once (Busy at once) is reached, or others wait for a place already,
//! it's queued instead, with all of that: see queue.sh. Once there's a place, start-lead.sh <type>/<slug> is enough.
//! Without --brief it can't be kept, and is sent afterwards, with the heel-watch skill's tell-agent.sh.
//!
//! Run it from inside the repo, from a herdr pane. Worktrees go to
//! ~/.herdr/worktrees/<repo>/<type>-<slug>. --setup runs in the new worktree
//! before the lead starts, and prints only if it fails, e.g. --setup 'npm ci' or
//! --setup 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt'.
//! --model and --effort are for this lead, e.g. opus and xhigh. Without one of them, it's
//! as the project's `Lead model:` says, or else the agent's default.
//! --again continues the conversation of a lead that has ended, in its worktree and its pane, for example on another
//! model. A restart of herdr brings it back that way then.

mod data;
mod logic;
mod view;

use crate::agents::Agent;
use crate::ask::{self, git, herdr, lock, prompt, Failed, Why};
use crate::order::in_order;
use crate::print;
use crate::queue::data::tidy;
use crate::settings::logic::catalog::Role;
use crate::shared::queue::Entry;
use crate::start::data::Place;
use crate::start::logic::Model;
use crate::start::view as both;
use crate::start::{end, here, model, Stop};
use crate::tell_agent::{self, logic::No};
use data::Wants;
use logic::{Call, Topic};
use view::Unsent;

type Done = Result<(), Stop>;
/// It says each thing as soon as it's so: one that is cut off later has said what there is by then.
type Say<'a> = &'a mut dyn FnMut(&str);

pub fn run(words: &[&str]) -> ! {
    end("start-lead", start_lead(words, &mut print).map(|()| vec![]))
}

/// What went wrong, for one that goes on all the same, or that has more to say of it.
fn warn(what: &str) {
    eprintln!("start-lead: {what}");
}

pub fn start_lead(words: &[&str], say: Say) -> Done {
    let call = logic::call(words).ok_or_else(|| Stop(view::USAGE.to_owned(), 2))?;
    let (place, agent) = here()?;
    let name = logic::name(call.branch, call.again.is_some()).map_err(|no| view::no_topic(&no))?;
    let path = place.repo.worktree(&name);
    let lead = Lead { call: &call, place: &place, agent, name: &name, path: &path };
    match call.again {
        Some(pane) => lead.goes_on(pane, say),
        None => lead.starts(say),
    }
}

/// The one that is to start.
struct Lead<'a> {
    call: &'a Call<'a>,
    place: &'a Place,
    agent: &'static dyn Agent,
    name: &'a str,
    /// Where its worktree is, or will be.
    path: &'a str,
}

/// What it's started with, and what is known of it by then.
struct Begun<'a> {
    topic: &'a Topic,
    model: &'a Model,
    /// It was queued before.
    was_queued: bool,
    /// The process that the queue has as the one that starts it, if it's in there: this one.
    me: Option<&'a str>,
    /// Its start was cut off after the lead ran.
    runs: bool,
    /// How its brief gets to it, if that goes wrong.
    unsent: &'a str,
}

impl Lead<'_> {
    /// One that has ended, with the conversation that it had.
    fn goes_on(&self, pane: &str, say: Say) -> Done {
        let Lead { name, path, agent, place, call } = *self;
        if is_named(name)? {
            return Err(both::is_taken(name).into());
        }
        if !data::is_folder(path) {
            return Err(view::no_worktree(path).into());
        }
        let talk = data::talk(name, path).ok_or_else(|| view::no_talk(name))?;
        let resumes = agent.resumes(&talk).ok_or_else(|| view::never_goes_on(agent.name()))?;
        // It would go on in whatever folder that pane is in.
        let folder = herdr::folder_of(pane);
        if !folder.as_deref().is_some_and(|folder| data::is_same(folder, path)) {
            return Err(view::is_elsewhere(pane, folder.as_deref(), path).into());
        }
        let model = model(place, agent, "start-lead", Role::Lead, call.given)?;
        // herdr types the command there: only behind a prompt that is surely empty.
        if !prompt::is_at_prompt(pane) {
            return Err(view::still_runs(pane).into());
        }
        let learned = prompt::learn(pane, path);
        if let prompt::Ended::Failed(failed) = &learned.ended {
            warn(&failed.to_string());
            if matches!(failed.why, Why::TooLong(_)) {
                warn(&view::opens_late(pane));
            }
        }
        if let Some(left) = &learned.left {
            eprintln!("{}", view::stays_open(left));
        }
        if !learned.empty.is_some_and(|empty| prompt::is_empty(pane, &empty)) {
            return Err(view::has_text(pane).into());
        }
        let mode = self.comes_up(pane, &model, resumes, "")?;
        let model = both::model(Role::Lead, &model);
        say(&view::goes_on(&view::Lead { name, pane, path, mode: &mode, model: &model }));
        Ok(())
    }

    /// Starts it in that pane, with these words before the others. In which permission mode.
    fn comes_up(&self, pane: &str, model: &Model, mut words: Vec<String>, unsent: &str) -> Result<String, Stop> {
        let start = self.place.starts(self.agent, self.name, Role::Lead, model, self.path);
        let start = start.map_err(|why| view::and(why, unsent))?;
        words.extend(start.args);
        herdr::start(self.name, self.agent.kind(), pane, None, &words).map_err(|failed| {
            warn(&failed.to_string());
            view::and(both::not_ready(self.agent.name(), self.name, pane), unsent)
        })?;
        Ok(start.mode)
    }

    fn starts(&self, say: Say) -> Done {
        let Lead { name, path, agent, place, call } = *self;
        let (branch, repo) = (call.branch, &place.repo);
        let brief = call.file.map(given_brief).transpose()?;
        let kept = data::queued(branch)?;
        let topic = Topic::of(call, brief, kept.as_ref());
        // It's given to the lead in a command. One in the queue can be from before this was asked.
        let most = ask::longest_word();
        if topic.brief.len() > most {
            return Err(view::long_brief(branch, topic.brief.len(), most).into());
        }
        if kept.as_ref().is_some_and(is_starting) {
            return Err(view::is_starting(branch).into());
        }
        let was_queued = kept.is_some();
        let unsent = Unsent { branch, name, file: call.file, is_queued: was_queued && !topic.brief.is_empty() };
        let (by_hand, unsent) = (unsent.by_hand(), unsent.how());

        // A start that was cut off leaves the worktree, or also the lead: then this goes on from there.
        let runs = is_named(name)?;
        if runs {
            if !was_queued {
                return Err(view::and(both::is_taken(name), &by_hand).into());
            }
            if !self.goes_on_with_it(&unsent)? {
                say(&view::and(view::has_its_brief(name, branch), &by_hand));
                return Ok(());
            }
        } else if data::is_there(path) && !repo.has_worktree(name) {
            return Err(view::is_anothers(path, &repo.name, branch, was_queued).into());
        }
        if !was_queued && data::is_there(path) {
            return Err(view::is_there(path).into());
        }
        let model = model(place, agent, "start-lead", Role::Lead, topic.given())?;

        // Without a limit, nothing is ever queued. One that was, before it was lifted, is taken off all the same.
        let max = repo.limit()?;
        let me = (max.is_some() || was_queued).then(lock::me);
        let me = me.as_deref();
        if let Some(me) = me {
            let wants = Wants { branch, path, topic: &topic, max, was_queued, here: &place.folder, me };
            let its = data::take_place(repo, &wants).map_err(|failed| {
                warn(&failed.to_string());
                view::cant_queue(branch)
            })?;
            match its {
                data::Place::Taken => {}
                data::Place::Starting => return Err(view::is_starting(branch).into()),
                data::Place::IsThere => return Err(view::is_there(path).into()),
                data::Place::HasBranch(why) => return Err(view::has_branch(&why, branch).into()),
                data::Place::Queued(why) if topic.brief.is_empty() => {
                    return Err(view::is_queued_without(&why, branch).into());
                }
                data::Place::Queued(why) => {
                    say(&view::is_queued(&why, branch));
                    return Ok(());
                }
            }
        }
        // It stays queued until its lead has the brief, however this ends: also if this is killed, as then its process is gone. One that
        // was refused right here, not.
        let mut has_brief = false;
        let begun = Begun { topic: &topic, model: &model, was_queued, me, runs, unsent: &unsent };
        let done = self.begins(&begun, &mut has_brief, say);
        if let Some(me) = me.filter(|_| has_brief || done.is_ok() || !was_queued) {
            data::leave_queue(branch, me).unwrap_or_else(|failed| warn(&failed.to_string()));
        }
        done
    }

    /// Whether its start goes on, which was cut off after the lead ran. False if it has its brief already.
    fn goes_on_with_it(&self, unsent: &str) -> Result<bool, Stop> {
        let Lead { name, place, .. } = *self;
        let (branch, repo) = (self.call.branch, &place.repo);
        let state = || Ok::<_, Failed>(repo.agents()?.into_iter().find(|agent| agent.name.as_deref() == Some(name)));
        if state()?.is_none() {
            return Err(view::is_taken_elsewhere(name, branch).into());
        }
        // That start can have sent the brief a moment ago.
        herdr::until_busy(name, &data::patience("WAIT_SENT_MS", "5000"));
        tidy(repo).map_err(|failed| {
            warn(&failed.to_string());
            view::cant_tidy(name)
        })?;
        if data::queued(self.call.branch)?.is_none() {
            return Ok(false);
        }
        match state()? {
            Some(lead) if lead.is_blocked() => Err(view::and(view::is_blocked(name), unsent).into()),
            Some(lead) if lead.is_working() => Err(view::works(name, branch, unsent).into()),
            _ => Ok(true),
        }
    }

    /// Its worktree, the setup in it, the lead, and its brief.
    fn begins(&self, begun: &Begun, has_brief: &mut bool, say: Say) -> Done {
        let Lead { name, path, .. } = *self;
        let Begun { topic, model, was_queued, me, runs, unsent } = *begun;
        let repo = &self.place.repo;
        let base = self.opens(topic, runs)?;
        if !topic.setup.is_empty() && !runs {
            data::set_up(repo, name, path, &topic.setup).map_err(|(log, last)| {
                if !last.is_empty() {
                    eprintln!("{last}");
                }
                view::no_setup(path, &log.to_string_lossy(), self.call.branch, !topic.brief.is_empty(), was_queued)
            })?;
        }
        if runs {
            say(&view::runs_already(name));
        } else {
            let mode = self.comes_up(&base.pane, model, vec![], unsent)?;
            let model = both::model(Role::Lead, model);
            let its = view::Lead { name, pane: &base.pane, path, mode: &mode, model: &model };
            say(&view::started(&its, self.call.branch, &base.branch));
        }
        if topic.brief.is_empty() {
            return Ok(());
        }
        // One that was typed and isn't read at once counts as sent: listen.sh says so if it never is.
        if let Err(no @ (No::Gone | No::Failed(_))) = tell_agent::tells(name, &topic.brief) {
            warn(&tell_agent::view::why_not(name, &no));
            return Err(view::and(view::didnt_take_it(name), unsent).into());
        }
        // Noted at once, as this can be killed while it waits. Between the two, the lead's own record tells: see was_told of its agent.
        *has_brief = true;
        if let Some(me) = me {
            data::note_sent(self.call.branch, me).unwrap_or_else(|failed| warn(&failed.to_string()));
        }
        // Until it's at work: only then does it count as busy for the next start.
        herdr::until_busy(name, &data::patience("WAIT_START_MS", "30000"));
        say(view::HAS_BRIEF);
        Ok(())
    }

    /// Has its worktree open in herdr, a new one or the one that is there, with the latest of what it begins at.
    fn opens(&self, topic: &Topic, runs: bool) -> Result<Base, Stop> {
        let Lead { name, path, .. } = *self;
        let (branch, repo) = (self.call.branch, &self.place.repo);
        let checkout = repo.checkout();
        let space = match herdr::main_space(checkout)? {
            Some(space) => space,
            None => herdr::new_space(checkout, &repo.name).map_err(|failed| {
                warn(&failed.to_string());
                view::no_main_space(&repo.name)
            })?,
        };
        git::fetch()?;
        let base = if topic.base.is_empty() { git::default_branch() } else { topic.base.clone() };
        let new = if !data::is_there(path) {
            herdr::new_worktree(&space, branch, &base, path, name)?
        } else if runs {
            return Ok(Base { branch: base, pane: String::new() });
        } else if let Some(open) = herdr::spaces()?.into_iter().find(|space| space.path.as_deref() == Some(path)) {
            let pane = herdr::first_pane(&open.id.unwrap_or_default())?.ok_or_else(|| view::no_pane(branch))?;
            return Ok(Base { branch: base, pane });
        } else {
            herdr::open_worktree(checkout, branch, name)?
        };
        // After general and the coordinator in herdr's sidebar.
        new.space.iter().for_each(|space| in_order(space));
        // The lead's tab, beside those it opens for workers and terminals.
        if !new.tab.is_some_and(|tab| herdr::rename_tab(&tab, "lead").is_ok()) {
            warn(view::NO_TAB_NAME);
        }
        Ok(Base { branch: base, pane: new.pane })
    }
}

/// What it begins at, and the pane that it's for.
struct Base {
    branch: String,
    pane: String,
}

/// Whether herdr has an agent of that name, in whatever project.
fn is_named(name: &str) -> Result<bool, Failed> {
    Ok(herdr::agents()?.iter().any(|agent| agent.name.as_deref() == Some(name)))
}

/// Whether another process does that right now.
fn is_starting(entry: &Entry) -> bool {
    entry.by.as_deref().is_some_and(lock::runs)
}

fn given_brief(file: &str) -> Result<String, Stop> {
    let brief = data::brief(file).map_err(|error| {
        eprintln!("{file}: {error}");
        view::no_brief(file)
    })?;
    if brief.trim().is_empty() {
        return Err(view::empty_brief(file).into());
    }
    Ok(brief)
}

#[cfg(test)]
mod tests;
