//! `heel uninstall`: takes away what install.sh and get.sh put in place for Heel itself, after a yes. Never the user's: their settings,
//! rules and lists stay, and so do their projects with all branches and worktrees, a clone of Heel that isn't surely as get.sh made it,
//! and the tools, which other things may use.
//!
//! The program is in that clone. It goes on from memory once its file is gone.

mod data;
pub mod logic;
mod view;

use crate::ask::{self, herdr, lock};
use crate::herdr_config;
use crate::installed::{self, Places};
use crate::resume::Said;
use crate::start::Stop;
use crate::system::{all_kept, Calm, Stops};
use crate::text::quoted;
use data::Left;
use std::path::{Path, PathBuf};
use std::process::exit;
use view::Itself;

pub fn run(clone: &str, words: &[&str]) -> ! {
    let ended = installed::places()
        .map_err(|why| Stop(why, 1))
        .and_then(|to| uninstall(Path::new(clone), &to, words, &mut Said::new(true)));
    match ended {
        Ok(()) => exit(0),
        Err(Stop(why, status)) => {
            if !why.is_empty() {
                crate::warn(&why);
            }
            exit(status)
        }
    }
}

fn uninstall(clone: &Path, to: &Places, words: &[&str], said: &mut Said) -> Result<(), Stop> {
    let is_agreed = logic::call(words).map_err(|word| Stop(view::wrong(word), 2))?;
    let command = |clone: &Path| quoted(&clone.join("bin/heel").to_string_lossy()) + " uninstall";
    if let Some(other) = data::other(to, clone) {
        return Err(Stop(view::is_another(&to.short(clone), &to.short(&other), &command(&other)), 1));
    }
    let is_idle = || -> Result<(), Stop> {
        let agents = data::agents().map_err(|failed| Stop(view::cant_ask(&failed), 1))?;
        let running = logic::still_run(&agents);
        if running.is_empty() {
            Ok(())
        } else {
            Err(Stop(view::still_run(&running), 1))
        }
    };
    is_idle()?;
    let place = data::place(to);
    let mut github = data::at_github(clone, &place);
    let mut stays = data::whose(clone, &place, github.as_deref()).err();
    if stays.is_none() {
        installed::may_use(&place).map_err(|why| Stop(why, 1))?;
    }
    let config = herdr_config::ours();
    let plugin = data::has_plugin(config.plugin());
    let there = view::There {
        plugin: matches!(plugin, Ok(true)),
        key: config.has_key,
        look: config.has_look,
        command: data::links(to, clone).contains(&data::command(to)),
    };
    let named = to.short(clone);

    said.adds(view::takes_away(&there, &named, stays.as_ref()));
    if !is_agreed {
        if !ask::can_be_answered() {
            return Err(Stop(view::NOBODY.to_owned(), 1));
        }
        if !ask::user(view::QUESTION).is_some_and(|answer| logic::is_yes(&answer)) {
            said.adds(view::NOTHING.to_owned());
            return Err(Stop(String::new(), 1));
        }
        // The question may have been there for long.
        is_idle()?;
        if stays.is_none() {
            github = data::at_github(clone, &place);
        }
    }
    let _alone = lock::clone_alone(clone).ok_or_else(|| Stop(view::is_taken(&named), 1))?;
    said.adds(String::new());
    let stops = Stops::with(&view::stopped(&command(clone)));

    // herdr first: its key and its bar would go on calling what is gone.
    let mut in_herdr = Vec::new();
    let mut is_out = config.hidden.is_none();
    // As it was when Heel first changed it. Without that and the look, what is as in the look is the user's own.
    let before = all_kept(Path::new(&config.path)).ok().and_then(|copies| copies.into_iter().next());
    if let Err(why) = if there.key { config.removes_key() } else { Ok(()) } {
        is_out = false;
        said.adds(view::key_stays(&why));
        in_herdr.push(view::KEY.to_owned());
    }
    if there.look {
        if let Err(why) = config.removes_look() {
            is_out = false;
            said.note(why);
        }
    }
    // It only goes as a whole, and the user may have taken a part of it out.
    let look = herdr_config::look(before.as_deref().unwrap_or(Path::new("")));
    if (there.look || before.is_some()) && !look.lines.is_empty() {
        is_out = false;
        said.adds(view::look_stays(&to.short(Path::new(&config.path)), &look.lines, look.has_bar));
        in_herdr.push(view::LOOK.to_owned());
    }
    herdr::reload_config();
    match plugin {
        Ok(false) => {}
        Ok(true) => {
            if let Err(failed) = herdr::removes_plugin(config.plugin()) {
                said.words_of(&failed);
                in_herdr.push(view::plugin_stays(config.plugin()));
            }
        }
        Err(failed) => {
            said.adds(view::cant_ask_for_plugin(&failed));
            in_herdr.push(view::plugin_may_stay(config.plugin()));
        }
    }
    // Once more, as late as it can be: what came into the clone since then is the user's too.
    stays = stays.or_else(|| data::whose(clone, &place, github.as_deref()).err());

    // From here on it's quick, and stopped halfway there may be no command heel any more to go on with it.
    let _calm = Calm::new();
    drop(stops);
    let hidden = data::hidden(to);
    hidden.iter().for_each(|(folder, error)| said.note(view::cant_look_into(&to.short(folder), error)));
    config.hidden.iter().for_each(|why| said.note(view::cant_look_at_config(&to.short(Path::new(&config.path)), why)));
    let mut is_whole = hidden.is_empty() && config.hidden.is_none();
    for link in data::links(to, clone) {
        if let Err(error) = data::removes(&link) {
            is_whole = false;
            said.note(view::cant_remove(&to.short(&link), &error));
        }
    }
    let itself = match &stays {
        Some(theirs) => Itself::Stays(theirs, command(clone)),
        None if !is_whole => Itself::Waits,
        None => match data::removes_clone(&place) {
            Ok(()) => Itself::Gone,
            Err(left) => {
                is_whole = false;
                let (itself, error) = match left {
                    Left::Whole(error) => (Itself::Waits, error),
                    Left::Rest(folder, error) => (Itself::Rest(to.short(&folder)), error),
                };
                said.note(view::cant_remove(&named, &error));
                itself
            }
        },
    };
    let herdrs = to.short(Path::new(&config.path));
    let copies = all_kept(Path::new(&config.path)).unwrap_or_else(|error| {
        said.note(view::cant_look_for_copies(&herdrs, &error));
        vec![]
    });
    let finishes = (!is_whole).then(|| command(clone));
    let short = |files: Vec<PathBuf>| -> Vec<String> { files.iter().map(|file| to.short(file)).collect() };
    let (kept, lost) = (short(data::kept(to)), short(data::lost(to)));
    let (settings, state) = (to.short(&to.data), data::state(to).map(|folder| to.short(&folder)));
    let left = view::Left {
        settings: &settings,
        state: state.as_ref(),
        clone: &named,
        itself: &itself,
        in_herdr: &in_herdr,
        without_welcome: config.skips_welcome().then_some(&herdrs),
        copies: &short(copies),
        is_out,
        kept: &kept,
        lost: &lost,
    };
    said.adds(view::done(&left, finishes.as_deref()));
    is_whole.then_some(()).ok_or(Stop(String::new(), 1))
}

#[cfg(test)]
mod tests;
