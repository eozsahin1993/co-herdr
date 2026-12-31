//! `heel guard`: Claude Code's hook that holds a coordinator to its role. What it's for is at the top of bin/guard.sh, which runs it.

mod data;
mod logic;
mod view;

use crate::print;
use crate::system::{json, whole};
use crate::time::now;
use logic::{Call, Env, Found};
use std::process::exit;

/// Whatever breaks in here, the tool runs: so it never ends with status 2, by which Claude Code refuses it.
pub fn run() -> ! {
    if let Some(Some(no)) = whole(|| answer(&data::given(), &data::env(), &data::session())) {
        print(&no);
    }
    exit(0)
}

/// What Claude Code gets back for that, if anything is refused. Heel's folder is only looked for if something is: this runs before
/// each tool.
fn answer(given: &[u8], env: &Env, session: &str) -> Option<String> {
    let call = Call::read(&json(given)?);
    if call.is_message {
        if call.lifts_the_guard() {
            data::set_free(session, now().floor() + logic::FREE_FOR);
        }
        return None;
    }
    let found = logic::find(&call, env);
    if found == Found::Nothing {
        return None;
    }
    if let Some(until) = data::free_until(session) {
        if logic::is_free(&until, now()) {
            return None;
        }
        data::no_longer_free(session);
    }
    let reason = match found {
        Found::Change(what) => view::change(&what),
        Found::Merges(commits) if commits.iter().all(|commit| logic::is_new(data::yes_at(commit), now())) => return None,
        _ => view::merge(),
    };
    Some(logic::no(&reason).to_string())
}

#[cfg(test)]
mod tests;
