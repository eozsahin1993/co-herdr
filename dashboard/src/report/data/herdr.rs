//! What herdr lists: its workspaces, their tabs, and the agents.

use crate::herdr;
use crate::report::logic::agents::{Agent, Space, Tab};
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

impl Tab {
    fn new(tab: &Value) -> Self {
        Tab { id: tab["tab_id"].as_str().map(str::to_owned), number: tab["number"].as_i64() }
    }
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
