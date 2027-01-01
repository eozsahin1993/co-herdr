//! `heel sidebar`

use super::super::logic::sidebar::{lines, Left, Old, BEGINS, ENDS, NAMES, STATUS, STUCK, WIDTH, WORKING};
use super::{Cant, Unwritten, RELOAD};
use std::fmt::Display;

pub const NO_HERDR: &str = "sidebar: herdr isn't installed";

pub fn wrong(word: &str) -> String {
    format!("heel: sidebar doesn't know {word}. See: heel help sidebar")
}

pub fn cant_read(path: &str) -> String {
    format!("sidebar: {}", super::cant(path, Cant::Read))
}

pub fn is_not_there(path: &str) -> String {
    format!("sidebar: Heel's lines aren't in {path}")
}

pub fn cant_remove(path: &str, cant: Cant) -> String {
    format!("sidebar: {}, so Heel's lines are still in it", super::cant(path, cant))
}

pub fn were_changed(path: &str) -> String {
    format!("sidebar: Heel's lines in {path} were changed since, so they stay")
}

/// How the user takes them out. Never a whole range with a line of their own in it: no copy may have that.
pub fn taken_out_by_hand(left: &Left) -> String {
    let lines = if left.is_one_piece {
        format!("Take it out by hand: the lines from \"{BEGINS}\" to \"{ENDS}\". ")
    } else {
        format!(
            "Take these lines out by hand, but for those that are your own, then each table and bracket that is empty:\n  {}\n",
            left.lines.join("\n  ")
        )
    };
    format!("{lines}Then run: {RELOAD}")
}

pub fn are_there(path: &str) -> String {
    format!("sidebar: {path} has these lines already: nothing to do")
}

pub fn has_own_rows(path: &str, old: Old) -> String {
    let rows = match (old.project, old.stuck) {
        (true, true) => "the row with the names was changed, and the one with $stuck isn't there",
        (true, false) => "the row with the names was changed",
        _ => "the row with $stuck isn't there",
    };
    format!("sidebar: {path} has these lines, but {rows}, so it stays as it is.\n{}", rows_by_hand(old))
}

pub fn has_own_settings(path: &str, has_stage: bool) -> String {
    let stage = if has_stage { "sidebar: the lines with $stage are from an earlier Heel: these go in their place\n" } else { "" };
    format!(
        "sidebar: {path} has [ui], sidebar or [theme.custom] settings of its own, so it stays as it is.\n{stage}{}",
        by_hand(path, None)
    )
}

/// What to do instead of a change: with the lines of an earlier Heel, only what they lack.
fn by_hand(path: &str, old: Option<Old>) -> String {
    old.map_or_else(
        || format!("To have this look, put this in {path} by hand, in the tables you have:\n\n{}\n\nThen run: {RELOAD}", lines()),
        rows_by_hand,
    )
}

fn rows_by_hand(old: Old) -> String {
    let mut text = String::new();
    if old.status {
        let (stuck, working) = (
            if old.stuck { format!("\n{STUCK}") } else { String::new() },
            if old.working { format!("\n{WORKING}") } else { String::new() },
        );
        text += &format!(
            "For the colors of herdr's theme, put this in the place of the row with $need by hand:\n\n{STATUS}{stuck}{working}\n\n"
        );
    } else if old.stuck {
        text += &format!("For the leads that are stuck, put this below the row with state_text by hand:\n\n{STUCK}\n\n");
    }
    if old.project {
        text += &format!(
            "For the project behind the name of a lead, put this in the place of the row with the names by hand:\n\n{NAMES}\n\n\
             Both names fit with this in [ui]:\n\n{WIDTH}\n\n"
        );
    }
    text + "Then run: " + RELOAD
}

pub fn is_read_only(path: &str, cant: Cant, old: Option<Old>) -> String {
    format!("sidebar: {}, so nothing is changed.\n{}", super::cant(path, cant), by_hand(path, old))
}

pub fn was_changed(path: &str, old: Old) -> String {
    format!("sidebar: {path} has the lines of an earlier Heel, but changed, so it stays as it is.\n{}", rows_by_hand(old))
}

pub fn refused(path: &str, why: &str, old: Option<Old>) -> String {
    format!(
        "sidebar: herdr doesn't accept {path} with the new lines, so it stays as it is. It says:\n{why}\n\n{}",
        by_hand(path, old)
    )
}

pub fn would_change(path: &str, difference: &str) -> String {
    format!(
        "sidebar: {path} has the lines of an earlier Heel. This would change in it:\n\n{difference}\n\
         Nothing is changed yet. To change it, run in a terminal: heel sidebar --write"
    )
}

pub fn would_add(path: &str) -> String {
    format!(
        "sidebar: this would go at the end of {path}:\n\n{}\n\nNothing is changed yet. To add it, run in a terminal: heel sidebar --write",
        lines()
    )
}

pub fn untried(why: &impl Display) -> String {
    format!("sidebar: the new lines couldn't be tried out: {why}")
}

pub fn cant_write(path: &str, unwritten: &Unwritten) -> String {
    format!("sidebar: {}", super::unwritten(path, unwritten))
}

pub fn kept(as_: &str) -> String {
    format!("sidebar: kept the old config as {as_}")
}

pub fn added(path: &str) -> String {
    format!("sidebar: added the lines to {path}. To see them, run in a terminal: {RELOAD}")
}

/// `is_read`: herdr has the new lines already.
pub fn updated(path: &str, old: Old, is_read: bool) -> String {
    let colors = if old.status { "sidebar: They now have the colors of herdr's theme, and follow it.\n" } else { "" };
    let names = if old.project {
        "sidebar: In the agents list, the project is now behind the name of each lead, and the machine is gone.\n"
    } else {
        ""
    };
    let stuck = if old.stuck { "sidebar: In the agents list, a lead that is stuck now says so, in red.\n" } else { "" };
    let reload = match () {
        () if is_read => String::new(),
        () if old.status => format!(", then run: {RELOAD}"),
        () => format!("\nsidebar: But herdr hasn't taken all of them yet. In each of its sessions, run: {RELOAD}"),
    };
    format!(
        "sidebar: updated the lines in {path}.\n{colors}{names}{stuck}sidebar: To see them, press Ctrl-C in each open report and run heel layout there{reload}"
    )
}
