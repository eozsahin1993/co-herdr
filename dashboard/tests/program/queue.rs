//! Topics that wait for a place, with the real git, several starts at once, and one that is killed. What `heel start-lead` and `heel queue`
//! say and do is checked in src/lead/ and src/queue/, in a made-up world, and the lock and the file in src/ask/.

use crate::home::{soon, Home, Said};
use crate::settings::settings;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

/// A lead that is started runs from then on, and works once it has its brief. So many can work at once.
fn home(limit: u32) -> Home {
    let home = Home::new();
    home.clones_heel(); // the settings ask its queue.sh what can start
    for mark in ["leads-run", "lists-new", "workspaces", "agents"] {
        home.write(&format!("fake/{mark}"), "");
    }
    set_limit(&home, limit);
    home
}

/// With a limit of 1, and a lead that works.
fn full() -> Home {
    let home = home(1);
    is_open(&home);
    let agent =
        json!({"workspace_id": "w1", "pane_id": "w1", "name": "feat-a", "agent_status": "working", "cwd": home.path("code/app")});
    home.adds("agents", &agent);
    home
}

/// The workspace of that lead.
fn is_open(home: &Home) {
    let tree =
        json!({"is_linked_worktree": true, "repo_key": home.path("code/app/.git"), "checkout_path": home.path("worktrees/1")});
    home.adds("workspaces", &json!({"workspace_id": "w1", "label": "feat-a", "agent_status": "idle", "worktree": tree}));
}

fn set_limit(home: &Home, limit: u32) {
    passes(home, &mut settings(home, &["set", "Workers", &limit.to_string()]));
}

/// herdr says that of a lead from now on.
fn is(home: &Home, name: &str, status: &str) {
    home.changes("agents", |all| {
        all.iter_mut().filter(|one| one["name"] == name).for_each(|one| one["agent_status"] = json!(status))
    });
}

fn is_gone(home: &Home, name: &str) {
    home.changes("agents", |all| all.retain(|one| one["name"] != name));
}

/// Of fix/x, as if it had never been there.
fn leaves_nothing(home: &Home) {
    is_gone(home, "fix-x");
    home.git(&format!("worktree remove --force {}", tree(home, "fix-x").display()));
    home.git("branch -qD fix/x");
    home.write("fake/workspaces", "");
    home.write("fake/calls", "");
    // Its conversation too: all this can be within a second, and it would count for the next one.
    drop(fs::remove_dir_all(home.path("home/.claude/projects")));
}

/// Where start-lead puts a worktree.
fn tree(home: &Home, name: &str) -> PathBuf {
    home.path(&format!("home/.herdr/worktrees/app/{name}"))
}

/// A file with a brief, of several lines and with what a shell or JSON could trip over.
fn brief(home: &Home, name: &str) -> String {
    let file = format!("{name}.md");
    home.write(&file, &format!("From the coordinator: {name}\n\n> it's \"50%\" $HOME \\n off\n\n## Done"));
    home.path(&file).to_str().unwrap().to_owned()
}

fn start(home: &Home, branch: &str, more: &[&str]) -> Command {
    home.heel(&[&["start-lead", branch], more].concat())
}

/// With its brief, which is named after the branch.
fn starts(home: &Home, branch: &str) -> Command {
    start(home, branch, &["--brief", &brief(home, branch.rsplit('/').next().unwrap())])
}

fn queue(home: &Home, words: &[&str]) -> Command {
    home.heel(&[&["queue"], words].concat())
}

#[track_caller]
fn passes(home: &Home, command: &mut Command) -> Said {
    ends(home, command, 0)
}

/// All that it says, where it goes wrong too.
#[track_caller]
fn says(home: &Home, command: &mut Command) -> String {
    let said = passes(home, command);
    [said.out, said.words].concat()
}

#[track_caller]
fn ends(home: &Home, command: &mut Command, status: i32) -> Said {
    let said = home.ends(command);
    assert_eq!(said.status, Some(status), "{said:#?}");
    said
}

