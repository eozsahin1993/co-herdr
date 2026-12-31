//! `heel report`, `heel usage` and `heel settings`: that screen, live, right in this terminal, or for Claude as a list, with its pane
//! beside the coordinator. What it does with which words is at the top of dashboard/show.sh, which runs it.

mod data;
pub mod logic;
mod view;

use crate::ask::{enter, go_on_as, has, herdr};
use crate::layout::logic::Screen;
use crate::shared::coordinator::Coordinator;
use crate::start::Stop;
use crate::{coordinator, layout, pane, print};
use logic::Call;
use std::process::exit;

/// What it goes on with, from the folder that it's in by then.
#[derive(Debug, PartialEq)]
enum Next<'a> {
    Beside(Call),
    Settings(Option<&'a str>),
    /// The settings as a list, which settings.sh prints.
    List,
}

pub fn run(words: &[&str]) -> ! {
    match next(words, &mut |line| print(line)) {
        Ok(Next::Beside(call)) => pane::beside_a_coordinator(&call),
        Ok(Next::Settings(what)) => pane::settings(what),
        Ok(Next::List) => {
            eprintln!("heel: {}", go_on_as(&data::settings_script(), &["show", "--chat"]));
            exit(1)
        }
        Err(Stop(why, status)) => {
            if !why.is_empty() {
                eprintln!("{why}");
            }
            exit(status)
        }
    }
    exit(0)
}

fn next<'a>(words: &[&'a str], say: &mut dyn FnMut(&str)) -> Result<Next<'a>, Stop> {
    let usage = || Stop(view::USAGE.to_owned(), 2);
    let (name, flags) = words.split_first().ok_or_else(usage)?;
    let screen = Screen::of(name).ok_or_else(usage)?;
    let ours = || coordinator::of(herdr::space().as_deref()).ok();
    if screen == Screen::Settings {
        // The table finds out by itself which project the folder is of.
        return match flags {
            ["--chat", ..] => with_its_pane(screen, ours().as_ref(), say).map(|()| Next::List),
            [] => can_run(screen, say).map(|()| Next::Settings(None)),
            [what @ ("--here" | "--start")] => can_run(screen, say).map(|()| Next::Settings(Some(what))),
            _ => Err(usage()),
        };
    }
    let mut call = logic::call(screen, flags).map_err(|wrong| Stop(view::wrong(screen, &wrong), 2))?;
    if !call.no_repo {
        let ours = ours();
        if call.chat {
            with_its_pane(screen, ours.as_ref(), say)?;
        }
        let mut in_repo = data::in_repo();
        if let Some(ours) = ours.as_ref().filter(|_| !in_repo) {
            enter(&ours.folder)?;
            in_repo = data::in_repo();
        }
        let about = logic::is_without(screen, ours.as_ref(), &data::folder(), in_repo);
        call.no_repo = about.ok_or_else(|| Stop(view::NOTHING.to_owned(), 1))?;
    }
    can_run(screen, say)?;
    Ok(Next::Beside(call))
}

/// The list is worth having when the pane can't be opened, too. From here on, this is in the coordinator's folder.
fn with_its_pane(screen: Screen, ours: Option<&Coordinator>, say: &mut dyn FnMut(&str)) -> Result<(), Stop> {
    if let Some(ours) = ours {
        layout::open(screen, say);
        enter(&ours.folder)?;
    } else {
        say(view::NOT_OURS);
    }
    say("");
    Ok(())
}

/// Whether what it asks is installed.
fn can_run(screen: Screen, say: &mut dyn FnMut(&str)) -> Result<(), Stop> {
    let missing: Vec<&str> = logic::needs(screen).iter().copied().filter(|tool| !has(tool)).collect();
    if missing.is_empty() {
        return Ok(());
    }
    say(&view::missing(screen, &missing)); // it's all that its pane shows
    Err(Stop(String::new(), 1))
}

#[cfg(test)]
mod tests;
