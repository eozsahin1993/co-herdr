//! What the report sends for herdr's sidebar, in a made-up world. With the lines that sidebar.sh writes, and over a real
//! socket, it's in dashboard/tests/program/sidebar.rs.

use crate::world::{checks, World, BEGIN};
use serde_json::{json, Value};

/// What herdr's config has of the lines of sidebar.sh, as far as the report looks at it.
const LINES: &str = r##"
[ui.sidebar.agents]
rows = [
  ["state_icon", { token = "workspace", bold = true }, "$project"],
  [{ token = "state_text" }],  # in place of $need
  [{ token = "$stuck", fg = "#e64553" }],
  ["$working"],
]
[ui]
sidebar_width = 32
"##;
/// The lines from when they had colors of their own, and those from before $working.
const FIXED_COLORS: &str = "rows = [\n  [{ token = \"$need\", fg = \"#f7768e\" }],\n  [\"$working\"],\n]\n";
const NO_WORKING: &str = "rows = [\n  [{ token = \"$need\", fg = \"#f7768e\" }],\n]\n";

fn config(w: &World, lines: &str) {
    w.write(".config/herdr/config.toml", lines);
}

/// All that was sent for that pane or workspace, each once and in order.
fn told(w: &World, place: &str) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    for request in w.list("told").iter() {
        let its = &request["params"];
        if (its["pane_id"] == place || its["workspace_id"] == place) && !all.contains(its) {
            all.push(its.clone());
        }
    }
    all
}

/// Its tokens, if it was always sent the same ones, or null if nothing was sent.
#[track_caller]
fn tokens(w: &World, place: &str) -> Value {
    let told = told(w, place);
    assert!(told.len() < 2, "{told:?}");
    told.first().map_or(Value::Null, |told| told["tokens"].clone())
}

/// The words for its status that herdr has now: null if none were ever sent, and "none" if they were taken back.
fn words(w: &World, pane: &str) -> Value {
    let last = |told: &Value| match &told["state_labels"] {
        Value::Null => (told["clear_state_labels"] == true).then(|| json!("none")),
        words => Some(words.clone()),
    };
    told(w, pane).iter().rev().find_map(last).unwrap_or_default()
}

/// A topic's stages.
#[track_caller]
fn stage(w: &World, space: &str) -> String {
    tokens(w, space)["stage"].as_str().unwrap_or_default().to_owned()
}

/// The agent of a coordinator in another project.
fn another_projects(w: &World, status: &str) {
    w.in_tab("w9", 1, "web-coord", status);
}

#[test]
fn each_topic_gets_its_stages_on_one_line() {
    let w = World::new();
    w.settings("- Merge: me");
    for (n, (name, status)) in
        [("a", "working"), ("b", "blocked"), ("c", "done"), ("d", "idle"), ("e", "done")].iter().enumerate()
    {
        w.topic(&format!("w{}", n + 1), &format!("feat/{name}"), status);
    }
    for name in ["coordinator", "general", "web-coord"] {
        w.topic(&format!("ws-{name}"), name, "idle");
    }
    w.open("feat/c", 3, checks("SUCCESS"));
    w.passed("feat/c");
    w.mark("feat/c", "coordReview", "you");
    w.open("feat/d", 4, checks("FAILURE"));
    w.merged("feat/e", 5, checks("SUCCESS"));
    w.opens();
    w.passes(10);
    assert_eq!(stage(&w, "w1"), "▸ ◉─○─○─○─○");
    assert_eq!(stage(&w, "w2"), "! ◉─○─○─○─○");
    assert_eq!(stage(&w, "w3"), "✓ ●─●─●─●─○ YOUR REVIEW");
    assert_eq!(stage(&w, "w4"), "· ●─●─✗─○─○");
    assert_eq!(stage(&w, "w5"), "✓ ●─●─●─●─●");
    let requests = w.list("told");
    let mut methods: Vec<&str> = Vec::new();
    for request in requests.iter() {
        let params = &request["params"];
        assert_eq!((&params["source"], &params["ttl_ms"]), (&json!("heel"), &json!(15000)));
        let space = params["workspace_id"].as_str();
        assert!(!space.is_some_and(|space| space.starts_with("ws-")), "{request}");
        let method = if space.is_some() { "workspace.report_metadata" } else { "pane.report_metadata" };
        assert_eq!(request["method"], method);
        methods.push(method);
    }
    assert!(methods.contains(&"workspace.report_metadata") && methods.contains(&"pane.report_metadata"));
}

