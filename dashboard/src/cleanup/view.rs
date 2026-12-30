//! What /heel cleanup says.

use super::logic::Kind;

pub const USAGE: &str = "usage: cleanup.sh [<topic>] | --drop <state>";

const HERE_INSTEAD: &str =
    "To clean up one topic, type /heel cleanup in its lead's chat. For every finished one, or /heel cleanup \
                            <topic>, type it in the coordinator's chat.";

// --- Why nothing goes ---

pub fn nothing(why: &str) -> String {
    format!("Nothing was removed: {why}")
}

pub const NOTHING: &str = "Nothing was removed.";
pub const SEVERAL: &str = "name one topic at a time, as the report shows it.";
pub const WORKERS_TAB: &str =
    "this is a worker's tab, and the topic is its lead's. Type /heel cleanup in the first tab, lead. To close \
                               only this tab, use herdr's own keys.";
pub const NO_SUCH_SPACE: &str = "herdr doesn't know this workspace.";
pub const NOT_FROM_HERE: &str = "to drop a topic from here, use the heel-cleanup skill's sweep.sh --drop <topic> <state>.";
pub const NO_PANE: &str = "herdr didn't say which pane this is.";
pub const CANT_LOOK: &str = "couldn't look at what is still open: see above.";
pub const IS_ANOTHER: &str = "it isn't as the user saw it any more.";

pub fn no_herdr() -> String {
    format!("this session isn't in herdr. {HERE_INSTEAD}")
}

/// For one that has no topic to clean up.
pub fn no_topic(kind: &Kind) -> String {
    match kind {
        Kind::NoRepo => "this project has no repository, so its topics have no worktrees.".to_owned(),
        Kind::General => format!("this is the general session, which has no topic. {HERE_INSTEAD}"),
        _ => format!("this session isn't in a topic's worktree. {HERE_INSTEAD}"),
    }
}

pub fn only_its_own(label: &str, topic: &str) -> String {
    format!(
        "this is the lead of {label}, which cleans up only that. For {topic}, type /heel cleanup {topic} in the coordinator's chat."
    )
}

// --- In the coordinator, and in a topic ---

pub const COORDINATOR: &str = "This is the coordinator.";
pub const NO_TOPICS: &str = "No topic has a worktree.";
pub const LATER: &str =
    "It goes as soon as your turn is over: the worktree, its tabs with this session, and its branch. Say so in one \
                         line, and end your turn.";

// --- Once the turn is over, for the log and for the user ---

pub const WORKS_ON: &str = "its lead went on working. Type /heel cleanup there again";
pub const WENT_ON: &str = "its lead went on after /heel cleanup. Type it there again";
pub const FAILED: &str = "the cleanup failed";

pub fn did(when: &str, what: &str) -> String {
    format!("{when} {what}")
}

pub fn stays(when: &str, label: &str, why: &str) -> String {
    format!("{when} {label} stays: {why}")
}

pub fn title(label: &str) -> String {
    format!("{label} wasn't cleaned up")
}
