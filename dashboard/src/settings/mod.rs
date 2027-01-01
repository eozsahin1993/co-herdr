//! The settings: which are in force, the table to change them in, and `heel settings.sh <words>...`, for
//! skills/heel-settings/settings.sh. The panes use them without starting anything.
//!
//! data/ has their files and the agents they are for, who reads and writes them for a command or for the table, and how
//! settings.sh prints and ends. logic/ has what there is to set, what a file says, which value is in force, what becomes of a
//! change, which commands there are and what each says, and what a key does in the table. view/ has the table as it's drawn, and the
//! words of settings.sh. Nobody else knows the rules. Where the settings can't be read, it fails and says so: nobody may take one for its
//! default then.
//!
//! settings.sh shows and changes the coordinator's settings: one line per setting, "- Key: value".
//!
//!     settings.sh show                 all of it: each setting in force, the user's rules and "Next up"
//!     settings.sh show --chat          only the settings and the rules, in plain words, for the user to read in the chat
//!     settings.sh show --terminal      the same as an aligned table: what `heel settings` prints
//!     settings.sh line [--rules]       what decides about reviews and merges, in one line, with the rules below it: other scripts print that
//!     settings.sh get <Key>            a setting's value in force
//!     settings.sh set <Key> <value>    set it for this project alone
//!     settings.sh remove <Key>         take this project's own one out: the shared one counts again
//!     settings.sh add '<line>'         add a rule of the user's own, for this project. Not an idea or a question, unless: add --rule '<line>'
//!     settings.sh remove '<line>'      take a rule out again
//!     settings.sh --shared set|remove|add ...    the same, for all projects
//!     settings.sh next                 this project's "Next up" list: ideas and open questions, numbered
//!     settings.sh next add '<item>'    put one on it
//!     settings.sh next remove <n>      take number n off it
//!     settings.sh files                where the settings are: the shared file, then this project's
//!     settings.sh tidy [--dry-run]     move an older file's rules and "Next up" to where they are now
//!     settings.sh check <Key> <value>  whether it can be set to that: what is wrong with it, or what to know about it
//!     settings.sh carry [--dry-run]    in all files: write down for leads what an older Worker model says for them too
//!
//! What the table of `heel settings` does, for its tests, also with --shared for the second:
//!     settings.sh table                all that it shows, in lines with tabs: view/print.rs
//!     settings.sh pick <Key> <value>   as set, but what counts without a line of its own gets none. Prints only what to know about it
//!     settings.sh back <Key> …         undoes that: `back` in logic/change.rs
//!     settings.sh now <Role> [<model>] what that role's agent runs as now, with that model or with none of its own: model, tab, effort
//!
//! The project is the repo you run it in (by its main checkout's folder name),
//! or the folder itself outside a repo. --project <name> picks one instead. Without it, in / and in a folder that is gone, what is
//! only a project's fails, and the rest is what counts for all projects, which it says.
//! --here: this folder is a project, even outside a repo and without any settings yet.
//!
//! The files, in ~/.config/heel (installed.rs):
//!     settings.md                      for all projects: settings, and the user's rules
//!     projects/<project>.md            the settings of one project, where it differs
//!     projects/notes/<project>.md      its rules and its "Next up" list
//!     backup/                          files as they were before `tidy` or `carry` changed them

pub mod data;
pub mod logic;
mod view;

use crate::pane::Screen;
use crate::press::{Press, Then};
use crate::system::goes_on;
use crate::ui::draw::Line;
use crate::ui::live::Beat;
use crate::ui::theme::Palette;
use crate::{fail, installed};
use data::place::Place;
use data::watch::Watch;
use logic::catalog::Key;
use logic::commands::Wrong;
use logic::in_force::Project;
use logic::table::State;
use std::os::unix::ffi::OsStrExt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// settings.sh itself. It goes by the folder's name byte for byte. In `data()` one that isn't UTF-8 is another: there, nothing would be set.
pub fn script(words: &[&str]) -> ! {
    let folder = installed::folder().unwrap_or_else(|why| fail(&why));
    let (told, wrong) = data::editor::called(&Place::new(&logic::lines::text(folder.as_os_str().as_bytes()), false), words);
    let bold = data::script::is_for_a_terminal();
    let lines = told.iter().map(|told| (told.is_warning(), view::print::text(told, bold)));
    data::script::end(lines, wrong, view::print::USAGE)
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
