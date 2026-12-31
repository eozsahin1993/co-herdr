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
use std::path::Path;
use std::process::exit;

pub fn run(clone: &str, words: &[&str]) -> ! {
    let ended = installed::places()
        .map_err(|why| Stop(why, 1))
        .and_then(|to| uninstall(Path::new(clone), &to, words, &mut Said::new(true)));
    match ended {
        Ok(()) => exit(0),
        Err(Stop(why, status)) => {
            if !why.is_empty() {
                eprintln!("{why}");
            }
            exit(status)
        }
    }
}

fn uninstall(clone: &Path, to: &Places, words: &[&str], said: &mut Said) -> Result<(), Stop> {
    let is_agreed = logic::call(words).map_err(|word| Stop(view::wrong(word), 2))?;
    let running = logic::still_run(&data::agents());
    if !running.is_empty() {
        return Err(Stop(view::still_run(&running), 1));
    }
    let (links, kept, place) = (data::links(to, clone), data::kept(to), data::place(to));
    let mine = data::whose(clone, &place);
    let stays = mine.as_ref().err();
    if stays.is_none() {
        installed::may_use(&place).map_err(|why| Stop(why, 1))?;
    }
    let config = herdr_config::ours();
    let there = view::There { plugin: herdr::has_plugin(config.plugin()), key: config.has_key, look: config.has_look };
    let named = to.short(clone);

    said.adds(view::takes_away(&there, &named, stays));
    if !is_agreed {
        if !ask::can_be_answered() {
            return Err(Stop(view::NOBODY.to_owned(), 1));
        }
        if !ask::user(view::QUESTION).is_some_and(|answer| logic::is_yes(&answer)) {
            said.adds(view::NOTHING.to_owned());
            return Err(Stop(String::new(), 1));
        }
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

    let mut is_whole = true;
    let mut all: Vec<_> = links.iter().map(|link| (link, data::removes(link))).collect();
    if stays.is_none() {
        all.push((&place, data::removes_all(&place)));
    }
    for (file, removed) in all {
        if let Err(error) = removed {
            is_whole = false;
            said.note(view::cant_remove(&to.short(file), &error));
        }
    }
    let kept: Vec<String> = kept.iter().map(|file| to.short(file)).collect();
    said.adds(view::done(&to.short(&to.data), &named, stays, &kept));
    is_whole.then_some(()).ok_or(Stop(String::new(), 1))
}

#[cfg(test)]
mod tests;
