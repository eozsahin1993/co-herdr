//! The starts of a lead and of a worker as scripts, with the real git, the hook of the lead and the status line. All else that they say
//! and do is in dashboard/src/lead/tests/ and dashboard/src/start/tests/, and what a lead does at the limit in
//! dashboard/tests/program/queue.rs.

use crate::check::{until, Check};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::time::{Duration, Instant};

const LEAD: &str = "skills/heel-kickoff/start-lead.sh";
const WORKER: &str = "skills/heel-kickoff/start-worker.sh";
const HOOK: &str = "skills/heel-watch/hook.sh";

/// The check is the working lead of feat/x from now on, in its worktree.
fn is_lead(c: &Check, label: &str) {
    let tree = c.worktree("feat/x");
    c.workspace("w1", &tree, label);
    c.agent("feat-x", "working", &tree);
    c.cd(&tree);
    c.set("HERDR_WORKSPACE_ID", "w1");
    c.set("HERDR_PANE_ID", "w1");
}

#[test]
fn a_lead_starts_on_a_new_branch() {
    let c = Check::new();
    c.passes([LEAD, "fix/login-timeout"]);
    c.has("lead fix-login-timeout: branch fix/login-timeout from origin/main");
    c.called("agent start fix-login-timeout ");
    let tree = c.at("home/.herdr/worktrees/app/fix-login-timeout");
    assert_eq!(c.asks(["git", "-C", &tree, "branch", "--show-current"]), "fix/login-timeout");
    // Or from another one than main.
    c.passes("git checkout -q -b feat/lower");
    c.passes("git commit -q --allow-empty -m work");
    c.passes("git push -q origin feat/lower");
    c.passes([LEAD, "fix/x", "--base", "feat/lower"]);
    assert_eq!(c.commit("fix/x"), c.commit("feat/lower"));
    assert_ne!(c.commit("fix/x"), c.commit("main"));
}

/// With the conversation that its hook wrote down.
#[test]
fn a_lead_that_ended_can_go_on() {
    let c = Check::new();
    let turns = ".git/worktrees/fix-x/turns/fix-x";
    let (file, settings) =
        [".json", ".settings.json"].map(|end| c.repo.join(format!("{turns}{end}")).to_string_lossy().into_owned()).into();
    let began = json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": "abc-1"}).to_string();
    c.passes([LEAD, "fix/x", "--model", "sonnet"]);
    c.with(&began, HOOK);
    assert!(!c.has_file(&file), "without TURN_FILE it wrote there");
    c.exits(1, [LEAD, "fix/x", "--again", "w1"]);
    c.has("nothing says which conversation was fix-x's");
    c.with(&began, [&format!("TURN_FILE={file}"), HOOK]);
    let rect = json!({"x": 0, "y": 0, "width": 300, "height": 80});
    let pane = json!({"pane_id": "w1", "cwd": c.at("home/.herdr/worktrees/app/fix-x"), "workspace_id": "wNew", "tab_id": "t", "runs": "", "rect": rect});
    c.write("fake/panes", format!("{pane}\n"));
    c.write(format!("{file}.unknown.a"), ""); // its last turn couldn't be written down
    c.passes([LEAD, "fix/x", "--again", "w1", "--model", "opus"]);
    c.has("lead fix-x: continued in pane w1");
    let args = format!("--resume abc-1 --permission-mode auto --model opus --settings {settings}");
    c.called(&format!("herdr agent start fix-x --kind claude --pane w1 -- {args}"));
}

/// In a tab of its lead's worktree. The status line comes from its own script, which an installed Heel has.
#[test]
fn a_worker_starts_with_settings_of_its_own() {
    let c = Check::new();
    fs::create_dir_all(c.at("home/.config/heel")).unwrap();
    symlink(c.at("heel/dashboard"), c.at("home/.config/heel/dashboard")).unwrap();
    is_lead(&c, "feat-x");
    c.passes([WORKER, "tests"]);
    c.has("worker feat-x-tests: tab tNew (tests), pane pNew, permissions auto, model default");
    let tree = c.at("worktrees/feat-x");
    c.called(&format!("herdr tab create --workspace w1 --cwd {tree} --label tests --env HEEL_WORKER=1 --no-focus"));
    let calls = c.text("fake/calls");
    let file = calls
        .lines()
        .find_map(|call| call.strip_prefix("herdr agent start feat-x-tests ")?.split_once(" --settings "))
        .expect("none")
        .1;
    let settings: Value = serde_json::from_str(&c.text(file)).unwrap();
    assert_eq!(
        (&settings["statusLine"]["command"], &settings["preferredNotifChannel"], &settings["permissions"]),
        (
            &json!("~/.config/heel/dashboard/status-line.sh"),
            &json!("notifications_disabled"),
            &json!({"deny": ["AskUserQuestion"]})
        )
    );
}

/// start-worker.sh once started leads, and a coordinator from then still calls it with <type>/<slug>. From a lead that is a slip.
#[test]
fn a_name_with_a_slash_starts_a_lead_only_for_a_coordinator() {
    let c = Check::new();
    is_lead(&c, "feat-x");
    c.exits(1, [WORKER, "tests/exporter"]);
    c.has("one short word");
    c.exits(1, "git show-ref --verify --quiet refs/heads/tests/exporter");
    c.not_called("agent start");
    let c = Check::new();
    is_lead(&c, "web-coord");
    c.passes([WORKER, "fix/y"]);
    c.has("lead fix-y: branch fix/y from origin/main");
}

/// The order in herdr's sidebar is only looks, so nothing is said of a herdr that can't be told of it. Each has one to tell it of: the
/// new one comes last, and the coordinator belongs before the topic.
#[test]
fn a_start_goes_on_without_the_order() {
    let c = Check::new();
    c.write("home/.config/heel/coordinator.md", "role\n");
    c.write("fake/lists-new", "");
    c.workspace("w1", &c.worktree("feat/a"), "feat-a");
    c.set("HERDR_SOCKET_PATH", c.at("nowhere"));
    for (start, called) in [
        (vec!["bin/heel", "web", &*c.repo.to_string_lossy()], "agent prompt web-coord"),
        (vec![LEAD, "fix/x"], "agent start fix-x "),
        (vec!["skills/heel-kickoff/order.sh", "w1"], ""),
    ] {
        c.passes(&*start);
        c.lacks("nowhere");
        c.lacks("No such file");
        c.called(called);
    }
    assert_eq!(c.out(), "");
}

/// As after a `git pull` that changed the program. The order in herdr's sidebar is only looks, so a start doesn't wait for it: the program
/// comes in the background, for the next time.
#[test]
fn the_order_doesnt_wait_for_the_program() {
    let c = Check::new();
    let program = c.is_set("HEEL");
    c.remove(&program);
    c.set("HEEL_PANES_URL", format!("file://{}", c.at("published")));
    c.script(
        "curl",
        &format!(
            "#!/bin/sh\n: >'{0}/asked'\nuntil [ -e '{0}/enough' ] || [ ! -e '{0}/home' ]; do sleep 0.05; done\nexit 1\n",
            c.t.display()
        ),
    );
    let began = Instant::now();
    c.passes("skills/heel-kickoff/order.sh w1");
    assert_eq!(c.out(), "");
    until("it's fetched", || c.has_file("asked"));
    assert!(began.elapsed() < Duration::from_secs(30) && !c.has_file("heel/dashboard/bin/failed"), "it waited for it");
    // It would make its folder again after the check.
    c.write("enough", "");
    until("the download is given up", || c.has_file("heel/dashboard/bin/failed"));
}