/// The file of the queue, and the lock beside it.
fn file(home: &Home) -> PathBuf {
    home.path(&format!("home/.config/heel/state/queue.{}.json", home.git("config coord.queue")))
}

fn lock(home: &Home) -> PathBuf {
    file(home).with_extension("lock")
}

/// The locks that are there, of whatever kind.
fn locks(home: &Home) -> Vec<String> {
    let all = fs::read_dir(home.path("home/.config/heel/state")).unwrap();
    all.map(|one| one.unwrap().file_name().into_string().unwrap()).filter(|name| name.contains(".lock")).collect()
}

fn queued(home: &Home) -> Vec<String> {
    let Ok(text) = fs::read_to_string(file(home)) else { return vec![] };
    let all: Vec<Value> = serde_json::from_str(&text).unwrap();
    all.iter().map(|one| one["branch"].as_str().unwrap().to_owned()).collect()
}

fn prompted(home: &Home, name: &str) -> usize {
    home.text_of("fake/calls").matches(&format!("herdr agent prompt {name} ")).count()
}

/// A process, as a lock has it.
fn named(home: &Home, process: u32) -> String {
    let lock = concat!(env!("CARGO_MANIFEST_DIR"), "/../bin/lock.sh");
    let mut says = home.command("bash");
    says.args(["-c", r#"source "$1"; echo "$2 $(started "$2")""#, "_", lock, &process.to_string()]);
    home.ends(&mut says).out
}

/// The number of a process that is gone.
fn dead() -> u32 {
    let mut one = Command::new("true").spawn().unwrap();
    one.wait().unwrap();
    one.id()
}

/// One that runs beside the test, and no longer than that.
struct Beside(Child);

fn beside(mut command: Command) -> Beside {
    Beside(command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap())
}

impl Beside {
    /// What it said, once it has ended.
    fn said(self) -> String {
        self.ends().0
    }

    /// With whether it went well.
    fn ends(mut self) -> (String, bool) {
        let mut said = String::new();
        self.0.stdout.take().unwrap().read_to_string(&mut said).unwrap();
        self.0.stderr.take().unwrap().read_to_string(&mut said).unwrap();
        (said, self.0.wait().unwrap().success())
    }

    fn has_ended(&mut self) -> bool {
        self.0.try_wait().unwrap().is_some()
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

fn lines_with(said: &[String], begin: &str) -> usize {
    said.iter().flat_map(|text| text.lines()).filter(|line| line.starts_with(begin)).count()
}

/// A setup that says when it has begun, and lasts until the test says so, or is over.
const LASTS: &str = "touch \"$TMPDIR/began\"; until [[ -e $TMPDIR/end || ! -d $TMPDIR ]]; do sleep 0.1; done";

fn has_begun(home: &Home) {
    soon("begun", || home.path("tmp/began").exists().then_some(()));
}

#[test]
fn it_starts_with_all_of_that_once_there_is_a_place() {
    let home = full();
    let more = ["--setup", "touch ready", "--model", "opus", "--effort", "high"];
    passes(&home, starts(&home, "fix/x").args(more));
    // A new session knows nothing of it but what the file has, and the file it came from is gone. Main went on meanwhile.
    fs::remove_file(home.path("x.md")).unwrap();
    is(&home, "feat-a", "idle");
    let (origin, other) = (home.path("origin.git"), home.path("other"));
    home.git(&format!("clone -q {} {}", origin.display(), other.display()));
    home.git(&format!("-C {} commit -q --allow-empty -m work", other.display()));
    home.git(&format!("-C {} push -q", other.display()));
    passes(&home, &mut queue(&home, &["--next"])).has("start fix/x").has("start-lead.sh fix/x");
    passes(&home, &mut start(&home, "fix/x", &[])).has("it has its brief").has("model opus, effort high");
    assert!(tree(&home, "fix-x").join("ready").exists(), "its setup didn't run");
    assert_eq!(home.git("rev-parse fix/x"), home.git(&format!("-C {} rev-parse main", origin.display())));
    assert!(home.text_of("fake/calls").contains("it's \"50%\" $HOME \\n off"));
    assert!(!file(&home).exists(), "the file is still there");
}

/// No lead's turn ends then, so whoever sets it is told.
#[test]
fn a_new_limit_says_what_can_start() {
    let home = full();
    for branch in ["fix/x", "fix/y", "fix/z"] {
        passes(&home, &mut starts(&home, branch));
    }
    let set = |words: &[&str]| passes(&home, &mut settings(&home, words));
    let picks = |limit: &str| says(&home, &mut settings(&home, &["pick", "Workers", limit]));
    set(&["set", "Busy at once", "3"]).has("start fix/x").has("start fix/y").lacks("fix/z");
    set(&["set", "Workers", "1"]).lacks("start fix");
    assert_eq!(picks("2"), "fix/x can start now: tell the coordinator");
    assert_eq!(picks("no limit"), "fix/x and 2 more can start now: tell the coordinator");
    set(&["set", "Workers", "1"]);
    set(&["--shared", "set", "Workers", "9"]).lacks("start fix");
    set(&["remove", "Workers"]).has("start fix/z");
    // Not where it says nothing about this repository, or for another setting.
    set(&["--project", "other", "set", "Workers", "5"]).lacks("start fix");
    set(&["set", "Review", "skim"]).lacks("start fix");
}

/// A crash ends no turn either.
#[test]
fn a_lead_that_is_gone_says_what_can_start() {
    let home = full();
    passes(&home, &mut starts(&home, "fix/x"));
    home.tree("web-coord");
    home.goes_to("worktrees/web-coord");
    // That lead's folder is gone too, or at least no repository any more.
    home.changes("agents", |all| all[0]["cwd"] = json!(home.path("")));
    let agents = home.text_of("fake/agents");
    // It's gone while this waits for its turn to end.
    let gone =
        "#!/bin/sh\n[ \"$1 $2\" != \"agent wait\" ] || { : >\"$FAKE/agents\"; exit 1; }\nexec \"$HEEL_STAND_IN\" herdr \"$@\"\n";
    home.has_command("herdr", gone);
    let waits = |words: &[&str]| ends(&home, &mut home.heel(&[&["wait-agent"], words].concat()), 1);
    waits(&["feat-a"]).has("feat-a gone").has("start fix/x");
    home.write("fake/agents", &agents);
    waits(&["feat-a", "--next"]).has("feat-a gone").has("start fix/x");
    // Or it was gone before.
    waits(&["feat-a"]).has("no live agent named feat-a").has("start fix/x");
    // A lead whose worker is gone starts no other lead.
    home.tree("feat/a");
    home.goes_to("worktrees/feat-a");
    let said = waits(&["feat-a-tests"]);
    assert_eq!([said.out, said.words].concat(), "no live agent named feat-a-tests");
}

/// As a coordinator starts them: only as many as there are places.
#[test]
fn of_several_starts_at_once_only_one_finds_the_place() {
    let home = home(1);
    let one = |n: u32| {
        let mut one = starts(&home, &format!("fix/n{n}"));
        one.args(["--setup", "sleep 1"]);
        beside(one)
    };
    let all: Vec<Beside> = (1..=5).map(one).collect(); // they begin before any is waited for
    let said: Vec<String> = all.into_iter().map(Beside::said).collect();
    assert_eq!((lines_with(&said, "lead "), lines_with(&said, "queued ")), (1, 4), "{said:#?}");
    assert_eq!(queued(&home).len(), 4);
}

/// Both have looked before one of them has the lock: that is held here until then.
#[test]
fn of_two_starts_of_one_topic_only_one_goes_on() {
    let home = home(3);
    home.git("config coord.queue abc");
    symlink(named(&home, std::process::id()), lock(&home)).unwrap();
    let briefs = ["one", "two"];
    let mut two = briefs.map(|its| beside(start(&home, "fix/x", &["--brief", &brief(&home, its), "--setup", LASTS])));
    sleep(Duration::from_secs(1));
    fs::remove_file(lock(&home)).unwrap();
    has_begun(&home);
    let refused = soon("one that is refused", || two.iter_mut().position(Beside::has_ended));
    // It leaves the other's brief where it is.
    assert_eq!(queued(&home), ["fix/x"]);
    passes(&home, &mut queue(&home, &[])).has("it's being started now");
    home.write("tmp/end", "");
    let said = two.map(Beside::said);
    assert!(said[refused].contains("is being started already"), "{said:#?}");
    assert_eq!(lines_with(&said, "lead "), 1, "{said:#?}");
    assert_eq!((prompted(&home, "fix-x"), queued(&home)), (1, vec![]));
    assert!(home.text_of("fake/calls").contains(&format!("From the coordinator: {}\n", briefs[1 - refused])), "not its brief");
}

#[test]
fn a_start_that_is_killed_is_not_lost() {
    for signal in [libc::SIGKILL, libc::SIGTERM] {
        let home = home(1);
        let mut first = starts(&home, "fix/x");
        first.args(["--setup", LASTS]);
        let mut first = beside(first);
        has_begun(&home);
        // While it runs, nobody else starts it, and it has a place.
        passes(&home, &mut queue(&home, &[])).has("it's being started now");
        assert_eq!(says(&home, &mut queue(&home, &["--next"])), "");
        ends(&home, &mut start(&home, "fix/x", &[]), 1).has("fix/x is being started already");
        passes(&home, &mut starts(&home, "fix/y")).has("queued fix/y");
        // SAFETY: this test started it, and has not waited for it yet.
        unsafe { libc::kill(first.0.id() as i32, signal) };
        home.write("tmp/end", "");
        assert!(!first.0.wait().unwrap().success());
        assert_eq!(queued(&home), ["fix/x", "fix/y"]);
        passes(&home, &mut queue(&home, &["--next"])).has("its start was cut off");
        // Its worktree is there: it goes on with that.
        passes(&home, &mut start(&home, "fix/x", &["--setup", "touch again"])).has("lead fix-x");
        assert_eq!(prompted(&home, "fix-x"), 1);
        assert!(tree(&home, "fix-x").join("again").exists(), "its setup didn't run again");
        assert_eq!(queued(&home), ["fix/y"]);
    }
}

/// Killed between the sending and the note of it, or after that: then its turn ends without a commit, and nobody saw it.
#[test]
fn a_brief_that_was_sent_is_not_sent_again() {
    let home = full();
    passes(&home, &mut starts(&home, "fix/y"));
    for when in ["prompt", "wait"] {
        is(&home, "feat-a", "working");
        passes(&home, &mut starts(&home, "fix/x"));
        passes(&home, &mut queue(&home, &["first", "fix/x"]));
        is(&home, "feat-a", "idle");
        home.write("fake/kill-after", when);
        let said = home.ends(&mut start(&home, "fix/x", &[]));
        assert_eq!(said.status, None, "it wasn't killed: {said:#?}");
        assert_eq!(queued(&home), ["fix/x", "fix/y"]);
        is(&home, "fix-x", "idle");
        if when == "prompt" {
            passes(&home, &mut start(&home, "fix/x", &[])).has("has the brief that was queued");
        } else {
            // The note alone is enough, for an agent without a record of its own.
            fs::remove_dir_all(home.path("home/.claude/projects")).unwrap();
            passes(&home, &mut queue(&home, &["--next"])).lacks("fix/x");
        }
        assert_eq!((prompted(&home, "fix-x"), queued(&home)), (1, vec!["fix/y".to_owned()]));
        leaves_nothing(&home);
        is_open(&home);
    }
}

/// Another repository in a folder of the same name: even a clone of this one.
#[test]
fn the_queue_is_this_repositorys_alone() {
    let home = full();
    passes(&home, &mut starts(&home, "fix/x"));
    is(&home, "feat-a", "idle");
    home.git(&format!("clone -q {} {}", home.path("origin.git").display(), home.path("other/app").display()));
    home.goes_to("other/app");
    assert_eq!(says(&home, &mut queue(&home, &[])), "");
    passes(&home, &mut home.heel(&["quiet"])).lacks("fix/x");
    passes(&home, &mut start(&home, "fix/x", &["--brief", &brief(&home, "other")])).has("lead fix-x");
    let its = home.git(&format!("-C {} rev-parse --path-format=absolute --git-common-dir", tree(&home, "fix-x").display()));
    assert_eq!(PathBuf::from(its), home.path("other/app/.git"));
    // Its worktree is where this one's would be. That isn't the start of this one that was cut off.
    is_gone(&home, "fix-x");
    home.goes_to("code/app");
    home.write("fake/calls", "");
    passes(&home, &mut queue(&home, &["--next"])).has("start fix/x").lacks("cut off");
    ends(&home, &mut start(&home, "fix/x", &[]), 1).has("another project's");
    assert!(!home.text_of("fake/calls").contains("agent start"));
    assert_eq!(queued(&home), ["fix/x"]);
}

/// Where the queue has no name yet, or a broken one: nothing is written anywhere else.
#[test]
fn the_queue_gets_a_name_of_its_own() {
    let home = full();
    assert!(home.command("git").args(["config", "coord.queue", ""]).status().unwrap().success());
    passes(&home, &mut starts(&home, "fix/x"));
    assert_eq!(queued(&home), ["fix/x"]);
    let name = home.git("config coord.queue");
    assert!(!name.is_empty() && name.bytes().all(|one| one.is_ascii_digit()), "its name: {name}");
    assert_eq!(home.git("status --porcelain"), "");
    // A config that can't be written, as on a full disk: then it isn't queued, and says so.
    home.git("config --unset coord.queue");
    let git = home.ends(home.command("sh").args(["-c", "command -v git"])).out;
    home.has_command(
        "git",
        &format!("#!/bin/sh\ncase \"$*\" in *\"--replace-all coord.queue\"*) exit 1 ;; esac\nexec '{git}' \"$@\"\n"),
    );
    ends(&home, &mut starts(&home, "fix/y"), 1).has("can't keep fix/y in the queue. Nothing was started");
    assert_eq!(home.git("status --porcelain"), "");
    assert!(!home.text_of("fake/calls").contains("agent start"));
}

/// The queue goes with the repository.
#[test]
fn the_queue_stays_when_the_folder_is_renamed() {
    let home = full();
    passes(&home, &mut starts(&home, "fix/x"));
    is(&home, "feat-a", "idle");
    fs::rename(home.path("code/app"), home.path("code/better")).unwrap();
    home.goes_to("code/better");
    passes(&home, &mut queue(&home, &["--next"])).has("start fix/x");
}

/// A lock left by a process that was killed doesn't count, and a broken file isn't written over.
#[test]
fn what_a_crash_leaves_behind_stops_nothing() {
    let home = full();
    home.git("config coord.queue abc");
    let lock = lock(&home);
    let (first, second, third) = (dead(), dead(), dead());
    symlink(format!("{first} then"), &lock).unwrap();
    // Nor does one that was killed while it took such a lock away, or while it did that for that one's.
    symlink(format!("{second} then"), format!("{}.{first}", lock.display())).unwrap();
    symlink(format!("{third} then"), format!("{}.{first}.{second}", lock.display())).unwrap();
    passes(&home, &mut starts(&home, "fix/x"));
    assert_eq!(queued(&home), ["fix/x"]);
    assert_eq!(locks(&home), Vec::<String>::new());
    fs::write(file(&home), "[{\"branch\":\n").unwrap();
    ends(&home, &mut starts(&home, "fix/y"), 1).has("can't read the queued topics");
    assert_eq!(fs::read_to_string(file(&home)).unwrap(), "[{\"branch\":\n");
}

/// Two see the lock of a dead process. The other one has removed it and has its own by the time that this one would. This is the
/// lock of the shell, which skills/heel-watch has.
#[test]
fn a_live_lock_is_not_taken_for_the_dead_one() {
    let home = full();
    passes(&home, &mut starts(&home, "fix/x"));
    let (lock, dead, mine) = (lock(&home), dead(), named(&home, std::process::id()));
    symlink(format!("{dead} then"), &lock).unwrap();
    let ln = r#"#!/bin/bash
if [[ ${!#} == *".$DEAD" && ! -e $TMPDIR/came ]]; then
  rm "$LOCK"; /bin/ln -s "$MINE" "$LOCK"; touch "$TMPDIR/came"
fi
exec /bin/ln "$@"
"#;
    home.has_command("ln", ln);
    let script = r#"set -uo pipefail; source "$1"; data="$HOME/.config/heel"; die() { echo "$*"; exit 1; }
        locked "$(basename "$LOCK" .lock)" rm "${LOCK%.lock}.json""#;
    let mut takes = home.command("bash");
    takes.args(["-c", script, "_", concat!(env!("CARGO_MANIFEST_DIR"), "/../bin/lock.sh")]);
    takes.env("LOCK", &lock).env("DEAD", dead.to_string()).env("MINE", &mine);
    let takes = beside(takes);
    soon("come", || home.path("tmp/came").exists().then_some(()));
    sleep(Duration::from_secs(1));
    assert_eq!(fs::read_link(&lock).unwrap().to_str().unwrap(), mine);
    assert_eq!(queued(&home), ["fix/x"]);
    fs::remove_file(&lock).unwrap();
    assert_eq!(takes.ends(), (String::new(), true));
    assert_eq!(queued(&home), Vec::<String>::new());
    assert_eq!(locks(&home), Vec::<String>::new());
}

#[test]
fn wrong_calls_print_the_usage() {
    let home = full();
    ends(&home, &mut queue(&home, &["--nonsense"]), 2);
    ends(&home, &mut queue(&home, &["drop"]), 2).has("queue.sh drop <branch>");
    let said = ends(&home, &mut queue(&home, &["drop", "fix/x"]), 1);
    assert_eq!([said.out, said.words].concat(), "queue.sh: fix/x isn't queued");
    // Its script gives it all words, and its status.
    let script = |words: &[&str]| {
        let mut script = home.command(home.path("heel/skills/heel-kickoff/queue.sh"));
        script.args(words);
        script
    };
    ends(&home, &mut script(&["drop"]), 2).has("queue.sh drop <branch>");
    ends(&home, &mut script(&["drop", "fix/x"]), 1).has("queue.sh: fix/x isn't queued");
    assert_eq!(says(&home, &mut script(&[])), "");
    // As git says it, outside of any repository.
    home.goes_to("home");
    ends(&home, &mut queue(&home, &[]), 128).has("not a git repository");
}

/// Another one can have the place then.
#[test]
fn what_can_start_is_said_after_a_change() {
    let home = full();
    for branch in ["fix/x", "fix/y"] {
        passes(&home, &mut starts(&home, branch));
    }
    assert_eq!(says(&home, &mut queue(&home, &["first", "fix/y"])).trim_end(), "fix/y goes first");
    is(&home, "feat-a", "idle");
    let said = says(&home, &mut queue(&home, &["drop", "fix/y"]));
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!((lines.len(), lines[0]), (2, "fix/y isn't queued any more"));
    assert!(lines[1].contains("start fix/x"), "{said}");
}
