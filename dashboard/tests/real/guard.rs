//! guard.sh, the hook that holds a coordinator to its role: that Claude Code gets its answer, also while the program isn't there. All that
//! it refuses and lets through is in dashboard/src/guard/tests/, and who is started with it in agents/claude-starts.rs.

use crate::check::{until, Check};
use crate::restart::settings;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const GUARD: &str = "bin/guard.sh";
// The check's own folder is a temporary one, where all is allowed. So these name made-up places. Never one in /home: a Mac looks for each
// of those on the network, and that takes a while.
const APP: &str = "/work/app";

fn new() -> Check {
    let c = Check::new();
    c.set("CLAUDE_CODE_SESSION_ID", "s1");
    c.unset("TMPDIR");
    c
}

/// What Claude Code gets back for that. The hook never fails.
#[track_caller]
fn hook(c: &Check, given: &str, words: &[&str]) -> String {
    c.with(given, words);
    c.out()
}

/// And never takes long: if it went round in circles, it would be stopped after three seconds of work, and say nothing.
#[track_caller]
fn soon(c: &Check, given: &str) -> String {
    let began = Instant::now();
    let answer = hook(c, given, &[GUARD]);
    assert!(began.elapsed() < Duration::from_secs(3), "it takes too long, for: {given}");
    answer
}

fn call(tool: &str, folder: &str, input: Value) -> String {
    json!({"hook_event_name": "PreToolUse", "tool_name": tool, "cwd": folder, "tool_input": input}).to_string()
}

fn runs(command: &str) -> String {
    call("Bash", APP, json!({"command": command}))
}

fn says(prompt: &str) -> String {
    json!({"hook_event_name": "UserPromptSubmit", "cwd": APP, "prompt": prompt}).to_string()
}

/// Why it's refused.
#[track_caller]
fn why(answer: &str) -> String {
    let said: Value = serde_json::from_str(answer).unwrap_or_else(|_| panic!("it went through: {answer}"));
    let said = &said["hookSpecificOutput"];
    assert_eq!(said["permissionDecision"], "deny", "{answer}");
    let why = said["permissionDecisionReason"].as_str().unwrap().to_owned();
    assert!(!why.contains('\n'), "more than one line: {why}");
    why
}

#[track_caller]
fn refuses(c: &Check, given: &str, part: &str) {
    let why = why(&soon(c, given));
    assert!(why.contains(part), "{why}");
}

#[track_caller]
fn allows(c: &Check, given: &str) {
    assert_eq!(soon(c, given), "", "refused: {given}");
}

#[test]
fn it_refuses_changes() {
    let c = new();
    refuses(&c, &call("Edit", APP, json!({"file_path": "/work/app/a.md"})), "Edit /work/app/a.md");
    for command in ["rm a", "git commit -m x", "cat > \"src/a b.ts\" <<EOF\nhi\nEOF"] {
        refuses(&c, &runs(command), "heel-kickoff");
    }
    allows(&c, &call("Write", APP, json!({"file_path": "/tmp/x/brief.md"})));
    allows(&c, &runs("ls 2>&1 >/dev/null"));
    allows(&c, &runs("echo x > /tmp/a"));
    // The folder is known from where Claude is, and a temporary one from the session's own variables.
    allows(&c, &call("Bash", "/tmp/w", json!({"command": "echo x > a"})));
    refuses(&c, &runs("echo x > /scratch/me/a"), "heel-kickoff");
    c.set("TMPDIR", "/scratch/me/");
    allows(&c, &runs("echo x > $TMPDIR/a"));
    allows(&c, &runs("echo x > /scratch/me/a"));
}

/// That file is as old as that.
fn is_from(file: &PathBuf, when: SystemTime) {
    File::open(file).and_then(|file| file.set_modified(when)).unwrap();
}

