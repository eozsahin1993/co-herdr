//! What is asked for it: herdr for the leads, git for their branches, GitHub for their pull requests, and their notes.

use super::logic::{needs_screen, Lead, Seen};
use crate::agents;
use crate::ask::{git, github, herdr, turns, Result};
use crate::shared::agent::Agent;
use crate::shared::topic::Topic;
use crate::shared::turn::talks;
use crate::time::now;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub fn look() -> Result<Seen> {
    let common = git::common()?;
    let here = git::run(&["rev-parse", "--show-toplevel"])?;
    let herd = herdr::herd()?;
    let branches = git::Branches::ask();
    let repo = String::from_utf8_lossy(&common);
    let topics = herd.topics(Some(&repo), |path| branches.of(path));
    let topics = topics.iter().filter(|topic| topic.path != here.trim_end_matches('\n'));
    let leads = topics.flat_map(|topic| watched(topic, &herd.agents).into_iter().map(|agent| lead(topic, agent)));
    let leads = leads.collect();
    let all = git::run(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"]).unwrap_or_default();
    let there: HashSet<&str> = all.lines().collect();
    let kept = branches.marked(&["coordhold", "coordreview"]).into_iter();
    let kept = kept.filter(|name| there.contains(name) || git::has(name)).map(|name| branches.named(name)).collect();
    let talks = talks(&turns::all(Path::new(OsStr::from_bytes(&common)), &there), now());
    let talks = talks.into_iter().map(|talk| {
        let its = talk.branches.iter().map(|name| branches.named(name)).collect();
        (talk, its)
    });
    Ok(Seen { leads, kept, talks: talks.collect() })
}

/// Its lead alone, as the workers are its own to watch, or without a live lead all that are there.
pub fn watched<'a>(topic: &Topic, agents: &'a [Agent]) -> Vec<&'a Agent> {
    let there: Vec<&Agent> = agents.iter().filter(|agent| agent.space == topic.space.id).collect();
    let lead: Vec<&Agent> = there.iter().copied().filter(|agent| agent.name.as_deref() == Some(topic.lead_name())).collect();
    if lead.is_empty() {
        there
    } else {
        lead
    }
}

fn lead(topic: &Topic, agent: &Agent) -> Lead {
    let name = agent.name.clone().unwrap_or("-".to_owned());
    let status = agent.status.clone().unwrap_or_default();
    let notes = turns::notes(&turns::file(&name, topic.path));
    let hooks = notes.record().is_some_and(turns::has_hooks);
    // A pane that can't be read shows nothing.
    let screen = || agent.pane.as_deref().and_then(|pane| herdr::screen(pane).ok());
    let needs_screen = needs_screen(&status, hooks);
    let kind = agents::seen(agent.kind.as_deref());
    let job = needs_screen && screen().is_some_and(|screen| kind.shows_job(&screen));
    let unknown = agent.kind.clone().filter(|kind| needs_screen && !kind.is_empty() && agents::of(kind).is_err());
    let branch = topic.branch.clone();
    let open = |branch: &str| github::pulls(&["--state", "open", "--head", branch, "--json", "number"]).ok()?.first()?.number;
    let pull = Some(branch.name.as_str()).filter(|name| !name.is_empty()).and_then(open);
    Lead { name, status, branch, notes, hooks, job, unknown, pull }
}