#[test]
fn leads_say_what_they_wait_for_and_workers_are_marked() {
    let w = World::new();
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "blocked");
    w.topic("w3", "feat/c", "idle");
    w.topic("w4", "feat/d", "working");
    w.in_tab("w4", 2, "feat-d-docs", "blocked");
    another_projects(&w, "blocked");
    w.open("feat/c", 3, checks("SUCCESS"));
    w.passed("feat/c");
    w.opens();
    w.passes(10);
    assert_eq!(tokens(&w, "w1:p1"), Value::Null);
    assert_eq!(tokens(&w, "w2:p1"), json!({"need": "waits on you", "first": "1"}));
    assert_eq!(tokens(&w, "w3:p1"), json!({"need": "#3 for your review", "first": "2"}));
    assert_eq!(tokens(&w, "w4:p1"), json!({"need": "worker waits on you", "first": "1"}));
    assert_eq!(tokens(&w, "w4:p2"), json!({"role": "worker"}));
    assert_eq!(tokens(&w, "w9:p1"), json!({"first": "1"}));
    assert_eq!(w.called("agent.view.set"), 0, "the agents list stays the user's");
}

#[test]
fn a_review_without_a_pull_request_has_no_number() {
    let mut w = World::new();
    w.with("not-github");
    w.topic("w1", "feat/a", "idle");
    w.commit("feat/a");
    w.passed("feat/a");
    let report = w.opens();
    // Known to be elsewhere only once gh has said so, and its topics are asked for again 5 seconds later.
    w.passes(8);
    assert_eq!(told(&w, "w1:p1").last().unwrap()["tokens"], json!({"need": "for your review", "first": "2"}));
    assert_eq!(told(&w, "w1").last().unwrap()["tokens"]["stage"], "· ●─●─○ YOUR REVIEW");
    w.shows(&*report, 113, 22);
    w.has("not on GitHub");
}

#[test]
fn lines_with_fixed_colors_still_get_what_they_ask_for() {
    let w = World::new();
    config(&w, FIXED_COLORS);
    w.topic("w1", "feat/a", "working");
    let report = w.opens();
    w.passes(725); // it was open before
    drop(report);
    w.closes("app");
    w.list("told").clear();
    w.topic("w2", "feat/b", "working");
    w.topic("w3", "feat/c", "idle");
    w.topic("w4", "feat/d", "blocked");
    w.topic("w5", "feat/e", "working");
    w.in_tab("w5", 2, "feat-e-docs", "blocked");
    w.topic("w6", "feat/f", "idle");
    w.open("feat/f", 6, checks("SUCCESS"));
    w.passed("feat/f");
    another_projects(&w, "working");
    w.opens();
    w.passes(5);
    assert_eq!(tokens(&w, "w1:p1"), json!({"need": null, "first": null, "working": "working · 12m"}));
    assert_eq!(tokens(&w, "w2:p1"), json!({"need": null, "first": null, "working": "working"}));
    assert_eq!(tokens(&w, "w3:p1"), Value::Null);
    assert_eq!(tokens(&w, "w4:p1"), json!({"need": "waits on you", "first": "1", "working": null}));
    assert_eq!(tokens(&w, "w5:p1"), json!({"need": "worker waits on you", "first": "1", "working": null}));
    assert_eq!(tokens(&w, "w6:p1"), json!({"need": "#6 for your review", "first": "2", "working": null}));
    assert_eq!(tokens(&w, "w9:p1"), Value::Null, "a coordinator only shows if it waits");
    assert_eq!(told(&w, "w1").len(), 0, "and no stages: these lines don't show them");
}

