//! What the two hooks do while Heel's program isn't there: after a `git pull` that changed it, until the new one is here. They get it
//! themselves then, and what nobody can write down meanwhile leaves a mark, as a merge goes by what the user wrote.

use crate::check::{until, Check, Started};
use crate::lead::{Lead, HOOK};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const STOP: &str = r#"{"hook_event_name": "Stop"}"#;
const WROTE: &str = r#"{"hook_event_name": "UserPromptSubmit", "prompt": "wait"}"#;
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

    /// Somebody has just tried in vain to get it.
    fn couldnt_be_had(&self) {
        let fails = r#"mkdir -p "$program_dir/bin"; echo "$program_key" >"$program_dir/bin/failed"; fetch_failed && echo yes"#;
        assert_eq!(self.in_shell(fails), "yes");
    }

    fn is_gone(&self) {
        fs::remove_file(self.program()).unwrap();
    }

    fn forgets_marks(&self) {
        self.lead.marks().iter().for_each(|mark| fs::remove_file(mark).unwrap());
    }

    /// Its file is as it was kept, and nobody has asked for the program yet.
    fn again(&self) {
        self.forgets_marks();
        let _ = fs::remove_file(self.c.at("heel/dashboard/bin/failed"));
        self.c.write(&self.lead.file, &self.kept);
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

    /// Nor does what hangs go on for more than a moment.
    #[track_caller]
    fn is_over(&self, what: &str) {
        let its = self.c.text("hangs");
        let is_there = || {
            let words = ["sh", "-c", r#"kill -0 "$0" 2>/dev/null && echo yes || true"#, its.trim()];
            self.c.asks(words) == "yes"
        };
        let began = Instant::now();
        while is_there() {
            assert!(began.elapsed() < Duration::from_secs(5), "{what} goes on");
            thread::sleep(Duration::from_millis(50));
        }
        self.c.remove("hangs");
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
        r#"{"hook_event_name": "UserPromptSubmit", "prompt": "From the coordinator: go on"}"#,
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
    gone.nobody_knows("without a file");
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
    gone.is_known();
    assert_eq!(c.text(&gone.lead.file), cut.to_string());
    gone.hook(0, WROTE, &[]);
    gone.publishes();
    assert!(!gone.begun(0, &[]).contains("started again"), "{}", c.out());
    gone.nobody_knows("begun");
    gone.hook(0, STOP, &[]);
    assert!(gone.lead.talks().contains("the user wrote to it at"), "{}", gone.lead.talks());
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
}

/// Until CI has published it, each session would ask for it at each event, and say each time that it isn't there.
#[test]
fn it_asks_only_now_and_then() {
    let c = Check::new();
    let gone = Gone::new(&c);
    c.script("curl", &format!("#!/bin/sh\necho >>'{}'\nPATH=${{PATH#*:}}; exec curl \"$@\"\n", c.at("asked")));
    let asked = || c.text("asked").lines().count();
    let failed = c.at("heel/dashboard/bin/failed");
    assert!(gone.hook(1, STOP, &[]).contains("it isn't published yet"), "{}", c.out());
    assert_eq!(asked(), 1);
    // What it can't write down leaves its mark as ever, above all a word of the user.
    for event in [STOP, WROTE, r#"{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}"#, ""] {
        gone.forgets_marks();
        gone.is_known();
        assert_eq!(gone.hook(0, event, &[]), "");
        gone.nobody_knows(event);
    }
    gone.forgets_marks();
    assert_eq!(gone.hook(0, r#"{"hook_event_name": "Stop", "agent_id": "a"}"#, &[]), "");
    gone.is_known();
    assert_eq!(asked(), 1);
    // Two minutes later it asks again. Nor does it wait until a clock that was set back has caught up.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    for (at, times) in [(now - 130, 2), (now + 1_000_000, 3)] {
        is_dated(&failed, at);
        gone.hook(1, STOP, &[]);
        assert_eq!(asked(), times);
        gone.hook(0, STOP, &[]);
        assert_eq!(asked(), times);
    }
    // And for another version.
    c.adds("heel/dashboard/src/main.rs", "// new");
    gone.hook(1, STOP, &[]);
    assert_eq!(asked(), 4);
    // What fetches it in the background goes by its own tries, and says too when one failed.
    let fetches = || gone.in_shell("fetch_later; wait; ! fetch_failed || echo failed");
    for _ in 0..2 {
        assert_eq!((fetches().as_str(), asked()), ("failed", 5));
    }
    let tried = c.at("heel/dashboard/bin/tried");
    is_dated(&tried, now + 1_000_000);
    assert_eq!((fetches().as_str(), asked()), ("failed", 6));
    c.remove(&tried);
    gone.publishes();
    assert_eq!(fetches(), "");
    gone.again();
    assert!(gone.hook(0, STOP, &[]).contains(r#""hookEventName":"Stop""#), "{}", c.out());
}

/// The session ends, or Claude Code's time for a hook is over, while the program is still on its way.
#[test]
fn it_is_ended_while_it_gets_the_program() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.download_hangs();
    // The second time comes while it leaves its mark.
    let mktemp = c.asks("sh -c 'command -v mktemp'");
    c.script("mktemp", &format!("#!/bin/sh\nsleep 0.4\nexec '{mktemp}' \"$@\"\n"));
    let (began, stop) = (Instant::now(), json!({"hook_event_name": "Stop"}));
    // By itself, with all that it has started, and twice in a row. Then the download is over too.
    for (how, all, twice) in [("alone", false, false), ("with all", true, false), ("twice", true, true)] {
        gone.again();
        gone.is_known();
        gone.lead.is_ended_at("hangs", &stop, &[], |hook| {
            hook.is_ended(all);
            if twice {
                thread::sleep(Duration::from_millis(200));
                hook.is_ended(all);
            }
        });
        gone.nobody_knows(how);
        gone.is_over("the download");
    }
    assert!(began.elapsed() < Duration::from_secs(20), "it waited for the download");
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
    let mut hook = gone.lead.starts(STOP, &[HOOK]);
    until("the program runs", || c.has_file("asks") || !hook.is_running());
    assert!(hook.is_running(), "it's over already");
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
    gone.is_over("what it asks herdr");
}

/// At the very moment at which the download begins, when the hook doesn't have its number yet.
#[test]
fn it_is_ended_as_the_download_begins() {
    let c = Check::new();
    let gone = Gone::new(&c);
    gone.download_hangs();
    // For the hook's own bash.
    c.write("env", r#"trap '[[ $BASH_COMMAND != "pid=\$!" ]] || { : >"$ENDED"; kill -TERM $$; }' DEBUG"#);
    let (env, ended) = (format!("BASH_ENV={}", c.at("env")), format!("ENDED={}", c.at("ended")));
    gone.hook(1, STOP, &[&env, &ended]);
    assert!(c.has_file("ended"), "it wasn't ended then");
    gone.nobody_knows("TERM");
    // If it began at all.
    thread::sleep(Duration::from_secs(1));
    if c.has_file("hangs") {
        gone.is_over("the download");
    }
}

/// That one is over without the program too, as the hook of heel-review says it, and that comes before the download.
#[test]
fn a_review_ends_first() {
    let c = Check::new();
    let gone = Gone::new(&c);
    c.set("HERDR_PANE_ID", "w2");
    c.set("REVIEW_WAITS", "1");
    // This one goes on in the background, until the check has enough of it.
    c.script(
        "curl",
        &format!("#!/bin/sh\nuntil [ -e '{0}/enough' ] || [ ! -e '{0}/home' ]; do sleep 0.05; done\nexit 1\n", c.t.display()),
    );
    let stop = ends_its_review(&c, &gone.lead);
    let worker = "HEEL_WORKER=1";
    let began = Instant::now();
    for also in [&[worker] as &[&str], &[worker, "TURN_FILE="]] {
        ends_its_review(&c, &gone.lead);
        let said: Value = serde_json::from_str(&gone.hook(0, &stop, also)).unwrap();
        assert!(said["systemMessage"].as_str().unwrap().contains("does not count"), "{said}");
        assert_eq!(said.as_object().unwrap().len(), 1, "{said}");
    }
    assert!(began.elapsed() < Duration::from_secs(10), "it waited for the download");
    gone.nobody_knows("a review that ended");
    // Also if it couldn't be had just now.
    gone.couldnt_be_had();
    ends_its_review(&c, &gone.lead);
    gone.forgets_marks();
    assert!(gone.hook(0, &stop, &[worker]).contains("does not count"), "{}", c.out());
    gone.nobody_knows("a review that ended, without asking for it");
    // It would make its folder again after the check.
    c.remove("heel/dashboard/bin/failed");
    c.write("enough", "");
    until("the download is given up", || c.has_file("heel/dashboard/bin/failed"));
}

/// The pane w2 reviews what w1 asked it to. What the hook gets once it says ok.
fn ends_its_review(c: &Check, lead: &Lead) -> String {
    let file = lead.a_review("w2", "w1");
    c.write("chat.jsonl", format!("Review {}:\n", Path::new(&file).file_stem().unwrap().to_string_lossy()));
    json!({"hook_event_name": "Stop", "last_assistant_message": "verdict: ok", "transcript_path": c.at("chat.jsonl")}).to_string()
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
    // A lead that a restart has cut off goes on, with both hooks of its start at once.
    let begun = gone.lead.starts(RESUMES, &["TURN_BEGUN_AFTER=3", HOOK, "begun"]);
    gone.hook(0, RESUMES, &[]);
    gone.is_known();
    gone.ends(2, begun, "begun");
    assert!(gone.lead.notes()["cut"].is_number(), "{}", gone.lead.notes());
    // So does a coordinator, which has only the second one.
    gone.is_gone();
    gone.couldnt_be_had();
    c.write(format!("home/.config/heel/state/back/{}", std::process::id()), "");
    let start = r#"TURN_START=["heel", "resume", "app-coord", "--back", "<conversation>"]"#;
    assert!(gone.begun(2, &["TURN_FILE=", start]).contains("restarted"), "{}", c.out());
    // A reviewer has ended: its verdict counts, and so does the end of the turn.
    gone.is_gone();
    gone.again();
    gone.couldnt_be_had();
    c.set("HERDR_PANE_ID", "w2");
    gone.hook(0, r#"{"hook_event_name": "UserPromptSubmit", "prompt": "From your lead: review it"}"#, &["HEEL_WORKER=1"]);
    let stop = ends_its_review(&c, &gone.lead);
    assert!(!gone.hook(0, &stop, &["HEEL_WORKER=1"]).contains("does not count"), "{}", c.out());
    gone.is_known();
    assert_eq!(gone.lead.notes()["turn"]["how"], "done");
}
