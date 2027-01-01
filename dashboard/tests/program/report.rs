//! The report in a real terminal with clicks, and with real processes. What each row says, and what changes as time passes, is checked in
//! src/report/tests/.

use crate::home::{soon, Home};
use crate::terminal::{Left, Terminal, BACK, NO_CLICKS};
use serde_json::{json, Value};
use std::fs;
use std::time::{Duration, Instant};

/// One frame of 113 columns.
fn report(home: &Home, more: &[&str]) -> Vec<String> {
    let mut heel = home.heel(&[&["report", "--once"], more].concat());
    let said = home.ends(heel.env("COLUMNS", "113").env("LINES", "22"));
    assert_eq!(said.status, Some(0), "{said:?}");
    said.out.lines().map(str::to_owned).collect()
}

#[track_caller]
fn row<'a>(lines: &'a [String], text: &str) -> &'a str {
    lines.iter().find(|line| line.contains(text)).unwrap_or_else(|| panic!("no {text}: {lines:#?}"))
}

fn setting(home: &Home, line: &str) {
    home.write("home/.config/heel/projects/app.md", &format!("# app\n\n- {line}\n"));
}

/// The shell gets no codes from the mouse, and its screen back.
#[track_caller]
fn is_given_back(left: &Left) {
    assert!(left.out.contains(&[NO_CLICKS, BACK].concat()), "{:?}", left.out);
}

// --- With real processes ---

/// What the agent there runs is found below the shell of its pane, for as long as it runs.
#[test]
fn while_tests_run_the_row_says_so() {
    let home = Home::new();
    home.topic("w1", "feat/a", "working");
    home.write("tests/go", "");
    home.write("tests/run.sh", "echo $$ >tests/pid\nwhile [[ -e tests/go ]]; do sleep 0.1; done\n");
    let below = r#""$@"; :"#;
    let mut agent = home.command("bash");
    agent.args(["-c", below, "agent", "bash", "-c", below, "tool", "bash", "tests/run.sh"]).current_dir(home.path(""));
    let shell = home.starts(agent.stderr(std::process::Stdio::null()));
    home.adds("panes", &json!({"pane_id": "w1:p1", "shell": shell, "runs": ""}));
    let process: i32 = soon("tests", || fs::read_to_string(home.path("tests/pid")).ok()?.strip_suffix('\n')?.parse().ok());
    let lines = report(&home, &[]);
    assert!(row(&lines, "feat-a").contains("▸ feat-a "), "{lines:#?}");
    assert!(row(&lines, "feat-a").contains("running tests ◉━━━━━━━○───────○"), "{lines:#?}");
    // SAFETY: this test started it. Nobody could have said that it's over.
    unsafe { libc::kill(process, libc::SIGKILL) };
    soon("an end", || (!row(&report(&home, &[]), "feat-a").contains("running tests")).then_some(()));
    assert!(row(&report(&home, &[]), "feat-a").contains("working      ◉"));
}

/// A plain folder, with the other agents of its herdr workspace.
#[test]
fn without_a_repository_it_lists_the_other_agents() {
    let home = Home::new();
    home.goes_to("desk");
    home.sets.borrow_mut().insert("HERDR_WORKSPACE_ID".into(), "wD".into());
    for (space, name, status) in [("wD", "desk-coord", "working"), ("wD", "trip-ideas", "blocked"), ("wX", "other", "working")] {
        home.adds("agents", &json!({"workspace_id": space, "pane_id": name, "name": name, "agent_status": status}));
    }
    let lines = report(&home, &["--no-repo"]);
    assert!(row(&lines, "desk").contains("1 open"), "{lines:#?}");
    assert!(row(&lines, "trip-ideas").contains("needs you"), "{lines:#?}");
    for other in ["desk-coord", "other", "PR"] {
        assert!(!lines.iter().any(|line| line.contains(other)), "{other}: {lines:#?}");
    }
    assert!(!home.text_of("fake/calls").contains("gh "));
    let said = home.ends(&mut home.heel(&["report", "--once"]));
    assert_eq!(said.status, Some(1));
    said.has("No report here");
}

#[test]
fn a_theme_that_only_herdr_knows_is_named() {
    let home = Home::new();
    home.topic("w1", "feat/x", "working");
    home.write("home/.config/herdr/config.toml", "[theme]\nname = \"aurora\"\n");
    assert!(report(&home, &[])[0].contains("1 open · herdr's theme aurora is new here: heel update"));
    // herdr doesn't know it either, and has its default then.
    let problem = "unknown theme name theme.name = \"aurora\"; using \"catppuccin\"; valid themes: catppuccin\n";
    home.write("fake/config-problem", problem);
    assert!(!report(&home, &[]).concat().contains("aurora"));
}

// --- In a real terminal ---