#[test]
fn what_a_lead_waits_for_are_herdrs_words_for_its_status() {
    let w = World::new();
    config(&w, LINES);
    for (n, (name, status)) in
        [("a", "working"), ("b", "blocked"), ("c", "idle"), ("d", "done"), ("e", "working")].iter().enumerate()
    {
        w.topic(&format!("w{}", n + 1), &format!("feat/{name}"), status);
    }
    w.open("feat/d", 6, checks("SUCCESS"));
    w.passed("feat/d");
    w.in_tab("w5", 2, "feat-e-docs", "working");
    w.in_tab("w5", 3, "feat-e-tests", "blocked");
    another_projects(&w, "blocked");
    w.opens();
    w.passes(10);
    let both = |pane| (tokens(&w, pane), words(&w, pane));
    assert_eq!(both("w1:p1"), (json!({"first": null, "working": "working", "stuck": null, "project": "app"}), json!("none")));
    let waits = json!({"first": "1", "working": null, "stuck": null, "project": "app"});
    assert_eq!(both("w2:p1"), (waits, json!({"blocked": "waits on you"})));
    assert_eq!(both("w3:p1"), (Value::Null, Value::Null));
    // In the color of its dot: teal while nobody has looked, then green.
    let review = json!({"done": "#6 for your review", "idle": "#6 for your review"});
    assert_eq!(both("w4:p1"), (json!({"first": "2", "working": null, "stuck": null, "project": "app"}), review));
    // A worker that waits is on the list itself, red, in place of its lead that works.
    assert_eq!(both("w5:p1"), (Value::Null, Value::Null));
    assert_eq!(both("w5:p2"), (json!({"role": "worker"}), json!("none")));
    let asks = json!({"first": "1", "role": null, "project": "app"});
    assert_eq!(both("w5:p3"), (asks, json!({"blocked": "worker waits on you"})));
    // Nothing of the words of an agent of another project: its own report may have sent some.
    assert_eq!(both("w9:p1"), (json!({"first": "1"}), Value::Null));
}

/// Below what waits on the user, and above the leads that work, as those have no $first.
#[test]
fn a_lead_that_has_handed_over_says_so() {
    let w = World::new();
    config(&w, LINES);
    let mut cases = vec![("a", "ready"), ("b", "stuck"), ("c", "answered")];
    cases.extend(["d", "e", "f", "g", "h", "i"].map(|name| (name, "ready")));
    for (n, (name, state)) in cases.iter().enumerate() {
        let branch = format!("feat/{name}");
        w.topic(&format!("w{}", n + 1), &branch, if *name == "e" { "working" } else { "idle" });
        let turn = json!({"n": 1, "ended": BEGIN, "how": "done"});
        let handover = json!({"state": state, "at": BEGIN, "turn": 1, "commit": w.head(&branch)});
        let agent = format!("feat-{name}");
        let all = json!({"version": 1, "agent": agent, "pid": std::process::id(), "turn": turn, "handover": handover});
        w.notes(&branch, &agent, &all.to_string());
    }
    w.open("feat/a", 7, checks("SUCCESS"));
    // For the user's review, on hold, merged, and with CI that failed since.
    w.open("feat/d", 8, checks("SUCCESS"));
    w.passed("feat/d");
    w.open("feat/f", 9, checks("SUCCESS"));
    w.mark("feat/f", "coordHold", "true");
    w.merged("feat/g", 10, checks("SUCCESS"));
    w.open("feat/h", 11, checks("FAILURE"));
    w.opens();
    w.passes(10);
    let both = |pane| (tokens(&w, pane)["first"].clone(), words(&w, pane));
    let says = |words: &str| json!({"done": words, "idle": words});
    assert_eq!(both("w1:p1"), (json!("4"), says("#7 ready")));
    assert_eq!(both("w9:p1"), (json!("4"), says("ready")));
    assert_eq!(both("w4:p1"), (json!("2"), says("#8 for your review")));
    assert_eq!(both("w5:p1"), (Value::Null, json!("none")));
    // One that is stuck is above those. Not in the words for its status, as herdr has them in its color, which is never red.
    assert_eq!(both("w2:p1"), (json!("3"), json!("none")));
    for pane in ["w3:p1", "w6:p1", "w7:p1", "w8:p1"] {
        assert_eq!(both(pane), (Value::Null, Value::Null), "{pane}");
    }
    // Nor if herdr doesn't know how it stands: the words are for a status.
    w.agent("w9:p1", json!({"agent_status": "unknown"}));
    // Once it goes on, it's one of those that work.
    w.agent("w1:p1", json!({"agent_status": "working"}));
    w.passes(10);
    assert_eq!(words(&w, "w1:p1"), "none");
    for pane in ["w1:p1", "w9:p1"] {
        assert_eq!(told(&w, pane).last().unwrap()["tokens"]["first"], Value::Null, "{pane}");
    }
}

