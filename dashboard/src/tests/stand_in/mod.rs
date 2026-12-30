//! The made-up herdr, GitHub and Claude Code of all tests. Those in Rust have them in their world: ../world.rs. Those in shell run them as
//! commands: main.rs.

pub mod claude;
pub mod files;
pub mod github;
pub mod herdr;
pub mod said;

use files::Files;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Around a test in Rust, the home folder, git and the processes are those of whoever runs it.
#[test]
fn nothing_real_is_touched_for_a_test_in_rust() {
    let mut files = Files::default();
    files.push("workspaces", json!({"workspace_id": "w1", "label": "a", "worktree": {"checkout_path": "/nowhere"}}));
    files.push("agents", json!({"name": "a", "agent_status": "working"}));
    files.put("leads-run", "");
    files.put("lists-new", "");
    files.put("meanwhile", "exit");
    for words in [
        "herdr agent prompt a go",
        "herdr agent wait a --until idle --timeout 1",
        "herdr workspace create --cwd /nowhere --label b",
        "herdr worktree create --cwd /nowhere --branch b",
        "herdr worktree open --cwd /nowhere --branch b",
        "herdr worktree remove --workspace w1",
        "gh release download v1 --dir /nowhere",
        "claude /exit",
    ] {
        files.push("releases", json!({"tagName": "v1"}));
        let words: Vec<&str> = words.split(' ').collect();
        let run = match words[0] {
            "gh" => github::run,
            "claude" => claude::run,
            _ => herdr::run,
        };
        let stopped = catch_unwind(AssertUnwindSafe(|| run(&mut files, &words[1..]).is_some()));
        let why = stopped.expect_err(&words.join(" "));
        assert!(why.downcast_ref::<&str>().is_some_and(|why| why.starts_with("only a shell test")), "{words:?}");
    }
}

#[test]
fn a_block_of_workspaces_is_moved_as_herdr_does_it() {
    let mut files = Files::default();
    for id in ["a", "b", "c"] {
        files.push("workspaces", json!({"workspace_id": id}));
    }
    let mut code_and_order = |ids: &[&str], before: Option<&str>| {
        let mut params = json!({"workspace_ids": ids});
        if let Some(before) = before {
            params["before_workspace_id"] = json!(before);
        }
        let answer = herdr::answer(&mut files, &json!({"method": "workspace.move_block", "params": params})).unwrap();
        let order: String = files.list("workspaces").iter().filter_map(|space| space["workspace_id"].as_str()).collect();
        (answer["error"]["code"].as_str().unwrap_or_default().to_owned(), order)
    };
    let mut is = |ids: &[&str], before: Option<&str>, code: &str, order: &str| {
        assert_eq!(code_and_order(ids, before), (code.to_owned(), order.to_owned()), "{ids:?} before {before:?}");
    };
    is(&["c"], Some("a"), "", "cab");
    is(&["a", "c"], None, "", "bac");
    is(&["b"], Some("gone"), "workspace_not_found", "bac");
    is(&["b", "gone"], None, "workspace_not_found", "bac");
    is(&["b"], Some("b"), "workspace_move_block_failed", "bac");
    is(&[], Some("b"), "workspace_move_block_failed", "bac");
}
