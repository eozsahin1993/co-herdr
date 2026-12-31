//! Which coordinator a workspace of herdr's belongs to, or a folder.

use crate::agents;
use crate::ask::herdr;
use crate::shared::agent::Agent;
use crate::shared::coordinator::{is_called_so, opened_in, pane_in, Coordinator, No};
use crate::shared::topic::Space;
use std::fs;

/// The one of that workspace, which for the one that this runs in is that of herdr::space().
pub fn of(space: Option<&str>) -> Result<Coordinator, No> {
    let id = space.ok_or(No::Outside)?;
    let spaces = herdr::spaces().map_err(|failed| No::Spaces(failed.why.to_string()))?;
    let space = spaces.iter().find(|space| space.id.as_deref() == Some(id)).ok_or_else(|| No::Unknown(id.to_owned()))?;
    look(id, space, &herdr::agents().map_err(|failed| No::Agents(failed.why.to_string()))?)
}

/// The one that works in that folder, in another workspace than that.
pub fn elsewhere(folder: &str, not: Option<&str>) -> Option<Coordinator> {
    let (spaces, agents) = (herdr::spaces().ok()?, herdr::agents().ok()?);
    let others = spaces.iter().filter(|space| is_called_so(space) && space.id.as_deref() != not);
    others.filter_map(|space| look(space.id.as_deref()?, space, &agents).ok()).find(|one| one.folder == folder)
}

fn look(id: &str, space: &Space, agents: &[Agent]) -> Result<Coordinator, No> {
    let pane = pane_in(space, agents, agents::COORDINATORS).ok_or(No::Another)?;
    let opened = || opened_in(pane.as_deref(), &herdr::panes(id).unwrap_or_default());
    let folder = if space.linked { space.path.clone() } else { opened() };
    let folder = folder.and_then(|folder| real(&folder)).ok_or(No::Folder)?;
    Ok(Coordinator { space: id.to_owned(), pane, folder, no_repo: !space.linked })
}

/// That folder without a link in its path. None if it's gone.
pub fn real(folder: &str) -> Option<String> {
    fs::canonicalize(folder).ok().filter(|folder| folder.is_dir()).map(|folder| folder.to_string_lossy().into_owned())
}
