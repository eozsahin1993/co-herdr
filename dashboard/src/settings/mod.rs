//! The settings: which are in force, the table to change them in, and the commands of skills/heel-settings/settings.sh, which
//! hands them on to `heel settings.sh <folder of the settings> …`. The panes use them without starting anything.
//!
//! data/ has their files and the agents they are for, who reads and writes them for a command or for the table, and how
//! settings.sh prints and ends. logic/ has what there is to set, what a file says, which value is in force, what becomes of a
//! change, which commands there are and what each says, and what a key does in the table. view/ has the table as it's drawn, and the words of settings.sh. dashboard/settings-program.sh goes
//! by this folder.

pub mod data;
pub mod logic;
mod view;

use crate::pane::Screen;
use crate::press::{Press, Then};
use crate::system::goes_on;
use crate::ui::draw::Line;
use crate::ui::live::Beat;
use crate::ui::theme::Palette;
use data::place::Place;
use data::watch::Watch;
use logic::catalog::Key;
use logic::commands::Wrong;
use logic::in_force::Project;
use logic::table::State;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// settings.sh itself.
pub fn script(folder: &str, words: &[&str]) -> ! {
    let (told, wrong) = data::editor::called(&Place::new(folder, false), words);
    let bold = data::script::is_for_a_terminal();
    let lines = told.iter().map(|told| (told.is_warning(), view::print::text(told, bold)));
    data::script::end(lines, wrong)
}

/// The value in force in the project that this runs in, for a script that has moved. None if it can't be read: what the user has set
/// must not count as not set then.
pub fn in_force(key: Key) -> Option<String> {
    Watch::new(&Project::here(false).ok()?.name).news(key)
}

/// What decides about reviews and merges in that project, with the user's rules, as `settings.sh line --rules` prints it. None if it
/// can't be read, and why is said.
pub fn with_rules(project: &str) -> Option<String> {
    let (told, wrong) = data::editor::Editor::new(Place::here(), &Project::named(project)).run(&["line", "--rules"]);
    let (warned, told): (Vec<_>, Vec<_>) = told.iter().partition(|told| told.is_warning());
    warned.iter().for_each(|told| eprintln!("{}", view::print::text(told, false)));
    if let Some(wrong) = wrong {
        eprintln!("settings.sh: {}", if let Wrong::Said(why) = wrong { why } else { String::new() });
        return None;
    }
    Some(told.iter().map(|told| view::print::text(told, false)).collect::<Vec<_>>().join("\n"))
}

/// The same without their rules, for the project that this runs in, as `settings.sh line` prints it. None if it can't be read.
pub fn line() -> Option<String> {
    let (told, wrong) = data::editor::called(Place::here(), &["line"]);
    let told = told.iter().filter(|told| !told.is_warning()).map(|told| view::print::text(told, false));
    wrong.is_none().then(|| told.collect::<Vec<_>>().join("\n"))
}

/// What settings.sh says to those words about the settings in that folder, for an install: each line, with whether it's a warning. And why
/// it failed, if it did.
pub fn told(folder: &str, words: &[&str]) -> (Vec<(bool, String)>, Option<String>) {
    let (told, wrong) = data::editor::called(&Place::new(folder, false), words);
    let wrong = wrong.map(|wrong| format!("settings.sh: {}", if let Wrong::Said(why) = wrong { why } else { String::new() }));
    (told.iter().map(|told| (told.is_warning(), view::print::text(told, false))).collect(), wrong)
}

/// The table to change them in: `heel settings` in a terminal.
pub struct Table {
    state: Mutex<State>,
    /// Something was pressed, or done.
    news: Condvar,
    project: Project,
}

impl Table {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Screen for Table {
    const RESTS: bool = false;
    const CLICKS: bool = true;
    const MOVES: bool = false;

    fn once(&self) {}

    fn start(self: Arc<Self>) {
        let table = Arc::clone(&self);
        goes_on(move || table.keep());
        goes_on(move || self.ask());
    }

    fn chat(&self) -> Vec<String> {
        Vec::new() // settings.sh does that
    }

    fn frame(&self, cols: i64, rows: i64, palette: &Palette, _: Option<Beat>) -> Vec<Line> {
        view::pane::frame(&self.lock().facts, (cols, rows), palette)
    }

    fn press(&self, press: Press) -> Then {
        let then = self.lock().press(press, Instant::now());
        self.news.notify_all();
        then
    }

    fn leave(&self) -> (Option<String>, i32) {
        self.ended()
    }
}

#[cfg(test)]
mod tests;
