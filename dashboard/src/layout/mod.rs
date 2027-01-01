//! `heel layout`, for dashboard/open.sh.
//!
//! Open the dashboard beside a coordinator: Claude keeps the left side at full height, and on the right come the report and the usage.
//! The focus stays where it is.
//!
//!     open.sh                                     this herdr workspace, a coordinator's
//!     open.sh --only report|usage                 the same, but only that pane
//!     open.sh --only settings                     the settings, below Claude, until the user is done with them
//!     open.sh --folder [--only ...]               the same for the coordinator in whose folder this is run, if there is one:
//!                                                 its own panes being there would say nothing about those
//!     open.sh <pane id> <folder> [--no-repo]      beside that pane, for a new coordinator
//!
//! Safe to run again, as `heel layout` does. It goes by the panes' names:
//! - a missing pane is opened in its place, never a second one of a name;
//! - the report or the usage is started again only in the pane of that name, and
//!   only while that sits at a shell prompt that is surely empty, as after a restart of herdr;
//! - every other pane is left alone, and so is everything if the user's own changes
//!   leave no clear place for a missing pane. It says so then.

mod data;
pub mod logic;
mod view;

use crate::ask::{herdr, lock};
use crate::shared::coordinator::Coordinator;
use crate::shared::pane::{Layout, Pane};
use crate::shared::prompt::Empty;
use crate::start::{end, Stop};
use crate::{coordinator, print};
use logic::{Call, Cant, Place, Screen, Where};

type Done = Result<(), Stop>;
/// It says each thing as soon as it's so.
type Say<'a> = &'a mut dyn FnMut(&str);

impl From<Cant> for Stop {
    fn from(what: Cant) -> Self {
        view::cant(&what).into()
    }
}

pub fn run(words: &[&str]) -> ! {
    end("layout", lay_out(words, &mut |line| print(&format!("layout: {line}"))).map(|()| vec![]))
}

/// Opens that one for whoever shows it as a list too, and says what came of it.
pub fn open(screen: Screen, say: Say) {
    tells(say, |say| lay_out(&["--only", screen.name()], say));
}

/// Opens what is missing beside the coordinator of that workspace, once `heel resume` has brought it back. `empty` is how it has seen an
/// empty prompt look here. False if that can't be done.
pub fn again(space: &str, empty: Option<&Empty>, say: Say) -> bool {
    let of = || coordinator::of(Some(space)).map_err(|no| Stop::from(view::no(&no)));
    tells(say, |say| opens(&of()?, None, empty, say))
}

/// Whether both are there beside the coordinator of that workspace, and run. No if that can't be told.
pub fn is_complete(space: &str) -> bool {
    let panes = herdr::panes(space).unwrap_or_default();
    let runs = |screen: Screen| panes.iter().any(|pane| pane.is_called(screen.name()) && data::shows(&pane.id, screen));
    runs(Screen::Report) && runs(Screen::Usage)
}

/// Opens them beside one that has just started in that pane, in that folder. What it does isn't said, only what went wrong.
pub fn beside(pane: &str, folder: &str, no_repo: bool) -> Result<(), String> {
    let call = Call { place: Where::Beside { pane, folder, no_repo }, only: None };
    let done = find(&call, &mut |_| {}).and_then(|at| opens(&at, None, None, &mut |_| {}));
    done.map_err(|Stop(why, _)| format!("layout: {why}"))
}

fn tells(say: Say, work: impl FnOnce(Say) -> Done) -> bool {
    let mut says = |line: &str| say(&format!("layout: {line}"));
    let done = work(&mut says);
    if let Err(Stop(why, _)) = &done {
        says(why);
    }
    done.is_ok()
}

fn lay_out(words: &[&str], say: Say) -> Done {
    let call = logic::call(words).ok_or_else(|| Stop(view::USAGE.to_owned(), 2))?;
    let at = find(&call, say)?;
    opens(&at, call.only, None, say)
}

fn opens(at: &Coordinator, only: Option<Screen>, empty: Option<&Empty>, say: Say) -> Done {
    // One at a time: the coordinator and the user may both run it.
    let done = lock::unless_locked(&format!("panes-{}", at.space), || Beside::new(at, only, empty)?.opens(say))?;
    done.unwrap_or_else(|| {
        say(view::BUSY);
        Ok(())
    })
}

/// The coordinator that this is about.
fn find(call: &Call, say: Say) -> Result<Coordinator, Stop> {
    let own = || coordinator::of(herdr::space().as_deref()).map_err(|no| view::no(&no).into());
    match call.place {
        Where::Here => own(),
        Where::Folder => {
            let Some(other) = data::of_this_folder() else { return own() };
            say(&view::of_another(&other.folder, &other.space));
            Ok(other)
        }
        Where::Beside { pane, folder, no_repo } => {
            let space = data::space_of(pane).map_err(|failed| view::no_panes(&failed.why))?.ok_or_else(|| view::no_pane(pane))?;
            let folder = coordinator::real(folder).ok_or(view::NO_FOLDER.to_owned())?;
            Ok(Coordinator { space, pane: Some(pane.to_owned()), folder, no_repo })
        }
    }
}

