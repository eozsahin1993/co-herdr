//! `heel start-worker`, for the heel-kickoff skill's start-worker.sh. What the start of a lead has in common with that
//! is here too: see ../lead/.
//!
//! Open a worker: a session of its own in a new tab of the lead's worktree,
//! for a part of the topic that can run beside the lead's own work. Then brief it
//! with the heel-watch skill's tell-agent.sh, from worker-brief.md.
//!
//!     start-worker.sh <tab name> [--model <model>] [--effort <effort>]
//!
//! Run it as a topic's lead, from its own pane. The tab gets that name, such as
//! exporter, tests or research, and the worker is <lead>-<tab name>. It counts toward
//! the project's `Workers:` limit, and gets its permission mode and `Worker model:`,
//! unless --model or --effort say otherwise for this one.
//! It sends no notifications and can't ask the user anything: it asks its lead.
//! It can't start workers.
//!
//! Once this started a lead: coordinators from then still call it with <type>/<slug>, which no tab
//! name can be, so that goes on to start-lead.sh. From inside a topic it's refused.

pub mod data;
pub mod logic;
pub mod view;

use crate::agents::Agent;
use crate::ask::{forget, go_on_as, herdr, Failed};
use crate::settings::logic::catalog::Role;
use crate::{clone, print};
use data::Place;
use std::process::exit;

/// Why it ends here, as it's said, and with which status.
pub struct Stop(pub String, pub i32);

impl From<String> for Stop {
    fn from(why: String) -> Self {
        Stop(why, 1)
    }
}

impl From<Failed> for Stop {
    fn from(failed: Failed) -> Self {
        Stop(failed.to_string(), failed.status())
    }
}

pub type Done = Result<Vec<String>, Stop>;

pub fn worker(words: &[&str]) -> ! {
    end("start-worker", start_worker(words))
}

/// What it says goes to the coordinator or the lead that ran the script of that name.
pub fn end(script: &str, done: Done) -> ! {
    match done {
        Ok(lines) => {
            lines.iter().for_each(|line| print(line));
            exit(0)
        }
        Err(Stop(why, status)) => {
            // A usage has no name in front.
            eprintln!("{}{why}", if why.starts_with("usage: ") { String::new() } else { format!("{script}: ") });
            exit(status)
        }
    }
}

fn start_worker(words: &[&str]) -> Done {
    if words.is_empty() {
        return Err(Stop(view::WORKER_USAGE.to_owned(), 2));
    }
    let (place, agent) = here()?;
    let spaces = herdr::spaces()?;
    let space = herdr::space().unwrap_or_default();
    let in_topic = spaces.iter().any(|one| one.id.as_ref() == Some(&space) && one.is_topic(Some(&place.repo.common)));
    // Once this script started leads. Coordinators from then still call it with <type>/<slug>, which no tab can be called.
    if words[0].contains('/') && !in_topic {
        return Err(go_on_as(&clone().join("skills/heel-kickoff/start-lead.sh").to_string_lossy(), words).into());
    }
    let call = logic::worker(words).ok_or_else(|| Stop(view::WORKER_USAGE.to_owned(), 2))?;
    let why_not = [
        (!logic::is_tab_name(call.tab), view::NO_TAB_NAME),
        (logic::is_coordinators(call.tab), view::COORDINATORS_TAB),
        (!in_topic, view::NO_TOPIC),
    ];
    if let Some((_, why)) = why_not.into_iter().find(|(is_so, _)| *is_so) {
        return Err(why.to_owned().into());
    }
    let name = logic::worker_name(&place.folder, call.tab);
    let agents = herdr::agents()?;
    if agents.iter().any(|agent| agent.name.as_ref() == Some(&name)) {
        return Err(view::is_taken(&name).into());
    }
    let _place = place.takes_place(&name, &spaces)?.map_err(|(busy, max)| view::no_place(busy, max))?;
    let model = model(&place, agent, "start-worker", Role::Worker, call.given)?;
    let start = place.starts(agent, &name, Role::Worker, &model, &place.folder).map_err(|why| view::refused(&why))?;
    let (tab, pane) = herdr::new_workers_tab(&space, &place.folder, call.tab)?;
    if let Err(failed) = herdr::start(&name, agent.kind(), &pane, None, &start.args) {
        eprintln!("start-worker: {failed}");
        return Err(view::not_ready(agent.name(), &name, &pane).into());
    }
    let its = view::Worker { name: &name, tab: &tab, tab_name: call.tab, pane: &pane, mode: &start.mode };
    Ok(view::worker(&its, &view::model(Role::Worker, &model)))
}

/// Where this runs, and what agents run on there.
pub fn here() -> Result<(Place, &'static dyn Agent), Stop> {
    if !herdr::is_there() {
        return Err(view::NO_HERDR.to_owned().into());
    }
    if herdr::is_workers() {
        return Err(view::IS_A_WORKER.to_owned().into());
    }
    let place = Place::here()?;
    let agent = place.agent()?.map_err(|why| view::no_such_agent(&why, &place.repo.name))?;
    // This may run in a coordinator, whose environment isn't meant for whom it starts.
    forget(agent.not_for_others());
    Ok((place, agent))
}

/// What one is to run on. Nothing is made before that is known to be fine.
pub fn model(place: &Place, agent: &dyn Agent, script: &str, role: Role, given: logic::Given) -> Result<logic::Model, Stop> {
    let model = place.model(role, given)?.map_err(|word| view::no_word(role, &word))?;
    let note = data::check(agent, &model).map_err(|why| view::refused(&why))?;
    if !note.is_empty() {
        eprintln!("{script}: {note}");
    }
    Ok(model)
}

#[cfg(test)]
mod tests;
