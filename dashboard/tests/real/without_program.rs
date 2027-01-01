//! What the hook of the turns does while Heel's program isn't there: after a `git pull` that changed it, until the new one is here. The one
//! from before does it then. If none can, the hook gets the new one itself, and what nobody can write down meanwhile leaves a mark, as a
//! merge goes by what the user wrote. The review's own hook is in review.rs, and guard.sh in guard.rs.

use crate::check::{until, Check, Started};
use crate::lead::{Lead, HOOK};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const STOP: &str = r#"{"hook_event_name": "Stop"}"#;
const WROTE: &str = r#"{"hook_event_name": "UserPromptSubmit", "prompt": "wait"}"#;
const ASKED: &str = r#"{"hook_event_name": "UserPromptSubmit", "prompt": "From the coordinator: go on"}"#;
const RESUMES: &str = r#"{"hook_event_name": "SessionStart", "source": "resume", "session_id": "abc-1"}"#;

/// The lead feat-x in the middle of its turn, and its clone without the program.
struct Gone<'a> {
    c: &'a Check,
    lead: Lead<'a>,
    /// What was written down before that.
    kept: String,
}

impl<'a> Gone<'a> {
    fn new(c: &'a Check) -> Self {
        let lead = c.lead("idle");
        lead.is_asked();
        // Commands of the check still have one, in the same clone.
        let program = c.is_set("HEEL");
        fs::rename(&program, c.at("heel/program")).unwrap();
        c.set("HEEL", c.at("heel/program"));
        c.set("HEEL_FETCH_PAUSE", "0");
        c.set("HEEL_PANES_URL", format!("file://{}", c.at("published")));
        let kept = c.text(&lead.file);
        Gone { c, lead, kept }
    }

    fn in_shell(&self, script: &str) -> String {
        self.c.asks(["bash", "-c", &format!("source \"$1\"; {script}"), "_", &self.c.at("heel/dashboard/binary.sh")])
    }