/// In a token of its own, as that can be red. Until the config has it, only the report says that a lead is stuck.
#[test]
fn a_stuck_lead_is_red_or_not_there() {
    for has_row in [true, false] {
        let w = World::new();
        let lines: String = LINES.split_inclusive('\n').filter(|line| has_row || !line.contains("$stuck")).collect();
        config(&w, &lines);
        let cases =
            [("a", "idle"), ("b", "done"), ("c", "idle"), ("d", "idle"), ("e", "blocked"), ("f", "working"), ("g", "unknown")];
        for (n, (name, status)) in cases.iter().enumerate() {
            let branch = format!("feat/{name}");
            w.topic(&format!("w{}", n + 1), &branch, status);
            let turn = json!({"n": 1, "ended": BEGIN, "how": "done"});
            let handover = json!({"state": "stuck", "at": BEGIN, "turn": 1, "commit": w.head(&branch)});
            let agent = format!("feat-{name}");
            let all = json!({"version": 1, "agent": agent, "pid": std::process::id(), "turn": turn, "handover": handover});
            w.notes(&branch, &agent, &all.to_string());
        }
        w.open("feat/b", 7, checks("FAILURE"));
        // One that got stuck after the merge, and one for the user's review.
        w.merged("feat/c", 8, json!({"mergedAt": "2026-03-01T00:00:00Z"}));
        w.open("feat/d", 9, checks("SUCCESS"));
        w.passed("feat/d");
        w.opens();
        w.passes(10);
        let stuck = |words: &str| {
            let tokens = json!({"first": "3", "stuck": words, "working": null, "project": "app"});
            if has_row {
                (tokens, json!("none"))
            } else {
                (Value::Null, Value::Null)
            }
        };
        let both = |pane| (tokens(&w, pane), words(&w, pane));
        assert_eq!(both("w1:p1"), stuck("stuck"));
        assert_eq!(both("w2:p1"), stuck("#7 stuck"));
        assert_eq!(both("w3:p1"), stuck("stuck"), "not with the number of the merged one");
        assert_eq!(both("w7:p1"), stuck("stuck"), "whatever herdr's status is");
        for (pane, first) in [("w4:p1", json!("2")), ("w5:p1", json!("1")), ("w6:p1", Value::Null)] {
            let its = tokens(&w, pane);
            assert_eq!((&its["first"], &its["stuck"]), (&first, &Value::Null), "{pane}");
        }
        // Once it goes on, that is taken back.
        w.agent("w1:p1", json!({"agent_status": "working"}));
        w.passes(10);
        let last = told(&w, "w1:p1").pop().unwrap()["tokens"].clone();
        assert_eq!((&last["first"], &last["stuck"], &last["working"]), (&Value::Null, &Value::Null, &json!("working")));
    }
}

/// Its worker's question goes before it, and the report follows herdr's config while it runs.
#[test]
fn a_stuck_lead_gives_way_and_comes_back() {
    let w = World::new();
    config(&w, LINES);
    w.topic("w1", "feat/a", "idle");
    let turn = json!({"n": 1, "ended": BEGIN, "how": "done"});
    let handover = json!({"state": "stuck", "at": BEGIN, "turn": 1, "commit": w.head("feat/a")});
    let all = json!({"version": 1, "agent": "feat-a", "pid": std::process::id(), "turn": turn, "handover": handover});
    w.notes("feat/a", "feat-a", &all.to_string());
    w.in_tab("w1", 2, "feat-a-tests", "idle");
    w.opens();
    let last = |pane: &str| {
        let its = told(&w, pane).pop().map_or(Value::Null, |told| told["tokens"].clone());
        (its["first"].clone(), its["stuck"].clone())
    };
    let is_stuck = (json!("3"), json!("stuck"));
    let is_out = (Value::Null, Value::Null);
    w.passes(10);
    assert_eq!((last("w1:p1"), last("w1:p2")), (is_stuck.clone(), is_out.clone()));
    w.agent("w1:p2", json!({"agent_status": "blocked"}));
    w.passes(10);
    assert_eq!((last("w1:p1"), last("w1:p2")), (is_out.clone(), (json!("1"), Value::Null)));
    w.agent("w1:p2", json!({"agent_status": "idle"}));
    w.passes(70);
    let from = w.list("told").len();
    w.passes(10);
    let now = |from: usize| -> Vec<Value> {
        let all = w.list("told")[from..].to_vec();
        all.iter().filter(|one| one["params"]["pane_id"] == "w1:p1").map(|one| one["params"]["tokens"]["stuck"].clone()).collect()
    };
    assert!(!now(from).is_empty() && now(from).iter().all(|its| its == "stuck"), "{:?}", now(from));
    // The user takes the row out.
    config(&w, &LINES.replace("  [{ token = \"$stuck\", fg = \"#e64553\" }],\n", ""));
    w.passes(70);
    let from = w.list("told").len();
    w.passes(10);
    assert!(now(from).iter().all(Value::is_null), "{:?}", now(from));
}