#[test]
fn it_moves_until_nobody_sees_it() {
    let home = Home::new();
    home.topic("w1", "feat/x", "working");
    home.topic("w2", "feat/y", "blocked");
    home.herdr_listens();
    let mut terminal = Terminal::open(&home, &["report"]);
    for moving in ["⠹", "⠴"] {
        terminal.draws(moving);
    }
    home.write("fake/hidden", "");
    terminal.stands_still();
    let all = terminal.all();
    assert!(all.starts_with("\x1b[?1049h\x1b[?25l"), "it didn't take the screen");
    assert!(all.contains("\x1b[?2026h") && !all.contains("\x1b[2J"), "each frame comes at once, and it's never cleared");
    is_given_back(&terminal.ends_by(libc::SIGKILL));
}

/// Two topics, one with a pull request, and a merged one whose lead is gone. The browser is a file.
fn clickable(processes: &str) -> Home {
    let home = Home::new();
    setting(&home, "Animations: off");
    home.herdr_listens();
    for browser in ["open", "xdg-open"] {
        home.has_command(browser, "#!/bin/sh\nprintf '%s\\n' \"$@\" >>\"$FAKE/opened\"\n");
    }
    home.write("fake/opened", "");
    is_attached(&home, processes);
    home.has_command("ps", "#!/bin/sh\ncat \"$FAKE/processes\"\n");
    home.topic("w1", "feat/x", "working");
    home.topic("w2", "fix/y", "idle");
    home.space("w3", "feat/gone");
    for (state, branch, number) in [("open", "fix/y", 12), ("merged", "feat/gone", 11)] {
        home.adds(
            "pulls",
            &json!({"state": state, "branch": branch, "headRefName": branch, "number": number, "title": format!("about {branch}"),
                "url": page(number)}),
        );
    }
    home
}

fn page(number: u32) -> String {
    format!("https://github.com/example/app/pull/{number}")
}

/// The processes on this computer, each with its number, its parent's and its command.
fn is_attached(home: &Home, processes: &str) {
    home.write("fake/processes.new", processes);
    fs::rename(home.path("fake/processes.new"), home.path("fake/processes")).unwrap();
}

/// The pages that the browser was asked for.
fn opened(home: &Home) -> Vec<String> {
    home.text_of("fake/opened").lines().map(str::to_owned).collect()
}

