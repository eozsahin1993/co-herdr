//! The usage in a real terminal, and which project it's about. What it says is checked in src/usage/.

use crate::home::{now, Home};
use crate::terminal::{Terminal, BACK};

/// The limit of five hours, told just now.
fn used(home: &Home, percent: u32) {
    let text = format!(r#"{{"at":{},"rate_limits":{{"five_hour":{{"used_percentage":{percent}}}}}}}"#, now());
    home.write("home/.config/heel/state/limits.json", &text);
}

/// A session of today in that folder.
fn tokens(home: &Home, folder: &str, count: u32) {
    let cwd = home.path(folder).to_str().unwrap().to_owned();
    let name: String = cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let time = home.command("date").args(["-u", "+%Y-%m-%dT%H:%M:%S.000Z"]).output().unwrap().stdout;
    let time = String::from_utf8(time).unwrap();
    let time = time.trim();
    let text = format!(
        r#"{{"type":"user","cwd":"{cwd}"}}
{{"type":"assistant","timestamp":"{time}","message":{{"id":"{name}","usage":{{"input_tokens":{count}}}}}}}
"#
    );
    home.write(&format!("home/.claude/projects/{name}/s1.jsonl"), &text);
}

#[test]
fn it_is_about_the_folder_that_it_runs_in() {
    let home = Home::new();
    used(&home, 37);
    tokens(&home, "home/.herdr/worktrees/app/feat-x", 1000);
    tokens(&home, "desk", 2000);
    home.sets.borrow_mut().extend([("COLUMNS".into(), "40".into()), ("LINES".into(), "22".into())]);
    let here = home.ends(&mut home.heel(&["usage", "--once"]));
    here.has("37%").has("x ").has("1k").has("██ re-read  █ new  ● active").lacks("2k").lacks("\x1b");
    assert_eq!(here.status, Some(0));
    home.ends(&mut home.heel(&["usage", "--chat"])).has("- 5 hours: 37%").has("- x: 1k").lacks("2k");
    home.goes_to("desk");
    for flags in [&["usage", "--once"][..], &["usage", "--once", "--no-repo"]] {
        home.ends(&mut home.heel(flags)).has("desk").has("2k").lacks("1k");
    }
    let bar = home.ends(&mut home.heel(&["bar"]));
    assert_eq!(bar.out, "🟢 5h ▰▰▰▰▱▱▱▱▱▱ 37%");
}

#[test]
fn a_missing_tool_is_named_in_the_pane() {
    let home = Home::new();
    home.has_command("only-this", "");
    home.sets.borrow_mut().insert("PATH".into(), home.path("bin").into());
    let said = home.ends(&mut home.heel(&["usage"]));
    assert_eq!(said.status, Some(1));
    said.has("The usage pane can't run without: git");
}

#[test]
fn the_bars_grow_and_the_terminal_is_given_back() {
    let home = Home::new();
    used(&home, 80);
    tokens(&home, "home/.herdr/worktrees/app/feat-x", 1000);
    let mut terminal = Terminal::open(&home, &["usage"]);
    for text in [" 14%", "○", " 80%"] {
        terminal.draws(text);
    }
    terminal.until("moved on", |it| (it.frames() > 8).then_some(()));
    assert!(terminal.all().starts_with("\x1b[?1049h\x1b[?25l"), "it didn't take the screen");
    let left = terminal.ends_by(libc::SIGTERM);
    assert!(left.out.contains(BACK), "it didn't give the screen back: {:?}", left.out);
    assert!(left.input);
    assert_eq!(left.status, 0);
}

#[test]
fn without_animations_the_bars_are_there_at_once() {
    let home = Home::new();
    used(&home, 80);
    tokens(&home, "home/.herdr/worktrees/app/feat-x", 1000);
    home.write("home/.config/heel/projects/app.md", "# app\n\n- Animations: off\n");
    let mut terminal = Terminal::open(&home, &["usage"]);
    terminal.shows(" 80%");
    terminal.shows(" 1k");
    terminal.stands_still();
    let all = terminal.all();
    assert!(!all.contains(" 14%") && !all.contains('○'), "{all:?}");
    assert!(terminal.frames() <= 4, "{} frames", terminal.frames());
}

#[test]
fn hidden_it_rests_and_catches_up_when_it_is_shown() {
    let home = Home::new();
    home.herdr_listens();
    home.write("fake/hidden", "");
    used(&home, 55);
    tokens(&home, "home/.herdr/worktrees/app/feat-x", 1000);
    let mut terminal = Terminal::open(&home, &["usage"]);
    terminal.shows(" 55%");
    terminal.stands_still(); // a topic that is active blinks for as long as anyone sees it
    used(&home, 77);
    std::fs::remove_file(home.path("fake/hidden")).unwrap();
    terminal.shows(" 77%"); // else it would only look again after a minute
}

#[test]
fn where_herdr_cannot_tell_it_counts_as_shown() {
    let home = Home::new();
    home.write("fake/socket-says", r#"{"error":{"code":"invalid_request"}}"#);
    home.herdr_listens();
    used(&home, 80);
    tokens(&home, "home/.herdr/worktrees/app/feat-x", 1000);
    let mut terminal = Terminal::open(&home, &["usage"]);
    terminal.shows(" 80%");
    let frames = terminal.frames();
    terminal.until("moving on", |it| (it.frames() > frames + 8).then_some(()));
}