/// $need is in the color of what waits on the user.
#[test]
fn a_handover_isnt_said_in_fixed_colors() {
    let w = World::new();
    config(&w, FIXED_COLORS);
    w.topic("w1", "feat/a", "idle");
    let turn = json!({"n": 1, "ended": BEGIN, "how": "done"});
    let handover = json!({"state": "ready", "at": BEGIN, "turn": 1, "commit": w.head("feat/a")});
    let all = json!({"version": 1, "agent": "feat-a", "pid": std::process::id(), "turn": turn, "handover": handover});
    w.notes("feat/a", "feat-a", &all.to_string());
    w.opens();
    w.passes(10);
    assert_eq!(tokens(&w, "w1:p1"), Value::Null);
}

#[test]
fn two_projects_leave_each_others_words_alone() {
    let w = World::new();
    config(&w, LINES);
    w.topic("w1", "feat/a", "blocked");
    w.topic("w2", "feat/b", "working");
    // Another project, with a worker that waits, and an agent that is in neither of them.
    w.goes_to("web");
    w.topic("w3", "feat/c", "blocked");
    w.topic("w4", "feat/d", "working");
    w.in_tab("w4", 2, "feat-d-tests", "blocked");
    w.in_tab("w9", 1, "notes", "blocked");
    w.opens();
    w.goes_to("app");
    w.opens();
    let both_said = || {
        assert_eq!(words(&w, "w1:p1"), json!({"blocked": "waits on you"}));
        assert_eq!(words(&w, "w3:p1"), json!({"blocked": "waits on you"}));
        assert_eq!(words(&w, "w4:p2"), json!({"blocked": "worker waits on you"}));
    };
    w.passes(7); // each line goes out again every 5 seconds
    both_said();
    // One of them ends: the other goes on for its own, and doesn't touch what is left of the first.
    w.closes("web");
    let before = w.list("told").len();
    w.passes(7);
    both_said();
    let of = |from: usize, name: &str| -> Vec<String> {
        let all = w.list("told")[from..].to_vec();
        let its = all.iter().map(|request| &request["params"]).filter(|params| !params[name].is_null());
        let mut panes: Vec<String> = its.filter_map(|params| Some(params["pane_id"].as_str()?.to_owned())).collect();
        panes.sort();
        panes.dedup();
        panes
    };
    assert_eq!(of(0, "clear_state_labels"), ["w2:p1"]);
    assert_eq!(of(before, "state_labels"), ["w1:p1"]);
    // Both say of every agent that waits that it goes on top, also of the one in neither.
    assert_eq!(tokens(&w, "w9:p1"), json!({"first": "1"}));
    assert!(w.list("told").iter().filter(|request| request["params"]["pane_id"] == "w9:p1").count() >= 4);
    // A lead's project is that of its own report, also on the worker that waits in its place.
    let projects =
        |pane| told(&w, pane).iter().filter_map(|told| Some(told["tokens"]["project"].as_str()?.to_owned())).collect::<Vec<_>>();
    for (pane, project) in [("w1:p1", "app"), ("w2:p1", "app"), ("w3:p1", "web"), ("w4:p2", "web")] {
        assert_eq!(projects(pane), [project], "{pane}");
    }
    assert!(projects("w4:p1").is_empty() && projects("w9:p1").is_empty());
}

#[test]
fn without_the_line_for_it_working_leads_are_not_listed() {
    let w = World::new();
    config(&w, NO_WORKING);
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "blocked");
    w.opens();
    w.passes(5);
    assert_eq!(tokens(&w, "w1:p1"), Value::Null);
    assert_eq!(tokens(&w, "w2:p1"), json!({"need": "waits on you", "first": "1"}));
}

