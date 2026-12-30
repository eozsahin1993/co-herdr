//! Which workspaces have to move. herdr lists new worktrees last. Only general and the coordinator move, to where the project's first
//! workspace is, so other projects keep their place, and the topics theirs among themselves.

use crate::shared::topic::Space;

/// These, in this order, go before that one, or to the end.
#[derive(Debug, PartialEq)]
pub struct Move {
    pub these: Vec<String>,
    pub before: Option<String>,
}

/// None if all is in order, or it's no project's.
pub fn moves(all: &[Space], one: &str) -> Option<Move> {
    let is = |space: &Space, id: &str| space.id.as_deref() == Some(id);
    let project = all.iter().find(|space| is(space, one)).and_then(project)?;
    let first = all.iter().position(|space| self::project(space).as_ref() == Some(&project))?;
    let now: Vec<&Space> = all.iter().filter(|space| self::project(space).as_ref() == Some(&project)).collect();
    if now.is_sorted_by_key(|space| rank(space)) {
        return None;
    }
    let mut want = now;
    want.sort_by_key(|space| rank(space));
    let these: Vec<String> = want.iter().filter(|space| rank(space) < 2).filter_map(|space| space.id.clone()).collect();
    // The first in the whole list that they must come before.
    let before = all[first..].iter().filter_map(|space| space.id.clone()).find(|id| !these.contains(id));
    Some(Move { these, before })
}

/// General first, then the coordinator. A worktree labeled docs-foo-general is a topic, on docs/foo-general.
fn rank(space: &Space) -> u8 {
    match space.label.as_str() {
        "general" => 0,
        label if label.ends_with("-general") && !space.linked => 0,
        "coordinator" => 1,
        label if label.ends_with("-coord") => 1,
        _ => 2,
    }
}

/// What tells it from others: its repository, or without one (--no-repo) its name, as it's just <name>-general and <name>-coord then.
#[derive(PartialEq)]
enum Project<'a> {
    Repo(&'a str),
    Named(&'a str),
}

fn project(space: &Space) -> Option<Project<'_>> {
    if space.linked {
        return space.repo.as_deref().map(Project::Repo);
    }
    let label = space.label.as_str();
    let name = label.strip_suffix("-general").or_else(|| label.strip_suffix("-coord")).unwrap_or(label);
    (rank(space) < 2).then_some(Project::Named(name))
}
