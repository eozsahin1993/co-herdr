//! order.sh in a made-up world. That each kind of start puts them in order is in the tests of init, lead, open and
//! resume, which use the first functions here, too.

use super::in_order;
use crate::world::World;
use serde_json::json;

/// A workspace with that label, of the project app or of another one.
fn space(w: &World, id: &str, label: &str, common: &str) {
    let worktree = json!({"is_linked_worktree": true, "repo_key": common, "checkout_path": format!("/worktrees/{id}")});
    w.list("workspaces").push(json!({"workspace_id": id, "label": label, "worktree": worktree}));
}

pub fn ours(w: &World, id: &str, label: &str) {
    space(w, id, label, &w.common());
}

pub fn other(w: &World, id: &str, label: &str) {
    space(w, id, label, "/code/other/.git");
}

/// The sidebar, from the top.
pub fn sidebar(w: &World) -> String {
    let all = w.list("workspaces");
    all.iter().map(|space| space["workspace_id"].as_str().unwrap()).collect::<Vec<_>>().join(" ")
}

#[test]
fn general_goes_first_and_then_the_coordinator() {
    for (label, coordinator) in [("general", "coordinator"), ("general", "web-coord")] {
        let w = World::new();
        other(&w, "o1", "o1");
        ours(&w, "a", "a");
        other(&w, "o2", "coordinator");
        ours(&w, "b", "b");
        other(&w, "o3", "o3");
        ours(&w, "c", coordinator);
        ours(&w, "g", label);
        in_order("b");
        assert_eq!(sidebar(&w), "o1 g c a o2 b o3");
        assert_eq!(w.called("workspace.move_block"), 1);
        in_order("b");
        assert_eq!(w.called("workspace.move_block"), 1);
    }
}

#[test]
fn what_is_in_order_is_not_moved() {
    let w = World::new();
    other(&w, "o1", "o1");
    ours(&w, "g", "general");
    other(&w, "o2", "o2");
    ours(&w, "c", "coordinator");
    ours(&w, "a", "a");
    // Neither for a workspace that is no project's, or isn't there.
    w.list("workspaces").push(json!({"workspace_id": "plain", "label": "notes"}));
    w.list("workspaces").push(json!({"workspace_id": "bare"}));
    for one in ["a", "plain", "bare", "gone", ""] {
        in_order(one);
    }
    assert_eq!((w.called("workspace.move_block"), sidebar(&w).as_str()), (0, "o1 g o2 c a plain bare"));
}

#[test]
fn only_two_out_of_order_stay_where_they_are() {
    let w = World::new();
    other(&w, "o1", "o1");
    ours(&w, "c", "coordinator");
    ours(&w, "g", "general");
    in_order("c");
    // At the end, they go before nothing.
    assert_eq!(sidebar(&w), "o1 g c");
    assert_eq!(w.list("told").last().unwrap()["params"], json!({"workspace_ids": ["g", "c"]}));
    other(&w, "o2", "o2");
    w.list("workspaces").swap(1, 2);
    in_order("c");
    assert_eq!(sidebar(&w), "o1 g c o2");
}

#[test]
fn a_topic_named_general_is_a_topic() {
    let w = World::new();
    ours(&w, "a", "a");
    ours(&w, "d", "docs-foo-general");
    ours(&w, "c", "coordinator");
    in_order("d");
    assert_eq!(sidebar(&w), "c a d");
}

/// As in a clone of a repo called my-coord: the main checkout's label ends like a coordinator's.
#[test]
fn a_repo_named_coord_keeps_its_main_checkout_in_place() {
    let w = World::new();
    let worktree = json!({"is_linked_worktree": false, "repo_key": w.common(), "checkout_path": "/code/app"});
    w.list("workspaces").push(json!({"workspace_id": "main", "label": "my-coord", "worktree": worktree}));
    other(&w, "o1", "o1");
    ours(&w, "a", "a");
    ours(&w, "c", "coordinator");
    ours(&w, "g", "general");
    in_order("a");
    assert_eq!(sidebar(&w), "main o1 g c a");
}

/// Then it's just <name>-general and <name>-coord.
#[test]
fn without_a_repository_the_name_says_what_belongs_together() {
    let w = World::new();
    for (id, label) in [("x", "desk"), ("c", "desk-coord"), ("n", "notes-coord"), ("g", "desk-general")] {
        w.list("workspaces").push(json!({"workspace_id": id, "label": label}));
    }
    in_order("g");
    assert_eq!(sidebar(&w), "x g c n");
}

/// It's only looks, and a start must go on.
#[test]
fn without_herdr_nothing_happens() {
    let w = World::new();
    ours(&w, "a", "a");
    ours(&w, "g", "general");
    w.state().sets.clear();
    in_order("a");
    assert_eq!((w.called("herdr"), w.called("workspace")), (0, 0));
    let w = World::new();
    ours(&w, "a", "a");
    ours(&w, "g", "general");
    w.with("herdr-down");
    in_order("a");
    assert_eq!(sidebar(&w), "a g");
}
