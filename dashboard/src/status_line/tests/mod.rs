//! status-line.sh in a made-up world. What Claude Code and the shells do with it is in
//! dashboard/tests/program/status_line.rs.

use super::{line, settings};
use crate::usage;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};

/// Claude Code runs it in the project's folder, with these limits.
fn given(w: &World, limits: &Value) -> Option<String> {
    let project = project(w);
    line(json!({"cwd": project, "workspace": {"project_dir": project}, "rate_limits": limits}).to_string().as_bytes())
}

fn project(w: &World) -> String {
    w.folder().join("code/app").to_string_lossy().into_owned()
}

fn five(used: f64, resets: i64) -> Value {
    json!({"five_hour": {"used_percentage": used, "resets_at": resets}})
}

/// All that is in the file.
fn file(w: &World) -> String {
    std::fs::read_to_string(w.folder().join("heel/state/limits.json")).unwrap_or_default()
}

fn saved(w: &World) -> Value {
    serde_json::from_str::<Value>(&file(w)).unwrap_or_default()["rate_limits"].take()
}

/// To the last character as the script wrote it, which older sessions still run.
#[test]
fn both_limits_are_saved_with_the_time() {
    let w = World::new();
    w.state().now += 0.75;
    let given_as = r#"{"rate_limits":{"seven_day":{"resets_at":2000500000,"used_percentage":40},"five_hour":{"used_percentage":12.5,"resets_at":2000000000,"more":"x"},"spend_limit":{"used_percentage":9}}}"#;
    assert_eq!(line(given_as.as_bytes()), None);
    let kept = concat!(
        r#"{"at":1773100800,"rate_limits":{"five_hour":{"used_percentage":12.5,"resets_at":2000000000},"#,
        r#""seven_day":{"used_percentage":40,"resets_at":2000500000}}}"#,
        "\n"
    );
    assert_eq!(file(&w), kept);
    let there = std::fs::read_dir(w.folder().join("heel/state")).unwrap();
    assert_eq!(there.map(|file| file.unwrap().file_name()).collect::<Vec<_>>(), ["limits.json"]);
    // And that is what the usage reads.
    assert!(usage::bar().contains(" 12%") && usage::bar().contains(" 40%"), "{}", usage::bar());
}

#[test]
fn one_limit_alone_is_saved_without_the_other() {
    let w = World::new();
    given(&w, &five(12.0, 2_000_000_000));
    assert_eq!(saved(&w), five(12.0, 2_000_000_000));
    let week = json!({"seven_day": {"used_percentage": 3, "resets_at": 2_000_500_000}});
    given(&w, &json!({"seven_day": week["seven_day"], "five_hour": {}}));
    assert_eq!(saved(&w), week);
}

#[test]
fn no_limits_save_nothing_and_keep_the_last() {
    let w = World::new();
    given(&w, &Value::Null);
    assert_eq!(file(&w), "");
    given(&w, &five(12.0, 2_000_000_000));
    let kept = file(&w);
    for none in [Value::Null, json!({}), json!({"five_hour": {"used_percentage": "12"}}), json!([1])] {
        given(&w, &none);
        assert_eq!(file(&w), kept, "{none}");
    }
    for odd in ["", "not json", "[]", "7"] {
        assert_eq!(line(odd.as_bytes()), None);
        assert_eq!(file(&w), kept, "{odd}");
    }
}

#[test]
fn old_numbers_of_an_idle_session_do_not_replace_newer_ones() {
    let w = World::new();
    given(&w, &five(50.0, 2_000_000_000));
    for (used, resets, counts) in [
        (30.0, 2_000_000_000, false),
        (90.0, 1_999_980_000, false),
        // The same window can be told a minute apart, and no more.
        (30.0, 2_000_000_060, false),
        (60.0, 1_999_999_940, true),
        (70.0, 1_999_999_879, false),
        (2.0, 2_000_018_000, true),
    ] {
        let before = saved(&w);
        given(&w, &five(used, resets));
        assert_eq!(saved(&w), if counts { five(used, resets) } else { before }, "{used} {resets}");
    }
    // Each of the two counts, and one that wasn't there is never old.
    let both = |week: i64| json!({"five_hour": {"used_percentage": 3, "resets_at": 2_000_018_000}, "seven_day": {"used_percentage": week, "resets_at": 2_000_500_000}});
    given(&w, &both(40));
    given(&w, &both(39));
    assert_eq!(saved(&w), both(40));
}