#[test]
fn a_merge_needs_a_yes_from_may_merge() {
    let c = new();
    let commit = "1111111111222222222233333333334444444444";
    let merge = runs(&format!("gh pr merge 42 --squash --match-head-commit {commit}"));
    refuses(&c, &merge, "may-merge.sh");
    let mark = format!("home/.config/heel/state/may-merge/{commit}");
    c.write(&mark, "");
    allows(&c, &merge);
    is_from(&c.t.join(mark), SystemTime::now() - Duration::from_secs(601));
    refuses(&c, &merge, "may-merge.sh");
}

#[test]
fn only_the_user_lifts_it() {
    let c = new();
    let change = runs("rm a");
    allows(&c, &says("Do it yourself"));
    refuses(&c, &change, "heel-kickoff");
    allows(&c, &says("/heel yourself fix the typo"));
    allows(&c, &change);
    allows(&c, &runs("git push"));
    // Only in that session, and for an hour.
    c.set("CLAUDE_CODE_SESSION_ID", "s2");
    refuses(&c, &change, "heel-kickoff");
    c.set("CLAUDE_CODE_SESSION_ID", "s1");
    let file = "home/.config/heel/state/yourself-s1";
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let until: u64 = c.text(file).trim().parse().unwrap();
    assert!((now..=now + 3600).contains(&until), "{until}, and now it's {now}");
    c.write(file, "1000\n");
    refuses(&c, &change, "heel-kickoff");
    assert!(!c.has_file(file), "the old file stays");
}

/// It never ends with status 2, which refuses.
#[test]
fn when_it_fails_the_tool_runs() {
    let c = new();
    allows(&c, "not json");
    allows(&c, "{}");
    // Without its other files.
    c.passes(["mkdir", &c.at("copy")]);
    c.passes(["cp", &c.at("heel/bin/guard.sh"), &c.at("copy")]);
    assert_eq!(hook(&c, &runs("rm a"), &[&c.at("copy/guard.sh")]), "");
}

/// The clone's programs, each by what follows "heel-" in its name.
struct Programs<'a>(&'a Check);

impl Programs<'_> {
    fn at(&self, name: &str) -> PathBuf {
        self.0.t.join("heel/dashboard/bin").join(format!("heel-{name}"))
    }

    /// Another one, that says this. So many days old, or to come.
    fn says(&self, name: &str, script: &str, days: i64) {
        let _ = fs::remove_file(self.at(name)); // it may be a link to the one that cargo built
        self.0.script(&format!("../heel/dashboard/bin/heel-{name}"), &format!("#!/usr/bin/env bash\n{script}\n"));
        let day = |n: i64| Duration::from_secs(n.unsigned_abs() * 24 * 60 * 60);
        let now = SystemTime::now();
        is_from(&self.at(name), if days < 0 { now - day(days) } else { now + day(days) });
    }

    fn removes(&self, name: &str) {
        fs::remove_file(self.at(name)).unwrap();
    }

    /// Somebody asks for the program of this commit, which nobody waits for.
    #[track_caller]
    fn is_asked_for(&self) {
        until("somebody asks for the program", || !self.0.text("fetched").is_empty());
        self.0.remove("fetched");
        self.0.remove("heel/dashboard/bin/tried");
    }
}

