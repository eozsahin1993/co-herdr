//! A coordinator, as herdr's workspace of it shows it: which pane is its own, and where it works.

use super::agent::Agent;
use super::pane::Pane;
use super::topic::Space;

pub struct Coordinator {
    pub space: String,
    /// None if it isn't clear which one that is.
    pub pane: Option<String>,
    pub folder: String,
    /// Whether it has no worktree of its own: then it's one without a code repository.
    pub no_repo: bool,
}

/// Why there is none.
#[derive(Debug, PartialEq)]
pub enum No {
    /// This runs in no workspace.
    Outside,
    Unknown(String),
    /// herdr didn't list the workspaces, and why.
    Spaces(String),
    Agents(String),
    /// The workspace is another one's.
    Another,
    Folder,
}

/// Whether a workspace is called like a coordinator's. The main checkout of a repo named like my-coord is, too.
pub fn is_called_so(space: &Space) -> bool {
    space.label == "coordinator" || space.label.ends_with("-coord")
}

/// The pane of the coordinator in that workspace, if there is one, which can be without a clear one. Its agent is <name>-coord. If herdr
/// lost that name, it's the only agent of its kind there.
pub fn pane_in(space: &Space, agents: &[Agent], kind: &str) -> Option<Option<String>> {
    let its = || agents.iter().filter(|agent| agent.space == space.id);
    let named: Vec<&Agent> = its().filter(|agent| agent.is_coordinator()).collect();
    if named.is_empty() && (space.is_main_checkout() || !is_called_so(space)) {
        return None;
    }
    let of_kind: Vec<&Agent> = its().filter(|agent| agent.kind.as_deref() == Some(kind)).collect();
    let only = |all: &[&Agent]| if let [one] = all { Some(one.pane.clone().unwrap_or_default()) } else { None };
    Some(only(&named).or_else(|| only(&of_kind)).filter(|pane| !pane.is_empty()))
}

/// The folder that one without a worktree was opened in: that of its own pane, or else of one of ours beside it.
pub fn opened_in(pane: Option<&str>, panes: &[Pane]) -> Option<String> {
    let own = panes.iter().filter(|one| Some(one.id.as_str()) == pane);
    let ours = ["report", "usage"].into_iter().flat_map(|name| panes.iter().filter(move |one| one.is_called(name)));
    own.chain(ours).find_map(|one| one.cwd.clone())
}
