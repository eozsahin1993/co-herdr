//! `heel resume` in a made-up herdr. With real processes, a real shell and a real terminal, and as what becomes Claude itself, it's in
//! dashboard/tests/program/resume.rs.

mod panes;
mod restart;

use super::logic::{self, Call, Resume, Typed, Wrong};
use super::{resume, Last, Said};
use crate::ask::{Failed, Why};
use crate::order::tests::{other, ours, sidebar};
use crate::start::Stop;
use crate::world::{and, Files, World};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// The process of the plain Claude in p1.
const PLAIN: i64 = 4000;

/// The project app, in a herdr that this runs in.
fn herdr() -> World {
    let w = World::new();
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    w.write("heel/coordinator.md", "role\n");
    w
}

/// A branch with its worktree and its workspace, called like it. Its folder.
fn space(w: &World, space: &str, branch: &str) -> String {
    w.space(space, branch);
    let folder = w.tree(branch);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A shell in that pane of the tab, and more about it.
fn pane(w: &World, id: &str, space: &str, folder: &str, more: Value) {
    let rect = json!({"x": 0, "y": 0, "width": 300, "height": 80});
    let new = json!({"pane_id": id, "workspace_id": space, "tab_id": format!("{space}:t1"), "cwd": folder, "runs": "",
        "agent_status": "unknown", "rect": rect});
    w.list("panes").push(and(new, more));
}

/// The conversation that herdr knows of a pane.
fn had(id: &str) -> Value {
    json!({"agent_session": {"agent": "claude", "value": id}})
}

/// The pane p2, elsewhere, of which herdr says the same conversation as of p1. As it says it of each pane that it brings back, also
/// before anything runs there.
fn another(w: &World, what: &str) {
    let folder = space(w, "w5", "fix/x");
    pane(w, "p2", "w5", &folder, had("c1"));
    now_has(w, "p2", what);
}

/// The agent that herdr 0.9.5 names in a pane that it brings back: Claude for the first half second of its shell, then none, until
/// it sees one run there.
const NAMED: [Option<&str>; 2] = [Some("claude"), None];

const OURS: &str = "heel resume web-coord --back c1";
/// Of a session that has another name, but the same conversation, as after /resume there.
const GENERALS: &str = "heel resume web-general --back c1";

/// What is there now: a new shell that has `read` herdr's command, or has yet to read `plain`, herdr's own one, a `lead's`, `ours` or the
/// `general's`. Or it shows nothing of it: a `greeting`, a `prompt` or `blank`, or its screen is `unreadable`. In an `old shell`, too. Or
/// the last two run, or `claude`, or `another program`. In a shell that is as old, that is the `old program`, or the `old one of it`, that
/// was started with it, the `old one without a name`, or the `old one of its start`. The last screen can be an `old unreadable` one too.
/// It's `unknown` if herdr can't tell.
fn now_has(w: &World, id: &str, what: &str) {
    let runs = |runs: &str| change(w, id, json!({"runs": runs}));
    let screen = format!("screen-{id}");
    let shows = |text: &str| w.says(&screen, &format!("{text}\n"));
    let is_old = what.starts_with("old ");
    change(w, id, json!({"shell": if is_old { 101 } else { 102 }}));
    w.says("new-shell", "102");
    if what == "old one of its start" {
        w.with("comes-with-shell");
    }
    if ["another program", "old program", "old one without a name", "old one of its start"].contains(&what) {
        shows("Welcome to zsh"); // nothing of the command
        runs("vi notes");
        change(w, id, json!({"unnamed": what == "old one without a name"}));
        return;
    }
    match what {
        "read" => shows(&format!("me@mac app % {OURS}\nheel: it's open\nme@mac app % ")),
        "read, and runs" => shows(&format!("me@mac app % {OURS}")),
        "of another chat" => shows("me@mac app % ls\nheel resume web-coord --back c2"),
        "plain" => shows("claude --resume c1"),
        "lead's" => shows("claude --resume c1 --model opus\nLast login: today"),
        "ours" => shows(&format!("{OURS}\nLast login: today")),
        "general's" => shows(&format!("{GENERALS}\nLast login: today")),
        "ours runs" => runs(OURS),
        "general's runs" => runs(GENERALS),
        "claude" => runs_claude(w, id, "idle", &["--resume", "c1"]),
        "old one of it" => runs("my-claude --resume c1"),
        "unknown" => w.says("no-front", id),
        "greeting" | "old shell" => shows("Welcome to zsh"),
        "prompt" => shows("me@mac app % "),
        "blank" => shows(""),
        "unreadable" | "old unreadable" => {
            w.without(&screen);
            drop(w.list(&screen)); // that is no file
        }
        _ => panic!("{what}"),
    }
}

fn each_named<T: Copy>(all: impl IntoIterator<Item = T>) -> impl Iterator<Item = (T, Option<&'static str>)> {
    all.into_iter().flat_map(|one| NAMED.map(|agent| (one, agent)))
}

/// herdr's config, for a start of Claude by Heel alone.
const BRINGS_NONE_BACK: &str = "[session]\nresume_agents_on_restore = false # Heel does\n";

/// What is said where that is in another pane, and has the conversation, or may get it.
fn is_open_in(pane: &str, what: &str) -> String {
    let its = if what == "claude" {
        format!("is open in pane {pane} too: close that one first")
    } else {
        format!("may be about to open in pane {pane} too: if it isn't there in a minute, end what runs there or close that pane")
    };
    format!("web-coord: its conversation {its}, then run heel resume web-coord again in a terminal")
}

/// Where only a shell is left, or what the user has started there: the other one has ended already, or never came up.
const NOBODY_THERE: [&str; 3] = ["read", "old shell", "old program"];

/// Of our own two, that in p1 comes back beside each of these, and that in p2.
const IN_ANOTHER: [(&str, bool, bool); 19] = [
    ("ours", true, false),
    ("ours runs", true, false),
    ("general's", true, false),
    ("general's runs", true, false),
    ("read, and runs", true, false),
    ("plain", false, false),
    ("lead's", false, false),
    ("claude", false, false),
    ("another program", false, false),
    ("old one of it", false, false),
    ("old one without a name", false, false),
    ("old one of its start", false, false),
    ("old unreadable", false, false),
    ("unknown", false, false),
    ("of another chat", false, false),
    ("greeting", false, false),
    ("prompt", false, false),
    ("blank", false, false),
    ("unreadable", false, false),
];

fn change(w: &World, id: &str, more: Value) {
    let mut panes = w.list("panes");
    let pane = panes.iter_mut().find(|pane| pane["pane_id"] == id).unwrap();
    *pane = and(pane.take(), more);
}

/// Claude is in front there, and in p1 as that process.
fn runs_claude(w: &World, id: &str, status: &str, args: &[&str]) {
    let argv: Vec<&str> = ["claude"].iter().chain(args).copied().collect();
    let process = if id == "p1" { PLAIN } else { PLAIN + 1 };
    change(w, id, json!({"agent": "claude", "agent_status": status, "pid": process, "argv": argv}));
}

const COMPLETE: &[&str] = &["--remote-control", "web", "--append-system-prompt-file", "role", "--resume", "c1"];

/// A conversation on disk, with the names that it was given.
fn chat(w: &World, id: &str, folder: &str, names: &[&str]) {
    let names = names.iter().map(|name| json!({"type": "custom-title", "customTitle": name}).to_string() + "\n");
    let text = names.collect::<String>() + &json!({"type": "user", "cwd": folder}).to_string() + "\n";
    w.write(&format!("{}/{id}.jsonl", chats(folder)), &text);
}

fn chats(folder: &str) -> String {
    let project: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!(".claude/projects/{project}")
}

/// The coordinator web in w1, whose Claude has ended, in p1.
fn ended() -> World {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    pane(&w, "p1", "w1", &folder, had("c1"));
    chat(&w, "c1", &folder, &["web"]);
    w
}

/// The same as herdr brings it back.
fn plain(status: &str) -> World {
    let w = ended();
    runs_claude(&w, "p1", status, &["--resume", "c1"]);
    w
}

/// Everything that it says, and how it ends.
fn heel_resume(words: &[&str]) -> (Last, String) {
    let mut said = Said::new(false);
    let last = resume(words, &mut said).unwrap_or_else(|Stop(why, status)| {
        said.lines.push(format!("heel: {why}"));
        Last::Ends(status)
    });
    (last, said.lines.join("\n"))
}

#[track_caller]
fn passes(words: &[&str]) -> String {
    let (last, said) = heel_resume(words);
    assert_eq!(last, Last::Ends(0), "{said}");
    said
}

#[track_caller]
fn leaves(words: &[&str]) -> String {
    let (last, said) = heel_resume(words);
    assert_eq!(last, Last::Ends(1), "{said}");
    said
}

#[track_caller]
fn has(said: &str, texts: &[&str]) {
    for text in texts {
        assert!(said.contains(text), "not there: {text}\n{said}");
    }
}

#[track_caller]
fn lacks(said: &str, texts: &[&str]) {
    for text in texts {
        assert!(!said.contains(text), "there: {text}\n{said}");
    }
}

fn calls(w: &World, text: &str) -> Vec<String> {
    w.calls().into_iter().filter(|call| call.contains(text)).collect()
}

#[track_caller]
fn called(w: &World, texts: &[&str]) {
    for text in texts {
        assert!(!calls(w, text).is_empty(), "not called: {text}\n{}", w.calls().join("\n"));
    }
}

fn set(files: &mut Files, id: &str, more: &Value) {
    files.change("panes", |panes| {
        panes.iter_mut().filter(|pane| pane["pane_id"] == id).for_each(|pane| *pane = and(pane.take(), more.clone()));
    });
}

/// The same for something that happens meanwhile.
fn has_called(files: &Files, start: &str) -> usize {
    files.text("calls").unwrap_or_default().lines().filter(|call| call.starts_with(start)).count()
}

#[track_caller]
fn not_called(w: &World, texts: &[&str]) {
    for text in texts {
        assert_eq!(calls(w, text), [""; 0]);
    }
}

fn forgets_calls(w: &World) {
    w.without("calls");
}

/// Whether someone has asked its Claude to end, and it did.
fn has_ended(w: &World) -> bool {
    w.files().text("ended").is_some_and(|all| all.lines().any(|one| one == PLAIN.to_string()))
}

#[track_caller]
fn untouched(w: &World) {
    assert_eq!(w.files().text("signals"), None);
    not_called(w, &["agent start", "agent prompt"]);
}

/// The panes that are there but for those of the dashboard.
fn panes(w: &World) -> Vec<String> {
    let mut all = w.list("panes").clone();
    all.retain(|pane| !["report", "usage"].contains(&pane["label"].as_str().unwrap_or_default()));
    all.iter().map(|pane| pane["pane_id"].as_str().unwrap().to_owned()).collect()
}

fn cant_read(w: &World, name: &str, so: bool) {
    fs::set_permissions(w.folder().join(name), fs::Permissions::from_mode(if so { 0 } else { 0o644 })).unwrap();
}

// --- What it's called with ---

#[test]
fn wrong_calls_are_refused() {
    for (words, wrong) in [
        (&["web", "more"][..], Wrong::Second("more")),
        (&["--fresh"], Wrong::FreshForAll),
        (&["web", "--what"], Wrong::Unknown("--what")),
        (&["web", "--workspace"], Wrong::NoValue("--workspace")),
        (&["web", "--back", ""], Wrong::NoValue("--back")),
        (&["--after-restart", "web"], Wrong::RestartForOne),
        (&["--after-restart", "--workspace", "w1"], Wrong::RestartForOne),
        (&["web", "--pane", "p1"], Wrong::OnlyOurs),
        (&["web", "--back", "c1"], Wrong::NotASession),
        (&["--settle", "4711"], Wrong::NotASession),
        // One is no less wrong for another one.
        (&["--fresh", "--after-restart"], Wrong::FreshForAll),
        (&["--pane", "p1", "--nothing"], Wrong::Unknown("--nothing")),
    ] {
        assert_eq!(logic::call(words), Err(wrong), "{words:?}");
    }
    let _w = herdr();
    assert_eq!(
        heel_resume(&["web", "more"]),
        (Last::Ends(2), "heel: resume takes one name, not also more. See: heel help resume".to_owned())
    );
    has(&leaves(&["--fresh"]), &["heel: --fresh needs a name, as in heel resume <name> --fresh. See: heel help resume"]);
    assert_eq!(leaves(&["nobody"]), "heel: no coordinator or general session named nobody is open in herdr");
    assert_eq!(leaves(&[]), "heel: no coordinator or general session is open in herdr");
}

#[test]
fn it_runs_only_inside_herdr() {
    let w = plain("idle");
    w.state().sets.remove("HERDR_ENV");
    for words in [&[][..], &["web"], &["--after-restart"], &["web", "--back", "c1"], &["web-coord", "--back", "c1"]] {
        assert_eq!(leaves(words), "heel: run this in a terminal inside herdr");
    }
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    has(&leaves(&["web", "--back", "c1"]), &["--back and --settle are only for herdr and its sessions"]);
    w.with("herdr-down");
    assert_eq!(leaves(&[]), "heel: herdr didn't list its workspaces");
    untouched(&w);
}

#[test]
fn right_calls_are_understood() {
    let typed = |wanted, only, into, fresh| Ok(Call::Typed(Typed { wanted, only, into, fresh }));
    assert_eq!(logic::call(&[]), typed(None, None, None, false));
    assert_eq!(logic::call(&["--fresh", "web"]), typed(Some("web"), None, None, true));
    let ours = ["web-coord", "--workspace", "w1", "--pane", "p1", "--fresh"];
    assert_eq!(logic::call(&ours), typed(Some("web-coord"), Some("w1"), Some("p1"), true));
    assert_eq!(logic::call(&["--after-restart"]), Ok(Call::AfterRestart));
    assert_eq!(logic::call(&["web-coord", "--back", "c1"]), Ok(Call::Back { who: "web-coord", talk: "c1" }));
    assert_eq!(logic::call(&["web-general", "--settle", "7"]), Ok(Call::Settle { who: "web-general", process: "7" }));
}

#[test]
fn only_names_of_sessions_are_ones() {
    for name in ["web-coord", "web-general", "a-coord", "my_web2-x-coord", "x-general-coord"] {
        assert!(logic::is_name(name), "{name}");
    }
    for name in
        ["", "web", "-coord", "coord", "Web-coord", "2web-coord", "web shop-coord", "web-coord ", "wéb-coord", "web-coord\nx"]
    {
        assert!(!logic::is_name(name), "{name}");
    }
}

#[test]
fn a_size_is_a_number_of_tokens_or_none() {
    let least = 100_000;
    for (size, is) in [("150000", 150_000), ("150k", 150_000), ("100K", 100_000), ("999999999k", 999_999_999_000)] {
        assert_eq!(logic::tokens(size, least), Some(is), "{size}");
    }
    for size in ["", "50k", "99999", "0150k", "150kk", "k", "1.5e6", "-150k", " 150k", "+150000", "1234567890"] {
        assert_eq!(logic::tokens(size, least), None, "{size}");
    }
}

#[test]
fn only_a_clear_on_is_on() {
    assert_eq!((Resume::of("on"), Resume::of("off")), (Resume::On, Resume::Off));
    for other in ["On", "", "on ", "no"] {
        assert_eq!(Resume::of(other), Resume::Neither(other.to_owned()));
    }
}

// --- With which options, and which conversation ---

fn start_of(w: &World, who: &str) -> String {
    calls(w, &format!("herdr agent start {who} ")).pop().unwrap_or_default()
}

#[test]
fn a_plain_one_is_ended_and_continued() {
    let w = plain("idle");
    let said = passes(&[]);
    assert!(has_ended(&w));
    assert_eq!(said.lines().next(), Some("web-coord: back, with its conversation, as web on the phone"));
    let start = start_of(&w, "web-coord");
    let (before, settings) = start.split_once(" --settings ").unwrap();
    let settings = settings.strip_suffix(" --resume c1").unwrap();
    let role = w.folder().join("heel/coordinator.md");
    let words = "herdr agent start web-coord --kind claude --pane p1 --timeout 60000 -- --remote-control web --name web --permission-mode auto";
    assert_eq!(before, format!("{words} --append-system-prompt-file {}", role.display()));
    let settings: Value = serde_json::from_str(settings).unwrap();
    assert_eq!(settings["autoCompactWindow"], Value::Null);
    called(&w, &["agent prompt web-coord You have just been restarted"]);
    not_called(&w, &["pane close p1"]);
    // Whose size to compact at this runs with isn't meant for that one.
    assert!(w.state().forgot.contains(&"CLAUDE_CODE_AUTO_COMPACT_WINDOW".to_owned()));
}

#[test]
fn its_options_are_those_that_are_set_now() {
    let w = plain("idle");
    w.settings("- Permissions: manual\n- Compact at: 150k\n- Message color: theme\n- Coordinator model: opus\n- Coordinator effort: xhigh");
    has(&passes(&[]), &["as web on the phone, model opus, effort xhigh"]);
    let start = start_of(&w, "web-coord");
    has(
        &start,
        &["--permission-mode manual", r#""autoCompactWindow":150000"#, "heel-theme", "--model opus --effort xhigh --resume c1"],
    );

    let folder = space(&w, "w2", "web-general");
    pane(&w, "p9", "w2", &folder, had("g1"));
    chat(&w, "g1", &folder, &["web-general"]);
    assert_eq!(passes(&["web-general"]), "web-general: back, with its conversation, as web-general on the phone");
    let start = start_of(&w, "web-general");
    has(
        &start,
        &[
            "--pane p9 ",
            "--permission-mode manual",
            "You are the general session for web,",
            "origin/main",
            "heel-theme",
            " --resume g1",
        ],
    );
    lacks(&start, &["autoCompactWindow", "--model", "--effort"]);
    not_called(&w, &["agent prompt web-general"]);
}

#[test]
fn a_repository_made_here_has_a_branch_to_begin_at_too() {
    let w = herdr();
    let folder = space(&w, "w2", "web-general");
    pane(&w, "p2", "w2", &folder, json!({}));
    w.with("no-remote");
    passes(&["web-general", "--fresh"]);
    has(&start_of(&w, "web-general"), &["origin/main"]);
    // Without a main, it's what the main checkout is on, and not its own branch.
    w.with("no-main");
    passes(&["web-general", "--fresh"]);
    has(&start_of(&w, "web-general"), &["origin/main"]);
}

#[test]
fn what_cant_be_one_is_left_out_and_said() {
    let w = plain("idle");
    w.settings("- Compact at: 50k\n- Coordinator model: auto\n- Coordinator effort: very high");
    let said = passes(&[]);
    let own = "Going without, so your own default decides";
    has(
        &said,
        &[
            "heel: Compact at in the settings of app isn't a number of tokens of 100000 or more: 50k. Going without, so your own /autocompact decides",
            &format!("heel: Coordinator model in the settings of app isn't a model: auto. {own}"),
            &format!("heel: Coordinator effort in the settings of app isn't an effort: very high. {own}"),
            "web-coord: back, with its conversation, as web on the phone\n",
        ],
    );
    lacks(&start_of(&w, "web-coord"), &["autoCompactWindow", "--model", "--effort"]);
}

#[test]
fn with_settings_that_cant_be_read_its_left_alone() {
    let w = plain("idle");
    w.write("heel/settings.md", "- Coordinator model: opus\n");
    cant_read(&w, "heel/settings.md", true);
    let file = w.folder().join("heel/settings.md");
    has(&leaves(&[]), &[&format!("web-coord: can't read {}, so it was left alone", file.display())]);
    untouched(&w);
}

#[test]
fn one_with_wrong_permissions_isnt_ended() {
    let w = plain("idle");
    w.settings("- Permissions: yolo");
    has(&leaves(&[]), &["web-coord: Permissions is wrong in its settings: yolo. So it was left alone"]);
    untouched(&w);
}

#[test]
fn a_missing_role_ends_nothing() {
    let w = plain("idle");
    let file = w.folder().join("heel/coordinator.md");
    fs::remove_file(&file).unwrap();
    assert_eq!(leaves(&[]), format!("web-coord: missing {}: in a terminal, run Heel's install.sh again", file.display()));
    untouched(&w);
}

#[test]
fn a_renamed_conversation_keeps_its_new_name() {
    let w = plain("idle");
    chat(&w, "c1", &w.tree("web-coord"), &["web", "Web shop"]);
    has(&passes(&[]), &["as Web shop on the phone"]);
    called(&w, &["--remote-control Web shop --name Web shop"]);
}

#[test]
fn with_claude_gone_the_conversation_is_found() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    pane(&w, "p1", "w1", &folder, json!({}));
    pane(&w, "p2", "w1", &folder, json!({"label": "terminal"}));
    chat(&w, "old", &folder, &["web"]);
    let old = fs::File::open(w.folder().join(chats(&folder)).join("old.jsonl")).unwrap();
    old.set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
    chat(&w, "c1", &folder, &["web"]);
    chat(&w, "other", &folder, &["something else"]);
    passes(&["web"]);
    has(&start_of(&w, "web-coord"), &["--pane p1 ", "--resume c1"]);
    not_called(&w, &["pane close p1"]);
}

#[test]
fn no_conversation_starts_nothing_without_fresh() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    pane(&w, "p1", "w1", &folder, json!({}));
    has(&leaves(&[]), &["web-coord: its conversation can't be found, so nothing was changed.", "heel resume web-coord --fresh"]);
    not_called(&w, &["agent start"]);
    has(&passes(&["web", "--fresh"]), &["web-coord: started with a new conversation, as web on the phone"]);
    lacks(&start_of(&w, "web-coord"), &["--resume"]);
    called(&w, &["agent prompt web-coord You have just been started"]);
}

