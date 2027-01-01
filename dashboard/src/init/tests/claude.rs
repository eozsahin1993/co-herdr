//! What the Claude of each is started with, by the settings.

use super::*;
use std::os::unix::fs::PermissionsExt;

fn shared(w: &World, lines: &str) {
    w.write("heel/settings.md", &format!("{lines}\n"));
}

#[test]
fn the_settings_for_all_projects_count() {
    let w = herdr();
    let app = app(&w);
    shared(&w, "- Permissions: manual\n- Compact at: 150k");
    let files = format!("settings: {0}/settings.md\nsettings: {0}/projects/app.md", w.folder().join("heel").display());
    has(&starts(By::Name, &["web", &app]), &["permissions manual, compacts at 150000 tokens\n", &files]);
    // Only one flag given: the others stay as they are.
    has(
        &starts(By::Name, &["two", &app, "--permissions", "acceptEdits"]),
        &["permissions acceptEdits, compacts at 150000 tokens"],
    );
}

#[test]
fn only_the_coordinator_gets_its_model_and_effort() {
    let w = herdr();
    let app = app(&w);
    shared(&w, "- Lead model: sonnet");
    lacks(&starts(By::Init, &[&app]), &["model"]);
    assert_eq!((behind(&w, "app-coord"), behind(&w, "app-general")), (String::new(), String::new()));
    for (name, set, says, args) in [
        ("one", "opus xhigh", "permissions auto, model opus, effort xhigh", "--model opus --effort xhigh"),
        ("two", "default max", "permissions auto, effort max", "--effort max"),
    ] {
        has(&starts(By::Name, &[name, &app, "--coordinator-model", set]), &[says]);
        assert_eq!(behind(&w, &format!("{name}-coord")), args);
    }
    shared(&w, "- Coordinator model: opus max");
    let desk = plain(&w, "desk");
    starts(By::Init, &[&desk]);
    assert_eq!((behind(&w, "desk-coord").as_str(), behind(&w, "desk-general").as_str()), ("--model opus --effort max", ""));
}

/// It has to come up all the same: the user may be away, and it says so.
#[test]
fn a_wrong_model_in_the_settings_file_starts_it_without() {
    let w = herdr();
    let app = app(&w);
    for (name, model, why, args) in [
        ("one", "opus hihg", "Coordinator effort in the settings of app: Claude Code has no effort hihg", "--model opus"),
        ("two", "opus for now", "isn't a model: opus for now", ""),
        ("three", "auto", "isn't a model: auto", ""),
        ("four", "claude-haiku-4-5 high", "claude-haiku-4-5 has no effort levels", "--model claude-haiku-4-5 --effort high"),
    ] {
        w.settings(&format!("- Coordinator model: {model}"));
        let said = starts(By::Name, &[name, &app]);
        has(&said, &[why]);
        assert_eq!(behind(&w, &format!("{name}-coord")), args, "{said}");
    }
}

#[test]
fn settings_that_cant_be_read_start_nothing() {
    let w = herdr();
    let app = app(&w);
    shared(&w, "- Coordinator model: opus");
    let file = w.folder().join("heel/settings.md");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    for (by, words) in [(By::Name, vec!["web", &app]), (By::Init, vec![app.as_str()])] {
        assert_eq!(refuses(&w, by, &words), format!("can't read {}, so nothing was started", file.display()));
    }
}

/// Claude Code would stop at once, in a worktree that is made by then.
#[test]
fn permissions_that_there_arent_start_nothing() {
    let w = herdr();
    let app = app(&w);
    w.settings("- Permissions: all");
    for (by, words) in [(By::Name, vec!["web", &app]), (By::Init, vec![app.as_str()])] {
        let why = "Permissions in the settings of app is auto, manual or acceptEdits, and not all, so nothing was started";
        assert_eq!(refuses(&w, by, &words), why);
    }
    has(&starts(By::Name, &["web", &app, "--permissions", "manual"]), &["permissions manual"]);
}

// --- The size to compact at ---

#[test]
fn only_the_coordinator_compacts_early() {
    let w = herdr();
    let app = app(&w);
    let size = |who: &str| {
        (given(&w, who)["autoCompactWindow"].clone(), given(&w, who)["env"]["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS"].clone())
    };
    let none = (Value::Null, Value::Null);
    lacks(&starts(By::Name, &["one", &app]), &["compacts at"]);
    assert_eq!(size("one-coord"), none);
    has(&starts(By::Name, &["two", &app, "--compact-at", "150k"]), &["compacts at 150000 tokens"]);
    // From then on it's the project's.
    starts(By::Init, &[&app]);
    for who in ["two-coord", "app-coord"] {
        assert_eq!(size(who), (json!(150_000), json!("150000")), "{who}");
    }
    assert_eq!(size("app-general"), none);
    assert!(!w.folder().join(".claude/settings.json").exists(), "it wrote the user's settings");
    w.settings("- Compact at: 50k");
    has(&starts(By::Name, &["three", &app]), &["isn't a number of tokens of 100000 or more: 50k"]);
    assert_eq!(size("three-coord"), none);
}

