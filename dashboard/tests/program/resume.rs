//! `heel resume` with real processes: a Claude here is one of that name, a shell one in a terminal of its own, and what goes on after the
//! command has ended really does. What it decides, in every case, is checked in src/resume/.

use crate::home::{runs, soon, Home, Said};
use crate::terminal::Terminal;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};

/// What goes on after the command, is a `heel resume` of its clone.
fn home() -> Home {
    let home = Home::new();
    home.clones_heel();
    home.write("home/.config/heel/coordinator.md", "role\n");
    home
}

/// Where the worktree of that one is.
fn tree(home: &Home, name: &str) -> String {
    home.path(&format!("worktrees/{name}")).to_str().unwrap().to_owned()
}

/// A shell in that one's worktree, and what herdr says of the pane besides.
fn pane(home: &Home, id: &str, space: &str, name: &str, more: &Value) {
    let mut pane = json!({"pane_id": id, "workspace_id": space, "tab_id": format!("{space}:t1"), "label": "", "cwd": tree(home, name),
        "runs": "", "agent_status": "unknown", "rect": {"x": 0, "y": 0, "width": 300, "height": 80}});
    pane.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    home.adds("panes", &pane);
}

/// A conversation on disk, which that one had.
fn chat(home: &Home, id: &str, name: &str, title: &str) {
    let folder = tree(home, name);
    let project: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let (title, user) = (json!({"type": "custom-title", "customTitle": title}), json!({"type": "user", "cwd": folder}));
    home.write(&format!("home/.claude/projects/{project}/{id}.jsonl"), &format!("{title}\n{user}\n"));
}