/// As after a `git pull` that changed the program, or one that isn't built for this machine.
#[test]
fn without_the_program_the_one_from_before_does_it() {
    let c = new();
    let all = Programs(&c);
    let (change, own) = (runs("rm a"), PathBuf::from(c.is_set("HEEL")));
    // Without a limit on the time, as nobody promises one while it looks for a program.
    let refuses = || assert!(why(&hook(&c, &change, &[GUARD])).contains("heel-kickoff"));
    let allows = || assert_eq!(hook(&c, &change, &[GUARD]), "");
    c.script("../heel/dashboard/fetch.sh", &format!("#!/usr/bin/env bash\necho x >>'{}'\n", c.at("fetched")));
    // There is none at all.
    let before = c.at("before");
    fs::rename(&own, &before).unwrap();
    allows();
    all.is_asked_for();
    // Only one from before.
    fs::hard_link(&before, all.at("000000000000")).unwrap();
    refuses();
    all.removes("000000000000");
    // Of several, that of this commit, whatever is newer, such as one from before that was built just now and doesn't know it.
    const USAGE: &str = r#"echo "usage: heel report" >&2; exit 1"#;
    all.says("222222222222", USAGE, 2);
    all.says("000000000000", "echo another", 1);
    fs::hard_link(&before, &own).unwrap();
    refuses();
    assert!(!c.has_file("fetched"), "it's there, and somebody asked for it");
    // Without that, the newest that can do it, and the right one is asked for.
    fs::rename(&own, all.at("111111111111")).unwrap();
    fs::create_dir(all.at("333333333333")).unwrap();
    is_from(&all.at("333333333333"), SystemTime::now() + Duration::from_secs(300_000));
    all.says("000000000000", "echo older", -3650);
    refuses();
    all.is_asked_for();
    // Also when nobody can tell which one that is.
    fs::rename(c.at("heel/dashboard/binary.sh"), c.at("binary.sh")).unwrap();
    refuses();
    fs::rename(c.at("binary.sh"), c.at("heel/dashboard/binary.sh")).unwrap();
    all.removes("222222222222");
    all.removes("111111111111");
    fs::remove_dir(all.at("333333333333")).unwrap();
    // One from before that doesn't know it lets it through, and says nothing.
    all.says("000000000000", r#"echo "usage: heel report" >&2; exit 2"#, -1);
    allows();
    all.is_asked_for();
    // None may take longer than a few seconds.
    all.says("000000000000", "ulimit -t", -1);
    assert_eq!(hook(&c, &change, &[GUARD]), "3");
    // Nor is anything refused by the one of this commit if that fails.
    all.says(own.file_name().unwrap().to_str().unwrap().strip_prefix("heel-").unwrap(), "exit 2", 0);
    allows();
    fs::remove_file(&own).unwrap();
    // However it's called.
    fs::hard_link(&before, &own).unwrap();
    let answer = c.within(&c.t.join("heel/bin"), || hook(&c, &change, &["bash", "guard.sh"]));
    assert!(why(&answer).contains("heel-kickoff"));
}

/// Each of them runs as Claude Code runs it: its command, in a shell.
#[test]
fn whoever_is_started_gets_hooks_that_run() {
    let c = new();
    c.write("home/.config/heel/coordinator.md", "role\n");
    c.passes(["bin/heel", "init", &c.repo.to_string_lossy()]);
    c.passes("skills/heel-kickoff/start-lead.sh fix/x");
    let tree = c.worktree("feat/x");
    c.workspace("w1", &tree, "feat-x");
    c.agent("feat-x", "working", &tree);
    c.within(&tree, || c.passes("HERDR_WORKSPACE_ID=w1 skills/heel-kickoff/start-worker.sh tests"));
    let ends = r#"{"hook_event_name": "Stop"}"#;
    for (who, is_held) in [("app-coord", true), ("app-general", false), ("fix-x", false), ("feat-x-tests", false)] {
        let hooks = &settings(&c, who)["hooks"];
        let run = |event: &str, given: &str| {
            let command = hooks[event][0]["hooks"][0]["command"].as_str().unwrap_or_else(|| panic!("{who} has no {event}"));
            hook(&c, given, &["sh", "-c", command])
        };
        assert_eq!(run("Stop", ends), "", "{who}");
        assert_eq!(hooks.to_string().contains("guard.sh"), is_held, "{who}: {hooks}");
        if is_held {
            assert!(why(&run("PreToolUse", &runs("rm a"))).contains("heel-kickoff"));
            assert_eq!(run("UserPromptSubmit", &says("/heel yourself")), "");
            assert_eq!(run("PreToolUse", &runs("rm a")), "");
        }
    }
}
