//! What it asks of git, herdr and the settings, and of this computer.

use super::logic::{Look, Set};
use crate::ask::{self, git, herdr, Failed, Why};
use crate::coordinator::real;
use crate::open::logic::Project;
use crate::resume::data::project_of;
use crate::settings::data::editor::Editor;
use crate::settings::data::place::Place;
use crate::settings::logic::commands::{Told, Wrong};
use crate::settings::logic::in_force;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// That folder, or without one the one that this runs in, as whoever typed it knows it: with the links in its path, as for `cd` and
/// `pwd` in a shell. None if it can't be opened.
pub fn folder(named: Option<&str>) -> Option<String> {
    let here = ask::folder().unwrap_or_default();
    let here = ask::set("PWD").filter(|known| known.starts_with('/') && real(known).as_ref() == Some(&here)).unwrap_or(here);
    let mut folder = PathBuf::new();
    for part in Path::new(&here).join(named.unwrap_or_default()).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(folder.pop()),
            part => folder.push(part),
        }
    }
    let folder = folder.to_string_lossy().into_owned();
    // With .. behind a link, that can be another one than the system would open. As in a shell, this one counts if it's there.
    real(&folder).map(|_| folder.clone()).or_else(|| real(named?))
}

/// The project of that folder. Without a repository it's the folder itself, also if it's to be one without.
pub fn project(folder: &str, common: Option<String>) -> Option<Project> {
    Some(Project { folder: real(folder)?, common })
}

/// The git folder that all worktrees of that repository share. None outside one. Where git can't tell, nothing may start: without a
/// repository, a coordinator works in the folder itself.
pub fn common(folder: &str) -> ask::Result<Option<String>> {
    git::At(folder).repo()
}

/// What the project is called in the settings.
pub fn name_of(folder: &str, in_repo: bool, else_name: &str) -> String {
    project_of(folder, in_repo).ok().filter(|name| !name.is_empty()).unwrap_or(else_name.to_owned())
}

/// Whether the small window of herdr's key shows this, which goes when it ends.
pub fn is_in_window() -> bool {
    ask::set("HERDR_PLUGIN_ENTRYPOINT_ID").is_some()
}

/// Whether the dashboard is installed.
pub fn has_dashboard() -> bool {
    ask::is_program(&Path::new(crate::data()).join("dashboard/open.sh"))
}

/// Starts herdr in the background, and waits until it answers. None if it doesn't.
pub fn starts_herdr() -> Option<herdr::Begun> {
    let begun = herdr::begins().ok()?;
    for _ in 0..60 {
        if herdr::spaces().is_ok() {
            return Some(begun);
        }
        ask::pause(Duration::from_millis(250));
    }
    None
}

/// Shows the user the table of the settings, in the terminal, and says how they left it.
pub fn shows_settings(heel: &str, folder: &str) -> Look {
    match ask::has_terminal(folder, heel, &["settings", "--start"]) {
        Ok(()) => Look::Seen,
        Err(Failed { why: Why::Ended(Some(1 | 2), _) | Why::NotThere | Why::Broken(_), .. }) => Look::None,
        Err(_) => Look::Left,
    }
}

/// Whether a model and its effort can be what that flag says: what there is to know about them, or why not.
pub fn check(project: &str, set: &Set) -> Result<String, String> {
    let (told, wrong) = settings(project, "check", set);
    let lines: Vec<String> = told.into_iter().map(|(line, _)| line).collect();
    wrong.map_or(Ok(lines.join("\n")), Err)
}

/// Writes it down for that project alone, and gives the warnings, and why it can't be, as settings.sh says it.
pub fn sets(project: &str, set: &Set) -> (Vec<String>, Option<String>) {
    let (told, wrong) = settings(project, "set", set);
    let warnings = told.into_iter().filter(|(_, is_warning)| *is_warning).map(|(line, _)| line);
    (warnings.collect(), wrong.map(|why| format!("settings.sh: {why}")))
}

/// What that command of the settings says, and which of it are warnings.
fn settings(project: &str, command: &str, set: &Set) -> (Vec<(String, bool)>, Option<String>) {
    let editor = Editor::new(Place::here(), &in_force::Project::named(project));
    let (told, wrong) = editor.run(&[command, set.key.name(), set.value]);
    let line = |told| match told {
        Told::Said(line) => Some((line, false)),
        Told::Warned(line) => Some((line, true)),
        _ => None,
    };
    let why = wrong.map(|wrong| if let Wrong::Said(why) = wrong { why } else { String::new() });
    (told.into_iter().filter_map(line).collect(), why)
}
