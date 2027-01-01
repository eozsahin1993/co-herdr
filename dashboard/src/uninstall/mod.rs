//! `heel uninstall`: takes away what install.sh and get.sh put in place for Heel itself, after a yes. Never the user's: their settings,
//! rules and lists stay, and so do their projects with all branches and worktrees, a clone of Heel that isn't surely as get.sh made it,
//! and the tools, which other things may use.
//!
//! The program is in that clone. It goes on from memory once its file is gone.

mod data;
mod logic;
mod view;

use crate::ask::{self, herdr};
use crate::herdr_config;
use crate::installed::{self, Places};
use crate::resume::Said;
use crate::start::Stop;
use crate::system::Calm;
use crate::text::quoted;
use data::Left;
use std::path::Path;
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
    let mut stays = data::whose(clone, &place).err();
    if stays.is_none() {
        installed::may_use(&place).map_err(|why| Stop(why, 1))?;
    }
    let config = herdr_config::ours();
    let there = view::There { plugin: herdr::has_plugin(config.plugin()), key: config.has_key, look: config.has_look };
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
        stays = stays.or_else(|| data::whose(clone, &place).err());
    }
    said.adds(String::new());

    // herdr first: its key and its bar would go on calling what is gone.
    if let Err(why) = if there.key { config.removes_key() } else { Ok(()) } {
        said.adds(view::key_stays(&why));
    }
    if there.look {
        if let Err(why) = config.removes_look() {
            said.note(why);
        }
        if herdr_config::ours().has_look {
            said.adds(view::look_stays(&to.short(Path::new(&config.path))));
        }
    }
    herdr::reload_config();
    if there.plugin {
        if let Err(failed) = herdr::removes_plugin(config.plugin()) {
            said.words_of(&failed);
            said.adds(view::plugin_stays(config.plugin()));
        }
    }

    // From here on it's quick, and stopped halfway there may be no command heel any more to go on with it.
    let _calm = Calm::new();
    let mut is_whole = true;
    for link in data::links(to, clone) {
        if let Err(error) = data::removes(&link) {
            is_whole = false;
            said.note(view::cant_remove(&to.short(&link), &error));
        }
    }
    let itself = match &stays {
        Some(theirs) => Itself::Stays(theirs),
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
    let finishes = (!is_whole).then(|| quoted(&clone.join("bin/heel").to_string_lossy()) + " uninstall");
    let kept: Vec<String> = data::kept(to).iter().map(|file| to.short(file)).collect();
    said.adds(view::done(&to.short(&to.data), &named, &itself, &kept, finishes.as_deref()));
    is_whole.then_some(()).ok_or(Stop(String::new(), 1))
}

#[cfg(test)]
mod tests;