#[test]
fn after_an_hour_lower_numbers_count() {
    let w = World::new();
    given(&w, &five(50.0, 2_000_000_000));
    w.state().now = BEGIN + 3599.9;
    given(&w, &five(30.0, 2_000_000_000));
    assert_eq!(saved(&w), five(50.0, 2_000_000_000));
    w.state().now = BEGIN + 3600.0;
    given(&w, &five(30.0, 2_000_000_000));
    assert_eq!(saved(&w), five(30.0, 2_000_000_000));
    // The same ones again are as new as they come: the usage pane says how old they are.
    w.state().now = BEGIN + 5000.0;
    given(&w, &five(30.0, 2_000_000_000));
    assert_eq!(serde_json::from_str::<Value>(&file(&w)).unwrap()["at"], BEGIN + 5000.0);
}

#[test]
fn a_name_that_was_cut_within_an_emoji_hides_nothing() {
    let w = World::new();
    w.write("code/app/.claude/settings.json", r#"{"more":"\ud83d","statusLine":{"type":"command","command":"echo mine"}}"#);
    let given = format!(
        r#"{{"session_name":"cut \ud83d","cwd":"{}","rate_limits":{{"five_hour":{{"used_percentage":5}}}}}}"#,
        project(&w)
    );
    assert_eq!(line(given.as_bytes()).as_deref(), Some("echo mine"));
    assert_eq!(saved(&w), json!({"five_hour": {"used_percentage": 5}}));
}

#[test]
fn a_broken_file_is_replaced() {
    let w = World::new();
    for broken in [r#"{"at": 1"#, "", "[1]", "7", r#"{"at": "now", "rate_limits": 5}"#] {
        w.write("heel/state/limits.json", broken);
        given(&w, &five(30.0, 2_000_000_000));
        assert_eq!(saved(&w), five(30.0, 2_000_000_000), "{broken}");
    }
}

/// During an update sessions of both write the same file.
#[test]
fn what_a_newer_heel_adds_stays() {
    let w = World::new();
    w.write(
        "heel/state/limits.json",
        r#"{"new":[1],"at":1773100000,"rate_limits":{"five_hour":{"used_percentage":1,"resets_at":5}}}"#,
    );
    given(&w, &json!({"five_hour": {"used_percentage": 30, "resets_at": 2_000_000_000}}));
    let kept = r#"{"new":[1],"at":1773100800,"rate_limits":{"five_hour":{"used_percentage":30,"resets_at":2000000000}}}"#;
    assert_eq!(file(&w).trim_end(), kept);
}

#[test]
fn the_projects_line_comes_before_the_users() {
    let w = World::new();
    let own = |command: &str| json!({"statusLine": {"type": "command", "command": command}}).to_string();
    let shows = || given(&w, &Value::Null);
    assert_eq!(shows(), None);
    w.write(".claude/settings.json", &own("echo user"));
    assert_eq!(shows().as_deref(), Some("echo user"));
    w.write("code/app/.claude/settings.json", &own("echo shared"));
    assert_eq!(shows().as_deref(), Some("echo shared"));
    w.write("code/app/.claude/settings.local.json", &own("echo local"));
    assert_eq!(shows().as_deref(), Some("echo local"));
    // Without a project, its folder counts.
    let only = |given: Value| line(given.to_string().as_bytes());
    assert_eq!(only(json!({"cwd": project(&w)})).as_deref(), Some("echo local"));
    assert_eq!(only(json!({"cwd": "/no/such/place"})).as_deref(), Some("echo user"));
    // One that can't be read, or that is none, isn't there. Another kind of status line is one, but not a command to run.
    w.write("code/app/.claude/settings.local.json", "{");
    assert_eq!(shows().as_deref(), Some("echo shared"));
    w.write("code/app/.claude/settings.local.json", r#"{"statusLine": false}"#);
    assert_eq!(shows().as_deref(), Some("echo shared"));
    w.write("code/app/.claude/settings.local.json", r#"{"statusLine": {"type": "static", "command": "echo x"}}"#);
    assert_eq!(shows(), None);
}

#[test]
fn the_settings_keep_the_users_other_fields() {
    let w = World::new();
    let folder = project(&w);
    let command = r#""command":"~/heel/dashboard/status-line.sh""#;
    assert_eq!(settings(&folder).to_string(), format!(r#"{{"statusLine":{{"type":"command",{command}}}}}"#));
    w.write(".claude/settings.json", r#"{"statusLine": {"padding":2,"command":"echo mine","type":"command"}}"#);
    assert_eq!(settings(&folder).to_string(), format!(r#"{{"statusLine":{{"padding":2,{command},"type":"command"}}}}"#));
}

#[test]
fn a_path_is_one_word_for_the_shell() {
    for (path, word) in [
        ("/people/me/.config/heel/a.sh", "~/.config/heel/a.sh"),
        ("/people/me/my config/a.sh", "'/people/me/my config/a.sh'"),
        ("/people/meg/a.sh", "'/people/meg/a.sh'"),
        ("/else/it's/a.sh", r"'/else/it'\''s/a.sh'"),
    ] {
        assert_eq!(super::view::word(path, "/people/me"), word);
    }
}