/// A process of that name. It ends with this, if nobody has ended it before.
struct Claude(i32, #[allow(dead_code, reason = "it waits for the end of this")] ChildStdin);

impl Claude {
    fn starts() -> Self {
        let mut claude = Command::new("bash");
        claude.arg0("claude").args(["-c", "read -r -t 60"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut claude = claude.spawn().unwrap();
        let (process, input) = (claude.id() as i32, claude.stdin.take().unwrap());
        // One that has ended is there until someone has waited for it, as its shell would.
        std::thread::spawn(move || claude.wait());
        Claude(process, input)
    }

    /// What herdr says of the pane that it's in front in.
    fn in_front(&self, args: &[&str]) -> Value {
        let argv = [&["claude"], args].concat();
        json!({"agent": "claude", "agent_status": "idle", "pid": self.0, "argv": argv})
    }
}

/// The coordinator web in w1 and the general session in w2, as herdr brings them back.
fn plain(home: &Home, space: &str, name: &str, title: &str) -> Claude {
    let (claude, number) = (Claude::starts(), &space[1..]);
    let talk = format!("c{number}");
    home.space(space, name);
    let mut more = claude.in_front(&["--resume", &talk]);
    more["agent_session"] = json!({"agent": "claude", "value": talk});
    pane(home, &format!("p{number}"), space, name, &more);
    chat(home, &talk, name, title);
    claude
}

/// Its workspace and its conversation, without a pane.
fn space(home: &Home, space: &str, name: &str, title: &str) {
    home.space(space, name);
    chat(home, &format!("c{}", &space[1..]), name, title);
}

#[track_caller]
fn passes(home: &Home, words: &[&str]) -> Said {
    let said = home.ends(&mut home.heel(&[&["resume"], words].concat()));
    assert_eq!(said.status, Some(0), "{said:#?}");
    said
}

#[track_caller]
fn leaves(home: &Home, words: &[&str]) -> Said {
    let said = home.ends(&mut home.heel(&[&["resume"], words].concat()));
    assert_eq!(said.status, Some(1), "{said:#?}");
    said
}

fn calls(home: &Home) -> String {
    home.text_of("fake/calls")
}

#[track_caller]
fn called(home: &Home, call: &str) {
    assert!(calls(home).contains(call), "never called: {call}\n{}", calls(home));
}

#[track_caller]
fn not_called(home: &Home, call: &str) {
    assert!(!calls(home).contains(call), "called: {call}\n{}", calls(home));
}

/// By what the command left behind, which goes on when it has ended.
#[track_caller]
fn soon_called(home: &Home, call: &str) {
    soon(&format!("called: {call}"), || calls(home).contains(call).then_some(()));
}

#[test]
fn a_plain_one_is_ended_and_continued() {
    let home = home();
    let claude = plain(&home, "w1", "web-coord", "web");
    // The size of the one it's typed in isn't meant for this one.
    for name in ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"] {
        home.sets.borrow_mut().insert(name.into(), "120000".into());
    }
    passes(&home, &[]).has("web-coord: back, with its conversation, as web on the phone");
    assert!(!runs(claude.0), "its Claude still runs");
    let calls = calls(&home);
    let start = calls.lines().find_map(|call| call.strip_prefix("herdr agent start web-coord ")).unwrap();
    let (before, settings) = start.split_once(" --settings ").unwrap();
    let role = home.path("home/.config/heel/coordinator.md");
    let begin = "--kind claude --pane p1 --timeout 60000 -- --remote-control web --name web --permission-mode auto --append-system-prompt-file";
    assert_eq!(before, format!("{begin} {}", role.display()));
    let settings: Value = serde_json::from_str(settings.strip_suffix(" --resume c1").unwrap()).unwrap();
    // As light as a new one.
    let mut env = settings["env"].as_object().unwrap().clone();
    env.remove("TURN_START");
    assert_eq!(json!(env), json!({"HEEL_REVIEW_HOOK": "1"}));
    assert_eq!(settings.get("autoCompactWindow"), None);
    assert_eq!(settings["enableArtifact"], false);
    assert_eq!(settings["permissions"]["deny"].as_array().unwrap().len(), 6);
    assert_eq!(settings["skillOverrides"]["code-review"], "name-only");
    // And held to its role by the same hook.
    let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str().unwrap();
    assert_eq!(hook, format!("'{}'", home.path("heel/bin/guard.sh").display()));
    called(&home, "agent prompt web-coord You have just been restarted");
    not_called(&home, "pane close p1");
    not_called(&home, "COMPACT");
    assert!(!home.path("fake/compact-env").exists(), "{}", home.text_of("fake/compact-env"));
}

// --- Typed in the pane that it belongs in ---

/// The command as someone types it there: it's in front in that pane for as long as it runs.
#[track_caller]
fn typed_in(home: &Home, pane: &str, words: &[&str]) -> (i32, String) {
    home.sets.borrow_mut().extend([("HERDR_PANE_ID".into(), pane.into()), ("HERDR_WORKSPACE_ID".into(), "w1".into())]);
    let mut all: Vec<Value> = home.text_of("fake/panes").lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    for one in all.iter_mut().filter(|one| one["pane_id"] == pane) {
        one["pid"] = json!("PID");
        one["argv"] = json!(["bash", "heel"]);
    }
    let text: String = all.iter().map(|one| format!("{one}\n")).collect();
    home.write("tmp/panes", &text.replace("\"PID\"", "$$"));
    // Only the process itself can say its number, right before it's the command.
    let heel = home.heel(&[&["resume"], words].concat());
    let mut typed = home.command("sh");
    typed.args(["-c", r#"sed "s/[$][$]/$$/" "$TMPDIR/panes" >"$FAKE/panes"; exec "$0" "$@""#]);
    typed.arg(heel.get_program()).args(heel.get_args());
    let mut terminal = Terminal::runs(home, &typed, "");
    let status = terminal.until("ended", |it| it.status());
    let said = terminal.all();
    (status, said)
}

#[test]
fn typed_in_its_own_pane_it_comes_back_there() {
    let home = home();
    space(&home, "w1", "web-coord", "web");
    for id in ["p1", "p2"] {
        pane(&home, id, "w1", "web-coord", &json!({}));
    }
    let (status, said) = typed_in(&home, "p1", &[]);
    assert_eq!(status, 1, "{said}");
    let folder = tree(&home, "web-coord");
    assert!(said.contains(&format!("the shell in its pane is in another folder: go to {folder} there")), "{said}");
    home.goes_to("worktrees/web-coord");
    // In that one, even though there is another shell.
    let notes = "#!/bin/sh\necho \"$PWD ${HERDR_PANE_ID-no pane}: $*\" >>\"$FAKE/from\"\nexec \"$HEEL_STAND_IN\" herdr \"$@\"\n";
    home.has_command("herdr", notes);
    let (status, said) = typed_in(&home, "p1", &[]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("web-coord: comes back in this pane in a moment, with its conversation"), "{said}");
    soon_called(&home, "agent start web-coord --kind claude --pane p1");
    called(&home, "--resume c1");
    not_called(&home, "pane close p1");
    soon_called(&home, "agent prompt web-coord You have just been restarted");
    // What goes on is no command of that pane any more, and holds on to no folder.
    let from = home.text_of("fake/from");
    let start = from.lines().find(|line| line.contains(": agent start web-coord ")).unwrap();
    assert!(start.starts_with(&format!("{} no pane: ", home.path("home").display())), "{start}");
}

#[test]
fn the_others_come_back_as_before() {
    let home = home();
    for (id, place, name, title) in [("p2", "w2", "web-general", "web-general"), ("p1", "w1", "web-coord", "web")] {
        space(&home, place, name, title);
        pane(&home, id, place, name, &json!({}));
    }
    home.goes_to("worktrees/web-coord");
    let (status, said) = typed_in(&home, "p1", &[]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("web-general: back, with its conversation"), "{said}");
    assert!(said.contains("web-coord: comes back in this pane"), "{said}");
    soon_called(&home, "agent start web-coord --kind claude --pane p1");
    soon_called(&home, "agent prompt web-coord ");
}

#[test]
fn what_fails_there_is_said_before_or_in_herdr() {
    let home = home();
    home.space("w1", "web-coord");
    pane(&home, "p1", "w1", "web-coord", &json!({}));
    home.goes_to("worktrees/web-coord");
    let (status, said) = typed_in(&home, "p1", &[]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("heel resume web-coord --fresh"), "{said}");
    not_called(&home, "agent start");
    home.write("fake/start-errors", "no such thing\n");
    let (status, said) = typed_in(&home, "p1", &["web", "--fresh"]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("web-coord: comes back in this pane in a moment"), "{said}");
    assert!(!said.contains("conversation"), "{said}");
    soon_called(&home, "notification show web-coord isn't back yet");
}

/// Beside a coordinator there may be a terminal of the user's own.
#[test]
fn a_terminal_beside_it_is_not_its_pane() {
    let home = home();
    space(&home, "w1", "web-coord", "web");
    pane(&home, "p1", "w1", "web-coord", &json!({}));
    pane(&home, "p2", "w1", "web-coord", &json!({"label": "terminal"}));
    let (status, said) = typed_in(&home, "p2", &[]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("web-coord: back, with its conversation"), "{said}");
    called(&home, "agent start web-coord --kind claude --pane p1");
}

// --- In its pane, as its hook has told herdr to ---

/// Runs that, which becomes Claude: what that is started with, and the mark that it came back.
#[track_caller]
fn becomes(home: &Home, mut heel: Command) -> (String, std::path::PathBuf) {
    home.has_command("claude", "#!/bin/sh\necho \"$$ $*\"\n");
    let heel = heel.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let process = heel.id().to_string();
    let end = heel.wait_with_output().unwrap();
    let said = String::from_utf8(end.stdout).unwrap();
    assert!(end.status.success(), "{said}{}", String::from_utf8_lossy(&end.stderr));
    // By the very process that herdr started.
    let args = said.lines().last().and_then(|last| last.strip_prefix(&format!("{process} ")));
    let args = args.unwrap_or_else(|| panic!("not {process}: {said}")).to_owned();
    not_called(home, "agent start");
    (args, home.path(&format!("home/.config/heel/state/back/{process}")))
}

fn back(home: &Home, name: &str, talk: &str) -> Command {
    home.heel(&["resume", name, "--back", talk])
}

#[test]
fn herdr_starts_it_once_with_the_options_of_now() {
    let home = home();
    space(&home, "w1", "web-coord", "web");
    space(&home, "w2", "web-general", "web-general");
    home.goes_to("home");
    home.setting("Coordinator model: opus");
    let (args, mark) = becomes(&home, back(&home, "web-coord", "c1"));
    let role = home.path("home/.config/heel/coordinator.md");
    let begin = format!(
        "--remote-control web --name web --permission-mode auto --append-system-prompt-file {} --settings ",
        role.display()
    );
    assert!(args.starts_with(&begin) && args.ends_with(" --model opus --resume c1"), "{args}");
    assert!(mark.exists(), "nothing says that it came back");
    // The hook of that Claude goes by the status, and gives it what goes where errors go.
    let process = mark.file_name().unwrap().to_str().unwrap();
    let settles = || home.ends(&mut home.heel(&["resume", "web-coord", "--settle", process]));
    let first = settles();
    assert_eq!((first.status, first.out.as_str()), (Some(2), ""));
    assert!(first.words.starts_with("You have just been restarted, with this conversation"), "{first:?}");
    let again = settles();
    assert_eq!((again.status, again.out.as_str(), again.words.as_str()), (Some(0), "", ""));
    let (args, _) = becomes(&home, back(&home, "web-general", "c2"));
    assert!(args.starts_with("--remote-control web-general --name web-general "), "{args}");
    assert!(args.contains("You are the general session for web,") && args.ends_with(" --resume c2"), "{args}");
    // Then it's as herdr would have started it by itself, and heel resume can do the rest.
    home.setting("Resume: off");
    let (args, mark) = becomes(&home, back(&home, "web-general", "c2"));
    assert_eq!(args, "--resume c2");
    assert!(!mark.exists(), "it counts as back");
    // By these words it knows a pane with nothing else in it.
    let gone =
        "heel: the conversation c9 isn't there any more. To start a new one, run in a terminal: heel resume web-coord --fresh";
    let said = leaves(&home, &["web-coord", "--back", "c9"]);
    assert_eq!((&*said.out, &*said.words), ("", gone));
}

/// Both begin at once, and herdr says nothing of either. What one has noted counts for as long as it runs, also as Claude.
#[test]
fn of_two_that_cant_see_each_other_one_comes_back() {
    let home = home();
    space(&home, "w1", "web-coord", "web");
    home.has_command("claude", "#!/bin/sh\necho $$ >>\"$FAKE/back\"; exec sleep 50\n");
    let starts = || back(&home, "web-coord", "c1").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut two = [starts(), starts()];
    // One ends, and one goes on.
    let ended = soon("one that ended", || two.iter_mut().position(|one| one.try_wait().unwrap().is_some()));
    let [first, second] = two;
    let (ended, mut other) = if ended == 0 { (first, second) } else { (second, first) };
    let who = soon("back", || fs::read_to_string(home.path("fake/back")).ok().filter(|who| who.ends_with('\n')));
    let is_other = who.trim() == other.id().to_string() && other.try_wait().unwrap().is_none();
    other.kill().unwrap();
    let other = other.wait_with_output().unwrap();
    assert!(is_other, "back: {who}");
    assert_eq!(String::from_utf8([other.stdout, other.stderr].concat()).unwrap(), "");
    let ended = ended.wait_with_output().unwrap();
    assert_eq!(String::from_utf8(ended.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(ended.stderr).unwrap(),
        "heel: web-coord: its conversation is open in another session too: close that one first, then run heel resume web-coord again in a terminal\n"
    );
    assert!(becomes(&home, back(&home, "web-coord", "c1")).0.ends_with(" --resume c1"));
}

/// As after an update, whose program isn't there yet, and can't be fetched either. The chat comes back all the same.
#[test]
fn without_the_program_it_becomes_the_plain_one() {
    let home = home();
    space(&home, "w1", "web-coord", "web");
    home.write("fake/workspaces", "");
    home.has_no_program();
    let heel = || home.command(home.path("heel/bin/heel"));
    let mut it = heel();
    it.args(["resume", "web-coord", "--back", "c1"]);
    let (args, mark) = becomes(&home, it);
    assert_eq!(args, "--resume c1");
    assert!(!mark.exists(), "it counts as back");
    // Any other says why it can't.
    let said = home.ends(heel().arg("resume"));
    assert!(said.status != Some(0) && !said.words.is_empty(), "{said:?}");
    // herdr's plugin says it where the user sees it, if there is anyone to bring back.
    let after = || home.ends(heel().args(["resume", "--after-restart"]));
    assert_eq!(after().status, Some(1));
    not_called(&home, "notification show");
    home.adds("workspaces", &json!({"workspace_id": "w1", "label": "web-coord"}));
    assert_eq!(after().status, Some(1));
    called(&home, "notification show Coordinators aren't back yet");
}

// --- Where herdr keeps the name ---

/// herdr leaves the name on the pane where its own `claude --resume` found no conversation, for as long as that is there. In the shell of
/// that pane, this was done.
fn stuck(job: impl FnOnce(&mut Terminal)) -> (Home, Terminal, Claude) {
    let home = home();
    home.space("w1", "web-general");
    let mut shell = Terminal::shell(&home);
    job(&mut shell);
    let more = json!({"shell": shell.shells(), "agent_session": {"agent": "claude", "value": "c9"}});
    pane(&home, "w1", "w1", "web-general", &more);
    home.adds(
        "agents",
        &json!({"workspace_id": "w1", "pane_id": "w1", "name": "web-general", "agent_status": "unknown", "cwd": tree(&home, "")}),
    );
    let prompt = "me@mac web-general %";
    let gone = "No conversation found with session ID: c9";
    home.write("fake/screen-w1", &format!("claude --resume c9\n{prompt} claude --resume c9\n{gone}\n{prompt} \n"));
    home.write("fake/start-errors", &"{\"error\":{\"code\":\"agent_name_taken\"}}\n".repeat(10));
    // As this machine really says what a shell has started: from /proc on Linux, even without ps, and from ps on a Mac.
    home.sets.borrow_mut().insert("HEEL_PROC".into(), "/proc".into());
    if Path::new("/proc/self/status").exists() {
        home.write("fake/no-ps", "");
    }
    // So the shell of a new pane has to be there too, and has started nothing.
    let other = Claude::starts();
    home.write("fake/other-shells", &format!("{}\n", other.0));
    (home, shell, other)
}

/// Whether that process has started another one.
fn has_one(process: u32) -> bool {
    let list = Command::new("/bin/ps").args(["-axo", "ppid="]).output().unwrap();
    String::from_utf8_lossy(&list.stdout).lines().any(|line| line.trim() == process.to_string())
}

#[test]
fn a_pane_with_nothing_of_the_users_gives_the_name_back() {
    let (home, _shell, _other) = stuck(|_| ());
    passes(&home, &["web-general", "--fresh"]).has("web-general: started with a new conversation");
    called(&home, "pane close w1");
    called(&home, "agent start web-general --kind claude --pane p2");
}

/// That pane isn't closed, nor is a second one left there, and it says so.
#[track_caller]
fn stays(home: &Home) {
    let said = leaves(home, &["web-general", "--fresh"]);
    said.has("herdr still has its name on pane w1");
    said.has("so it's still open: close it, then run heel resume web-general --fresh");
    not_called(home, "pane close w1");
    let panes = home.text_of("fake/panes");
    let ids: Vec<Value> = panes.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["pane_id"].clone()).collect();
    assert_eq!(ids, ["w1"]);
}

/// herdr only says what is in front, so this doesn't show there.
#[test]
fn a_job_in_the_background_keeps_its_pane() {
    let (home, _shell, _other) = stuck(|shell| {
        shell.types("sleep 300 &\n");
        soon("a job", || has_one(shell.shells()).then_some(()));
    });
    stays(&home);
}

#[test]
fn a_stopped_job_keeps_its_pane() {
    let (home, _shell, _other) = stuck(|shell| {
        shell.types("sleep 300\n");
        // Before that, Ctrl-Z would be for the shell, which does nothing with it.
        shell.until("a job in front", |it| (it.in_front() != it.shells()).then_some(()));
        shell.types("\x1a");
        shell.draws("Stopped");
    });
    stays(&home);
}

// --- After a restart of herdr, as its plugin runs it ---

#[test]
fn after_a_restart_each_comes_back_by_itself() {
    let home = home();
    let claudes = [plain(&home, "w1", "web-coord", "web"), plain(&home, "w2", "web-general", "web-general")];
    // herdr says the pane with the focus, which is the coordinator's here.
    home.sets.borrow_mut().insert("HERDR_PANE_ID".into(), "p1".into());
    let said = passes(&home, &["--after-restart"]);
    assert!(claudes.iter().all(|claude| !runs(claude.0)), "one still runs");
    said.has("web-coord: back, with its conversation, as web on the phone");
    said.has("web-general: back, with its conversation, as web-general on the phone");
    let left = Command::new("find").arg(home.path("home/.config/heel/state")).args(["-type", "f"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&left.stdout), "");
}

/// herdr starts a pane only when someone looks at it, which can be hours later.
#[test]
fn one_that_waits_holds_up_no_other() {
    let home = home();
    home.space("w3", "app-coord");
    let agent =
        json!({"workspace_id": "w3", "pane_id": "w3", "name": "app-coord", "agent_status": "unknown", "cwd": tree(&home, "")});
    home.adds("agents", &agent);
    space(&home, "w1", "web-coord", "web");
    pane(&home, "p1", "w1", "web-coord", &json!({"agent_session": {"agent": "claude", "value": "c1"}}));
    let mut waits = home.heel(&["resume", "--after-restart"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    soon_called(&home, "agent start web-coord --kind claude --pane p1");
    let still = waits.try_wait().unwrap().is_none();
    drop(waits.kill());
    let said = waits.wait_with_output().unwrap();
    assert!(still, "it didn't wait for the other one: {said:?}");
    not_called(&home, "agent start app-coord");
    not_called(&home, "notification show");
}
