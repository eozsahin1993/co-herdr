//! An agent, as herdr lists it: a coordinator, a lead or a worker.

use crate::text::clean;
use serde_json::Value;

#[derive(Default)]
pub struct Agent {
    pub space: Option<String>,
    pub tab: Option<String>,
    pub pane: Option<String>,
    pub name: Option<String>,
    pub status: Option<String>,
    /// Which one it is, such as claude.
    pub kind: Option<String>,
    pub cwd: String,
    pub session: String,
    pub title: String,
    /// How often its status changed.
    pub changes: Value,
    /// How many of its turns are over, as herdr counts them.
    pub turns: Option<i64>,
    /// The processes of the agents whose reviewers read its topic now, from the labels of the heel-review
    /// skill's review.sh. A label can stay behind, so each counts only as long as that process lives.
    pub reviewers: Vec<String>,
}

impl Agent {
    pub fn is_blocked(&self) -> bool {
        self.status.as_deref() == Some("blocked")
    }

    pub fn is_working(&self) -> bool {
        self.status.as_deref() == Some("working")
    }

    /// Whether it's in the middle of something.
    pub fn is_busy(&self) -> bool {
        self.is_working() || self.is_blocked()
    }

    pub fn is_coordinator(&self) -> bool {
        self.name.as_deref().unwrap_or_default().ends_with("-coord")
    }

    /// Whether it sits beside the coordinator, in its workspace: where there are no worktrees, that is where they are.
    pub fn is_beside(&self, space: Option<&str>) -> bool {
        self.space.as_deref() == space && !self.is_coordinator()
    }

    /// What it's called where it stands for a topic of its own.
    pub fn shown_name(&self) -> String {
        clean(self.name.as_deref().filter(|name| !name.is_empty()).unwrap_or("unnamed"))
    }

    /// A worker's name without its lead's in front, as start-worker.sh puts it there.
    pub fn short(&self, lead: Option<&Agent>) -> &str {
        let name = self.name.as_deref().unwrap_or("unnamed");
        let lead = lead.and_then(|lead| lead.name.as_deref()).unwrap_or_default();
        name.strip_prefix(lead).and_then(|rest| rest.strip_prefix('-')).filter(|_| !lead.is_empty()).unwrap_or(name)
    }
}
