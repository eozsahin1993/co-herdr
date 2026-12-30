//! One that has ended goes on, with the conversation that it had.

use super::{fails, path, refused, started, starts, world};
use crate::world::World;
use serde_json::{json, Value};

/// A lead that has ended, and the pane w1 in its worktree. In w2 is the main checkout.
fn ended() -> World {
    let w = world();
    starts(&["fix/x", "--model", "sonnet"]);
    let notes = w.folder().join("code/app/.git/worktrees/fix-x/turns/fix-x.json");
    w.write(
        notes.strip_prefix(w.folder()).unwrap().to_str().unwrap(),
        &json!({"version": 1, "agent": "fix-x", "session": "abc-1"}).to_string(),
    );
    pane(&w, "w1", &path(&w, "fix-x"), json!({}));
    let main = w.folder().join("code/app").to_string_lossy().into_owned();
    pane(&w, "w2", &main, json!({}));
    w
}

fn pane(w: &World, id: &str, cwd: &str, more: Value) {
    let rect = json!({"x": 0, "y": 0, "width": 300, "height": 80});
    let new = json!({"pane_id": id, "workspace_id": "wNew", "tab_id": "t", "cwd": cwd, "runs": "", "rect": rect});
    w.list("panes").retain(|pane| pane["pane_id"] != id);
    w.list("panes").push(crate::world::and(new, more));
}

#[test]
fn it_goes_on_on_another_model() {
    let w = ended();
    // What its last turn did couldn't be written down. Which conversation it was is known all the same.
    w.write("code/app/.git/worktrees/fix-x/turns/fix-x.json.unknown.1", "");
    w.settings("- Permissions: manual");
    let before = w.called("herdr worktree create");
    let folder = path(&w, "fix-x");
    let how = "Prompt it to go on. Only one that had ended by itself in the middle of its work does without";
    assert_eq!(
        starts(&["fix/x", "--again", "w1", "--model", "opus", "--effort", "high"]),
        [format!("lead fix-x: continued in pane w1, {folder}, permissions manual, model opus, effort high. {how}")]
    );
    let args = "--resume abc-1 --permission-mode manual --model opus --effort high";
    let (words, settings) = started(&w);
    assert_eq!(words, format!("herdr agent start fix-x --kind claude --pane w1 -- {args}"));
    assert_eq!(w.called("herdr worktree create"), before);
    // Also after the next restart of herdr.
    let file = w.folder().join("code/app/.git/worktrees/fix-x/turns/fix-x.settings.json");
    let again = [
        "claude",
        "--resume",
        "<conversation>",
        "--permission-mode",
        "manual",
        "--model",
        "opus",
        "--effort",
        "high",
        "--settings",
    ];
    let again: Vec<&str> = again.into_iter().chain(file.to_str()).collect();
    assert_eq!(settings["env"]["TURN_START"], json!(json!(again).to_string()));
}

/// Nothing is typed behind what the user has typed, or while something runs there.
#[test]
fn it_needs_a_free_pane_in_its_worktree() {
    let w = ended();
    let folder = path(&w, "fix-x");
    let main = w.folder().join("code/app").to_string_lossy().into_owned();
    std::fs::create_dir_all(&main).unwrap();
    let again = |pane: &str| refused(&w, &["fix/x", "--again", pane]);
    assert_eq!(again("w2"), format!("pane w2 is in {main}, not in {folder}. Nothing was started"));
    assert_eq!(again("w3"), format!("pane w3 is in no folder that herdr knows, not in {folder}. Nothing was started"));
    pane(&w, "w1", &folder, json!({"runs": "vim"}));
    assert_eq!(again("w1"), "something still runs in pane w1. Nothing was started");
    pane(&w, "w1", &folder, json!({"typed": "make deploy"}));
    let why = "something may be typed in pane w1, or it can't be told that nothing is: look there, and send it or delete it. Nothing was started";
    assert_eq!(again("w1"), why);
    // What was opened to see how a prompt looks is closed again.
    assert_eq!(w.list("panes").iter().filter(|pane| pane["cwd"] == folder.as_str()).count(), 2, "with the one it was started in");
}

/// Then no prompt is known to be empty.
#[test]
fn it_starts_nothing_if_herdr_hangs() {
    let w = ended();
    w.says("herdr-hangs", "pane split");
    assert!(refused(&w, &["fix/x", "--again", "w1"]).starts_with("something may be typed in pane w1, or it can't be told"));
}

#[test]
fn it_needs_its_conversation_and_its_worktree() {
    let w = ended();
    w.write("code/app/.git/worktrees/fix-x/turns/fix-x.json", "{}");
    let why = "nothing says which conversation was fix-x's: it was started before that was written down. Look in its pane";
    assert_eq!(refused(&w, &["fix/x", "--again", "w1"]), why);
    let none = format!("there is no worktree {}", path(&w, "fix-y"));
    assert_eq!(refused(&w, &["fix/y", "--again", "w1"]), none);
    // One that began when such a name could still be used goes on.
    assert!(refused(&w, &["try/y", "--again", "w1"]).starts_with("there is no worktree"));
    w.in_tab("wNew", 1, "fix-x", "idle");
    assert_eq!(refused(&w, &["fix/x", "--again", "w1"]), "a live herdr agent is already named fix-x");
}

#[test]
fn another_kind_goes_on_in_its_own_way_or_not_at_all() {
    let w = ended();
    w.settings("- Agent: other");
    starts(&["fix/x", "--again", "w1"]);
    assert!(started(&w).0.ends_with(" --kind other --pane w1 -- --again=abc-1 --as=lead --checks=auto"), "{}", started(&w).0);
    w.settings("- Agent: bare");
    assert_eq!(refused(&w, &["fix/x", "--again", "w1"]), "Bare can't go on with a conversation. Nothing was started");
}

#[test]
fn one_that_doesnt_come_up_is_said() {
    let w = ended();
    w.says("start-errors", "agent_not_ready\n");
    let why = "Claude didn't come up ready in pane w1 (a trust prompt?); check it with: herdr agent read fix-x";
    assert_eq!(fails(&["fix/x", "--again", "w1"]), why);
}
