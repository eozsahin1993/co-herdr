//! What runs below the agents: herdr says which shell is in a pane, and ps what there is below that.

use crate::ask::{herdr, run};
use crate::report::logic::testing::{Processes, Running};
use serde_json::json;
use std::collections::HashMap;

/// The shell in each pane, which herdr is asked for once. After a restart of herdr it's another one.
#[derive(Default)]
pub struct Shells(HashMap<String, String>);

impl Shells {
    /// What runs now in these panes, each with the folder of its agent.
    pub fn look(&mut self, panes: &[(&str, &str)]) -> Running {
        if panes.is_empty() {
            return Running::default();
        }
        let list = run("ps", &["x", "-ww", "-o", "pid=,ppid=,args="]).unwrap_or_default();
        let all = Processes::new(&list);
        self.0.retain(|pane, shell| all.has(shell) && panes.iter().any(|(its, _)| its == pane));
        for (pane, _) in panes {
            if !self.0.contains_key(*pane) {
                self.0.extend(shell(pane).map(|shell| ((*pane).to_owned(), shell)));
            }
        }
        all.running(panes, &self.0)
    }
}

fn shell(pane: &str) -> Option<String> {
    let command = ["pane", "process-info", "--pane", pane];
    let told = herdr::ask_or_run("pane.process_info", json!({"pane_id": pane}), &command).ok()?;
    Some(told["process_info"]["shell_pid"].as_i64()?.to_string())
}