#[test]
fn a_worker_without_its_lead_shows_as_itself() {
    let w = World::new();
    w.space("w1", "feat/a");
    w.in_tab("w1", 2, "feat-a-tests", "blocked");
    w.opens();
    w.passes(5);
    assert_eq!(tokens(&w, "w1:p2"), json!({"first": "1"}));
}

#[test]
fn a_hidden_report_keeps_the_sidebar_up_to_date() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    let report = w.opens();
    w.shown.set(false);
    w.passes(4);
    assert_eq!(tokens(&w, "w1:p1"), Value::Null);
    w.agent("w1:p1", json!({"agent_status": "blocked"}));
    w.passes(6);
    assert_eq!(tokens(&w, "w1:p1")["need"], "waits on you");
    w.shows(&*report, 113, 22);
    w.has("waits for your answer");
}

#[test]
fn github_out_of_reach_is_not_shown_as_a_stage() {
    let w = World::new();
    w.topic("w1", "feat/a", "blocked");
    w.open("feat/a", 1, checks("SUCCESS"));
    w.with("gh-down");
    w.opens();
    w.passes(5);
    assert_eq!(stage(&w, "w1"), "! ?─?─?─?");
    // Once it was read, a line stays as it was then.
    w.without("gh-down");
    w.topic("w2", "feat/b", "working");
    w.passes(125); // it's read every two minutes
    w.with("gh-down");
    w.list("told").clear();
    w.passes(125);
    assert_eq!((stage(&w, "w1"), stage(&w, "w2")), ("! ●─●─●─◉─○".to_owned(), "▸ ◉─○─○─○─○".to_owned()));
}

#[test]
fn only_one_report_of_a_repo_sends() {
    let w = World::new();
    w.topic("w1", "feat/a", "idle");
    let sent = || w.list("told").len();
    w.opens();
    w.passes(4);
    assert_eq!((sent(), stage(&w, "w1")), (1, "· ◉─○─○─○".to_owned()), "an unchanged line goes out every 5 seconds");
    w.opens();
    w.passes(4);
    assert_eq!(sent(), 2);
    w.closes("app");
    w.opens(); // and the next one can
    w.passes(0);
    assert_eq!(sent(), 3);
}

#[test]
fn a_herdr_without_it_is_not_asked_again_at_once() {
    let mut w = World::new();
    w.with("refuses");
    w.topic("w1", "feat/a", "working");
    let report = w.opens();
    w.passes(55);
    assert_eq!(w.list("told").len(), 1);
    w.passes(10);
    assert_eq!(w.list("told").len(), 2, "it may be a new one by then");
    w.shows(&*report, 113, 22);
    w.has("feat-a");
}

#[test]
fn a_pane_that_was_just_closed_holds_nothing_up() {
    let w = World::new();
    w.topic("w1", "feat/a", "blocked");
    w.topic("w2", "feat/b", "blocked");
    w.says("closed", "w1:p1");
    w.opens();
    w.passes(5);
    assert_eq!(tokens(&w, "w2:p1")["first"], "1");
}

/// What it had runs out by itself.
#[test]
fn a_report_that_cant_send_any_more_says_so() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    let report = w.opens();
    w.passes(5);
    w.state().breaks = "workspace.report_metadata";
    w.passes(6);
    w.shows(&*report, 113, 22);
    w.lacks("broke off"); // once can be by chance
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.has("1 open · herdr's sidebar gets no lines, as sending them broke off");
    w.has("feat-a");
    w.state().breaks = "";
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.lacks("broke off");
}

/// As herdr forgets it when it's restarted.
#[test]
fn the_agents_list_is_asked_for_again_each_minute() {
    let w = World::new();
    config(&w, LINES);
    w.topic("w1", "feat/a", "working");
    w.opens();
    w.passes(130);
    assert_eq!(w.called("agent.view.set"), 3);
}

#[test]
fn once_and_a_folder_without_a_repository_send_nothing() {
    use crate::{pane::Screen, report::Report};
    use std::sync::Arc;
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    w.report(113, 22);
    w.state().sets.insert("HERDR_WORKSPACE_ID", "w1".to_owned());
    let report = Arc::new(Report::new("desk", None, Arc::clone(&w.shown)));
    Arc::clone(&report).start();
    w.passes(10);
    w.shows(&*report, 113, 22);
    w.has("feat-a");
    assert_eq!(w.list("told").len(), 0);
}
