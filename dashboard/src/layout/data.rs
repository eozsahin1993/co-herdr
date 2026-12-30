//! What it asks herdr of the panes, and what it has herdr do with them.

use super::logic::{is_screen, is_usual_prompt, Cant, Screen};
use crate::ask::{self, git, herdr, pause, prompt, Failed};
use crate::shared::coordinator::Coordinator;
use crate::shared::prompt::Empty;
use crate::{coordinator, home};
use std::collections::BTreeSet;
use std::time::Duration;

/// The one way in: what the user types in any other pane, too. With its folder, as that may not be on the PATH. The pane's own shell
/// reads the ~, whichever shell that is.
const HEEL: &str = "~/.local/bin/heel";

/// The coordinator in whose folder this runs, if that isn't the one of this workspace: one can have gone there with cd. Its own panes
/// being there would say nothing about those.
pub fn of_this_folder() -> Option<Coordinator> {
    let top = git::run(&["rev-parse", "--show-toplevel"]).ok();
    let here = top.and_then(|top| coordinator::real(top.trim_end_matches('\n'))).or_else(ask::folder)?;
    let own = herdr::space();
    let is_it = coordinator::of(own.as_deref()).is_ok_and(|one| one.folder == here);
    if is_it {
        return None;
    }
    coordinator::elsewhere(&here, own.as_deref())
}

/// The workspace of that pane.
pub fn space_of(pane: &str) -> Result<Option<String>, Failed> {
    Ok(herdr::all_panes()?.into_iter().find(|one| one.id == pane).and_then(|one| one.space))
}

/// Whether that pane already runs that screen.
pub fn shows(pane: &str, screen: Screen) -> bool {
    let Some(front) = herdr::front(pane) else { return false };
    let mut all = front["foreground_processes"].as_array().into_iter().flatten();
    all.any(|one| one["cmdline"].as_str().is_some_and(|command| is_screen(command, screen)))
}

/// Whether its own shell, and nothing else, is in front, in that folder.
pub fn is_ready(pane: &str, folder: &str) -> bool {
    prompt::folder_at_prompt(pane).and_then(|its| coordinator::real(&its)).as_deref() == Some(folder)
}

/// Whether the prompt there is surely empty: as `heel resume` has learned that here, or else a usual one for that folder.
pub fn has_nothing_typed(pane: &str, folder: &str) -> bool {
    let learned = ask::set("HEEL_EMPTY_PROMPT").and_then(|text| Empty::of(&text));
    learned.is_some_and(|empty| prompt::is_empty(pane, &empty))
        || prompt::last_line(pane).is_some_and(|line| is_usual_prompt(&line, folder, &home().to_string_lossy()))
}

/// Types the command, and waits until it runs, so that a next look finds it.
pub fn start(pane: &str, screen: Screen, no_repo: bool) -> Result<(), Cant> {
    let flag = if no_repo { " --no-repo" } else { "" };
    herdr::run_in(pane, &format!("{HEEL} {}{flag}", screen.name()))
        .map_err(|failed| Cant::Start(screen, failed.why.to_string()))?;
    for _ in 0..10 {
        if shows(pane, screen) {
            break;
        }
        pause(Duration::from_millis(500));
    }
    Ok(())
}

/// Its pane goes with it.
pub fn start_settings(pane: &str) -> Result<(), Cant> {
    herdr::run_in(pane, &format!("exec {HEEL} settings --here"))
        .map_err(|failed| Cant::Start(Screen::Settings, failed.why.to_string()))
}

/// Opens a pane with that screen's name.
pub fn split(pane: &str, direction: &str, share: f64, folder: &str, screen: Screen) -> Result<String, Cant> {
    let new = herdr::split(pane, direction, share, folder).map_err(|failed| Cant::Open(screen, failed.why.to_string()))?;
    if let Err(failed) = herdr::name_pane(&new, screen.name()) {
        let _ = herdr::close_pane(&new); // without its name, the next run would open another one
        return Err(Cant::Name(screen, failed.why.to_string()));
    }
    Ok(new)
}

/// Puts a new pane above the one that it opened below. That takes the focus, from another workspace too, so it's given back: first to
/// the pane that had it in this tab, then to the one the user is in. False if that can't be done.
pub fn above(new: &str, other: &str, screen: Screen) -> Result<bool, Cant> {
    let in_tab = herdr::layout(other).ok().and_then(|layout| layout.focused);
    let all = herdr::all_panes().unwrap_or_default().into_iter().filter(|pane| pane.focused).map(|pane| pane.id);
    let mut seen = BTreeSet::new();
    let had: Vec<String> = in_tab.into_iter().chain(all).filter(|pane| seen.insert(pane.clone())).collect();
    herdr::swap(new, other).map_err(|failed| Cant::Raise(screen, failed.why.to_string()))?;
    // herdr sets that in each of its panes, and only there it can be asked for the focus.
    Ok(herdr::socket().is_none() || had.iter().all(|pane| herdr::focus(pane)))
}
