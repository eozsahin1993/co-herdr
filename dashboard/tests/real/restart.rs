//! What a restart of herdr does to a session: how herdr is told to start it again, and that one that was cut off goes on. With the real
//! scripts that start one. Who goes on and who doesn't is in dashboard/src/hook/tests/restart.rs.

use crate::check::Check;
use serde_json::{json, Value};
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::process::Command;

/// What the hook is told as its turn is over.
const ENDS: &str = r#"{"hook_event_name": "Stop", "session_id": "abc-1", "background_tasks": []}"#;
const WAKES: &str = "skills/heel-watch/hook.sh begun";

/// The hook that runs beside a session that has begun: how it ends.
fn begun(c: &Check, source: &str) -> i32 {
    let input = json!({"hook_event_name": "SessionStart", "source": source, "session_id": "abc-1"});
    c.starts_with(&input.to_string(), WAKES).ends()
}

/// What that agent was started with.
pub fn settings(c: &Check, agent: &str) -> Value {
    let calls = c.text("fake/calls");
    let call = calls.lines().find(|call| call.starts_with(&format!("herdr agent start {agent} ")));
    let given = call.unwrap_or_else(|| panic!("{agent} wasn't started: {calls}")).split_once(" --settings ").unwrap().1;
    // A lead's are in a file.
    let given = if given.starts_with('/') { c.text(given) } else { given.to_owned() };
    serde_json::from_str(&given).expect("it's JSON")
}

#[test]
fn herdr_is_told_how_to_start_it_again() {
    let c = Check::new();
    c.passes("skills/heel-kickoff/start-lead.sh fix/x --model opus --effort high");
    let file = c.repo.join(".git/worktrees/fix-x/turns/fix-x.settings.json");
    let words = format!("--permission-mode auto --model opus --effort high --settings {}", file.display());
    c.called(&format!("herdr agent start fix-x --kind claude --pane pNew -- {words}"));
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    for name in ["TURN_FILE", "TURN_START"] {
        c.set(name, settings(&c, "fix-x")["env"][name].as_str().unwrap());
    }
    c.set("HERDR_PANE_ID", "w1");
    c.set("TURN_BEGUN_AFTER", "0");
    let told =
        "herdr pane report-agent-session w1 --source turns --agent claude --agent-session-id abc-1 -- claude --resume abc-1";
    assert_eq!((begun(&c, "startup"), c.out()), (0, String::new()));
    c.called(&format!("{told} {words}"));
    c.write("fake/calls", "");
    c.with(ENDS, "skills/heel-watch/hook.sh");
    c.called(&format!("{told} {words}"));
}

/// And not with a command that is out of date by then: `heel resume` reads the settings when it runs.
#[test]
fn a_coordinator_has_herdr_start_it_by_its_name() {
    let c = Check::new();
    c.write("home/.config/heel/coordinator.md", "role\n");
    c.passes(["bin/heel", "init", &c.repo.to_string_lossy()]);
    let wakes = &settings(&c, "app-coord")["hooks"]["SessionStart"][0]["hooks"][0];
    assert_eq!(wakes["rewakeSummary"], "Heel: herdr was restarted, so this goes on");
    c.set("HERDR_PANE_ID", "w1");
    c.set("TURN_BEGUN_AFTER", "0");
    for who in ["app-coord", "app-general"] {
        c.set("TURN_START", settings(&c, who)["env"]["TURN_START"].as_str().unwrap());
        let ends = || c.with(ENDS, "skills/heel-watch/hook.sh");
        ends();
        c.not_called(&format!("-- heel resume {who}")); // there is no heel that is this one
        symlink(c.at("heel/bin/heel"), c.at("bin/heel")).unwrap();
        assert_eq!((begun(&c, "startup"), c.out()), (0, String::new()));
        c.not_called(&format!("-- heel resume {who}")); // it has no conversation yet
        ends();
        let told = "report-agent-session w1 --source turns --agent claude --agent-session-id abc-1";
        c.called(&format!("{told} -- heel resume {who} --back abc-1"));
        c.remove("bin/heel");
    }
    c.set("TURN_START", r#"["other"]"#);
    c.with(ENDS, "skills/heel-watch/hook.sh");
    assert_eq!(c.out(), "");
    c.not_called("-- other");
}

/// Also one that was told of as dead before.
#[test]
fn a_lead_that_was_cut_off_goes_on() {
    let c = Check::new();
    let lead = c.lead("idle");
    c.set("TURN_BEGUN_AFTER", "0");
    let again = || {
        lead.event("SessionStart", json!({"source": "resume", "session_id": "abc-1"}));
        c.set("TURN_FILE", &lead.file);
        assert_eq!(c.within(&lead.tree, || begun(&c, "resume")), 2, "it wasn't woken: {}", c.out());
        c.has("go on");
        c.unset("TURN_FILE");
        c.passes("heel wait-agent feat-x --now");
        c.has("feat-x cut off: it was started again in the middle of its work, and goes on by itself in a moment");
    };
    lead.is_asked();
    again();
    lead.is_asked();
    let mut gone = Command::new("true").spawn().unwrap();
    gone.wait().unwrap();
    let mut notes = lead.notes();
    notes["pid"] = json!(gone.id());
    c.write(&lead.file, notes.to_string());
    c.exits(1, "heel wait-agent feat-x");
    c.has("feat-x died");
    again();
}