    /// Where the clone has its program, once it's there.
    fn program(&self) -> PathBuf {
        PathBuf::from(self.in_shell(r#"echo "$program""#))
    }

    /// It's there to be had from now on, for whatever machine this is.
    fn publishes(&self) {
        let folder = self.c.t.join(format!("published/panes-{}", self.in_shell(r#"echo "$program_key""#)));
        fs::create_dir_all(&folder).unwrap();
        let sums = self.c.asks([
            "sh",
            "-c",
            r#"{ sha256sum "$1" || shasum -a 256 "$1"; } 2>/dev/null"#,
            "_",
            &self.c.at("heel/program"),
        ]);
        let sum = sums.split_whitespace().next().unwrap();
        let names = ["heel-macos-arm64", "heel-macos-x86_64", "heel-linux-arm64", "heel-linux-x86_64"];
        for name in names {
            fs::hard_link(self.c.at("heel/program"), folder.join(name)).unwrap();
        }
        fs::write(folder.join("SHA256SUMS"), names.map(|name| format!("{sum}  {name}\n")).concat()).unwrap();
    }

    /// Somebody has just tried in vain to get it, in the background.
    fn couldnt_be_had(&self) {
        let fails = r#"cd "$program_dir/bin"; echo "$program_key" | tee tried >failed; fetch_failed && echo yes"#;
        assert_eq!(self.in_shell(fails), "yes");
    }

    fn is_gone(&self) {
        fs::remove_file(self.program()).unwrap();
    }

    fn forgets_marks(&self) {
        self.lead.marks().iter().for_each(|mark| fs::remove_file(mark).unwrap());
    }

    /// One from before is there. It's the same, as only its name says which one it is.
    fn has_one_from_before(&self) -> PathBuf {
        let before = self.c.t.join("heel/dashboard/bin/heel-000000000000");
        fs::hard_link(self.c.at("heel/program"), &before).unwrap();
        before
    }

    /// Its file is as it was kept, and nobody has asked for the program yet.
    fn again(&self) {
        self.forgets_marks();
        self.forgets_tries();
        self.c.write(&self.lead.file, &self.kept);
    }

    /// Nobody has asked for it yet.
    fn forgets_tries(&self) {
        for note in ["tried", "failed"] {
            let _ = fs::remove_file(self.c.at(&format!("heel/dashboard/bin/{note}")));
        }
    }

    /// The hook gets that, and ends with that status.
    #[track_caller]
    fn hook(&self, status: i32, event: &str, also: &[&str]) -> String {
        let words = [also, &[HOOK]].concat();
        self.ends(status, self.lead.starts(event, &words), event)
    }

    /// The one that runs beside a session that has just begun.
    #[track_caller]
    fn begun(&self, status: i32, also: &[&str]) -> String {
        let words = [&["TURN_BEGUN_AFTER=0"], also, &[HOOK, "begun"]].concat();
        self.ends(status, self.lead.starts(RESUMES, &words), "begun")
    }

    #[track_caller]
    fn ends(&self, status: i32, hook: Started, what: &str) -> String {
        let is = hook.ends();
        assert!(is == status, "exit status {is}, not {status}, after: {what}\noutput: {}", self.c.out());
        self.c.out()
    }

    #[track_caller]
    fn nobody_knows(&self, after: &str) {
        assert!(!self.lead.is_known(), "it's known, after: {after}");
    }

    #[track_caller]
    fn is_known(&self) {
        assert!(self.lead.is_known(), "nobody knows: {}", self.c.text(&self.lead.file));
    }

    #[track_caller]
    fn is_as_kept(&self, after: &str) {
        assert_eq!(self.c.text(&self.lead.file), self.kept, "it changed: {after}");
    }

    /// Once the program asks git that, there is the file `asks`, and git does that first.
    fn asks_whether_its_held(&self, first: &str) {
        let git = self.c.asks("sh -c 'command -v git'");
        let asks = format!("case \"$*\" in *coordHold*) : >'{}'; {first}\n;; esac", self.c.at("asks"));
        self.c.script("git", &format!("#!/bin/sh\n{asks}\nexec '{git}' \"$@\"\n"));
    }

    /// The download never ends. Its number is in the file `hangs`.
    fn download_hangs(&self) {
        self.hangs("curl");
    }

    fn hangs(&self, name: &str) {
        let at = self.c.at("hangs");
        self.c.script(name, &format!("#!/bin/sh\necho $$ >'{at}.new'; mv '{at}.new' '{at}'\nexec sleep 30\n"));
    }

    /// The download goes on only once there is the file `comes`. It has begun once there is `asked`.
    fn download_waits(&self) {
        let (asked, comes) = (self.c.at("asked"), self.c.at("comes"));
        let waits = format!("while [ ! -e '{comes}' ]; do /bin/sleep 0.05; done");
        self.c.script("curl", &format!("#!/bin/sh\n: >'{asked}'\n{waits}\nPATH=${{PATH#*:}}; exec curl \"$@\"\n"));
    }

    /// Both come one after the other while nobody has the program, and wait for it.
    fn both_wait(&self, first: &str, second: &str, also: &[&str]) -> [Started<'_>; 2] {
        for file in ["asked", "comes"] {
            let _ = fs::remove_file(self.c.at(file));
        }
        if self.program().exists() {
            self.is_gone();
        }
        self.again();
        let first = self.lead.starts(first, &[HOOK]);
        until("the download begins", || self.c.has_file("asked"));
        thread::sleep(Duration::from_millis(50));
        let second = self.lead.starts(second, &[also, &[HOOK]].concat());
        until("both wait", || self.lead.marks().len() == 2);
        [first, second]
    }

    /// The program comes now.
    fn comes(&self) {
        self.c.write("comes", "");
        until("the program is there", || self.program().exists());
    }

    /// What hangs is the check's own, and nothing that ends the hook ends it.
    fn is_over(&self) {
        self.c.passes(["kill", "-KILL", self.c.text("hangs").trim()]);
        self.c.remove("hangs");
    }

    /// The download is over without the program, as curl sees to after a while.
    fn is_given_up(&self) {
        self.c.script("curl", "#!/bin/sh\nexit 1\n"); // it's tried once more
        self.is_over();
        until("it's known that it failed", || self.c.has_file("heel/dashboard/bin/failed"));
    }
}

fn is_dated(file: &str, seconds: u64) {
    File::options().append(true).open(file).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)).unwrap();
}

#[test]
fn nobody_knows_who_wrote() {
    let c = Check::new();
    let gone = Gone::new(&c);
    // What it wouldn't have written down either changes nothing.
    for event in [
        r#"{"hook_event_name": "SessionEnd", "reason": "other"}"#,
        r#"{"hook_event_name": "Stop", "agent_id": "a"}"#,
        r#"{"hook_event_name": "PostToolUse", "tool_name": "TaskStop"}"#,
    ] {
        gone.again();
        gone.hook(1, event, &[]);
        gone.is_known();
        gone.is_as_kept(event);
    }
    for event in [
        WROTE,
        r#"{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}"#,
        r#"{"hook_event_name": "SessionStart", "source": "clear"}"#,
        r#"{"hook_event_name": "UserPromptSubmit""#,
        "",
        ASKED,
        r#"{"hook_event_name": "UserPromptSubmit", "prompt": "<task-notification>it ended"}"#,
        r#"{"hook_event_name": "Stop", "last_assistant_message": "UserPromptSubmit"}"#,
        RESUMES,
        r#"{"hook_event_name": "SessionEnd", "reason": "prompt_input_exit"}"#,
    ] {
        gone.again();
        gone.hook(1, event, &[]);
        gone.nobody_knows(event);
        gone.is_as_kept(event);
    }
    assert!(gone.lead.talks().contains("nobody knows whether the user wrote to feat-x"), "{}", gone.lead.talks());
    gone.again();
    c.remove(&gone.lead.file);
    gone.hook(1, WROTE, &[]);
    assert!(gone.lead.marks().len() == 1 && !c.has_file(&gone.lead.file), "there is more than a mark");
    // That is enough to find it by.
    assert!(gone.lead.talks().contains("nobody knows whether the user wrote to feat-x"), "{}", gone.lead.talks());
    // Its folder can be gone too. Only the user can read what is made.
    gone.forgets_marks();
    fs::remove_dir_all(gone.lead.turns()).unwrap();
    gone.forgets_tries();
    gone.hook(1, WROTE, &[]);
    for made in [gone.lead.turns(), &gone.lead.marks()[0]] {
        assert_eq!(made.metadata().unwrap().permissions().mode() & 0o077, 0, "{}", made.display());
    }
    // Where no mark can be made, as on a full disk, what is there is no longer so.
    gone.again();
    c.script("mktemp", "#!/bin/sh\nexit 1\n");
    gone.hook(1, WROTE, &[]);
    assert_eq!((gone.lead.marks().len(), c.text(&gone.lead.file).as_str()), (0, ""));
    c.remove("bin/mktemp");
    // A coordinator has no turns: nothing is made where it works.
    gone.again();
    let here = || fs::read_dir(&gone.lead.tree).unwrap().count();
    let before = here();
    gone.hook(1, WROTE, &["TURN_FILE=", "HEEL_ONLY_IN="]);
    assert_eq!(here(), before);
    gone.is_as_kept("a coordinator's");
    gone.again();
    gone.hook(1, WROTE, &["HEEL_ONLY_IN=/nowhere"]);
    gone.is_known();
    gone.is_as_kept("it isn't its own");
}

/// It isn't woken into the old work, and what the user wrote meanwhile stays.
#[test]
fn one_that_was_cut_off_stays_as_it_is_until_then() {
    let c = Check::new();
    let gone = Gone::new(&c);
    let mut cut: Value = serde_json::from_str(&gone.kept).unwrap();
    cut["cut"] = json!(5);
    c.write(&gone.lead.file, cut.to_string());
    gone.begun(1, &[]);
    // Nobody can run a hook by hand.
    c.has(&format!("run this again: {}.", c.at("heel/dashboard/fetch.sh")));
    c.lacks("hook.sh");
    gone.is_known();
    assert_eq!(c.text(&gone.lead.file), cut.to_string());
    gone.hook(1, WROTE, &[]);
    gone.publishes();
    assert!(!gone.begun(0, &[]).contains("started again"), "{}", c.out());
    gone.nobody_knows("begun");
    gone.hook(0, STOP, &[]);
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
}

/// Nobody can get the new one, as without a network. The one from before wakes it all the same.
#[test]
fn one_that_was_cut_off_goes_on_with_the_one_from_before() {
    let c = Check::new();
    let gone = Gone::new(&c);
    let before = gone.has_one_from_before();
    let woken = "This session was started again while you were in the middle of";
    gone.hook(0, RESUMES, &[]);
    assert!(gone.lead.notes()["cut"].is_number(), "{}", gone.lead.notes());
    assert!(gone.begun(2, &[]).starts_with(woken), "{}", c.out());
    // Nor does it wait for a download. But one begins beside it, as it comes only once.
    gone.couldnt_be_had();
    gone.download_hangs();
    assert!(gone.begun(2, &[]).starts_with(woken), "{}", c.out());
    until("the download begins", || c.has_file("hangs"));
    gone.is_given_up();
    // One that wasn't cut off isn't woken.
    gone.lead.is_asked();
    assert_eq!(gone.begun(0, &[]), "");
    gone.hook(0, RESUMES, &[]);
    // One from before that doesn't know how is no help, and its words are none for the session. So it waits for the new one.
    fs::remove_file(before).unwrap();
    let usage = "#!/bin/sh\necho 'usage: heel report' >&2; exit 1\n";
    c.script("../heel/dashboard/bin/heel-1", usage);
    c.remove("bin/curl");
    gone.publishes();
    assert!(gone.begun(2, &[]).contains(woken) && !c.out().contains("usage"), "{}", c.out());
}

/// Where it comes right away, all is written down as ever.
#[test]
fn it_goes_on_with_the_one_that_it_got() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    assert!(gone.hook(0, STOP, &[]).contains(r#""hookEventName":"Stop""#), "{}", c.out());
    gone.is_gone();
    gone.again();
    gone.hook(0, WROTE, &[]);
    gone.is_known();
    let notes = gone.lead.notes();
    assert_eq!((&notes["turn"]["n"], &notes["turn"]["by"]), (&json!(1), &json!("user")));
    assert!(notes["user_wrote"].as_f64() > notes["ordered"].as_f64(), "{notes}");
    // The coordinator's next word ends that, as ever.
    gone.lead.is_asked();
    assert_eq!(gone.lead.talks(), "");
    // Nor does anything stay of what the program has no use for.
    gone.is_gone();
    gone.again();
    gone.hook(0, r#"{"hook_event_name": "Another"}"#, &[]);
    gone.is_known();
    gone.is_as_kept("another event");
}

/// The user's word came after the coordinator's, or before it, and that is so whoever is the first to see that the program has come.
#[test]
fn what_waits_is_written_down_in_its_order() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    gone.download_waits();
    let is_right = |second: &str| {
        gone.is_known();
        let (notes, talks) = (gone.lead.notes(), gone.lead.talks());
        assert_eq!(talks.contains("the user wrote to it at"), second == WROTE, "{talks}\n{notes}");
        assert_eq!(notes["turn"]["by"], if second == WROTE { "user" } else { "coordinator" });
    };
    for (one, other) in [(ASKED, WROTE), (WROTE, ASKED)] {
        // The first one takes long to see it. The other waits for that.
        let [first, mut second] = gone.both_wait(one, other, &["TURN_LOCK=25"]);
        first.signal("STOP");
        gone.comes();
        thread::sleep(Duration::from_millis(800));
        assert!(second.is_running() && gone.lead.marks().len() == 2, "it didn't wait for the one before it");
        first.signal("CONT");
        [first, second].into_iter().for_each(|hook| drop(gone.ends(0, hook, "both")));
        is_right(other);
        // Or the other does: what it waits for is none of the first one's business.
        let [first, second] = gone.both_wait(one, other, &[]);
        second.signal("STOP");
        gone.comes();
        gone.ends(0, first, one);
        assert_eq!(gone.lead.marks().len(), 1, "it took the mark of the other");
        second.signal("CONT");
        gone.ends(0, second, other);
        is_right(other);
    }
}

/// It counts from when it happened, not from when the program came.
#[test]
fn what_waited_has_its_own_time() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    gone.download_waits();
    gone.again();
    let hook = gone.lead.starts(WROTE, &[HOOK]);
    until("the download begins", || c.has_file("asked"));
    let left = fs::metadata(&gone.lead.marks()[0]).unwrap().modified().unwrap();
    thread::sleep(Duration::from_millis(500));
    gone.comes();
    gone.ends(0, hook, WROTE);
    let wrote = gone.lead.notes()["user_wrote"].as_f64().unwrap();
    assert!((left.duration_since(UNIX_EPOCH).unwrap().as_secs_f64() - wrote).abs() < 0.01, "{wrote}");
}

/// Or what the user writes next would count as answered, until the clock has caught up.
#[test]
fn what_waited_is_never_from_a_time_to_come() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    gone.download_waits();
    gone.again();
    let hook = gone.lead.starts(ASKED, &[HOOK]);
    until("the download begins", || c.has_file("asked"));
    // As if the clock had been set back by an hour since.
    let mark = gone.lead.marks().remove(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    is_dated(&mark.to_string_lossy(), now + 3600);
    gone.comes();
    gone.ends(0, hook, ASKED);
    gone.is_known();
    gone.hook(0, WROTE, &[]);
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
    // Set back by less than a second, two that wait keep their order, also if the second one is the first to see the program.
    let [first, second] = gone.both_wait(ASKED, WROTE, &["TURN_LOCK=25"]);
    first.signal("STOP");
    let mut marks = gone.lead.marks();
    marks.sort_by_key(|mark| fs::metadata(mark).unwrap().modified().unwrap());
    let now = SystemTime::now();
    for (mark, ahead) in marks.iter().zip([900, 950]) {
        File::options().append(true).open(mark).unwrap().set_modified(now + Duration::from_millis(ahead)).unwrap();
    }
    gone.comes();
    thread::sleep(Duration::from_millis(800));
    first.signal("CONT");
    [first, second].into_iter().for_each(|hook| drop(gone.ends(0, hook, "both")));
    gone.is_known();
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
}

/// Nobody waits for long for one that doesn't go on. What it had to write down came before the other then, so nobody knows.
#[test]
fn one_that_is_too_slow_isnt_written_down_out_of_order() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    gone.download_waits();
    let [first, second] = gone.both_wait(ASKED, WROTE, &["TURN_LOCK=1"]);
    first.signal("STOP");
    gone.comes();
    gone.ends(0, second, WROTE);
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
    first.signal("CONT");
    gone.ends(0, first, ASKED);
    gone.nobody_knows("it came too late");
    assert!(gone.lead.talks().contains("nobody knows whether the user wrote to feat-x"), "{}", gone.lead.talks());
}

/// The first thing that is ever written down of it waited too. That there was nothing before it is no word of the user.
#[test]
fn nobody_wrote_to_one_that_has_just_started() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    let worker = gone.lead.worker("feat-x-tests");
    for (event, who) in [
        (r#"{"hook_event_name": "SessionStart", "source": "startup"}"#, Value::Null),
        (r#"{"hook_event_name": "UserPromptSubmit", "prompt": "From your lead: do that part"}"#, json!("lead")),
    ] {
        gone.ends(0, worker.starts(event, &[HOOK]), event);
        assert!(worker.is_known());
        assert_eq!((&worker.notes()["turn"]["by"], &worker.notes()["user_wrote"]), (&who, &Value::Null), "{event}");
        gone.is_gone();
        gone.forgets_tries();
    }
    gone.lead.is_asked();
    assert_eq!(gone.lead.talks(), "");
}

/// It's the one that the session has had until now. So nothing is lost, and nobody waits.
#[test]
fn the_one_from_before_goes_on() {
    let c = Check::new();
    let gone = Gone::new(&c);
    let before = gone.has_one_from_before();
    gone.download_hangs();
    let began = Instant::now();
    assert!(gone.hook(0, STOP, &[]).contains(r#""hookEventName":"Stop""#), "{}", c.out());
    gone.is_known();
    gone.hook(0, WROTE, &[]);
    gone.is_known();
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
    assert!(began.elapsed() < Duration::from_secs(20), "it waited for the download");
    // It was asked for all the same, once.
    until("the download begins", || c.has_file("hangs"));
    gone.is_given_up();
    // One that is newer and doesn't know how changes nothing, nor does one that breaks off, or a folder.
    for (name, script) in [("1", r#"echo "usage: heel report"; echo "usage" >&2; exit 1"#), ("2", "kill -KILL $$")] {
        c.script(&format!("../heel/dashboard/bin/heel-{name}"), &format!("#!/usr/bin/env bash\nexec >&2\n{script}\n"));
    }
    fs::create_dir(c.at("heel/dashboard/bin/heel-3")).unwrap();
    gone.lead.is_asked();
    assert_eq!(gone.lead.talks(), "");
    gone.is_known();
    // Once the new one is there, those from before are gone, and it goes on with what they wrote.
    fs::remove_dir(c.at("heel/dashboard/bin/heel-3")).unwrap();
    c.remove("bin/curl");
    c.remove("heel/dashboard/bin/tried");
    gone.publishes();
    gone.hook(0, STOP, &[]);
    until("the new one is there", || gone.program().exists() && !before.exists());
    gone.hook(0, WROTE, &[]);
    gone.is_known();
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
}

/// Until CI has published it, each session would ask for it at each event, and say each time that it isn't there.
#[test]
fn it_asks_only_now_and_then() {
    let c = Check::new();
    let gone = Gone::new(&c);
    c.script("curl", &format!("#!/bin/sh\necho >>'{}'\nPATH=${{PATH#*:}}; exec curl \"$@\"\n", c.at("asked")));
    let asked = || c.text("asked").lines().count();
    let (tried, failed) = (c.at("heel/dashboard/bin/tried"), c.at("heel/dashboard/bin/failed"));
    let said = gone.hook(1, STOP, &[]);
    assert!(said.starts_with("Heel: its program is missing") && said.contains(&c.at("heel/dashboard/fetch.sh")), "{said}");
    assert_eq!(asked(), 1);
    // What it can't write down leaves its mark as ever, above all a word of the user. Nor does it wait for what has failed.
    let began = Instant::now();
    for event in [STOP, WROTE, r#"{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}"#, ""] {
        gone.forgets_marks();
        gone.is_known();
        assert_eq!(gone.hook(0, event, &[]), "");
        gone.nobody_knows(event);
    }
    gone.forgets_marks();
    assert_eq!(gone.hook(0, r#"{"hook_event_name": "Stop", "agent_id": "a"}"#, &[]), "");
    gone.is_known();
    assert!(began.elapsed() < Duration::from_secs(25), "it waited each time");
    assert_eq!(asked(), 1);
    // Two minutes later it asks again. Nor does it wait until a clock that was set back has caught up.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    for (at, times) in [(now - 130, 2), (now + 1_000_000, 3)] {
        is_dated(&tried, at);
        gone.hook(1, STOP, &[]);
        assert_eq!(asked(), times);
        gone.hook(0, STOP, &[]);
        assert_eq!(asked(), times);
    }
    // That it failed goes by the version: another one may be there. And by the time.
    let failed_by_now = || gone.in_shell("! fetch_failed || echo failed");
    assert_eq!(failed_by_now(), "failed");
    let source = c.text("heel/dashboard/src/main.rs");
    c.write("heel/dashboard/src/main.rs", "// new");
    assert_eq!(failed_by_now(), "");
    c.write("heel/dashboard/src/main.rs", &source);
    for (at, is_so) in [(now - 130, ""), (now + 1_000_000, ""), (now, "failed")] {
        is_dated(&failed, at);
        assert_eq!(failed_by_now(), is_so);
    }
    // So does that somebody asked for it.
    c.write("heel/dashboard/src/main.rs", "// new");
    gone.hook(1, STOP, &[]);
    assert_eq!(asked(), 4);
    c.write("heel/dashboard/src/main.rs", source);
    // While it's fetched, it hasn't failed yet: then the hook waits for it.
    is_dated(&tried, now - 130);
    gone.forgets_marks();
    gone.publishes();
    assert!(gone.hook(0, STOP, &[]).contains(r#""hookEventName":"Stop""#), "{}", c.out());
    assert_eq!(failed_by_now(), "");
}

/// Herdr's bar and the status line ask for it too, and say nothing. Nor is there anything to wait for if nobody can get it.
#[test]
fn it_says_so_whoever_asked_for_it() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.couldnt_be_had();
    let notes = ["tried", "failed"].map(|note| c.at(&format!("heel/dashboard/bin/{note}")));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    notes.iter().for_each(|note| is_dated(note, now - 60));
    assert!(gone.hook(1, STOP, &[]).contains("its program is missing"), "{}", c.out());
    assert_eq!(gone.hook(0, STOP, &[]), "");
    // Or each event would wait for it once only one of them counts.
    let [tried, failed] = notes.map(|note| fs::metadata(note).unwrap().modified().unwrap());
    assert!(tried <= failed, "that somebody asked for it counts for longer than that it failed");
    // Nothing can be written down in its folder.
    fs::rename(c.at("heel/dashboard/bin"), c.at("heel/dashboard/away")).unwrap();
    c.write("heel/dashboard/bin", "");
    gone.forgets_marks();
    gone.download_hangs();
    c.script("sleep", &format!("#!/bin/sh\n: >'{}'\nPATH=${{PATH#*:}}; exec sleep \"$@\"\n", c.at("waited")));
    assert!(gone.hook(1, STOP, &[]).contains("its program is missing"), "{}", c.out());
    gone.nobody_knows("nobody can get it");
    // Nor that the user has read that. So it goes by the marks.
    assert_eq!(gone.hook(0, STOP, &[]), "");
    assert_eq!(gone.lead.marks().len(), 2);
    // Nor does anything say it that leaves no mark, as it would say so each time: a job that was stopped, and a coordinator, whose scripts
    // say it.
    gone.forgets_marks();
    assert!(gone.hook(1, STOP, &[]).contains("its program is missing"), "{}", c.out());
    assert_eq!(gone.hook(0, r#"{"hook_event_name": "PostToolUse", "tool_name": "TaskStop"}"#, &[]), "");
    assert_eq!(gone.hook(0, STOP, &["TURN_FILE="]), "");
    // Where there can't be a mark either, nothing else says it.
    gone.forgets_marks();
    c.script("mktemp", "#!/bin/sh\nexit 1\n");
    assert!(gone.hook(1, STOP, &[]).contains("its program is missing"), "{}", c.out());
    assert!(!c.has_file("hangs"), "it's fetched, and nobody knows that");
    assert!(!c.has_file("waited"), "it waits, and nobody gets it");
}

/// It's fetched beside a session, or a check, which can be over before that.
#[test]
fn a_checkout_that_is_gone_by_then_stays_gone() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    c.script("curl", &format!("#!/bin/sh\nrm -rf '{}'\nexit 6\n", c.at("heel")));
    c.exits(1, [c.at("heel/dashboard/fetch.sh").as_str()]);
    c.has("the download failed");
    assert!(!Path::new(&c.at("heel")).exists());
}

/// What has come can be of no use, or end in the middle. Then there is still the mark.
#[test]
fn one_that_writes_nothing_down_leaves_the_mark() {
    let c = Check::new();
    let gone = Gone::new(&c);
    let gets = |script: &str| {
        c.write("other", script);
        c.passes(["chmod", "+x", &c.at("other")]);
        let puts = "#!/usr/bin/env bash\nsource \"${0%/*}/binary.sh\"; cp \"${0%/*}/../../other\" \"$program\"\n";
        c.script("../heel/dashboard/fetch.sh", puts);
    };
    for script in ["#!/nowhere/bash\n", "#!/bin/sh\nkill -KILL $$\n"] {
        gone.again();
        gets(script);
        gone.lead.starts(WROTE, &[HOOK]).ends();
        assert!(gone.program().exists());
        gone.nobody_knows(script);
        gone.is_as_kept(script);
        gone.is_gone();
    }
}

/// The session ends, or Claude Code's time for a hook is over, while the program is still on its way.
#[test]
fn it_is_ended_while_it_waits_for_the_program() {
    let c = Check::new();
    let gone = Gone::new(&c);
    // Nothing that it can do about it: then the mark is there by now.
    let waits = || {
        gone.download_hangs();
        gone.again();
        gone.is_known();
        let mut hook = gone.lead.starts(STOP, &[HOOK]);
        until("the download begins", || c.has_file("hangs") || !hook.is_running());
        gone.nobody_knows("the download has begun");
        hook
    };
    waits().kill();
    gone.nobody_knows("KILL");
    gone.is_given_up();
    // Else it isn't ended, by itself or with all that it has started. But it doesn't wait for long.
    let began = Instant::now();
    let mut hook = waits();
    for all in [false, true] {
        hook.is_ended(all);
        thread::sleep(Duration::from_millis(300));
    }
    assert!(hook.is_running(), "it's over already");
    assert!(gone.ends(1, hook, "TERM").contains("its program is missing"), "{}", c.out());
    assert!(began.elapsed() < Duration::from_secs(25), "it waited for the download");
    gone.nobody_knows("TERM");
    gone.is_given_up();
}

/// Once the program is there, it writes that down by itself.
#[test]
fn it_is_ended_once_the_program_is_there() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    let lock = gone.lead.is_locked();
    // The program runs by then, and has yet to write.
    gone.asks_whether_its_held("");
    let runs = || {
        let mut hook = gone.lead.starts(STOP, &[HOOK]);
        until("the program runs", || c.has_file("asks") || !hook.is_running());
        assert!(hook.is_running(), "it's over already");
        c.remove("asks");
        hook
    };
    runs().kill();
    gone.nobody_knows("KILL");
    gone.is_gone();
    gone.again();
    let hook = runs();
    hook.is_ended(false);
    thread::sleep(Duration::from_millis(200));
    drop(lock);
    assert!(gone.ends(0, hook, "TERM").contains(r#""hookEventName":"Stop""#), "{}", c.out());
    gone.is_known();
    assert_eq!(gone.lead.notes()["asked"], 1);
}

/// Then too it's ended as with the program there from the start: what it asks goes on, and what it has written down counts.
#[test]
fn one_that_got_the_program_is_ended_as_ever() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.publishes();
    // On hold, a lead isn't sent back. The hook alone is ended while the program asks git for that.
    c.passes("git config branch.feat/x.coordHold true");
    gone.asks_whether_its_held("sleep 0.7");
    gone.lead.is_ended_at("asks", &json!({"hook_event_name": "Stop"}), &[], |hook| hook.is_ended(false));
    gone.is_known();
    assert_eq!((&gone.lead.notes()["asked"], &gone.lead.notes()["turn"]["how"]), (&Value::Null, &json!("done")));
    // And while herdr, which is told how to start it again, gives no answer.
    c.remove("bin/git");
    gone.is_gone();
    gone.again();
    gone.hangs("herdr");
    c.write(gone.lead.file.replace(".json", ".settings.json"), "{}");
    let also = ["HERDR_PANE_ID=w1", r#"TURN_START=["claude", "--resume", "<conversation>"]"#];
    gone.lead
        .is_ended_at("hangs", &json!({"hook_event_name": "Stop", "session_id": "abc-1"}), &also, |hook| hook.is_ended(false));
    gone.is_known();
    assert_eq!(gone.lead.notes()["turn"]["how"], "done");
    gone.is_over();
}

/// As in a pane of a reviewer: a worker that says it itself, or the subagent of whoever asked for it.
#[test]
fn a_review_ends_too() {
    let c = Check::new();
    let gone = Gone::new(&c);
    c.set("HERDR_PANE_ID", "w2");
    let file = gone.lead.a_review("w2", "w1");
    c.write("chat.jsonl", format!("Review {}:\n", Path::new(&file).file_stem().unwrap().to_string_lossy()));
    let of = |event: Value| {
        let mut all = json!({"last_assistant_message": "verdict: ok", "transcript_path": c.at("chat.jsonl")});
        all.as_object_mut().unwrap().extend(event.as_object().unwrap().clone());
        all.to_string()
    };
    let (worker, stop) = ("HEEL_WORKER=1", of(json!({"hook_event_name": "Stop"})));
    let subagent = of(json!({"hook_event_name": "SubagentStop", "agent_transcript_path": c.at("chat.jsonl")}));
    // The subagent's hook says that by itself, with or without turns. Nobody would have written down anything else.
    for also in [&[] as &[&str], &["TURN_FILE="]] {
        let said: Value = serde_json::from_str(&gone.hook(0, &subagent, also)).unwrap();
        assert!(said["systemMessage"].as_str().unwrap().contains("does not count"), "{said}");
        gone.is_known();
    }
    // A worker's stays open, and the end of its turn is marked.
    let kept = c.text(&file);
    gone.hook(1, &stop, &[worker]);
    gone.nobody_knows("a worker that has reviewed it");
    assert_eq!(c.text(&file), kept);
    // So it counts once the worker says it again, and until then the worker is asked for it.
    fs::rename(c.at("heel/program"), gone.program()).unwrap();
    c.set("HEEL", gone.program().to_string_lossy());
    let asks = gone.hook(0, &of(json!({"hook_event_name": "Stop", "last_assistant_message": "I'm done."})), &[worker]);
    assert!(asks.contains(r#""decision":"block""#), "{asks}");
    assert_eq!(gone.hook(0, &stop, &[worker]), "");
    assert!(!c.has_file(&file), "its verdict wasn't taken: {}", c.text(&file));
}

/// Within two minutes after somebody tried in vain it's there to be had. What comes only once doesn't wait for a next time.
#[test]
fn what_comes_only_once_asks_for_it_at_once() {
    let c = Check::new();
    let mut gone = Gone::new(&c);
    // Its process is gone, and nothing wrote that down.
    let dead = c.starts("true");
    let mut notes = gone.lead.notes();
    notes["pid"] = json!(dead.id());
    dead.ends();
    gone.kept = notes.to_string();
    gone.again();
    gone.publishes();
    gone.couldnt_be_had();
    gone.hook(1, STOP, &[]);
    gone.nobody_knows("the end of a turn, which doesn't ask for it");
    gone.again();
    gone.couldnt_be_had();
    // A lead that a restart has cut off goes on, with both hooks of its start at once.
    let begun = gone.lead.starts(RESUMES, &["TURN_BEGUN_AFTER=3", HOOK, "begun"]);
    gone.hook(0, RESUMES, &[]);
    gone.is_known();
    gone.ends(2, begun, "begun");
    assert!(gone.lead.notes()["cut"].is_number(), "{}", gone.lead.notes());
    // So it does if only the first one is there to ask for it.
    gone.is_gone();
    gone.again();
    gone.couldnt_be_had();
    gone.hook(0, RESUMES, &[]);
    gone.is_known();
    // And a coordinator, which has only the second one, and needs the new one for what comes then.
    gone.is_gone();
    c.script("../heel/dashboard/bin/heel-1", &format!("#!/bin/sh\n: >'{}'\nexit 1\n", c.at("ran")));
    gone.couldnt_be_had();
    c.write(format!("home/.config/heel/state/back/{}", std::process::id()), "");
    let start = r#"TURN_START=["heel", "resume", "app-coord", "--back", "<conversation>"]"#;
    assert!(gone.begun(2, &["TURN_FILE=", start]).contains("restarted"), "{}", c.out());
    assert!(!c.has_file("ran"), "the one from before had a try");
}