/// The panes that herdr was asked to go to.
fn focused(home: &Home) -> Vec<String> {
    let told = fs::read_to_string(home.path("fake/told")).unwrap_or_default();
    let all = told.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    all.filter(|one| one["method"] == "agent.focus").map(|one| one["params"]["target"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_click_goes_to_the_lead_or_the_pull_request() {
    let home = clickable("9 1 herdr\n");
    let mut terminal = Terminal::open(&home, &["report"]);
    // First what does nothing, also later: a drag, the wheel, the headings and keys.
    terminal.drags("fix-y");
    for text in ["fix-y", "about feat/gone"] {
        terminal.turns_the_wheel(text);
    }
    for text in ["work    PR", "3 open", "merged"] {
        terminal.clicks_row(text);
    }
    terminal.types("x\r\x1a\x1b[A");
    // The topic without a lead, and its line in the list of merged ones, go to its pull request.
    let (mut panes, mut pages) = (vec![], vec![]);
    let mut comes = |terminal: &mut Terminal, pane: Option<&str>, number: Option<u32>| {
        panes.extend(pane.map(str::to_owned));
        pages.extend(number.map(page));
        terminal.until("there", |_| (focused(&home).len() >= panes.len() && opened(&home).len() >= pages.len()).then_some(()));
        assert_eq!((focused(&home), opened(&home)), (panes.clone(), pages.clone()));
    };
    terminal.clicks_row("feat-x");
    comes(&mut terminal, Some("w1:p1"), None);
    terminal.clicks_row("feat-gone ");
    comes(&mut terminal, None, Some(11));
    terminal.clicks("#12");
    comes(&mut terminal, None, Some(12));
    terminal.clicks_row("about feat/gone");
    comes(&mut terminal, None, Some(11));
    terminal.clicks_row("fix-y");
    comes(&mut terminal, Some("w2:p1"), None);
    // In a small pane, and back in a large one.
    terminal.resizes(62, 9);
    terminal.shows("●━●━◉─○");
    terminal.clicks("#12");
    comes(&mut terminal, None, Some(12));
    terminal.resizes(113, 22);
    terminal.shows("work    PR");
    terminal.clicks_row("feat-x");
    comes(&mut terminal, Some("w1:p1"), None);
    // With a theme that says all colors, the terminal isn't asked for its own.
    assert!(!terminal.all().contains("[?996n"));
    assert_eq!(terminal.copied(), Vec::<String>::new());
    let left = terminal.ends_by(libc::SIGTERM);
    is_given_back(&left);
    assert!(left.input, "the input is not as before");
    assert!(!home.text_of("fake/calls").contains("herdr "), "all of it goes over the socket");
}

/// herdr passes what is copied (OSC 52) on to the computer of the one who clicked.
#[test]
fn a_click_from_another_computer_copies_the_address() {
    let there = "9 1 /usr/bin/herdr remote-client-bridge\n";
    let home = clickable(there);
    let mut terminal = Terminal::open(&home, &["report"]);
    terminal.clicks("#12");
    terminal.shows(&format!("copied: {}", page(12)));
    assert_eq!(opened(&home), Vec::<String>::new());
    // Then someone sits here too, and herdr doesn't say who clicked.
    is_attached(&home, &format!("{there}10 1 herdr\n"));
    terminal.clicks("#11");
    terminal.shows(&format!("copied: {}", page(11)));
    terminal.until("opened", |_| (opened(&home) == [page(11)]).then_some(()));
    terminal.stands_still(); // it's drawn again meanwhile, and not copied again
    assert_eq!(terminal.copied(), [page(12), page(11)]);
    let left = terminal.ends(|it| it.types("\x03"));
    is_given_back(&left);
    assert!(left.input, "the input is not as before");
}

/// That screen in a terminal that is dark, and turns light once it's drawn in dark. All that the terminal got, and herdr's two default
/// themes show in the color of its small print.
fn in_one_that_turns_light(home: &Home, screen: &str) -> String {
    const DARK: &str = "38;2;127;132;156m";
    const LIGHT: &str = "38;2;140;143;161m";
    let mut terminal = Terminal::open(home, &[screen]);
    let mut answered = 0;
    let mut waits_for = |terminal: &mut Terminal, color: &str, light: u8| {
        terminal.until(color, |it| {
            let all = it.all();
            while answered < all.matches("\x1b[?996n").count() {
                it.types(&format!("\x1b[?997;{light}n\x1b]11;rgb:10/10/10\x1b\\\x1b]4;15;rgb:f0/f0/f0\x1b\\")); // and the last one
                answered += 1;
            }
            all.contains(color).then_some(())
        });
    };
    waits_for(&mut terminal, DARK, 1);
    assert!(!terminal.all().contains(LIGHT));
    terminal.types("\x1b[?997;2n");
    waits_for(&mut terminal, LIGHT, 2);
    terminal.stands_still();
    let all = terminal.all();
    let (before, after) = all.split_once(LIGHT).unwrap();
    assert!(before.split_once(DARK).unwrap().0.contains("\x1b[?996n"), "it doesn't ask before it draws");
    assert!(!after.contains(DARK), "it doesn't stay light");
    assert!(all.contains("\x1b[?2031h"), "it isn't asked to say when it turns");
    assert!(!all.contains('⠹'), "it moves");
    let left = terminal.ends_by(libc::SIGTERM);
    assert!(left.out.contains(BACK) && left.input); // BACK has the terminal no longer say when it turns
    let all = all + &left.out;
    assert!(!all.contains("997;"), "the answers are on the screen");
    all
}

/// In a pane without anything to click, the mouse stays herdr's.
#[test]
fn a_pane_switches_with_the_terminal_and_only_the_report_takes_clicks() {
    let home = Home::new();
    home.topic("w1", "feat/x", "working");
    setting(&home, "Animations: off");
    home.write("home/.config/herdr/config.toml", "[theme]\nauto_switch = true\n");
    let clicks = "\x1b[?1000h";
    let report = in_one_that_turns_light(&home, "report");
    assert!(report.contains(clicks));
    // Nothing is known of it here any more.
    fs::rename(home.path("home/.config/heel/state"), home.path("before")).unwrap();
    assert!(!in_one_that_turns_light(&home, "usage").contains(clicks));
    // What has no terminal goes by what a pane heard last.
    assert_eq!(home.ends(&mut home.heel(&["theme", "claude"])).status, Some(0));
    let theme: Value = serde_json::from_str(&home.text_of("home/.claude/themes/heel-theme.json")).unwrap();
    assert_eq!(theme["base"], "light");
    let all = home.ends(&mut home.heel(&["theme"])).out;
    assert!(all.lines().any(|line| line == "yellow #df8e1d"), "{all}");
}

/// Ctrl-C ends the report while a slow terminal is still saying its colors.
#[test]
fn a_slow_terminals_answers_are_not_typed_into_the_shell() {
    let home = Home::new();
    home.write("home/.config/herdr/config.toml", "[theme]\nname = \"terminal\"\n");
    let typed = r#"IFS= read -rs -t 1 -n 1 typed; printf 'typed: %q.' "$typed""#;
    let mut terminal = Terminal::then(&home, &["report"], typed);
    terminal.draws("\x1b]4;15;?");
    terminal.types("\x03");
    let questions = [10, 11].map(|n| n.to_string()).into_iter().chain((0..16).map(|n| format!("4;{n}")));
    // Each at a time of its own, so that a busy computer doesn't make the last one later than the report waits for it.
    let begins = Instant::now() + Duration::from_millis(300);
    let answers = questions.map(|of| format!("\x1b]{of};rgb:10/10/10\x1b\\"));
    let mut answers = answers.zip(0..).map(|(answer, n)| (answer, begins + n * Duration::from_millis(50))).peekable();
    let typed = terminal.until("typed", |it| {
        while let Some((answer, _)) = answers.next_if(|(_, at)| *at <= Instant::now()) {
            it.types(&answer);
        }
        it.all().split_once("typed: ")?.1.split_once('.').map(|(typed, _)| typed.to_owned())
    });
    assert_eq!(typed, "''");
    let all = terminal.all();
    assert!(all.contains("ended 0."), "{all:?}");
    assert!(!all.contains("rgb:"), "the answers are on the screen: {all:?}");
}
