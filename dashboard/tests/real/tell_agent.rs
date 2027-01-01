//! tell-agent.sh with the real hook, and what wait-agent.sh and answer.sh say then. The rest is in dashboard/src/tell_agent/tests/ and
//! dashboard/src/hook/tests/orders.rs.

use crate::check::{until, Check};
use crate::lead::{told, Lead};
use serde_json::{json, Value};
use std::fs;

/// What herdr types into the pane gets to the hook, as Claude Code does it with a prompt. What it answers is in the file `given`.
fn has_a_pane(c: &Check, lead: &Lead) {
    c.set("ITS_FILE", &lead.file);
    c.set("ITS_HOOK", c.at("heel/skills/heel-watch/hook.sh"));
    c.set("MADE_UP", c.made_up("herdr"));
    c.script(
        "herdr",
        r#"#!/usr/bin/env bash
if [[ "$1 $2" == "agent prompt" ]]; then
  [[ $4 != *slowly* ]] || { : >"$ITS_FILE.typing"; sleep 0.7; }
  jq -nc --arg text "$4" '{hook_event_name: "UserPromptSubmit", prompt: $text}' | TURN_FILE=$ITS_FILE "$ITS_HOOK" >>"$ITS_FILE.given"
fi
exec "$MADE_UP" "$@"
"#,
    );
}

fn given(c: &Check, lead: &Lead) -> String {
    c.text(format!("{}.given", lead.file))
}

/// Of each: its number, whether it's kept, and whether it was read.
fn orders(lead: &Lead) -> Vec<(i64, bool, bool)> {
    let of = |one: &Value| (one["n"].as_i64().unwrap(), one["kept"] == true, !one["read"].is_null());
    lead.notes()["orders"].as_array().unwrap().iter().map(of).collect()
}

#[test]
fn an_idle_lead_says_that_it_has_read_it() {
    let c = Check::new();
    let lead = c.lead("idle");
    has_a_pane(&c, &lead);
    assert_eq!(c.asks("heel tell-agent feat-x 'do it, please'"), "feat-x has read it");
    c.called("herdr agent prompt feat-x From the coordinator: do it, please");
    assert_eq!(orders(&lead), [(1, false, true)]);
    assert_eq!([&lead.notes()["turn"]["by"], &lead.notes()["owed"]], [&json!("coordinator"), &json!(true)]);
    c.with("one\n\ntwo\n", "heel tell-agent feat-x -");
    assert_eq!(c.out(), "feat-x has read it");
    assert_eq!(lead.notes()["orders"].as_array().unwrap().last().unwrap()["text"], "From the coordinator: one\n\ntwo");
    c.passes(["TURN_FILE=/nowhere/a.json", "heel", "tell-agent", "feat-x", "go on"]);
    c.called("herdr agent prompt feat-x From your lead: go on");
}

/// Else its hook would take the first for lost, and give it that besides.
#[test]
fn two_at_once_come_one_after_the_other() {
    let c = Check::new();
    let lead = c.lead("idle");
    has_a_pane(&c, &lead);
    let mut first = c.starts("heel tell-agent feat-x slowly");
    until("it's typed", || c.has_file(format!("{}.typing", lead.file)) || !first.is_running());
    // Another agent can be told something meanwhile.
    let state =
        fs::read_dir(c.at("home/.config/heel/state")).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());
    assert_eq!(state.filter(|name| name.ends_with(".lock")).collect::<Vec<_>>(), ["tell-agent.feat-x.lock"]);
    assert_eq!(c.asks("heel tell-agent feat-x 'and that'"), "feat-x has read it");
    assert_eq!((first.ends(), c.out().as_str()), (0, "feat-x has read it"));
    assert_eq!((given(&c, &lead).as_str(), orders(&lead)), ("", vec![(2, false, true)]));
}

#[test]
fn one_that_doesnt_read_it_is_named() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    lead.stops("All done.");
    lead.stops("All done.");
    c.exits(1, "TELL_WAIT=0.2 heel tell-agent feat-x 'do it'");
    c.has("tell-agent: it's typed into the pane of feat-x, but wasn't read so far");
    c.passes("heel wait-agent feat-x --now");
    c.has("it hasn't read what it was told at");
    c.has("\"From the coordinator: do it\"");
}

/// Or at the end of its turn, if they don't answer.
#[test]
fn a_blocked_one_gets_it_with_the_users_answer() {
    for is_answered in [true, false] {
        let c = Check::new();
        let lead = c.lead("idle");
        lead.is_asked();
        lead.now_is("blocked");
        has_a_pane(&c, &lead);
        c.passes("heel tell-agent feat-x 'use blue'");
        c.has("feat-x is blocked, so it's kept");
        c.not_called("agent prompt");
        if is_answered {
            let answers = json!({"answers": {"Which one?": "red"}});
            let said = lead.event("PostToolUse", json!({"tool_name": "AskUserQuestion", "tool_response": answers}));
            let (event, text) = told(&said);
            let end = ", and new to you:\nFrom the coordinator: use blue\n\n2. the user's answer that this comes with";
            assert!(event == "PostToolUse" && text.ends_with(end), "{said}");
        } else {
            let said = lead.stops("All done.");
            assert_eq!(told(&said).0, "Stop");
            assert!(said.contains("From the coordinator: use blue") && !said.contains("handover.sh ready"), "{said}");
            let said = lead.stops("All done.");
            assert!(told(&said).0 == "Stop" && said.contains("handover.sh ready, answered or stuck"), "{said}");
            assert_eq!(lead.stops("All done."), "");
        }
        assert_eq!(orders(&lead), [(1, true, true)]);
    }
}

#[test]
fn an_answer_goes_the_same_way() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    has_a_pane(&c, &lead);
    lead.shows_a_question();
    assert_eq!(c.asks("heel answer feat-x blue"), "feat-x has the answer");
    assert_eq!((given(&c, &lead).as_str(), orders(&lead)), ("", vec![(1, false, true)]));
    // What was kept for it is older than that.
    lead.now_is("blocked");
    c.passes("heel tell-agent feat-x 'use blue'");
    lead.shows_a_question();
    assert_eq!(c.asks("heel answer feat-x red"), "feat-x has the answer");
    let (_, text) = told(&given(&c, &lead));
    let kept = ", and new to you:\nFrom the coordinator: use blue\n\n2. told at ";
    let typed =
        ", and in the prompt that this comes with. It begins with \"From the coordinator: the user answered your question";
    assert!(text.split_once(kept).is_some_and(|(_, rest)| rest.contains(typed)), "{text}");
}