/// The panes beside a coordinator, as they are when this begins.
struct Beside<'a> {
    at: &'a Coordinator,
    /// The one that this is about, or else it's about both.
    only: Option<Screen>,
    /// How an empty prompt looks here, if that is known.
    empty: Option<&'a Empty>,
    panes: Vec<Pane>,
}

impl<'a> Beside<'a> {
    fn new(at: &'a Coordinator, only: Option<Screen>, empty: Option<&'a Empty>) -> Result<Self, Stop> {
        let panes = herdr::panes(&at.space).map_err(|failed| view::no_panes(&failed.why))?;
        Ok(Beside { at, only, empty, panes })
    }

    fn of(&self, name: &str) -> Option<&str> {
        self.panes.iter().find(|pane| pane.is_called(name)).map(|pane| pane.id.as_str())
    }

    fn is_about(&self, screen: Screen) -> bool {
        self.only.is_none_or(|only| only == screen)
    }

    fn opens(&self, say: Say) -> Done {
        let twice = logic::twice(&self.panes);
        if !twice.is_empty() {
            say(&view::twice(&twice));
            return Ok(());
        }
        if self.only == Some(Screen::Settings) {
            return self.settings(say);
        }
        let again = self.starts_again(say)?;
        let missing = |screen: Screen| self.is_about(screen) && self.of(screen.name()).is_none();
        let missing = [Screen::Report, Screen::Usage].map(missing);
        if missing == [false, false] {
            say(&view::there(self.only, &again));
            return Ok(());
        }
        // An earlier version opened a terminal above the two. One that is still there stays, and they go below it.
        let ours = ["terminal", "report", "usage"].map(|name| self.of(name));
        let claude = self.at.pane.as_deref();
        let layout = claude.or(ours.into_iter().flatten().next()).map_or_else(|| Ok(Layout::default()), layout)?;
        if let Err(unclear) = logic::is_clear(&layout, claude, &ours) {
            say(&view::unclear(&unclear, &again));
            return Ok(());
        }
        let mut place =
            Place { claude, terminal: ours[0], report: ours[1].map(str::to_owned), usage: ours[2].map(str::to_owned) };
        let mut opened = vec![];
        for screen in
            [Screen::Report, Screen::Usage].into_iter().zip(missing).filter(|(_, missing)| *missing).map(|(screen, _)| screen)
        {
            let to = place.of(screen);
            let new = data::split(to.beside, to.direction, to.share, &self.at.folder, screen)?;
            if to.above && !data::above(&new, to.beside, screen)? {
                say(view::NO_FOCUS);
            }
            data::start(&new, screen, self.at.no_repo)?;
            opened.push(screen);
            place.has(screen, new);
        }
        say(&view::opened(&opened, &again));
        Ok(())
    }

    /// The ones that sit at an empty prompt, as after a restart of herdr. Every other one is left alone. Which ones it has started.
    fn starts_again(&self, say: Say) -> Result<Vec<Screen>, Stop> {
        let mut again = vec![];
        for screen in [Screen::Report, Screen::Usage].into_iter().filter(|screen| self.is_about(*screen)) {
            let Some(pane) = self.of(screen.name()) else { continue };
            if data::shows(pane, screen) {
                continue;
            }
            if !data::is_ready(pane, &self.at.folder) {
                say(&view::other(screen));
            } else if data::has_nothing_typed(pane, &self.at.folder, self.empty) {
                data::start(pane, screen, self.at.no_repo)?;
                again.push(screen);
            } else {
                say(&view::typed(screen, self.at.no_repo));
            }
        }
        Ok(again)
    }

    /// A pane that is there for a while. It goes below Claude, whose width stays as it is, so that the text of its chat doesn't break
    /// anew. When the user is done, the pane closes, as its shell became the table.
    fn settings(&self, say: Say) -> Done {
        if let Some(pane) = self.of(Screen::Settings.name()) {
            say(if data::shows(pane, Screen::Settings) {
                view::SETTINGS_ARE_THERE
            } else if data::is_ready(pane, &self.at.folder) && data::has_nothing_typed(pane, &self.at.folder, self.empty) {
                data::start_settings(pane)?;
                view::SETTINGS_AGAIN
            } else {
                view::OTHER_THAN_SETTINGS
            });
            return Ok(());
        }
        let Some(claude) = self.at.pane.as_deref() else {
            say(view::NO_CLAUDE);
            return Ok(());
        };
        let layout = layout(claude)?;
        if layout.zoomed {
            say(view::ZOOMED);
            return Ok(());
        }
        let share = logic::share_above_settings(layout.of(claude).unwrap_or_default().height);
        let new = data::split(claude, "down", share, &self.at.folder, Screen::Settings)?;
        data::start_settings(&new)?;
        say(&view::opened(&[Screen::Settings], &[]));
        Ok(())
    }
}

fn layout(pane: &str) -> Result<Layout, Stop> {
    herdr::layout(pane).map_err(|failed| view::no_layout(&failed.why).into())
}

#[cfg(test)]
pub mod tests;
