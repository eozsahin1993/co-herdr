//! What it asks of herdr and git, of this computer, and of the user.

use super::logic::{folder_in, is_coordinators, worktrees, By, Cant, Open, Project};
use crate::agents::COORDINATORS;
use crate::ask::{self, git, herdr, Result};
use crate::coordinator::real;
use crate::resume::data::options::Settings;
use crate::resume::data::Front;
use std::path::Path;
use std::time::Duration;

/// Who runs this: herdr says so when its plugin does.
pub fn by() -> By {
    if ask::set("HERDR_PLUGIN_ACTION_ID").is_some() {
        By::Key(ask::set("HERDR_PLUGIN_CONTEXT_JSON").and_then(|context| folder_in(&context)))
    } else if ask::set("HERDR_PLUGIN_ENTRYPOINT_ID").is_some() {
        By::Window
    } else {
        By::Typed
    }
}

/// What herdr calls its plugin that runs this.
pub fn plugin() -> String {
    ask::set("HERDR_PLUGIN_ID").unwrap_or("heel".to_owned())
}

/// The project of that folder. None if it can't be opened. It fails if git can't tell whether it's in a repository.
pub fn project(folder: &str) -> Result<Option<Project>> {
    let Some(folder) = real(folder) else { return Ok(None) };
    let common = git::At(&folder).repo()?;
    let folder = common.as_deref().map_or(Some(folder), |common| real(Project::folder_of(common)));
    Ok(folder.map(|folder| Project { folder, common }))
}

/// Its coordinators that are open in herdr.
pub fn open_ones(project: &Project) -> Result<Vec<Open>> {
    let mut all = vec![];
    for space in herdr::spaces()?.into_iter().filter(|space| project.may_have(space)) {
        let Some(id) = space.id else { continue };
        let who = match &space.path {
            // In a worktree the branch has the name, as the label can be plain "coordinator".
            Some(path) if space.linked => git::At(path).branch().ok().flatten(),
            _ => {
                let is_there = herdr::panes(&id)?.iter().any(|pane| pane.cwd.as_ref() == Some(&project.folder));
                is_there.then(|| space.label.clone())
            }
        };
        if let Some(who) = who.filter(|who| is_coordinators(who)) {
            all.push(Open { space: id, label: space.label, who });
        }
    }
    Ok(all)
}

/// Those whose worktree is still there. With their workspace closed, that is all that is left of them.
pub fn closed_ones(project: &Project) -> Result<Vec<String>> {
    if project.common.is_none() {
        return Ok(vec![]);
    }
    let list = git::At(&project.folder).worktrees()?;
    let is_one = |(folder, who): &(&str, &str)| is_coordinators(who) && *folder != project.folder && Path::new(folder).is_dir();
    Ok(worktrees(&list).into_iter().filter(is_one).map(|(_, who)| who.to_owned()).collect())
}

/// Goes to a coordinator of the project that runs with all it needs. False if there is none.
pub fn goes_to_running(project: &Project) -> bool {
    let is_complete = |pane: &str| Front::of(pane).is_some_and(|front| front.is_complete());
    open_ones(project).unwrap_or_default().iter().any(|one| {
        let panes = herdr::panes(&one.space).unwrap_or_default();
        let mut its = panes.iter().filter(|pane| pane.agent.as_deref() == Some(COORDINATORS));
        its.any(|pane| is_complete(&pane.id) && herdr::goes_to(&pane.id).is_ok())
    })
}

/// Waits a moment for the shell of a pane that has just opened: nothing starts in one that isn't at its prompt.
pub fn awaits_prompt(pane: &str) {
    for _ in 0..20 {
        if ask::prompt::is_at_prompt(pane) {
            return;
        }
        ask::pause(Duration::from_millis(500));
    }
}

/// What keeps a first coordinator from starting there.
pub fn cant_start(project: &Project) -> Option<Cant> {
    let folder = project.folder.as_str();
    if folder == "/" || real(&crate::home().to_string_lossy()).as_deref() == Some(folder) {
        return Some(Cant::NoProject);
    }
    if let Some(tool) = ["herdr", "jq", "git", COORDINATORS].into_iter().find(|tool| !ask::has(tool)) {
        return Some(Cant::NotInstalled(tool));
    }
    (project.common.is_some() && !has_commit(project)).then_some(Cant::NoCommit)
}

pub fn has_commit(project: &Project) -> bool {
    git::At(&project.folder).commit("HEAD^{commit}").is_some()
}

/// Whether something is set for this project alone.
pub fn has_settings(project: &Project) -> bool {
    Settings::of(&project.folder, project.common.is_some()).is_ok_and(|settings| settings.has_own())
}
