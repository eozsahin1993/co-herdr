//! What runs below the agents: herdr says which shell is in a pane, and ps what there is below that.

use crate::herdr;
use crate::report::logic::testing::{Processes, Running};
use crate::system::{run, run_json};
use serde_json::{json, Value};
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
    let pid = |answer: Value| Some(answer.pointer("/result/process_info/shell_pid")?.as_i64()?.to_string());
    let asked = herdr::ask("pane.process_info", json!({"pane_id": pane})).ok().and_then(pid);
    asked.or_else(|| pid(run_json("herdr", &["pane", "process-info", "--pane", pane])?))
}
