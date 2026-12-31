//! What it says.

use super::logic::Wrong;
use crate::layout::logic::Screen;

pub const USAGE: &str = "usage: show.sh report|usage [--no-repo] [--once]  |  show.sh report|usage|settings --chat  |  \
    show.sh settings [--here|--start]";
pub const NOT_OURS: &str = "layout: no pane opened, as this isn't a coordinator's session";
pub const NOTHING: &str = "No report here: this folder has no repository, and this isn't a coordinator's workspace";

pub fn wrong(screen: Screen, wrong: &Wrong) -> String {
    let name = screen.name();
    let what = match wrong {
        Wrong::Unknown(flag) => format!("{name} doesn't know {flag}"),
        Wrong::Together(flags) => format!("these don't go together: {flags}"),
    };
    format!("heel: {what}. See: heel help {name}")
}

pub fn missing(screen: Screen, tools: &[&str]) -> String {
    let name = screen.name();
    format!("The {name} pane can't run without: {}\nInstall that, then run in a terminal: heel {name}", tools.join(", "))
}
