//! What it says, to the coordinator or the lead that starts one.

use super::logic::Model;
use crate::settings::logic::catalog::Role;

pub const WORKER_USAGE: &str = "usage: start-worker.sh <tab name> [--model <model>] [--effort <effort>]";
pub const NO_HERDR: &str = "run this from inside a herdr pane";
pub const IS_A_WORKER: &str = "you are a worker, and only a lead starts workers: say in your report what else is needed";
pub const NO_TAB_NAME: &str = "a tab name is one short word, such as tests or review: at most 15 of a-z, 0-9 and -";
pub const COORDINATORS_TAB: &str = "a name ending in -coord is a coordinator's: pick another tab name";
pub const NO_TOPIC: &str = "only the lead of a topic starts workers, in its own worktree";

pub fn no_such_agent(why: &str, repo: &str) -> String {
    format!("{why}. Nothing was started: change Agent in the settings of {repo} with heel-settings, or remove it")
}

pub fn is_taken(name: &str) -> String {
    format!("a live herdr agent is already named {name}")
}

pub fn all_are_busy(busy: usize, max: usize) -> String {
    format!("{busy} leads and workers are already busy, and the project allows {max} at once (Busy at once: {max})")
}

pub fn no_place(busy: usize, max: usize) -> String {
    let all = all_are_busy(busy, max);
    format!("{all}. Start this one when one finishes, or raise it with heel-settings")
}

pub fn no_word(role: Role, word: &str) -> String {
    let role = role.name();
    format!("a {role} model and effort are one word each, such as opus and xhigh, not: {word}. Nothing was started")
}

pub fn refused(why: &str) -> String {
    format!("{why}. Nothing was started")
}

pub fn model(role: Role, its: &Model) -> String {
    let mut text = if its.model.is_empty() { "default" } else { &its.model }.to_owned();
    if its.is_open {
        text += &format!(" ({} model is auto, and no --model was given)", role.name());
    }
    if !its.effort.is_empty() {
        text += &format!(", effort {}", its.effort);
    }
    text
}

pub fn not_ready(agent: &str, name: &str, pane: &str) -> String {
    format!("{agent} didn't come up ready in pane {pane} (a trust prompt?); check it with: herdr agent read {name}")
}

pub struct Worker<'a> {
    pub name: &'a str,
    pub tab: &'a str,
    pub tab_name: &'a str,
    pub pane: &'a str,
    pub mode: &'a str,
}

pub fn worker(its: &Worker, model: &str) -> Vec<String> {
    let Worker { name, tab, tab_name, pane, mode } = its;
    vec![
        format!("worker {name}: tab {tab} ({tab_name}), pane {pane}, permissions {mode}, model {model}"),
        format!("when its work is in: herdr tab close {tab}"),
    ]
}
