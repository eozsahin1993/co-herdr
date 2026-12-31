//! What it says. Each line has "layout: " in front, but for the usage.

use super::logic::{Cant, Screen, Unclear};
use crate::shared::coordinator::No;
use std::fmt::Display;

pub const USAGE: &str = "usage: open.sh [[--folder] [--only report|usage|settings] | <pane id> <folder> [--no-repo]]";
pub const BUSY: &str = "already at work on this workspace";
pub const NO_FOLDER: &str = "can't tell which folder this coordinator works in";
pub const NO_FOCUS: &str = "the focus moved to the new pane, and couldn't be given back";
pub const SETTINGS_ARE_THERE: &str = "the settings pane is there";
pub const SETTINGS_AGAIN: &str = "started the settings again";
pub const OTHER_THAN_SETTINGS: &str = "the settings pane runs something else: left alone. In any terminal: heel settings";
pub const NO_CLAUDE: &str = "no pane opened, as it isn't clear which one is Claude's. In any terminal: heel settings";
pub const ZOOMED: &str = "no pane opened, as a pane is zoomed. In any terminal: heel settings";

pub fn no(why: &No) -> String {
    match why {
        No::Outside => "run this in a terminal inside herdr".to_owned(),
        No::Unknown(space) => format!("herdr doesn't know workspace {space}"),
        No::Spaces(why) => format!("herdr didn't list the workspaces: {why}"),
        No::Agents(why) => format!("herdr didn't list the agents: {why}"),
        No::Another => "this isn't a coordinator's workspace: run it in a terminal in one".to_owned(),
        No::Folder => NO_FOLDER.to_owned(),
    }
}

pub fn no_panes(why: &impl Display) -> String {
    format!("herdr didn't list the panes: {why}")
}

pub fn no_layout(why: &impl Display) -> String {
    format!("herdr didn't give the layout: {why}")
}

pub fn no_pane(pane: &str) -> String {
    format!("herdr doesn't know pane {pane}")
}

pub fn of_another(folder: &str, space: &str) -> String {
    format!("for the coordinator in {folder} (herdr workspace {space})")
}

pub fn twice(names: &[&str]) -> String {
    format!("more than one pane is named {}, so nothing was changed: rename or close one", names.join(" and "))
}

pub fn typed(screen: Screen, no_repo: bool) -> String {
    let (name, flag) = (screen.name(), if no_repo { " --no-repo" } else { "" });
    format!("something may be typed in the {name} pane: left alone. If not, run there: heel {name}{flag}")
}

pub fn other(screen: Screen) -> String {
    format!("the {} pane runs something else, or is in another folder: left alone", screen.name())
}

/// What was done before, behind that.
fn and(again: &[Screen], between: &str) -> String {
    let again: Vec<String> = again.iter().map(|screen| format!("started the {} again", screen.name())).collect();
    if again.is_empty() {
        String::new()
    } else {
        format!("{between}{}", again.join(", "))
    }
}

pub fn there(only: Option<Screen>, again: &[Screen]) -> String {
    let what = only.map_or("all panes are there".to_owned(), |only| format!("the {} pane is there", only.name()));
    what + &and(again, ", ")
}

pub fn unclear(why: &Unclear, again: &[Screen]) -> String {
    let why = match why {
        Unclear::Zoomed => "a pane is zoomed",
        Unclear::Others => "other panes are where it goes",
        Unclear::Apart => "the panes are in different tabs",
        Unclear::Moved => "the panes were moved",
    };
    format!("a pane is missing, but {why}, so none was opened{}", and(again, "; "))
}

pub fn opened(new: &[Screen], again: &[Screen]) -> String {
    let new: Vec<&str> = new.iter().map(|screen| screen.name()).collect();
    format!("opened {}{}", new.join(", "), and(again, ", "))
}

pub fn cant(what: &Cant) -> String {
    match what {
        Cant::Open(screen, why) => format!("herdr couldn't open the {} pane: {why}", screen.name()),
        Cant::Name(screen, why) => format!("herdr couldn't name the {} pane: {why}", screen.name()),
        Cant::Start(screen, why) => format!("herdr couldn't start the {}: {why}", screen.name()),
        Cant::Raise(screen, why) => format!("the {} pane is open, but below the one it goes above: {why}", screen.name()),
    }
}