#[test]
fn a_conversation_open_elsewhere_is_left_alone() {
    let w = plain("idle");
    // It has the file of one, and is there.
    w.write(".claude/sessions/21.json", r#"{"pid": 21, "sessionId": "c1"}"#);
    w.runs(21, 1, "claude --resume c1");
    let words = "its conversation is open in another session too: close that one first, then run heel resume web-coord again in a terminal";
    assert_eq!(leaves(&[]), format!("web-coord: {words}"));
    untouched(&w);
    // If that can't be told, it may be.
    w.with("no-ps");
    has(&leaves(&[]), &["web-coord: can't tell whether its conversation is open in another session too, so it was left alone: "]);
    untouched(&w);
}

/// herdr goes on saying it of a pane where no Claude ever came up. That one keeps the conversation from nobody.
#[test]
fn a_pane_that_only_had_it_doesnt_count() {
    for (what, agent) in each_named(NOBODY_THERE) {
        let w = ended();
        another(&w, what);
        change(&w, "p2", json!({"agent": agent}));
        has(&passes(&[]), &["web-coord: back, with its conversation"]);
    }
    // Where herdr is set not to bring any back, nothing is to come that isn't to be seen.
    // With something wrong in its config, herdr doesn't go by that.
    for (what, problem, is_there) in [
        ("prompt", "", false),
        ("blank", "", false),
        ("plain", "", true),
        ("claude", "", true),
        ("blank", "config parse error; using defaults", true),
    ] {
        let w = ended();
        another(&w, what);
        w.write(".config/herdr/config.toml", BRINGS_NONE_BACK);
        if !problem.is_empty() {
            w.says("config-problem", problem);
        }
        assert_eq!(heel_resume(&[]).0 == Last::Ends(0), !is_there, "{what}");
    }
    // Nor if this is typed there.
    let w = ended();
    another(&w, "greeting");
    change(&w, "p2", json!({"runs": "heel resume web-coord"}));
    w.state().sets.insert("HERDR_PANE_ID", "p2".to_owned());
    w.state().group = 200;
    has(&passes(&["web-coord"]), &["web-coord: back, with its conversation"]);
    // Without ps, nobody knows how old a shell is.
    let unknown = each_named(["old shell"]).map(|(what, agent)| (what, agent, "no-ps"));
    for (what, agent, ps) in each_named(IN_ANOTHER.map(|(what, ..)| what)).map(|(what, agent)| (what, agent, "")).chain(unknown) {
        let w = ended();
        w.with(ps);
        another(&w, what);
        change(&w, "p2", json!({"agent": agent}));
        assert_eq!(leaves(&[]), is_open_in("p2", what), "{what} {agent:?}");
        untouched(&w);
    }
}

/// Such as `cc`, a link to Claude Code: neither herdr nor ps says that this is one, but it has written down what it has open. It can
/// also be below a script, or in the background.
#[test]
fn a_claude_under_another_name_is_found_in_its_pane() {
    // What is in front there, as process 200, and each process with the one that has started it.
    for (runs, below, process) in [
        ("cc", "", 200),
        ("bash my-claude", "4999 200", 4999),
        ("bash my-claude", "4999 4998\n4998 200", 4999),
        ("", "4999 100", 4999),
        ("vi notes", "4999 100", 4999),
    ] {
        for (talk, is_there) in [("c1", true), ("c2", false)] {
            let w = ended();
            another(&w, "old shell");
            change(&w, "p2", json!({"runs": runs, "shell": 100}));
            w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
            w.says("children", below);
            w.write(&format!(".claude/sessions/{process}.json"), &json!({"pid": process, "sessionId": talk}).to_string());
            if is_there {
                assert_eq!(leaves(&[]), is_open_in("p2", "claude"), "{runs} {below}");
                untouched(&w);
                assert_eq!(leaves(&["web-coord", "--back", "c1"]), format!("heel: {}", is_open_in("p2", "claude")));
            } else {
                has(&passes(&[]), &["web-coord: back, with its conversation"]);
            }
        }
    }
    // What runs there can have got the number of one that was killed. And which one it has may not be to read.
    for (text, is_there) in [(r#"{"pid": 200, "sessionId": "c1"}"#, false), ("{\"pid\": 2", true), ("", true)] {
        let w = ended();
        another(&w, "old shell");
        change(&w, "p2", json!({"runs": "cc"}));
        w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
        w.write(".claude/sessions/200.json", text);
        if !is_there {
            let file = fs::File::options().write(true).open(w.folder().join(".claude/sessions/200.json")).unwrap();
            file.set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
        }
        if is_there {
            assert_eq!(leaves(&[]), is_open_in("p2", "cc"), "{text}");
            untouched(&w);
            assert_eq!(leaves(&["web-coord", "--back", "c1"]), format!("heel: {}", is_open_in("p2", "cc")));
        } else {
            assert!(matches!(heel_resume(&["web-coord", "--back", "c1"]).0, Last::Becomes(_)), "{text}");
            has(&passes(&[]), &["web-coord: back, with its conversation"]);
        }
    }
}

#[test]
fn another_folder_ends_nothing() {
    let w = plain("idle");
    let (folder, other) = (w.tree("web-coord"), w.folder().to_str().unwrap().to_owned());
    change(&w, "p1", json!({"cwd": other}));
    has(
        &leaves(&[]),
        &[&format!("web-coord: the shell in its pane is in another folder: go to {folder} there, and run heel resume again")],
    );
    untouched(&w);
    change(&w, "p1", and(had("c2"), json!({"cwd": folder})));
    runs_claude(&w, "p1", "idle", &["--resume", "c2"]);
    chat(&w, "c2", &other, &["web"]);
    has(&leaves(&[]), &[&format!("its conversation belongs to another folder than {folder}: left alone")]);
    untouched(&w);
    fs::remove_dir_all(&folder).unwrap();
    has(&leaves(&[]), &["can't tell which folder it works in: left alone"]);
}

// --- Which ones, and in which pane ---

#[test]
fn a_complete_one_is_left_alone() {
    let w = plain("idle");
    runs_claude(&w, "p1", "idle", COMPLETE);
    assert_eq!(passes(&[]), "web-coord: already complete, left alone");
    untouched(&w);
}

#[test]
fn tabs_without_a_name_get_one() {
    let w = plain("idle");
    let folder = space(&w, "w2", "web-general");
    pane(&w, "p2", "w2", &folder, had("c2"));
    let names = |w: &World| w.list("tabs").iter().map(|tab| tab["label"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let name = |w: &World, is: &str| w.list("tabs").iter_mut().for_each(|tab| tab["label"] = json!(is));
    runs_claude(&w, "p2", "idle", &["--remote-control", "web-general", "--append-system-prompt", "text"]);
    name(&w, "1");
    has(&passes(&[]), &["web-coord: back", "web-general: already complete"]);
    assert_eq!(names(&w), ["coordinator", "general"]);

    // One that the user named keeps it.
    name(&w, "mine");
    forgets_calls(&w);
    passes(&[]);
    runs_claude(&w, "p1", "idle", COMPLETE);
    w.without("ended");
    passes(&[]);
    assert_eq!(names(&w), ["mine", "mine"]);
    not_called(&w, &["tab rename"]);

    name(&w, "1");
    w.with("tab-rename-fails");
    has(
        &passes(&[]),
        &["heel: couldn't name the tab coordinator\nweb-coord: already complete", "heel: couldn't name the tab general"],
    );
}

#[test]
fn a_busy_one_is_left_alone() {
    for now in ["working", "blocked", "unknown"] {
        let w = plain(now);
        let said = leaves(&[]);
        assert_eq!(
            said,
            format!("web-coord: it's {now}, not idle, so it was left alone: run heel resume again in a terminal when it's idle")
        );
        untouched(&w);
    }
}

#[test]
fn a_claude_that_only_answers_something_is_left_to_end() {
    let w = plain("idle");
    runs_claude(&w, "p1", "idle", &["--safe-mode", "-p", "/effort status"]);
    let said =
        "something else runs in its pane p1, so it was left alone: if it isn't back in a moment, end that, then run heel resume web-coord again in a terminal";
    assert_eq!(leaves(&[]), format!("web-coord: {said}"));
    untouched(&w);
}

#[test]
fn two_shells_are_not_guessed_between() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    pane(&w, "p1", "w1", &folder, json!({}));
    pane(&w, "p2", "w1", &folder, json!({}));
    chat(&w, "c1", &folder, &["web"]);
    has(&leaves(&[]), &["more than one shell in its workspace could be its pane: type heel resume in the one you want it in"]);
    for pane in ["p1", "p2"] {
        change(&w, pane, json!({"runs": "vim"}));
    }
    has(&leaves(&[]), &["nothing in its workspace is free for it: open a new pane there, and type heel resume in that one"]);
    not_called(&w, &["agent start"]);
}

#[test]
fn no_dashboard_pane_is_taken_for_claudes() {
    let w = ended();
    let folder = w.tree("web-coord");
    w.list("panes").clear();
    pane(&w, "p1", "w1", &folder, json!({}));
    for name in ["terminal", "report", "usage", "settings"] {
        pane(&w, &format!("at-{name}"), "w1", &folder, json!({"label": name}));
    }
    passes(&[]);
    called(&w, &["agent start web-coord --kind claude --pane p1 "]);
}

#[test]
fn the_name_that_herdr_knows_tells_the_pane() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    chat(&w, "c1", &folder, &["web"]);
    pane(&w, "p1", "w1", &folder, json!({}));
    pane(&w, "p2", "w1", &folder, json!({}));
    w.list("agents").push(json!({"workspace_id": "w1", "pane_id": "p2", "name": "web-coord"}));
    passes(&[]);
    called(&w, &["agent start web-coord --kind claude --pane p2 "]);
    forgets_calls(&w);
    w.list("agents")[0]["workspace_id"] = json!("w7");
    assert_eq!(leaves(&[]), "web-coord: another workspace has an agent of that name: left alone");
    not_called(&w, &["agent start"]);
}

#[test]
fn a_pane_that_herdr_hasnt_started_yet_is_left_alone() {
    let w = plain("idle");
    // Its process can't be told once it has been found.
    w.says("herdr-hangs", "pane process-info");
    has(&leaves(&[]), &["web-coord: herdr hasn't started its pane yet: run heel resume again in a terminal in a moment"]);
    untouched(&w);
}

#[test]
fn what_herdr_doesnt_list_is_said() {
    let w = plain("idle");
    for (list, what) in [("pane.list", "panes"), ("agent.list", "agents")] {
        w.says("no-list", list);
        assert_eq!(leaves(&[]), format!("web-coord: herdr didn't list its {what}, so it was left alone: not now"));
    }
    untouched(&w);
}

#[test]
fn in_place_the_folder_is_shared_and_the_names_tell() {
    let w = herdr();
    let desk = w.folder().join("desk").to_str().unwrap().to_owned();
    fs::create_dir(&desk).unwrap();
    for (space, label, id, talk) in [("w1", "desk-coord", "p1", "c1"), ("w2", "desk-general", "p2", "c2")] {
        w.list("workspaces").push(json!({"workspace_id": space, "label": label}));
        pane(&w, id, space, &desk, json!({}));
        chat(&w, talk, &desk, &[label.trim_end_matches("-coord")]);
    }
    let said = passes(&[]);
    has(&start_of(&w, "desk-coord"), &["--pane p1 ", "--resume c1"]);
    has(&start_of(&w, "desk-general"), &["--pane p2 ", "--resume c2"]);
    lacks(&(said + &start_of(&w, "desk-general")), &["git fetch"]);
}

#[test]
fn topics_are_not_looked_at() {
    let w = plain("idle");
    let folder = space(&w, "w2", "feat/x");
    pane(&w, "p9", "w2", &folder, json!({}));
    passes(&[]);
    not_called(&w, &["--pane p9"]);
}

/// Both of a project have its name, or that of its folder.
#[test]
fn one_name_is_for_both_of_a_project() {
    let w = plain("idle");
    let folder = space(&w, "w2", "web-general");
    pane(&w, "p2", "w2", &folder, had("c2"));
    chat(&w, "c2", &folder, &["web-general"]);
    for (name, texts, not) in [
        ("web", &["web-coord: ", "web-general: "][..], &[][..]),
        ("app", &["web-coord: ", "web-general: "], &[]),
        ("web-coord", &["web-coord: "], &["web-general: "]),
        ("web-general", &["web-general: "], &["web-coord: "]),
    ] {
        let said = passes(&[name]);
        has(&said, texts);
        lacks(&said, not);
    }
    has(&passes(&["web", "--workspace", "w2"]), &["web-general: "]);
    assert_eq!(leaves(&["web", "--workspace", "w3"]), "heel: no coordinator or general session named web is open in herdr");
}

// --- Typed in its own pane ---

#[test]
fn from_inside_its_claude_it_ends_nothing() {
    let w = plain("idle");
    w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
    has(
        &leaves(&[]),
        &["this runs inside its Claude, which has to end first: type /exit there, then heel resume in the same pane"],
    );
    untouched(&w);
    w.state().sets.insert("HERDR_PANE_ID", "p2".to_owned());
    passes(&[]);
    assert!(has_ended(&w));
}

/// As after /exit in its chat. In that one, even though there is another shell.
#[test]
fn typed_in_its_own_pane_it_leaves_the_rest_to_another_one() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    pane(&w, "p1", "w1", &folder, json!({"runs": "bash heel resume"}));
    pane(&w, "p2", "w1", &folder, json!({}));
    w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
    w.state().group = 200;
    has(&leaves(&["web", "--workspace", "w1"]), &["heel resume web-coord --fresh"]);
    has(&leaves(&["web", "--fresh"]), &[&format!("the shell in its pane is in another folder: go to {folder} there")]);
    w.state().folder = Some(folder.clone());
    let (last, said) = heel_resume(&["web", "--fresh"]);
    assert_eq!(said, "web-coord: comes back in this pane in a moment");
    let words = |fresh: &[&str]| {
        let words = ["web-coord", "--workspace", "w1", "--pane", "p1"].iter().chain(fresh);
        Last::Leaves(words.map(|word| (*word).to_owned()).collect(), 0)
    };
    assert_eq!(last, words(&["--fresh"]));
    chat(&w, "c1", &folder, &["web"]);
    let (last, said) = heel_resume(&[]);
    assert_eq!(said, "web-coord: comes back in this pane in a moment, with its conversation");
    assert_eq!(last, words(&[]));
    not_called(&w, &["agent start"]);

    // That one waits for the prompt, and nobody sees what it prints.
    w.state().sets.remove("HERDR_PANE_ID");
    w.meanwhile(|files| {
        files.change("panes", |panes| panes[0]["runs"] = json!(""));
    });
    has(&passes(&["web-coord", "--workspace", "w1", "--pane", "p1"]), &["web-coord: back, with its conversation"]);
    called(&w, &["agent start web-coord --kind claude --pane p1", "agent prompt web-coord You have just been restarted"]);
    not_called(&w, &["notification show", "pane close p1"]);
    w.says("start-errors", "no such thing");
    leaves(&["web-coord", "--workspace", "w1", "--pane", "p1"]);
    called(&w, &["notification show web-coord isn't back yet --body Claude didn't come up ready in pane p1."]);
}

/// Beside a coordinator there may be a terminal of the user's own.
#[test]
fn a_terminal_beside_it_is_not_its_pane() {
    let w = herdr();
    let folder = space(&w, "w1", "web-coord");
    chat(&w, "c1", &folder, &["web"]);
    pane(&w, "p1", "w1", &folder, json!({}));
    pane(&w, "p2", "w1", &folder, json!({"label": "terminal", "runs": "bash heel resume"}));
    w.state().sets.insert("HERDR_PANE_ID", "p2".to_owned());
    w.state().group = 200;
    has(&passes(&[]), &["web-coord: back, with its conversation"]);
    called(&w, &["agent start web-coord --kind claude --pane p1"]);
}

/// Only one of several can go on in this pane. The others come back as before.
#[test]
fn the_others_come_back_right_now() {
    let w = herdr();
    for (space_, who, pane_, talk, name) in
        [("w2", "web-general", "p2", "c2", "web-general"), ("w1", "web-coord", "p1", "c1", "web")]
    {
        let folder = space(&w, space_, who);
        chat(&w, talk, &folder, &[name]);
        pane(&w, pane_, space_, &folder, json!({"runs": if pane_ == "p1" { "bash heel resume" } else { "" }}));
        w.state().folder = Some(folder);
    }
    w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
    w.state().group = 200;
    let (last, said) = heel_resume(&[]);
    has(&said, &["web-general: back, with its conversation", "web-coord: comes back in this pane"]);
    assert!(matches!(last, Last::Leaves(..)));
}

#[test]
fn all_that_a_command_said_is_shown() {
    let mut said = Said::new(false);
    let git = "hint: You can choose:\nhint:\n\nfatal: Not possible to \u{1b}[31mfast-forward, aborting.\n";
    said.words_of(&Failed::new("git merge", Why::Ended(Some(128), git.to_owned())));
    assert_eq!(said.all(), "hint: You can choose:\nhint:\n\nfatal: Not possible to [31mfast-forward, aborting.");
    let mut said = Said::new(false);
    said.words_of(&Failed::new("git merge", Why::Ended(Some(1), "\n".to_owned())));
    said.words_of(&Failed::new("git merge", Why::NotThere));
    assert_eq!(said.all(), "");
}

/// Also of one that it leaves alone.
#[test]
fn they_get_their_places_in_the_sidebar() {
    let w = herdr();
    other(&w, "o1", "o1");
    ours(&w, "a", "a");
    for (id, branch, label) in [("c", "app-coord", "coordinator"), ("g", "app-general", "general")] {
        let folder = space(&w, id, branch);
        w.list("workspaces").last_mut().unwrap()["label"] = json!(label);
        pane(&w, &format!("p-{id}"), id, &folder, json!({"runs": "vi notes"}));
    }
    let _ = resume(&[], &mut Said::new(false));
    assert_eq!(sidebar(&w), "o1 g c a");
}
