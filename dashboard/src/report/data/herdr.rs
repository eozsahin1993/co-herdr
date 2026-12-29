//! What herdr lists: its workspaces, their tabs, and the agents.

use crate::herdr;
use crate::system::run_json;
use serde_json::{json, Value};

pub struct Herd {
    pub spaces: Vec<Space>,
    pub tabs: Vec<Tab>,
    pub agents: Vec<Agent>,
}

impl Herd {
    /// None if herdr doesn't answer.
    pub fn ask() -> Option<Self> {
        let (spaces, tabs, agents) = (listed("workspace")?, listed("tab")?, listed("agent")?);
        Some(Herd {
            spaces: spaces.iter().map(Space::new).collect(),
            tabs: tabs.iter().map(Tab::new).collect(),
            agents: agents.iter().map(Agent::new).collect(),
        })
    }
}

/// A workspace.
pub struct Space {
    pub id: Option<String>,
    pub label: String,
    /// The git folder of the repository that its folder is in.
    pub repo: Option<String>,
    /// Whether that's a worktree of its own, not the main checkout.
    pub linked: bool,
    pub path: Option<String>,
}

impl Space {
    fn new(space: &Value) -> Self {
        let (text, tree) = (|text: &Value| text.as_str().map(str::to_owned), &space["worktree"]);
        Space {
            id: text(&space["workspace_id"]),
            label: text(&space["label"]).unwrap_or_default(),
            repo: text(&tree["repo_key"]),
            linked: tree["is_linked_worktree"] == true,
            path: text(&tree["checkout_path"]),
        }
    }
}

pub struct Tab {
    /// Its workspace's, with a colon and more behind that.
    pub id: Option<String>,
    pub number: Option<i64>,
}

impl Tab {
    fn new(tab: &Value) -> Self {
        Tab { id: tab["tab_id"].as_str().map(str::to_owned), number: tab["number"].as_i64() }
    }
}

pub struct Agent {
    pub space: Option<String>,
    pub tab: Option<String>,
    pub pane: Option<String>,
    pub name: Option<String>,
    pub status: Option<String>,
    pub cwd: String,
    pub session: String,
    pub title: String,
    /// How often its status changed.
    pub changes: Value,
    /// The processes of the agents whose reviewers read its topic now, from the labels of the heel-review
    /// skill's review.sh. A label can stay behind, so each counts only as long as that process lives.
    pub reviewers: Vec<String>,
}

impl Agent {
    fn new(agent: &Value) -> Self {
        let text = |name: &str| agent[name].as_str().map(str::to_owned);
        Agent {
            space: text("workspace_id"),
            tab: text("tab_id"),
            pane: text("pane_id"),
            name: text("name"),
            status: text("agent_status"),
            cwd: text("cwd").unwrap_or_default(),
            session: agent["agent_session"]["value"].as_str().unwrap_or("None").to_owned(),
            title: text("terminal_title_stripped").unwrap_or_default(),
            changes: agent["state_change_seq"].clone(),
            reviewers: agent["tokens"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| name.starts_with("review_"))
                .filter_map(|(_, label)| Some(label.as_str()?.split_whitespace().next()?.to_owned()))
                .collect(),
        }
    }
}

/// herdr's workspaces, tabs or agents: from its socket, or else from its command.
fn listed(kind: &str) -> Option<Vec<Value>> {
    let rows = |answer: Value| match answer.pointer(&format!("/result/{kind}s")) {
        Some(Value::Array(rows)) => Some(rows.clone()),
        _ => None,
    };
    herdr::ask(&format!("{kind}.list"), json!({})).ok().and_then(rows).or_else(|| rows(run_json("herdr", &[kind, "list"])?))
}