/// As when it runs in a coordinator that compacts early, or the user's shell exports these.
#[test]
fn a_size_in_the_callers_environment_is_not_passed_on() {
    for (by, words) in [(By::Init, vec![]), (By::Name, vec!["web"])] {
        let w = herdr();
        w.state().sets.insert("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "120000".to_owned());
        starts(by, &words);
        assert_eq!(w.state().forgot, ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"]);
    }
}

// --- The color of the user's messages ---

const THEIRS: &str = r#"{"theme":"custom:heel-theme","maxProseWidth":90}"#;

fn look(w: &World, who: &str) -> String {
    let its = given(w, who);
    json!({"theme": its["theme"], "maxProseWidth": its["maxProseWidth"]}).to_string()
}

#[test]
fn the_users_messages_get_the_color_of_the_project() {
    let w = herdr();
    let app = app(&w);
    starts(By::Init, &[&app, "--message-color", "theme"]);
    assert_eq!((look(&w, "app-coord").as_str(), look(&w, "app-general").as_str()), (THEIRS, THEIRS));
    assert!(w.folder().join(".claude/themes/heel-theme.json").exists());
    // Without a repository too. A fixed color from before counts as this one.
    let desk = plain(&w, "desk");
    w.write("heel/projects/desk.md", "- Message color: blue-light\n");
    lacks(&starts(By::Init, &[&desk]), &["Message color"]);
    assert_eq!(look(&w, "desk-general"), THEIRS);
    assert!(!w.folder().join(".claude/settings.json").exists(), "it wrote the user's settings");
}

#[test]
fn a_color_that_cant_be_used_is_named_and_left_out() {
    let w = herdr();
    let app = app(&w);
    let none = r#"{"theme":null,"maxProseWidth":null}"#;
    starts(By::Name, &["one", &app]);
    starts(By::Name, &["two", &app, "--message-color", "off"]);
    assert_eq!((look(&w, "one-coord").as_str(), look(&w, "two-coord").as_str()), (none, none));
    w.settings("- Message color: pink");
    has(&starts(By::Name, &["three", &app]), &["isn't off or theme: pink. Going without"]);
    // Where the theme can't be written.
    w.write(".claude/themes", "in the way");
    has(&starts(By::Name, &["four", &app, "--message-color", "theme"]), &["the theme for Message color isn't there"]);
    assert_eq!((look(&w, "three-coord").as_str(), look(&w, "four-coord").as_str()), (none, none));
}

/// The file of that theme, or the one beside it that ends with this.
fn themes(w: &World, end: &str) -> String {
    fs::read_to_string(w.folder().join(format!(".claude/themes/heel-theme.json{end}"))).unwrap()
}

/// Claude's theme has herdr's colors, as they are at each start.
#[test]
fn the_color_goes_by_herdrs_theme() {
    let w = herdr();
    let app = app(&w);
    let written = || {
        let theme: Value = serde_json::from_str(&themes(&w, "")).unwrap();
        json!([theme["base"], theme["overrides"]["claude"]]).to_string()
    };
    w.write(".config/herdr/config.toml", "[theme]\nname = \"nord\"\n");
    starts(By::Name, &["one", &app, "--message-color", "theme"]);
    assert_eq!(written(), r##"["dark","#81a1c1"]"##);
    w.write(".config/herdr/config.toml", "[theme]\nname = \"tokyo-night-day\"\n");
    starts(By::Name, &["two", &app]);
    assert_eq!(written(), r##"["light","#2e7de9"]"##);
}

#[test]
fn a_theme_of_the_users_with_that_name_is_kept() {
    let w = herdr();
    let app = app(&w);
    let theirs = |name: &str| format!("{{\"name\": \"{name}\"}}\n");
    for name in ["one", "two"] {
        w.write(".claude/themes/heel-theme.json", &theirs(name));
        starts(By::Name, &[name, &app, "--message-color", "theme"]);
        has(&themes(&w, ""), &["Heel, as herdr's theme"]);
    }
    assert_eq!(themes(&w, ".before-heel"), theirs("one"));
    assert_eq!(themes(&w, ".before-heel.2"), theirs("two"));
    // Ours isn't kept.
    starts(By::Name, &["three", &app]);
    assert_eq!(fs::read_dir(w.folder().join(".claude/themes")).unwrap().count(), 3);
}

// --- What only the coordinator has ---

#[test]
fn only_the_coordinator_goes_without_what_its_role_never_uses() {
    let w = herdr();
    starts(By::Init, &[&app(&w)]);
    let its = given(&w, "app-coord");
    assert_eq!(its["enableArtifact"], json!(false));
    let gone =
        ["Workflow", "ReportFindings", "ScheduleWakeup", "Agent(claude-code-guide)", "Agent(statusline-setup)", "Agent(Plan)"];
    assert_eq!(its["permissions"]["deny"], json!(gone));
    // Skills are only shortened to their names, never turned off, and its own not even that.
    let skills = its["skillOverrides"].as_object().unwrap();
    assert!(skills.values().all(|how| how == "name-only") && skills.contains_key("code-review"));
    assert!(skills.contains_key("anthropic-skills:docs"));
    for skill in fs::read_dir(crate::clone().join("skills")).unwrap() {
        let skill = skill.unwrap().file_name().into_string().unwrap();
        assert!(!skills.contains_key(&skill), "{skill}");
    }
    assert_eq!(its["statusLine"], json!({"type": "command", "command": "~/heel/dashboard/status-line.sh"}));
    let general = given(&w, "app-general");
    assert_eq!(general.as_object().unwrap().keys().collect::<Vec<_>>(), ["env", "hooks"]);
}
