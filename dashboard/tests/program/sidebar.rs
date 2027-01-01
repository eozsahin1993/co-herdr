//! dashboard/sidebar.sh with the real diff and a herdr that is really asked about the new config, `heel sidebar`, and that the report
//! sends what those lines show. What it adds, updates and takes out, in which config, is checked in src/herdr_config/tests/sidebar.rs, and
//! all that the report sends, and when, in src/report/tests/sidebar.rs.

use crate::home::{Home, Said};
use crate::show::heel;
use crate::terminal::Terminal;
use serde_json::{json, Value};
use std::fs;

const CONFIG: &str = "home/.config/herdr/config.toml";
const BEFORE: &str = "onboarding = false\n";

fn installed() -> Home {
    let home = Home::new();
    home.is_installed();
    home.write(CONFIG, BEFORE);
    home
}

#[track_caller]
fn ends(home: &Home, status: i32, words: &[&str]) -> Said {
    let said = home.ends(&mut home.script("dashboard/sidebar.sh", words));
    assert_eq!(said.status, Some(status), "{words:?}: {said:?}");
    said
}

#[test]
fn the_script_shows_adds_updates_and_takes_out() {
    let home = installed();
    let old = r##"  [{ token = "$need", fg = "#f7768e", rules = [{ contains = "review", fg = "#e0af68" }] }],"##;
    ends(&home, 0, &[]).has("Nothing is changed yet");
    assert_eq!(home.text_of(CONFIG), BEFORE);
    ends(&home, 0, &["--write"]).has("added the lines");
    assert_eq!(home.text_of(CONFIG), home.text_of("fake/checked"), "herdr checked something else");
    let was: String = home
        .text_of(CONFIG)
        .lines()
        .map(|line| format!("{}\n", if line.contains(r#"token = "state_text""#) { old } else { line }))
        .collect();
    assert!(was.contains(old), "{was}");
    home.write(CONFIG, &was);
    ends(&home, 0, &["--update", "--dry-run"])
        .has("This would change in it:")
        .has(&format!("< {old}"))
        .has("> ")
        .has("To change it, run in a terminal: heel sidebar --write");
    assert_eq!(home.text_of(CONFIG), was);
    ends(&home, 0, &["--update"]).has("updated the lines in");
    let is = home.text_of(CONFIG);
    let changed: Vec<(&str, &str)> = was.lines().zip(is.lines()).filter(|(was, is)| was != is).collect();
    assert!(
        matches!(changed[..], [(was, is)] if was == old && is.starts_with(r#"  [{ token = "state_te"#))
            && was.lines().count() == is.lines().count(),
        "{changed:?}"
    );
    ends(&home, 0, &["--remove"]);
    assert_eq!(home.text_of(CONFIG), BEFORE);
    home.write("fake/config-problem", "unknown sidebar token\n");
    ends(&home, 1, &["--write"]).has("unknown sidebar token");
    ends(&home, 2, &["--update", "more"]);
    let other = home.path("other.toml");
    home.sets.borrow_mut().insert("HERDR_CONFIG_PATH".into(), other.clone().into());
    ends(&home, 1, &["--write"]).has(other.to_str().unwrap());
    // A name alone is in the folder that it runs in.
    fs::remove_file(home.path("fake/config-problem")).unwrap();
    home.goes_to("here");
    home.write("here/config.toml", BEFORE);
    home.sets.borrow_mut().insert("HERDR_CONFIG_PATH".into(), "config.toml".into());
    ends(&home, 0, &["--write"]).has("added the lines");
    let mut names: Vec<_> = fs::read_dir(home.path("here")).unwrap().map(|one| one.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["config.toml", "config.toml.before-heel"]);
    ends(&home, 0, &["--remove"]);
    assert_eq!(home.text_of("here/config.toml"), BEFORE);
}

#[test]
fn the_command_passes_it_on() {
    let home = Home::new();
    home.clones_heel(); // and that's all
    let said = home.ends(&mut heel(&home, &["sidebar"]));
    assert_eq!(said.status, Some(1));
    said.has("run Heel's install.sh again");
    let said = home.ends(&mut heel(&installed(), &["sidebar", "--write"]));
    assert_eq!(said.status, Some(0), "{said:?}");
    said.has("added the lines");
}

/// With the lines that sidebar.sh writes, and over a real socket.
#[test]
fn what_the_report_sends_is_what_our_lines_show() {
    let home = installed();
    home.herdr_listens();
    home.setting("Animations: off");
    ends(&home, 0, &["--write"]);
    home.topic("w1", "feat/a", "working");
    home.topic("w2", "feat/b", "blocked");
    let once = home.ends(&mut home.script("dashboard/show.sh", &["report", "--once"]));
    assert_eq!(once.status, Some(0), "{once:?}");
    assert!(!home.path("fake/told").exists(), "--once sent: {}", home.text_of("fake/told"));
    let told = || -> Vec<Value> {
        let text = fs::read_to_string(home.path("fake/told")).unwrap_or_default();
        text.split_inclusive('\n').filter(|line| line.ends_with('\n')).map(|line| serde_json::from_str(line).unwrap()).collect()
    };
    let sent = |pane: &str| {
        let mut all: Vec<Value> = told()
            .iter()
            .map(|one| &one["params"])
            .filter(|one| one["pane_id"] == pane)
            .map(|one| json!([one["tokens"], one["state_labels"]]))
            .collect();
        all.dedup();
        all
    };
    let mut terminal = Terminal::runs(&home, &home.script("dashboard/show.sh", &["report"]), "");
    terminal.until("sent", |_| ["w1:p1", "w2:p1"].iter().all(|pane| !sent(pane).is_empty()).then_some(()));
    assert_eq!(terminal.ends_by(libc::SIGTERM).status, 0);
    assert_eq!(sent("w1:p1"), [json!([{"first": null, "working": "working", "stuck": null, "project": "app"}, null])]);
    assert_eq!(
        sent("w2:p1"),
        [json!([{"first": "1", "working": null, "stuck": null, "project": "app"}, {"blocked": "waits on you"}])]
    );
    // The agents list changes only with our lines in the config.
    let lists: Vec<Value> =
        told().into_iter().filter(|one| one["method"] == "agent.view.set").map(|one| one["params"].clone()).collect();
    assert_eq!(lists.len(), 1, "{lists:?}");
    let (filters, sort) = (&lists[0]["filter"]["filters"], &lists[0]["sort"]);
    let fields: Vec<&Value> = filters[1]["filters"].as_array().unwrap().iter().map(|one| &one["field"]).collect();
    assert_eq!(
        json!([lists[0]["label"], filters[0]["filter"]["value"], fields, sort[0]["field"]["token"], sort[1]]),
        json!(["active", "worker", [{"token": "first"}, {"token": "working"}, "status"], "first", {"field": "attention", "order": "desc"}])
    );
}
