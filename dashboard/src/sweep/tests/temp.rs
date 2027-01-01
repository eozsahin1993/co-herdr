//! The temporary folders of a topic's sessions, with the real git, in a made-up folder for temporary files. What isn't surely theirs, is
//! in use, or has something that is nowhere else is never deleted.

use super::git::{merged, topic, with, Topic};
use crate::ask::git::{Did, Stray};
use crate::world::World;
use serde_json::{json, Value};
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, SystemTime};

const LEAD: &str = "00000000-0000-4000-8000-00000000000a";
const WORKER: &str = "00000000-0000-4000-8000-00000000000b";
const BEFORE: &str = "00000000-0000-4000-8000-00000000000c";
const ANOTHER: &str = "00000000-0000-4000-8000-00000000000d";
const FREED: &str = "feat-x: the temporary folders of its sessions are deleted, which freed";
/// The same where one of them stays.
const SOME: &str = "feat-x: some of the temporary folders of its sessions are deleted, which freed";

/// Of one that is through.
fn notes(talk: &str) -> Value {
    json!({"version": 1, "session": talk, "turn": {"n": 1, "ended": 5, "how": "done"}})
}

/// feat/x is merged, and its lead had that conversation, whose scratchpad has the number 1.
fn finished() -> (Topic, PathBuf) {
    let its = merged();
    its.has_notes("feat-x", &notes(LEAD));
    let scratchpad = its.had(LEAD, &its.tree("feat/x"), 1);
    (its, scratchpad)
}

impl Topic {
    /// Claude Code's folder for temporary files.
    fn temp(&self) -> PathBuf {
        // SAFETY: it only asks for a number, and never fails.
        let root = self.folder().join("tmp").join(format!("claude-{}", unsafe { libc::getuid() }));
        fs::create_dir_all(&root).unwrap();
        root.canonicalize().unwrap()
    }

    /// A conversation that began in that folder, with a scratchpad of that number: that one, with a file.
    fn had(&self, talk: &str, began_in: &str, number: u32) -> PathBuf {
        let scratchpad = self.temp().join(format!("s/{number:012}/scratchpad"));
        fs::create_dir_all(&scratchpad).unwrap();
        fs::write(scratchpad.join("notes.md"), "x".repeat(300_000)).unwrap();
        fs::create_dir_all(self.prints(talk)).unwrap();
        fs::write(self.prints(talk).join("a.output"), "").unwrap();
        let began_in = Path::new(began_in).canonicalize().unwrap();
        let named = json!({"type": "environment", "snapshot": {"scratchpadDirectory": scratchpad}});
        let all = [json!({"type": "user", "cwd": began_in}), json!({"type": "attachment", "attachment": named})];
        let project: String =
            began_in.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        self.write(&format!(".claude/projects/{project}/{talk}.jsonl"), &all.map(|one| format!("{one}\n")).concat());
        scratchpad
    }

    fn record(&self, talk: &str) -> PathBuf {
        let projects = fs::read_dir(self.folder().join(".claude/projects")).unwrap();
        projects.map(|one| one.unwrap().path().join(format!("{talk}.jsonl"))).find(|file| file.exists()).unwrap()
    }

    /// What the background commands of that one print goes there.
    fn prints(&self, talk: &str) -> PathBuf {
        self.temp().join("-app").join(talk)
    }

    /// That Claude Code runs, with that conversation.
    fn is_open(&self, process: u32, talk: &str) {
        World::runs(self, process, 1, "claude");
        self.write(&format!(".claude/sessions/{process}.json"), &json!({"pid": process, "sessionId": talk}).to_string());
    }

    fn open(&self, file: &Path) {
        self.says("open-files", &file.to_string_lossy());
    }

    /// A clone of the project in that folder, as for a trial.
    fn cloned(&self, from: &str, to: &Path) -> String {
        let to = to.to_string_lossy().into_owned();
        self.git(&format!("clone -q {from} {to}"));
        to
    }

    /// The same in that folder, where a word can have spaces.
    fn git_with(&self, at: &str, args: &[&str]) {
        assert!(now(at, args), "{args:?}");
    }

    /// What is written down of those that aren't gone yet.
    fn waits_for(&self) -> String {
        fs::read_to_string(crate::state().join("temp-folders.json")).unwrap_or_default()
    }

    /// Nothing of them is waited for any more.
    #[track_caller]
    fn has_settled(&self) {
        assert_eq!(self.waits_for(), "");
    }
}

#[test]
fn they_go_with_the_topic_and_all_others_stay() {
    for words in ["--remove w1", "--remove-done"] {
        let (its, lead) = finished();
        // The lead began anew once, and there was a worker.
        its.has_notes("feat-x", &with(notes(LEAD), "sessions_before", json!([BEFORE])));
        its.has_notes("feat-x-tests", &notes(WORKER));
        let tree = its.tree("feat/x");
        let all = [lead, its.had(BEFORE, &tree, 2), its.had(WORKER, &tree, 3)];
        // Another topic, which is done too but not named, or not done. And what is none of Heel's.
        its.begins("w2", "feat/y");
        its.commit("feat/y");
        its.notes("feat/y", "feat-y", &notes(ANOTHER).to_string());
        let neighbour = its.had(ANOTHER, &its.tree("feat/y"), 4);
        let others = ["s/000000000005/scratchpad", "-app/other", "-app/00000000-0000-4000-8000-00000000000e", "../mine"];
        let others = others.map(|other| its.temp().join(other));
        others.iter().for_each(|other| fs::create_dir_all(other).unwrap());
        its.passes(words).has("w1 feat-x: removed").has(&format!("{FREED} 9")).lacks("stays");
        for gone in all.iter().chain(&[LEAD, BEFORE, WORKER].map(|talk| its.prints(talk))) {
            assert!(!gone.exists(), "{}", gone.display());
        }
        for there in others.iter().chain([&neighbour, &its.prints(ANOTHER)]) {
            assert!(there.exists(), "{}", there.display());
        }
        its.has_settled();
        its.passes("--remove-done").is("");
    }
}

#[test]
fn a_topic_that_stays_keeps_them() {
    let (its, scratchpad) = finished();
    its.is_now("w1", "working");
    its.passes("--remove w1").has("left alone");
    its.passes("--remove-done").is("");
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
    // git refuses at the last moment. By then it's written down, as this program could be ended right after that.
    its.is_now("w1", "idle");
    let (file, known) = (crate::state().join("temp-folders.json"), Rc::new(Cell::new(false)));
    let knows = known.clone();
    its.fails_when(move |call| {
        let is_it = call.contains("worktree remove");
        knows.set(knows.get() || is_it && fs::read_to_string(&file).is_ok_and(|all| all.contains(LEAD)));
        is_it
    });
    its.runs("--remove w1").lacks("removed");
    assert!(known.get());
    its.fails_when(|_| false);
    its.is_now("w1", "working");
    its.passes("--remove-done").is("");
    its.has_settled();
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
}

/// Its session ends a moment after its pane is closed, or much later.
#[test]
fn a_session_that_still_runs_keeps_its_own() {
    let (its, scratchpad) = finished();
    its.is_open(700, LEAD);
    let stays = format!("feat-x: {} stays: its session still runs", scratchpad.display());
    its.passes("--remove w1").has("w1 feat-x: removed").has(&stays).lacks("freed");
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
    // That's said once, and it's in the list.
    its.passes("--remove-done").is("");
    its.passes("").has(&stays);
    its.state().processes.clear();
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!scratchpad.exists() && !its.prints(LEAD).exists());
    its.has_settled();

    let (its, scratchpad) = finished();
    its.is_open(700, LEAD);
    let (session, mut looks) = (its.folder().join(".claude/sessions/700.json"), 0);
    its.meanwhile(move |_| {
        looks += 1;
        if looks == 5 {
            fs::remove_file(&session).unwrap();
        }
    });
    its.passes("--remove w1").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

/// Claude Code says nothing of it any more, as if it kept that elsewhere by now. But its hook wrote down which process it is.
#[test]
fn a_process_that_runs_is_known_by_its_number_too() {
    let (its, scratchpad) = finished();
    its.has_notes("feat-x", &with(notes(LEAD), "pid", json!(std::process::id())));
    its.passes("--remove w1").has(&format!("{} stays: its session still runs", scratchpad.display())).lacks("freed");
    let was = its.waits_for().replace(&format!("\"{} ", std::process::id()), "\"0 ");
    fs::write(crate::state().join("temp-folders.json"), was).unwrap();
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
}

#[test]
fn what_a_process_uses_stays() {
    let (its, scratchpad) = finished();
    its.open(&scratchpad.join("copy/target"));
    let locked = scratchpad.join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    its.passes("--remove w1").has(&format!("{} stays: a process uses it", scratchpad.display())).has(SOME);
    assert_eq!(fs::metadata(&locked).unwrap().permissions().mode() & 0o777, 0o555, "nothing is changed in it");
    assert!(scratchpad.join("notes.md").exists() && !its.prints(LEAD).exists());
    // The one beside it is another one.
    its.open(&its.temp().join("s/000000000001/scratchpad-2/file"));
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
    its.has_settled();
}

#[test]
fn they_stay_where_nobody_can_tell_whether_they_are_used() {
    let (its, scratchpad) = finished();
    its.with("no-lsof");
    its.passes("--remove w1").has("stays: nobody can tell whether a process uses it").lacks("freed");
    its.without("no-lsof");
    its.with("lsof-is-blind");
    its.passes("--remove-done").is("");
    its.passes("").has("stays: nobody can tell whether a process uses it");
    // Which conversation one of the sessions has can't be read.
    its.without("lsof-is-blind");
    World::runs(&its, 700, 1, "claude");
    its.write(".claude/sessions/700.json", "{");
    its.passes("--remove-done")
        .has("stays: Claude Code's process 700: it can't be read which conversation it has open")
        .lacks("freed");
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
}

/// As on a Linux where something runs that isn't known here.
#[test]
fn it_names_the_process_that_lets_nobody_look_at_it() {
    let (its, scratchpad) = finished();
    its.write("proc/self/status", "");
    its.write("proc/self/mountinfo", "");
    its.write("proc/8/stat", "8 (kwin_x11) S 1 1");
    its.passes("--remove w1").has("uses it, as kwin_x11 lets nobody look at it").lacks("freed");
    assert!(scratchpad.exists());
    its.write("proc/8/stat", "8 (kwin_wayland) S 1 1");
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
}

/// On Linux another folder of the same disk can be there like that, and nothing else tells it from a plain one.
#[test]
fn one_with_something_mounted_in_it_stays() {
    let (its, scratchpad) = finished();
    let mount = |at: &Path| format!("36 35 98:0 /from {} rw - ext4 /dev/sda1 rw\n", at.display());
    its.write("proc/self/status", "");
    its.write("proc/self/mountinfo", &(mount(Path::new("/")) + &mount(&scratchpad.join("more"))));
    its.passes("--remove w1").has(&format!("stays: {} is mounted there", scratchpad.join("more").display()));
    fs::remove_file(its.folder().join("proc/self/mountinfo")).unwrap();
    its.passes("--remove-done").has("stays: nobody can tell what is mounted there");
    assert!(scratchpad.exists());
    its.write("proc/self/mountinfo", &mount(&scratchpad.with_file_name("scratchpad-2")));
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
}

/// lsof writes some letters in a way of its own.
#[test]
fn one_with_an_odd_name_stays() {
    let (its, _) = finished();
    let odd = its.folder().join("zwölf");
    fs::rename(its.folder().join("tmp"), &odd).unwrap();
    its.state().sets.insert("CLAUDE_CODE_TMPDIR", odd.to_string_lossy().into_owned());
    its.passes("--remove w1").has(&format!("{LEAD} stays: nobody can tell whether a process uses it")).lacks("freed");
}

/// A process can start while the folder is looked through.
#[test]
fn it_looks_again_right_before_it_deletes() {
    let (its, scratchpad) = finished();
    its.says("open-later", &scratchpad.to_string_lossy());
    its.passes("--remove w1").has("w1 feat-x: removed").has(&format!("{} stays: a process uses it", scratchpad.display()));
    assert!(scratchpad.join("notes.md").exists());
}

// --- What is only there ---

#[test]
fn a_commit_that_is_only_there_is_for_the_user_to_decide() {
    let (its, scratchpad) = finished();
    // From the worktree, which is gone when it's looked at again.
    let copy = its.cloned(&its.tree("feat/x"), &scratchpad.join("copy"));
    its.is("done", "feat/x", "all in main");
    its.git(&format!("-C {copy} commit -q --allow-empty -m tried"));
    let commit = its.git(&format!("-C {copy} rev-parse HEAD"))[..7].to_owned();
    let only = format!("this is only in a temporary folder of its sessions: {copy}: {commit} tried");
    its.is("ask", "feat/x", &format!("all in main, but {only}"));
    its.stays();
    let said = its.fails("--check w1", 1);
    said.has(&format!(
        "commits and changed files that are only in the temporary folders of its sessions, 1:\n  {copy}: {commit} tried"
    ));
    // One more, which the user hasn't seen.
    its.git(&format!("-C {copy} commit -q --allow-empty -m more"));
    its.passes(&format!("--drop w1 {}", said.state())).has("it has changed since the user saw what would be lost");
    assert!(scratchpad.exists());
    let state = its.fails("--check w1", 1).state();
    its.passes(&format!("--drop w1 {state}")).has("w1 feat-x: removed").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
    its.has_settled();
}

/// Whether the user is asked, after that was done with a clone.
fn asks(does: impl Fn(&Topic, &str)) -> bool {
    let (its, scratchpad) = finished();
    let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
    does(&its, &copy);
    let asks = its.passes("").lines().any(|line| line.starts_with("ask   w1 "));
    its.passes("--remove w1").has(if asks { "left alone" } else { FREED }).lacks("stays");
    assert_eq!(scratchpad.exists(), asks);
    asks
}

fn writes(copy: &str, name: &str) {
    fs::write(Path::new(copy).join(name), "new").unwrap();
}

fn commits(its: &Topic, at: &str) {
    its.git(&format!("-C {at} commit -q --allow-empty -m tried"));
}

/// The same by the real time, as for what is made during a session: the other ones are from before the folder was there.
fn commits_now(at: &str) {
    assert!(now(at, &["commit", "-q", "--allow-empty", "-m", "tried"]));
}

/// What git does there by the real time, and whether it worked.
fn now(at: &str, does: &[&str]) -> bool {
    let who = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"];
    let mut git = Command::new("git");
    git.args(["-C", at]).args(who).args(does).env_remove("GIT_COMMITTER_DATE").env_remove("GIT_AUTHOR_DATE");
    git.stderr(Stdio::null()).stdout(Stdio::null()).status().unwrap().success()
}

/// Another repository of the user's, from a while ago. Only its tag leads to its last commit.
fn other(its: &Topic) -> String {
    let other = its.folder().join("other").to_string_lossy().into_owned();
    its.git(&format!("init -q {other}"));
    commits(its, &other);
    its.git(&format!("-C {other} switch -q --detach"));
    commits(its, &other);
    its.git(&format!("-C {other} tag v1"));
    its.git(&format!("-C {other} tag -a -m v2 v2"));
    its.git(&format!("-C {other} switch -q -"));
    World::passes(its, 60);
    other
}

/// What came from `from` came over the network, and that one can't be asked for anything.
fn is_from_afar(from: &str, copy: &str) {
    let git = Some(Path::new(copy).join(".git")).filter(|git| git.exists()).unwrap_or(copy.into());
    let mut all = vec![git.join("config"), git.join("FETCH_HEAD"), git.join("logs"), git.join("worktrees")];
    while let Some(file) = all.pop() {
        all.extend(fs::read_dir(&file).into_iter().flatten().map(|one| one.unwrap().path()));
        if let Ok(all) = fs::read_to_string(&file) {
            let when = fs::metadata(&file).unwrap().modified().unwrap();
            let all = all.replace(&format!("file://{from}"), from).replace(from, "https://example.com/other.git");
            fs::write(&file, all).unwrap();
            fs::File::open(&file).unwrap().set_modified(when).unwrap();
        }
    }
    let _ = fs::rename(from, format!("{from}-gone"));
}

/// Also one in a folder, in a stash, and in a worktree of that clone.
#[test]
fn a_changed_file_is_the_users_to_decide() {
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} commit -q --allow-empty -m a"));
        its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/a"));
        writes(copy, "new");
    }));
    assert!(asks(|_, copy| {
        fs::create_dir_all(Path::new(copy).join("a b")).unwrap();
        writes(copy, "a b/new");
    }));
    assert!(asks(|its, copy| {
        writes(copy, "new");
        its.git(&format!("-C {copy} add new"));
    }));
    assert!(asks(|its, copy| {
        writes(copy, "new");
        its.git(&format!("-C {copy} stash push -q -u"));
    }));
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} worktree add -q --detach {copy}-2"));
        writes(&format!("{copy}-2"), "new");
    }));
    // Added, and gone since then: git still has it.
    assert!(asks(|its, copy| {
        writes(copy, "new");
        its.git(&format!("-C {copy} add new"));
        fs::remove_file(Path::new(copy).join("new")).unwrap();
    }));
}

/// The file itself has what the project has too.
#[test]
fn what_was_added_and_is_not_in_the_file_counts_too() {
    for is_new in [false, true] {
        assert!(asks(|its, copy| {
            writes(copy, "config");
            let known = if is_new { "other" } else { "config" };
            fs::write(Path::new(copy).join(known), "as before").unwrap();
            its.git(&format!("-C {copy} add {known}"));
            commits(its, copy);
            its.git(&format!("-C {copy} push -q {} HEAD:refs/heads/known", its.main()));
            fs::write(Path::new(copy).join("config"), "tried").unwrap();
            its.git(&format!("-C {copy} add config"));
            fs::write(Path::new(copy).join("config"), "as before").unwrap();
            let sign = if is_new { "AM" } else { "MM" };
            its.fails("--check w1", 1).has("sessions, 1:\n").has(&format!("{copy}: {sign} config, as it was added"));
        }));
    }
}

/// It's looked at by itself.
#[test]
fn a_changed_file_in_a_submodule_counts() {
    assert!(asks(|its, copy| writes(&has_lib(its, copy), "tried")));
}

/// A submodule with a file, which is pushed: its folder.
fn has_lib(its: &Topic, copy: &str) -> String {
    let other = other(its);
    writes(&other, "a.txt");
    its.git(&format!("-C {other} add a.txt"));
    commits(its, &other);
    its.git(&format!("-C {copy} -c protocol.file.allow=always submodule add -q {other} lib"));
    commits(its, copy);
    its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/with-lib"));
    format!("{copy}/lib")
}

/// Git says nothing of what is in the folder of a submodule, whatever that is. So each has to be looked at as a repository, or be empty.
#[test]
fn files_of_a_submodule_whose_repository_is_not_there_count() {
    /// A clone beside that one, without its submodule: the folder of that.
    fn without(its: &Topic, copy: &str) -> String {
        its.git(&format!("clone -q --branch with-lib {} {copy}-2", its.main()));
        format!("{copy}-2/lib")
    }
    type Does = fn(&Topic, &str);
    /// It's taken out of that clone, and something else comes there: that is committed and pushed.
    fn replaces(its: &Topic, copy: &str, does: impl Fn(&str)) {
        let lib = has_lib(its, copy);
        its.git(&format!("-C {copy} rm -q lib"));
        does(&lib);
        commits(its, copy);
        its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/with-lib"));
    }
    let all: [(Does, Option<&str>); 14] = [
        // Copied from another clone, which has its repository.
        (
            |its, copy| {
                let (from, lib) = (has_lib(its, copy), without(its, copy));
                fs::remove_dir(&lib).unwrap();
                copies(&from, &lib);
                fs::write(format!("{lib}/a.txt"), "tried").unwrap();
            },
            Some("copy-2: lib"),
        ),
        // Its repository is gone.
        (
            |its, copy| {
                fs::write(format!("{}/a.txt", has_lib(its, copy)), "tried").unwrap();
                fs::remove_dir_all(format!("{copy}/.git/modules/lib")).unwrap();
            },
            Some("copy: lib"),
        ),
        // It never had one, or an empty one.
        (
            |its, copy| {
                has_lib(its, copy);
                writes(&without(its, copy), "tried");
            },
            Some("copy-2: lib"),
        ),
        (
            |its, copy| {
                has_lib(its, copy);
                let lib = without(its, copy);
                fs::create_dir(format!("{lib}/.git")).unwrap();
                writes(&lib, "tried");
            },
            Some("copy-2: lib"),
        ),
        // Its repository is there, and says where its files are.
        (
            |its, copy| {
                let lib = has_lib(its, copy);
                fs::remove_file(format!("{lib}/.git")).unwrap();
                fs::write(format!("{lib}/a.txt"), "tried").unwrap();
            },
            Some("copy/lib:  M a.txt"),
        ),
        // Also if somebody has made one up in that folder since then.
        (
            |its, copy| {
                let lib = has_lib(its, copy);
                fs::remove_file(format!("{lib}/.git")).unwrap();
                its.git(&format!("init -q {lib}"));
                commits_now(&lib);
                fs::write(format!("{lib}/a.txt"), "tried").unwrap();
            },
            Some("copy/lib:  M a.txt"),
        ),
        // In a copy of a worktree the project says what belongs there.
        (
            |its, copy| {
                let (main, other) = (its.main(), other(its));
                its.git(&format!("-C {main} -c protocol.file.allow=always submodule add -q {other} lib"));
                commits(its, &main);
                copies(&its.tree("feat/x"), &format!("{copy}-2"));
                fs::create_dir(format!("{copy}-2/lib")).unwrap();
                writes(&format!("{copy}-2/lib"), "tried");
            },
            Some("copy-2: lib"),
        ),
        // Nothing is lost of one without files, or with those that it has in its repository.
        (|its, copy| drop((has_lib(its, copy), without(its, copy))), None),
        (|its, copy| fs::remove_file(format!("{}/.git", has_lib(its, copy))).unwrap(), None),
        (|its, copy| drop(has_lib(its, copy)), None),
        // Also of one in another one, of which the clone itself knows nothing.
        (
            |its, copy| {
                let (lib, third) = (has_lib(its, copy), its.folder().join("third").to_string_lossy().into_owned());
                its.git(&format!("clone -q {} {third}", its.folder().join("other").display()));
                its.git(&format!("-C {lib} -c protocol.file.allow=always submodule add -q {third} sub"));
                commits(its, &lib);
                its.git(&format!("-C {lib} push -q origin HEAD:refs/heads/with-sub"));
                its.git(&format!("-C {copy} add lib"));
                commits(its, copy);
                its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/with-lib"));
                fs::remove_file(format!("{lib}/sub/.git")).unwrap();
                fs::remove_file(format!("{lib}/.git")).unwrap();
            },
            None,
        ),
        // Of one that isn't there any more the repository still says so: another one has that folder by now, or the clone itself.
        (
            |its, copy| {
                replaces(its, copy, |_| {
                    let (other, third) = (its.folder().join("other"), its.folder().join("third").to_string_lossy().into_owned());
                    its.git(&format!("clone -q {} {third}", other.display()));
                    fs::write(format!("{third}/a.txt"), "another").unwrap();
                    its.git(&format!("-C {third} add a.txt"));
                    commits(its, &third);
                    its.git(&format!("-C {copy} -c protocol.file.allow=always submodule add -q --name third {third} lib"));
                });
            },
            None,
        ),
        (
            |its, copy| {
                replaces(its, copy, |lib| {
                    fs::create_dir(lib).unwrap();
                    fs::write(format!("{copy}/.git/info/exclude"), "*.o\n").unwrap();
                    writes(lib, "b.txt");
                    writes(lib, "b.o");
                    its.git(&format!("-C {copy} add lib/b.txt"));
                });
            },
            None,
        ),
        // What is new in there is the clone's.
        (
            |its, copy| {
                replaces(its, copy, |lib| {
                    fs::create_dir(lib).unwrap();
                    writes(lib, "b.txt");
                    its.git(&format!("-C {copy} add lib/b.txt"));
                });
                fs::write(format!("{copy}/lib/b.txt"), "tried").unwrap();
            },
            Some("copy:  M lib/b.txt"),
        ),
    ];
    for (n, (does, only)) in all.into_iter().enumerate() {
        let is_asked = asks(|its, copy| {
            does(its, copy);
            if let Some(only) = only {
                its.fails("--check w1", 1).has("sessions, 1:\n").has(&format!("/{only}\n"));
            }
        });
        assert_eq!(is_asked, only.is_some(), "{n}");
    }
}

/// As the source of a program that was packed without its repository. Git can't say there what has changed, but what came with it is older.
#[test]
fn files_of_a_repository_that_is_not_there_count_once_one_is_new() {
    fn unpacked(at: &str, its: impl Fn(&str), is_new: bool) {
        fs::create_dir_all(format!("{at}/src")).unwrap();
        its(&format!("{at}/.git"));
        for name in ["a.txt", "src/b.txt"] {
            writes(at, name);
            let old = SystemTime::now() - Duration::from_secs(if is_new && name == "src/b.txt" { 0 } else { 86400 * 365 });
            fs::File::open(format!("{at}/{name}")).unwrap().set_modified(old).unwrap();
        }
    }
    let all: [fn(&str); 3] = [
        |git| fs::write(git, "gitdir: ../../nowhere\n").unwrap(),
        |git| fs::write(git, "something else\n").unwrap(),
        |git| fs::create_dir_all(format!("{git}/hooks")).unwrap(),
    ];
    for (n, git) in all.into_iter().enumerate() {
        for is_new in [false, true] {
            let is_asked = asks(|its, copy| {
                unpacked(&format!("{copy}-2"), git, is_new);
                if is_new {
                    let only = format!("{copy}-2: files of a repository that isn't there\n");
                    its.fails("--check w1", 1).has("sessions, 1:\n").has(&only);
                }
            });
            assert_eq!(is_asked, is_new, "{n}");
        }
    }
    // Of a clone around it git names each file, but nobody asks one that was made up.
    assert!(asks(|its, copy| {
        unpacked(&format!("{copy}/lib"), all[0], true);
        its.fails("--check w1", 1).has("sessions, 2:\n").has(&format!("{copy}: ?? lib/src/b.txt\n"));
    }));
    // Nor does a clone say anything of what is in such a one.
    for (is_new, made_up) in [(false, "-2"), (true, "-2"), (false, "/inner"), (true, "/inner")] {
        let is_asked = asks(|its, copy| {
            its.git(&format!("init -q {copy}{made_up}"));
            commits_now(&format!("{copy}{made_up}"));
            unpacked(&format!("{copy}{made_up}/lib"), all[0], is_new);
        });
        assert_eq!(is_asked, is_new);
    }
    // Of a copy of a worktree the project names each.
    assert!(asks(|its, copy| {
        copies(&its.tree("feat/x"), &format!("{copy}-2"));
        unpacked(&format!("{copy}-2/lib"), all[0], true);
        its.fails("--check w1", 1).has("sessions, 2:\n").has(&format!("{copy}-2: lib/src/b.txt\n"));
    }));
    // An empty one never said anything.
    for empty in [|git: &str| fs::write(git, "").unwrap(), |git: &str| fs::create_dir(git).unwrap()] {
        assert!(!asks(|_, copy| unpacked(&format!("{copy}-2"), empty, true)));
    }
}

/// Then it can have been changed before the session began, and the only one is here now.
#[test]
fn files_that_were_moved_away_from_their_repository_count() {
    assert!(asks(|its, copy| {
        let (from, scratchpad) = (its.folder().join("lib"), Path::new(copy).parent().unwrap());
        fs::create_dir(&from).unwrap();
        fs::write(from.join(".git"), "gitdir: ../.git/modules/lib\n").unwrap();
        writes(&from.to_string_lossy(), "a.txt");
        // That folder is a later one.
        thread::sleep(Duration::from_millis(1100));
        fs::remove_dir_all(scratchpad).unwrap();
        fs::create_dir(scratchpad).unwrap();
        fs::rename(&from, format!("{copy}-2")).unwrap();
        its.fails("--check w1", 1).has("sessions, 1:\n").has("copy-2: files of a repository that isn't there\n");
    }));
}

/// Only its settings say that, and no ".git" is beside them.
#[test]
fn files_count_that_a_repository_has_elsewhere() {
    // Git has its settings in two files at times.
    for (is_new, file) in [(false, "--local"), (true, "--local"), (true, "--worktree")] {
        let is_asked = asks(|its, copy| {
            let files = format!("{copy}-files");
            its.git(&format!("clone -q --no-checkout {copy} {copy}-2"));
            fs::create_dir(&files).unwrap();
            its.git(&format!("-C {copy}-2 config extensions.worktreeConfig true"));
            its.git(&format!("-C {copy}-2 config {file} core.worktree {files}"));
            its.git(&format!("-C {copy}-2 reset -q --hard"));
            if is_new {
                writes(&files, "tried");
                its.fails("--check w1", 1).has("sessions, 1:\n").has(&format!("{files}: ?? tried\n"));
            }
        });
        assert_eq!(is_asked, is_new);
    }
}

/// What a clone ignores is a package that its build has got. But not where only the settings of a repository say that its files are, as with
/// those for a home. Nor is it one if its own files aren't in there.
#[test]
fn files_count_though_something_around_them_is_ignored() {
    /// With a file, at that place: its name.
    fn other_at(its: &Topic, at: &str) -> String {
        let other = other(its);
        writes(&other, "a.txt");
        its.git(&format!("-C {other} add a.txt"));
        commits(its, &other);
        its.git(&format!("clone -q file://{other} {at}"));
        is_from_afar(&other, at);
        at.to_owned()
    }
    fn changes(tree: &str) {
        fs::write(format!("{tree}/a.txt"), "tried").unwrap();
    }
    fn is_ignored(git: &str, what: &str) {
        fs::create_dir_all(format!("{git}/info")).unwrap();
        fs::write(format!("{git}/info/exclude"), format!("{what}\n")).unwrap();
    }
    type Does = fn(&Topic, &str) -> String;
    let all: [Does; 6] = [
        |its, copy| {
            let (config, home) = (format!("{copy}-config"), format!("{copy}-home"));
            its.git(&format!("clone -q --bare {} {config}", its.main()));
            its.git(&format!("-C {config} config core.bare false"));
            its.git(&format!("-C {config} config core.worktree {home}"));
            is_ignored(&config, "*");
            other_at(its, &format!("{home}/lib"))
        },
        // It's in its own files, which ignore it.
        |its, copy| {
            let tree = other_at(its, &format!("{copy}-2"));
            fs::rename(format!("{tree}/.git"), format!("{tree}/.config")).unwrap();
            its.git(&format!("--git-dir={tree}/.config config core.worktree {tree}"));
            is_ignored(&format!("{tree}/.config"), ".config");
            tree
        },
        |its, copy| {
            let tree = other_at(its, &format!("{copy}-2"));
            fs::rename(format!("{tree}/.git"), format!("{tree}/.config")).unwrap();
            fs::write(format!("{tree}/.git"), "gitdir: .config\n").unwrap();
            is_ignored(&format!("{tree}/.config"), ".config");
            tree
        },
        |its, copy| {
            ignores(&format!("{copy}/.git"));
            let (one, files) = (other_at(its, &format!("{copy}/.build/lib")), format!("{copy}-files"));
            fs::create_dir(&files).unwrap();
            its.git(&format!("-C {one} config core.worktree {files}"));
            its.git(&format!("-C {one} reset -q --hard"));
            files
        },
        // Only the files are ignored, by another clone.
        |its, copy| {
            ignores(&format!("{copy}/.git"));
            let (one, files) = (other_at(its, &format!("{copy}-2")), format!("{copy}/.build/files"));
            fs::create_dir_all(&files).unwrap();
            its.git(&format!("-C {one} config core.worktree {files}"));
            its.git(&format!("-C {one} reset -q --hard"));
            files
        },
        // Only the repository is ignored, and for the clone its files are in one of their own.
        |its, copy| {
            ignores(&format!("{copy}/.git"));
            let tree = other_at(its, &format!("{copy}/lib"));
            fs::create_dir(format!("{copy}/.build")).unwrap();
            fs::rename(format!("{tree}/.git"), format!("{copy}/.build/lib")).unwrap();
            fs::write(format!("{tree}/.git"), "gitdir: ../.build/lib\n").unwrap();
            tree
        },
    ];
    for (n, does) in all.into_iter().enumerate() {
        for is_new in [false, true] {
            let is_asked = asks(|its, copy| {
                let tree = does(its, copy);
                if is_new {
                    changes(&tree);
                    its.fails("--check w1", 1).has("sessions, 1:\n").has(&format!("{tree}:  M a.txt\n"));
                }
            });
            assert_eq!(is_asked, is_new, "{n}");
        }
    }
}

/// Its files go like any others that aren't in a repository. But there is one, and it would know what has changed there.
#[test]
fn one_whose_files_nobody_knows_stays() {
    type Does = fn(&Topic, &str);
    let all: [(Does, bool); 10] = [
        (|_, copy| fs::rename(format!("{copy}/.git"), format!("{copy}/.git.bak")).unwrap(), true),
        (
            |its, copy| {
                its.git(&format!("clone -q --bare {copy} {copy}.git"));
                fs::create_dir(format!("{copy}-files")).unwrap();
                its.git(&format!("--git-dir={copy}.git --work-tree={copy}-files checkout -q -f"));
            },
            true,
        ),
        // Those of another worktree of it are known, but they aren't these.
        (
            |its, copy| {
                its.git(&format!("clone -q --bare {copy} {copy}.git"));
                fs::create_dir(format!("{copy}-files")).unwrap();
                its.git(&format!("--git-dir={copy}.git --work-tree={copy}-files checkout -q -f"));
                its.git(&format!("-C {copy}.git worktree add -q --detach {copy}-tree"));
            },
            true,
        ),
        // It's in the folder of another one, but is no submodule of that.
        (
            |its, copy| {
                let other = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
                its.git(&format!("-C {other} read-tree HEAD"));
                fs::rename(format!("{other}/.git"), format!("{copy}/.git/aside")).unwrap();
            },
            true,
        ),
        (
            |_, copy| {
                fs::create_dir(format!("{copy}-modules")).unwrap();
                fs::create_dir(format!("{copy}-modules/modules")).unwrap();
                fs::rename(format!("{copy}/.git"), format!("{copy}-modules/modules/aside")).unwrap();
            },
            true,
        ),
        (|its, copy| its.git_with(copy, &["config", "core.worktree", "../../none"]), true),
        // Nobody asks about one that was made up, and that of a submodule is left where it was when its folder goes.
        (
            |its, copy| {
                its.git(&format!("init -q {copy}-2"));
                commits_now(&format!("{copy}-2"));
                writes(&format!("{copy}-2"), "new");
                its.git(&format!("-C {copy}-2 add new"));
                fs::rename(format!("{copy}-2/.git"), format!("{copy}-2/.git.bak")).unwrap();
            },
            false,
        ),
        (|its, copy| fs::remove_dir_all(has_lib(its, copy)).unwrap(), false),
        // Whatever the folder is called that it's left in.
        (
            |its, copy| {
                its.git(&format!("clone -q --separate-git-dir={copy}-git {} {copy}-2", its.main()));
                has_lib(its, &format!("{copy}-2"));
                its.git(&format!("-C {copy}-2 rm -q lib"));
                commits(its, &format!("{copy}-2"));
                its.git(&format!("-C {copy}-2 push -q origin HEAD:refs/heads/with-lib"));
            },
            false,
        ),
        (
            |its, copy| {
                has_lib(its, copy);
                its.git(&format!("clone -q --bare --branch with-lib {} {copy}.git", its.main()));
                its.git(&format!("-C {copy}.git worktree add -q --detach {copy}-tree with-lib"));
                its.git(&format!("-C {copy}-tree -c protocol.file.allow=always submodule --quiet update --init"));
                fs::remove_dir_all(format!("{copy}-tree")).unwrap();
            },
            false,
        ),
    ];
    for (n, (does, stays)) in all.into_iter().enumerate() {
        let (its, scratchpad) = finished();
        let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
        // So that it has an index.
        its.git(&format!("-C {copy} read-tree HEAD"));
        does(&its, &copy);
        let said = its.passes("--remove w1");
        if stays {
            said.has(": nobody can tell where its files are");
        } else {
            said.has(FREED).lacks("stays");
        }
        assert_eq!(scratchpad.exists(), stays, "{n}");
    }
}

/// Only of git's own files it matters.
#[test]
fn a_file_that_nobody_may_read_keeps_nothing() {
    assert!(!asks(|_, copy| {
        let logs = Path::new(copy).with_file_name("logs");
        fs::create_dir(&logs).unwrap();
        writes(&logs.to_string_lossy(), "locked");
        fs::set_permissions(logs.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    }));
}

/// Wherever the two are, none of them is any good without the other one.
#[test]
fn a_repository_and_its_files_stay_together() {
    for (lead_is, is_leads) in [(1, true), (1, false), (2, true), (2, false)] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            let (git, files) = if is_leads { (origin, copy) } else { (copy, origin) };
            its.cloned(&its.main(), Path::new(git));
            fs::create_dir(files).unwrap();
            its.git(&format!("-C {git} config core.worktree {files}"));
            writes(files, "tried");
        });
        let (git, files) = if is_leads { (&lead, &worker) } else { (&worker, &lead) };
        let said = its.passes("--remove w1");
        said.has(": its files are in ").has(&format!("{} can have something from it, and stays", git.display()));
        assert!(git.exists() && files.exists());
    }
    // One of these can also be in use elsewhere.
    let (its, scratchpad) = finished();
    let (copy, files) = (its.cloned(&its.main(), &scratchpad.join("copy")), its.folder().join("files"));
    fs::create_dir(&files).unwrap();
    its.git(&format!("-C {copy} config core.worktree {}", files.display()));
    its.passes("--remove w1").has(&format!(": its files are in {}", files.display()));
    assert!(Path::new(&copy).exists());
    // Or nobody can tell.
    let (its, scratchpad) = finished();
    let (copy, none) = (its.cloned(&its.main(), &scratchpad.join("copy")), its.folder().join("none"));
    fs::create_dir_all(none.join("files")).unwrap();
    its.git(&format!("-C {copy} config core.worktree {}/files", none.display()));
    fs::set_permissions(&none, fs::Permissions::from_mode(0o000)).unwrap();
    its.passes("--remove w1").has(&format!("{}/files: ", none.display()));
    assert!(Path::new(&copy).exists());
    fs::set_permissions(&none, fs::Permissions::from_mode(0o700)).unwrap();
}

/// Git runs what the settings of a repository name, also to look what has changed there. Anybody can have written these.
#[test]
fn nothing_runs_that_a_repository_there_names() {
    fn has_file(its: &Topic, at: &str) {
        writes(at, "a.txt");
        its.git(&format!("-C {at} add a.txt"));
        commits(its, at);
    }
    /// That file is looked at anew, with a filter of that name.
    fn touches(git: &str, tree: &str) {
        fs::create_dir_all(format!("{git}/info")).unwrap();
        fs::write(format!("{git}/info/attributes"), "* filter=x\n").unwrap();
        writes(tree, "a.txt");
    }
    fn other_with_file(its: &Topic) -> String {
        let other = other(its);
        has_file(its, &other);
        other
    }
    type Does = fn(&Topic, &str, &str);
    let all: [(Does, &str); 8] = [
        (|its, copy, runs| its.git_with(copy, &["config", "filter.x.clean", runs]), "filter.x.clean"),
        (|its, copy, runs| its.git_with(copy, &["config", "filter.x.process", runs]), "filter.x.process"),
        (
            |its, copy, runs| {
                its.git_with(copy, &["config", "--file", ".git/more", "filter.x.clean", runs]);
                its.git_with(copy, &["config", "include.path", "more"]);
            },
            "include.path",
        ),
        (
            |its, copy, runs| {
                its.git_with(copy, &["config", "extensions.worktreeConfig", "true"]);
                its.git_with(copy, &["config", "--worktree", "filter.x.clean", runs]);
            },
            "filter.x.clean",
        ),
        (
            |its, copy, runs| {
                let tree = format!("{copy}-2");
                its.git_with(copy, &["config", "extensions.worktreeConfig", "true"]);
                its.git_with(copy, &["worktree", "add", "-q", "--detach", &tree]);
                its.git_with(&tree, &["config", "--worktree", "filter.x.clean", runs]);
                touches(&format!("{copy}/.git"), &tree);
            },
            "filter.x.clean",
        ),
        (
            |its, copy, runs| {
                let (other, lib) = (other_with_file(its), format!("{copy}/lib"));
                its.git(&format!("-C {copy} -c protocol.file.allow=always submodule add -q {other} lib"));
                commits(its, copy);
                its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/with-lib"));
                its.git_with(&lib, &["config", "filter.x.clean", runs]);
                touches(&format!("{copy}/.git/modules/lib"), &lib);
            },
            "filter.x.clean",
        ),
        // One that the build of a clone has got.
        (
            |its, copy, runs| {
                let (other, lib) = (other_with_file(its), format!("{copy}/.build/lib"));
                fs::write(format!("{copy}/.git/info/exclude"), ".build/\n").unwrap();
                its.git(&format!("clone -q {other} {lib}"));
                its.git_with(&lib, &["config", "filter.x.clean", runs]);
                touches(&format!("{lib}/.git"), &lib);
            },
            "filter.x.clean",
        ),
        // That one is known, and turned off.
        (|its, copy, runs| its.git_with(copy, &["config", "core.fsmonitor", runs]), ""),
    ];
    for (n, (does, odd)) in all.into_iter().enumerate() {
        let (its, scratchpad) = finished();
        has_file(&its, &its.main());
        let (copy, ran) = (its.cloned(&its.main(), &scratchpad.join("copy")), its.folder().join("ran"));
        does(&its, &copy, &format!("touch {}; cat", ran.display()));
        touches(&format!("{copy}/.git"), &copy);
        its.passes("");
        let said = its.passes("--remove w1");
        assert!(!ran.exists(), "{n}");
        if odd.is_empty() {
            said.has(FREED).lacks("stays");
        } else {
            let why = format!(": its settings: {odd} isn't known here, and git could run a program by it");
            said.has(&why);
            // A worktree of its own says it once more, of its files.
            let times = said.lines().filter(|line| line.contains(&why)).count();
            assert_eq!(times, if n == 4 { 2 } else { 1 }, "{n}");
        }
        assert_eq!(scratchpad.exists(), !odd.is_empty(), "{n}");
        // It's as much as git runs by itself.
        if scratchpad.exists() {
            let tree = if n == 4 {
                format!("{copy}-2")
            } else if n == 6 {
                format!("{copy}/.build/lib")
            } else {
                copy
            };
            now(&tree, &["status"]);
            assert!(ran.exists(), "{n}: this would have shown nothing");
        }
    }
}

#[test]
fn settings_are_looked_at_wherever_git_has_them_from() {
    let (its, scratchpad) = finished();
    let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
    its.git(&format!("-C {copy} worktree add -q --detach {copy}-2"));
    let own = format!("{copy}/.git/worktrees/copy-2");
    assert!(Stray::found(&own).is_harmless().is_ok());
    its.git(&format!("-C {copy} config gpg.program x"));
    assert!(Stray::found(&own).is_harmless().is_err() && Stray::found(&own).log().is_err());
    // Somebody's own can have that.
    assert!(Stray::known(&own).log().is_ok());
    // A blank at the end is part of the name for git.
    let other = scratchpad.join("other ");
    copies(&format!("{copy}/.git"), &other.to_string_lossy());
    copies(&format!("{copy}/.git"), &scratchpad.join("other").to_string_lossy());
    its.git(&format!("config --file {} --unset gpg.program", scratchpad.join("other/config").display()));
    fs::write(Path::new(&own).join("commondir"), format!("{}\n", other.display())).unwrap();
    assert!(Stray::found(&own).is_harmless().is_err());
    [scratchpad.join("other"), other].iter().for_each(|one| fs::remove_dir_all(one).unwrap());
    fs::write(Path::new(&own).join("commondir"), "../..\n").unwrap();
    // Whoever reads that one waits for ever.
    fs::remove_file(format!("{copy}/.git/config")).unwrap();
    assert!(Command::new("mkfifo").arg(format!("{copy}/.git/config")).status().unwrap().success());
    its.passes("--remove w1").has("stays: ").has("/copy/.git/config: it's no file");
}

#[test]
fn a_repository_in_a_clone_that_was_added_to_it_is_no_change() {
    assert!(!asks(|its, copy| {
        let inner = format!("{copy}/inner");
        its.git(&format!("init -q {inner}"));
        commits_now(&inner);
        its.git(&format!("-C {copy} add inner"));
        commits_now(&inner);
    }));
}

/// What was put aside for a rebase, and the commits that it hasn't got to yet, have no name.
#[test]
fn what_git_is_not_through_with_counts() {
    assert!(asks(|its, copy| {
        for name in ["a", "b"] {
            writes(copy, name);
            its.git(&format!("-C {copy} add {name}"));
            commits(its, copy);
        }
        its.git(&format!("-C {copy} push -q {} HEAD:refs/heads/known", its.main()));
        assert!(!now(copy, &["rebase", "-q", "--force-rebase", "--exec", "false", "HEAD~1"]));
        its.fails("--check w1", 1).has(&format!("{copy}: git isn't through there: rebase-merge"));
        its.git(&format!("-C {copy} push -q -f {} HEAD:refs/heads/so-far", its.main()));
        its.fails("--check w1", 1).has("sessions, 1:\n");
    }));
    assert!(asks(|its, copy| {
        commits(its, copy);
        its.git(&format!("-C {copy} push -q {} HEAD:refs/heads/known", its.main()));
        fs::write(Path::new(copy).join(".git/MERGE_AUTOSTASH"), its.git(&format!("-C {copy} rev-parse HEAD"))).unwrap();
        its.fails("--check w1", 1).has("sessions, 1:\n").has(&format!("{copy}: git isn't through there: MERGE_AUTOSTASH"));
    }));
}

/// Without git, which then takes it for what it was copied from.
fn copies(from: &str, to: &str) {
    assert!(Command::new("cp").args(["-R", from, to]).status().unwrap().success());
}

#[test]
fn a_copy_of_the_worktree_is_judged_by_what_is_in_its_files() {
    for changes in [false, true] {
        let asks = asks(|its, copy| {
            let (tree, copy) = (its.tree("feat/x"), format!("{copy}-2"));
            writes(&tree, "before");
            its.git(&format!("-C {tree} add before"));
            commits(its, &tree);
            copies(&tree, &copy);
            // That the worktree went on since then is no change there.
            writes(&tree, "later");
            its.git(&format!("-C {tree} add later"));
            commits(its, &tree);
            its.git(&format!("-C {tree} push -q origin HEAD:main"));
            if changes {
                fs::write(Path::new(&copy).join("before"), "changed").unwrap();
            }
        });
        assert_eq!(asks, changes);
    }
    // The user has told git not to look at that one, in their own checkout or in a clone.
    for mark in ["--skip-worktree", "--assume-unchanged"] {
        for is_clone in [false, true] {
            assert!(asks(|its, copy| {
                let main = its.main();
                writes(&main, "config");
                its.git("add config");
                commits(its, &main);
                its.git("push -q origin HEAD:main");
                its.git(&format!("-C {copy} pull -q"));
                let marked = if is_clone { copy } else { &main };
                its.git(&format!("-C {marked} update-index {mark} config"));
                if !is_clone {
                    its.git(&format!("worktree add -q --detach {main}-2"));
                    copies(&format!("{main}-2"), &format!("{copy}-2"));
                }
                let changed = if is_clone { copy.to_owned() } else { format!("{copy}-2") };
                fs::write(Path::new(&changed).join("config"), "tried").unwrap();
            }));
        }
    }
    // A link has nothing of its own, as one to the packages that the worktree has. But it can be there in place of a file.
    for changes in [false, true] {
        let asks = asks(|its, copy| {
            let tree = its.tree("feat/x");
            symlink("nowhere", format!("{tree}/known")).unwrap();
            writes(&tree, "file");
            its.git(&format!("-C {tree} add known file"));
            commits(its, &tree);
            its.git(&format!("-C {tree} push -q origin HEAD:main"));
            its.git("pull -q");
            its.cloned(&tree, Path::new(&format!("{copy}-2")));
            copies(&tree, &format!("{copy}-3"));
            for copy in [format!("{copy}-2"), format!("{copy}-3")] {
                symlink("elsewhere", format!("{copy}/link")).unwrap();
                if changes {
                    fs::remove_file(format!("{copy}/file")).unwrap();
                    symlink("elsewhere", format!("{copy}/file")).unwrap();
                }
            }
        });
        assert_eq!(asks, changes);
    }
    // git would ignore that file, if the topic hadn't added it all the same. The user's own checkout doesn't have it yet.
    for changes in [false, true] {
        let asks = asks(|its, copy| {
            let (tree, info) = (its.tree("feat/x"), Path::new(&its.main()).join(".git/info"));
            fs::create_dir_all(&info).unwrap();
            fs::write(info.join("exclude"), "*.env\n").unwrap();
            writes(&tree, "test.env");
            its.git(&format!("-C {tree} add -f test.env"));
            commits(its, &tree);
            its.git(&format!("-C {tree} push -q origin HEAD:main"));
            copies(&tree, &format!("{copy}-2"));
            if changes {
                fs::write(format!("{copy}-2/test.env"), "changed").unwrap();
            }
        });
        assert_eq!(asks, changes);
    }
}

/// That has the worktrees of all topics, and they aren't the copy's.
#[test]
fn a_copy_of_the_main_checkout_is_as_good_as_a_clone() {
    for changes in [false, true] {
        let asks = asks(|its, copy| {
            copies(&its.main(), &format!("{copy}-2"));
            if changes {
                commits(its, &format!("{copy}-2"));
            }
        });
        assert_eq!(asks, changes);
    }
    // Only the last stash has a name.
    assert!(!asks(|its, copy| {
        for n in [1, 2] {
            fs::write(Path::new(&its.main()).join("new"), n.to_string()).unwrap();
            its.git("stash push -q -u");
        }
        copies(&its.main(), &format!("{copy}-2"));
    }));
}

/// Once the worktree is gone that it was copied from, it's still none of a program's packed source.
#[test]
fn a_copy_of_a_worktree_that_is_gone_is_known() {
    for (project, stays) in [(true, "this is only in a temporary folder"), (false, "is a copy of a worktree of")] {
        let (its, scratchpad) = finished();
        let (from, copy) = (if project { its.main() } else { other(&its) }, scratchpad.join("copy"));
        let tree = its.folder().join("gone").to_string_lossy().into_owned();
        its.git(&format!("-C {from} worktree add -q --detach {tree}"));
        copies(&tree, &copy.to_string_lossy());
        fs::write(copy.join("new"), "new").unwrap();
        its.git(&format!("-C {from} worktree remove {tree}"));
        if project {
            its.is("ask", "feat/x", &format!("all in main, but {stays} of its sessions: {}: new", copy.display()));
        } else {
            its.passes("--remove w1").has("w1 feat-x: removed").has(stays);
        }
        assert!(copy.join("new").exists());
    }
}

/// With a part that can't be judged the folder stays, and the topic can go. But the user has to know of all the rest before that.
#[test]
fn what_cannot_be_told_hides_nothing() {
    type Does = fn(&Topic, &Path);
    let worktree: Does = |its, at| drop(its.git(&format!("worktree add -q --detach {}", at.join("tree").display())));
    let broken: Does = |_, at| {
        fs::create_dir(at.join("a")).unwrap();
        fs::write(at.join("a/.git"), "gitdir: /nowhere/.git\n").unwrap();
    };
    // git doesn't take that for a repository any more, and there can be something in it.
    let half: Does = |its, at| {
        let half = its.cloned(&its.main(), &at.join("half"));
        fs::remove_dir_all(Path::new(&half).join(".git/refs")).unwrap();
    };
    let headless: Does = |its, at| {
        let headless = its.cloned(&its.main(), &at.join("headless"));
        fs::remove_file(Path::new(&headless).join(".git/HEAD")).unwrap();
    };
    // The same of one without files, whose folder has another name.
    let bare_headless: Does = |its, at| {
        its.git(&format!("clone -q --bare {} {}", its.main(), at.join("all.git").display()));
        fs::remove_file(at.join("all.git/HEAD")).unwrap();
    };
    let bare_half: Does = |its, at| {
        its.git(&format!("clone -q --bare {} {}", its.main(), at.join("all.git").display()));
        its.git(&format!("-C {} repack -q -a -d", at.join("all.git").display()));
        for part in ["refs", "objects/info"] {
            fs::remove_dir_all(at.join("all.git").join(part)).unwrap();
        }
    };
    // As git gives one that is a file of a project: without its empty folders.
    let bare_small: Does = |its, at| {
        its.git(&format!("clone -q --bare {} {}", its.main(), at.join("all.git").display()));
        for empty in ["refs", "objects/info", "objects/pack"] {
            fs::remove_dir_all(at.join("all.git").join(empty)).unwrap();
        }
    };
    let bare_borrowed: Does = |its, at| {
        its.git(&format!("clone -q --bare --shared {} {}", its.main(), at.join("all.git").display()));
        for empty in ["refs", "objects/pack"] {
            fs::remove_dir_all(at.join("all.git").join(empty)).unwrap();
        }
    };
    // Nor does a clone say anything of it if it ignores that.
    let ignored_half: Does = |its, at| {
        let around = its.cloned(&its.main(), &at.join("around"));
        ignores(&format!("{around}/.git"));
        its.git(&format!("clone -q --bare {} {around}/.build/all.git", its.main()));
        fs::remove_dir_all(format!("{around}/.build/all.git/refs")).unwrap();
    };
    // Git goes on without a word if it can't read one of these.
    fn unread(its: &Topic, at: &Path, file: &str) {
        let unread = Path::new(&its.cloned(&its.main(), &at.join("unread"))).join(file);
        fs::write(&unread, "").unwrap();
        fs::set_permissions(&unread, fs::Permissions::from_mode(0o000)).unwrap();
    }
    let unread_fetches: Does = |its, at| unread(its, at, ".git/FETCH_HEAD");
    let unread_log: Does = |its, at| unread(its, at, ".git/logs/HEAD");
    // Or not always: this is the commit of an older stash, and the last one is pushed.
    let unread_stash: Does = |its, at| {
        let copy = its.cloned(&its.main(), &at.join("unread"));
        for name in ["a", "b"] {
            writes(&copy, name);
            its.git(&format!("-C {copy} stash push -q -u"));
        }
        its.git(&format!("-C {copy} push -q origin refs/stash:refs/heads/known"));
        let stash = its.git(&format!("-C {copy} rev-parse stash@{{1}}"));
        let file = format!("{copy}/.git/objects/{}/{}", &stash[..2], stash[2..].trim());
        fs::set_permissions(file, fs::Permissions::from_mode(0o000)).unwrap();
    };
    let all = [
        (worktree, " is a worktree of "),
        (broken, " leads to /nowhere/.git, which isn't there"),
        (half, "half: its repository can't be read"),
        (headless, "headless/.git: git can't read that"),
        (bare_headless, "all.git: git can't read that"),
        (bare_half, "all.git: git can't read that"),
        (bare_small, "all.git: git can't read that"),
        (bare_borrowed, "all.git: git can't read that"),
        (ignored_half, ".build/all.git: git can't read that"),
        (unread_fetches, "unread/.git/FETCH_HEAD: "),
        (unread_log, "unread/.git/logs/HEAD: "),
        (unread_stash, "unread/.git/objects/"),
    ];
    for (does, why) in all {
        for changes in [false, true] {
            let (its, scratchpad) = finished();
            let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
            does(&its, &scratchpad);
            let mut words = "--remove w1".to_owned();
            if changes {
                commits(&its, &copy);
                let said = its.fails("--check w1", 1);
                said.has(" tried");
                words = format!("--drop w1 {}", said.state());
            }
            its.passes(&words).has("w1 feat-x: removed").has(why);
            assert!(Path::new(&copy).join(".git").exists());
        }
    }
    // One that lets nobody look is opened once the topic is gone.
    let (its, scratchpad) = finished();
    let none = scratchpad.join("none");
    let copy = its.cloned(&its.main(), &none.join("copy"));
    commits(&its, &copy);
    fs::set_permissions(&none, fs::Permissions::from_mode(0o000)).unwrap();
    its.passes("--remove w1").has("w1 feat-x: removed").has(" stays: this is only in a temporary folder").has(" tried");
    assert!(Path::new(&copy).join(".git").exists());
}

/// As GitPython has them, which many a venv has.
#[test]
fn folders_that_are_only_called_like_those_of_git_keep_nothing() {
    let (its, scratchpad) = finished();
    let package = scratchpad.join("venv/lib/python3.14/site-packages/git");
    for file in ["objects/base.py", "objects/submodule/base.py", "refs/head.py"] {
        fs::create_dir_all(package.join(file).parent().unwrap()).unwrap();
        fs::write(package.join(file), "").unwrap();
    }
    its.passes("--remove w1").has("w1 feat-x: removed").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

/// Also within one repository.
#[test]
fn a_file_that_cannot_be_judged_hides_no_other_one() {
    for is_clone in [true, false] {
        let (its, scratchpad) = finished();
        let copy = scratchpad.join("copy").to_string_lossy().into_owned();
        if is_clone {
            its.cloned(&its.main(), Path::new(&copy));
        } else {
            copies(&its.tree("feat/x"), &copy);
        }
        // As a Mac has it in folders with a picture of their own.
        writes(&copy, "Icon\r");
        let sign = if is_clone { "?? " } else { "" };
        let said = its.fails("--check w1", 1);
        said.has("sessions, 1:\n").has(&format!("{copy}: {sign}Icon"));
        writes(&copy, "new");
        writes(&copy, "none");
        fs::set_permissions(Path::new(&copy).join("none"), fs::Permissions::from_mode(0o000)).unwrap();
        let said = its.fails("--check w1", 1);
        said.has("sessions, 3:\n").has(&format!("{copy}: {sign}new")).has(&format!("{copy}: {sign}none"));
        // Once the user agreed, that one is no reason to stay.
        for name in ["none", "new"] {
            fs::remove_file(Path::new(&copy).join(name)).unwrap();
        }
        let state = its.fails("--check w1", 1).state();
        its.passes(&format!("--drop w1 {state}")).has(FREED).lacks("stays");
    }
}

/// As `git new-workdir` lays it out, and others that keep the objects of several in one place.
#[test]
fn a_repository_can_be_made_of_links() {
    for parts in [&["objects"][..], &["objects", "refs"]] {
        assert!(asks(|its, copy| {
            writes(copy, "new");
            for part in parts {
                let (part, kept) = (format!("{copy}/.git/{part}"), format!("{copy}-{part}"));
                fs::rename(&part, &kept).unwrap();
                symlink(&kept, &part).unwrap();
            }
            its.git(&format!("-C {copy} rev-parse HEAD"));
        }));
    }
}

/// One with only a part of all commits would get the others from its remote, and that can take for ever.
#[test]
fn no_question_goes_to_a_remote() {
    let (its, scratchpad) = finished();
    let (from, copy) = (its.main(), scratchpad.join("copy").to_string_lossy().into_owned());
    its.git(&format!("-C {from} config uploadpack.allowFilter true"));
    its.git(&format!("-C {from} config uploadpack.allowAnySHA1InWant true"));
    its.git(&format!("clone -q --filter=blob:none file://{from} {copy}"));
    writes(&from, "new");
    its.git("add new");
    commits(&its, &from);
    let new = its.git("rev-parse HEAD");
    let (git, file) = (format!("{copy}/.git"), format!("{from}/new"));
    let has = || (Stray::known(&git).has(&[&new], "commit").unwrap(), Stray::known(&git).has_files(&[&file]).unwrap());
    assert_eq!(has(), (vec![false], vec![false]));
    // Anybody else who asks gets it.
    its.git(&format!("-C {copy} cat-file -p {new}:new"));
    assert_eq!(has(), (vec![true], vec![true]));
}

/// Wherever it was made, and whatever leads to it.
#[test]
fn a_commit_counts_if_no_remote_has_it() {
    // Only a tag, and only a worktree of it.
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} switch -q --detach"));
        commits(its, copy);
        its.git(&format!("-C {copy} tag tried"));
        its.git(&format!("-C {copy} switch -q main"));
    }));
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} worktree add -q --detach {copy}-2"));
        commits(its, &format!("{copy}-2"));
    }));
    // Only what one looks for with git bisect in such a worktree.
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} worktree add -q --detach {copy}-2"));
        commits(its, &format!("{copy}-2"));
        its.git(&format!("-C {copy}-2 bisect start HEAD"));
        its.git(&format!("-C {copy}-2 checkout -q --detach origin/main"));
        its.fails("--check w1", 1).has("sessions, 1:\n");
    }));
    // No remote any more, or one that is there too.
    assert!(asks(|its, copy| {
        its.git(&format!("-C {copy} remote remove origin"));
        commits(its, copy);
    }));
    assert!(asks(|its, copy| {
        its.git(&format!("clone -q --bare {copy} {copy}.git"));
        its.git(&format!("-C {copy} remote set-url origin {copy}.git"));
        commits(its, copy);
        its.git(&format!("-C {copy} push -q origin HEAD"));
    }));
    // Or it's another project's.
    assert!(asks(|its, copy| {
        its.git(&format!("clone -q {} {copy}-2", other(its)));
        commits(its, &format!("{copy}-2"));
    }));
    // Also if only a tag leads to it: those that came with the clone are older.
    for is_afar in [false, true] {
        assert!(asks(|its, copy| {
            let (other, copy) = (other(its), format!("{copy}-2"));
            its.git(&format!("clone -q {other} {copy}"));
            its.git(&format!("-C {copy} switch -q --detach"));
            commits(its, &copy);
            its.git(&format!("-C {copy} tag tried"));
            its.git(&format!("-C {copy} switch -q -"));
            if is_afar {
                is_from_afar(&other, &copy);
            }
        }));
    }
    // Without a word about it, and as the last stash, of which there is no log.
    assert!(asks(|its, copy| {
        for _ in [1, 2] {
            its.git(&format!("-C {copy} commit -q --allow-empty --allow-empty-message -m "));
        }
    }));
    assert!(asks(|its, copy| {
        writes(copy, "new");
        its.git(&format!("-C {copy} stash push -q -u"));
        fs::remove_file(Path::new(copy).join(".git/logs/refs/stash")).unwrap();
    }));
    // Somebody can have pushed it to a mirror, and nothing tells it from the others there.
    assert!(asks(|its, copy| {
        its.git(&format!("clone -q --mirror {} {copy}-2", other(its)));
        its.git(&format!("clone -q {copy}-2 {copy}-3"));
        commits(its, &format!("{copy}-3"));
        its.git(&format!("-C {copy}-3 push -q origin HEAD:refs/heads/tried"));
        fs::remove_dir_all(format!("{copy}-3")).unwrap();
    }));
}

/// The names that a repository has for what is elsewhere say only how that once was.
#[test]
fn a_commit_counts_if_the_one_that_it_came_from_has_lost_it() {
    type Does = fn(&Topic, &str);
    // The clone of a clone that had it: that one is deleted, or has another address by now.
    let all: [Does; 29] = [
        |its, copy| {
            commits(its, copy);
            its.git(&format!("clone -q {copy} {copy}-2"));
            fs::remove_dir_all(copy).unwrap();
        },
        |its, copy| {
            let other = other(its);
            let from = format!("{other}-2");
            its.git(&format!("clone -q {other} {from}"));
            commits(its, &from);
            its.git(&format!("clone -q {from} {copy}-2"));
            fs::remove_dir_all(from).unwrap();
        },
        |its, copy| {
            let from = its.cloned(&its.main(), &its.folder().join("other"));
            commits(its, &from);
            its.git(&format!("clone -q {from} {copy}-2"));
            its.git(&format!("-C {copy}-2 remote set-url origin https://example.com/app.git"));
            fs::remove_dir_all(from).unwrap();
        },
        // Its remote isn't there at the moment, as on a disk that isn't plugged in.
        |its, copy| {
            let other = other(its);
            its.git(&format!("init -q {copy}-2"));
            its.git(&format!("-C {copy}-2 remote add origin {other}"));
            commits_now(&format!("{copy}-2"));
            fs::rename(&other, format!("{other}-gone")).unwrap();
        },
        // It was pushed there, and is deleted by now.
        |its, copy| {
            commits(its, copy);
            its.git(&format!("-C {copy} push -q {} HEAD:refs/heads/tried", its.main()));
            its.git(&format!("-C {copy} remote set-url origin {}", its.main()));
            its.git(&format!("-C {copy} fetch -q"));
            its.git("branch -q -D tried");
            its.git("prune --expire=now");
        },
        // The project only has a look at it, and nothing there leads to it.
        |its, copy| {
            commits_now(copy);
            its.git(&format!("fetch -q {copy} HEAD"));
        },
        // The same with a merge that has nothing else of its own, and where the logs aren't in files.
        |its, copy| {
            its.git("switch -q -c side");
            commits(its, &its.main());
            its.git("switch -q main");
            its.git(&format!("-C {copy} fetch -q"));
            assert!(now(copy, &["merge", "-q", "--no-ff", "-m", "both", "origin/side"]));
            its.git(&format!("fetch -q {copy} HEAD"));
        },
        |its, copy| {
            // Only a git from 2.45 on has that.
            let way = if now(copy, &["clone", "-q", "--ref-format=reftable", ".", &format!("{copy}-2")]) { "-2" } else { "" };
            let copy = format!("{copy}{way}");
            commits_now(&copy);
            its.git(&format!("fetch -q {copy} HEAD"));
        },
        // Nor does a bare one for trials, which the clone pushes to, know that it was made here.
        |its, copy| {
            its.git(&format!("init -q --bare {copy}.git"));
            commits_now(copy);
            its.git(&format!("-C {copy} push -q {copy}.git HEAD"));
            its.git(&format!("-C {copy} remote add trial {copy}.git"));
            its.git(&format!("fetch -q {copy} HEAD"));
        },
        // It has the commits of a clone that is gone by now, whatever git's log says of how they came.
        |its, copy| {
            its.git(&format!("clone -q {copy} {copy}-2"));
            commits(its, copy);
            its.git(&format!("-C {copy}-2 fetch -q origin"));
            fs::remove_dir_all(copy).unwrap();
        },
        |its, copy| {
            its.git(&format!("clone -q {copy} {copy}-2"));
            commits(its, copy);
            its.git(&format!("-C {copy}-2 pull -q origin"));
            fs::remove_dir_all(copy).unwrap();
        },
        |its, copy| {
            let one = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits(its, &one);
            its.git(&format!("-C {copy} remote add worker {one}"));
            its.git(&format!("-C {copy} fetch -q worker"));
            its.git(&format!("-C {copy} merge -q worker/main"));
            fs::remove_dir_all(one).unwrap();
        },
        |its, copy| {
            let one = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits(its, &one);
            its.git(&format!("-C {copy} remote add worker {one}"));
            its.git(&format!("-C {copy} fetch -q worker"));
            its.git(&format!("-C {copy} merge -q worker/main"));
            its.git(&format!("-C {copy} remote remove worker"));
            its.git(&format!("-C {copy} fetch -q"));
            fs::remove_dir_all(one).unwrap();
        },
        // The user's settings have a short name for a folder, which looks like another computer's.
        |its, copy| {
            let one = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits(its, &one);
            its.git(&format!("-C {copy} -c url.{copy}.insteadOf=work:app fetch -q work:app-2 HEAD:refs/heads/x"));
            its.git(&format!("-C {copy} fetch -q"));
            fs::remove_dir_all(one).unwrap();
        },
        // That one only pushes to another computer.
        |its, copy| {
            let one = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits(its, &one);
            its.git(&format!("-C {copy} remote add worker {one}"));
            its.git(&format!("-C {copy} remote set-url --push worker https://example.com/app.git"));
            its.git(&format!("-C {copy} fetch -q worker"));
            its.git(&format!("-C {copy} merge -q worker/main"));
            fs::remove_dir_all(one).unwrap();
        },
        // It was made here, and only its first line says something else.
        |its, copy| {
            let other = other(its);
            its.git(&format!("clone -q file://{other} {copy}-2"));
            assert!(now(&format!("{copy}-2"), &["commit", "-q", "--allow-empty", "-m", "fix: Fast-forward"]));
            commits(its, &other);
            assert!(now(&format!("{copy}-2"), &["-c", "pull.rebase=true", "pull", "-q", "origin", "HEAD"]));
            is_from_afar(&other, &format!("{copy}-2"));
        },
        |its, copy| {
            let one = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits(its, &one);
            let since = "--shallow-since=2001-01-01 10:00:00";
            assert!(now(copy, &["fetch", "-q", since, &format!("file://{one}"), "HEAD:refs/heads/x"]));
            its.git(&format!("-C {copy} fetch -q"));
            fs::remove_dir_all(one).unwrap();
        },
        // A branch of the clone that is gone, set by a fetch that says more than it has to, and then there was another one.
        |its, copy| {
            commits(its, copy);
            its.git(&format!("clone -q {} {copy}-2", its.main()));
            let from = format!("file://{copy} HEAD:refs/heads/x");
            its.git(&format!("-C {copy}-2 fetch -q --shallow-since 2001-01-01T10:00:00 {from}"));
            its.git(&format!("-C {copy}-2 fetch -q"));
            fs::remove_dir_all(copy).unwrap();
        },
        // The same with a tag for it, which was set here.
        |its, copy| {
            let (other, one) = (other(its), format!("{copy}-2"));
            its.git(&format!("clone -q file://{other} {one}"));
            commits(its, &one);
            World::passes(its, 60);
            its.git(&format!("clone -q file://{other} {copy}-3"));
            its.git(&format!("-C {copy}-3 fetch -q {one} HEAD:refs/heads/x"));
            its.git(&format!("-C {copy}-3 tag tried x"));
            its.git(&format!("-C {copy}-3 fetch -q"));
            is_from_afar(&other, &format!("{copy}-3"));
            fs::remove_dir_all(one).unwrap();
        },
        // Only its tag leads to it, and that is older than the clone of the clone.
        |its, copy| {
            its.git(&format!("-C {copy} switch -q --detach"));
            commits(its, copy);
            its.git(&format!("-C {copy} tag tried"));
            its.git(&format!("-C {copy} switch -q main"));
            World::passes(its, 60);
            its.git(&format!("clone -q {copy} {copy}-2"));
            fs::remove_dir_all(copy).unwrap();
        },
        // What a shallow one begins with can be anything.
        |its, copy| {
            let from = its.cloned(&its.main(), Path::new(&format!("{copy}-2")));
            commits_now(&from);
            its.git(&format!("clone -q --depth 1 file://{from} {copy}-3"));
            fs::remove_dir_all(from).unwrap();
        },
        // Nor is one made up that began with something from another computer.
        |its, copy| {
            let (other, one) = (other(its), format!("{copy}-2"));
            commits_now(&other);
            its.git(&format!("clone -q file://{other} {one}"));
            is_from_afar(&other, &one);
            its.git(&format!("clone -q --depth 1 file://{one} {copy}-3"));
            commits_now(&format!("{copy}-3"));
        },
        // Once that was outside of these folders, whatever way it's written.
        |its, copy| {
            its.git(&format!("init -q {copy}-2"));
            its.git(&format!("-C {copy}-2 remote add origin ../../../../gone"));
            commits_now(&format!("{copy}-2"));
        },
        // A bare one has no logs. Not even one that was never changed.
        |its, copy| {
            commits(its, copy);
            its.git(&format!("clone -q --bare file://{copy} {copy}.git"));
            fs::remove_dir_all(copy).unwrap();
        },
        |its, copy| {
            commits(its, copy);
            its.git(&format!("clone -q --bare file://{copy} {copy}.git"));
            its.git(&format!("-C {copy}.git remote set-url origin https://example.com/app.git"));
            fs::remove_dir_all(copy).unwrap();
        },
        |its, copy| {
            let (other, all) = (other(its), format!("{copy}.git"));
            its.git(&format!("clone -q --bare file://{other} {all}"));
            is_from_afar(&other, &all);
            its.git(&format!("-C {all} worktree add -q --detach {copy}-2"));
            commits(its, &format!("{copy}-2"));
        },
        // The names are those of what was pushed to another address, or to a server on this computer.
        |its, copy| {
            its.git(&format!("clone -q --bare {copy} {copy}.git"));
            is_from_afar(&its.main(), copy);
            fs::rename(format!("{}-gone", its.main()), its.main()).unwrap();
            its.git(&format!("-C {copy} remote set-url --push origin {copy}.git"));
            commits(its, copy);
            its.git(&format!("-C {copy} push -q origin HEAD:main"));
            fs::remove_dir_all(format!("{copy}.git")).unwrap();
        },
        |its, copy| {
            commits(its, copy);
            its.git(&format!("-C {copy} remote add server http://127.0.0.1:8000/app.git"));
            its.git(&format!("-C {copy} update-ref refs/remotes/server/main HEAD"));
        },
        // That one goes with the worktree.
        |its, copy| {
            let origin = format!("{}/target/origin.git", its.tree("feat/x"));
            let info = Path::new(&its.main()).join(".git/info");
            fs::create_dir_all(&info).unwrap();
            fs::write(info.join("exclude"), "target/\n").unwrap();
            its.git(&format!("clone -q --bare {} {origin}", its.main()));
            commits(its, copy);
            its.git(&format!("-C {copy} remote set-url origin {origin}"));
            its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/tried"));
        },
    ];
    for (n, does) in all.into_iter().enumerate() {
        assert!(asks(does), "{n}");
    }
}

/// Each one on the way of a rebase too, and not only the last one.
#[test]
fn all_commits_count_that_a_rebase_made() {
    let (its, scratchpad) = finished();
    let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
    commits_now(&copy);
    commits_now(&copy);
    commits(&its, &its.main());
    its.git(&format!("-C {copy} fetch -q"));
    assert!(now(&copy, &["rebase", "-q", "origin/main"]));
    its.git(&format!("fetch -q {copy} HEAD"));
    its.fails("--check w1", 1).has("sessions, 2:\n");
}

#[test]
fn what_a_log_says_is_read_as_git_writes_it() {
    let did = |what: &str| Did { commit: "1".repeat(40), when: 0, what: what.to_owned() };
    for what in [
        "commit: (start) of it",
        "commit (amend): tried",
        "commit (merge): both",
        "cherry-pick: tried",
        "revert: tried",
        "am: tried",
        "merge side: Merge made by the 'ort' strategy.",
        "pull origin main: Merge made by the 'ort' strategy.",
        "rebase (pick): one (start) of it",
        "rebase (reword): x: Fast-forward",
        "rebase (fixup): updating the manual",
        "rebase (squash): tried",
        "pull --rebase (pick): tried",
    ] {
        assert!(did(what).was_made(), "{what}");
    }
    for what in [
        "clone: from https://example.com/app.git",
        "checkout: moving from main to x",
        "reset: moving to HEAD~1",
        "rebase (start): checkout origin/main",
        &format!("rebase (finish): refs/heads/main onto {}", "1".repeat(40)),
        "rebase (abort): updating HEAD",
        "merge side: Fast-forward",
        "pull: Fast-forward",
        "pull: fast-forward",
        "pull -q: storing head",
        "pull -q origin: forced-update",
        "pull --rebase (start): checkout 1111111",
        "fetch origin main:x: storing head",
        "branch: Created from HEAD",
    ] {
        assert!(!did(what).was_made(), "{what}");
    }
    for (what, from) in [
        ("fetch -q --no-tags --depth 1 origin pull/12/head:tried: storing head", Some("origin")),
        ("fetch --depth=1 --no-recurse-submodules -u origin x:x: storing head", Some("origin")),
        ("fetch https://example.com/app.git x:x: storing head", Some("https://example.com/app.git")),
        ("pull --ff-only ../copy HEAD: Fast-forward", Some("../copy")),
        ("fetch -q origin: fast-forward", Some("origin")),
        ("pull -q origin: Fast-forward", Some("origin")),
        ("fetch -q: fast-forward", None),
        ("fetch -q --shallow-since=2001-01-01 10:00:00 ../copy x:x: storing head", None),
        ("pull origin main: Merge made by the 'ort' strategy.", None),
        ("pull origin main (pick): fix: Fast-forward", None),
        ("pull origin main (pick): Fast-forward", None),
        // The word after such an option can be a part of it.
        ("fetch --filter blob:none ../copy x:x: storing head", None),
        ("fetch --shallow-since 2001-01-01T10:00:00 ../copy x:x: storing head", None),
        ("fetch --filter=blob:none ../copy x:x: storing head", Some("../copy")),
        ("fetch -q -o a:b ../copy x:x: storing head", None),
        ("commit: fetch origin x", None),
    ] {
        assert_eq!(did(what).from(), from, "{what}");
    }
}

/// Then no branch leads to its commits any more, nor to one that was made anew. And nothing says so in some of the copies.
#[test]
fn nobody_is_asked_about_the_commits_of_a_topic_after_a_squash_merge() {
    type Copies = fn(&Topic, &str, &str);
    let all: [Copies; 7] = [
        |its, tree, copy| drop(its.cloned(tree, Path::new(copy))),
        |its, tree, copy| drop(its.git(&format!("clone -q --bare {tree} {copy}"))),
        |its, tree, copy| drop(its.git(&format!("clone -q --mirror {tree} {copy}"))),
        |its, _, copy| copies(&its.main(), copy),
        |its, tree, copy| {
            its.cloned(tree, Path::new(copy));
            its.git(&format!("-C {copy} remote set-url origin https://example.com/app.git"));
        },
        // With what was new since then, also of the other topic.
        |its, _, copy| {
            its.cloned(&its.main(), Path::new(copy));
            its.commit("feat/x");
            its.commit("feat/y");
            assert!(now(copy, &["pull", "-q"]));
        },
        // Made in the clone, and taken over from there.
        |its, tree, copy| {
            its.cloned(tree, Path::new(copy));
            commits_now(copy);
            its.git(&format!("-C {tree} pull -q --ff-only {copy} HEAD"));
        },
    ];
    for (n, copies) in all.into_iter().enumerate() {
        for is_amended in [false, true] {
            let its = topic();
            its.has_notes("feat-x", &notes(LEAD));
            let (tree, scratchpad) = (its.tree("feat/x"), its.had(LEAD, &its.tree("feat/x"), 1));
            its.commit("feat/x");
            // The one of another topic too, which is gone by now.
            its.begins("w2", "feat/y");
            its.commit("feat/y");
            copies(&its, &tree, &scratchpad.join("copy").to_string_lossy());
            if is_amended {
                its.git(&format!("-C {tree} commit -q --amend --allow-empty -m again"));
                its.git(&format!("-C {} commit -q --amend --allow-empty -m again", its.tree("feat/y")));
            }
            for (branch, number) in [("feat/y", 6), ("feat/x", 7)] {
                its.merged(branch, number, json!({"headRefOid": its.head(branch)}));
            }
            its.passes("--remove w2").has("w2 feat-y: removed, local branch deleted");
            its.passes("--remove w1").has("w1 feat-x: removed, local branch deleted").has(FREED).lacks("stays");
            assert!(!scratchpad.exists(), "{n} {is_amended}");
        }
    }
}

/// Its address isn't there any more once the worktree is gone, nor can it be found by going through it.
#[test]
fn a_clone_by_a_path_through_the_worktree_is_one_of_the_project() {
    let (its, scratchpad) = finished();
    let (tree, copy) = (its.tree("feat/x"), scratchpad.join("copy").to_string_lossy().into_owned());
    fs::create_dir(Path::new(&tree).join("docs")).unwrap();
    its.cloned(&tree, Path::new(&copy));
    its.git(&format!("-C {copy} remote set-url origin {tree}/docs/.."));
    its.passes("--remove w1").has("w1 feat-x: removed").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

/// As in a project that began after the session did. Nothing in the copy says any more where it's from.
#[test]
fn what_began_as_the_project_is_not_made_up() {
    assert!(asks(|its, copy| {
        its.git("switch -q --orphan new");
        commits_now(&its.main());
        its.git(&format!("clone -q --single-branch --branch new {} {copy}-2", its.main()));
        its.git(&format!("-C {copy}-2 remote remove origin"));
        fs::remove_dir_all(format!("{copy}-2/.git/logs")).unwrap();
        commits_now(&format!("{copy}-2"));
    }));
}

/// Nobody can tell where that is, and it's no thing of a trial: it was there before the session.
#[test]
fn a_copy_of_a_repository_without_a_remote_is_not_made_up() {
    for (changes, is_gone) in [(true, false), (false, true)] {
        assert!(asks(|its, copy| {
            let other = other(its);
            copies(&other, &format!("{copy}-2"));
            if changes {
                commits_now(&format!("{copy}-2"));
            }
            if is_gone {
                fs::remove_dir_all(&other).unwrap();
            }
        }));
    }
    // A Mac sets back when the folder was made along with this, as if it had been copied there by rsync.
    assert!(asks(|its, copy| {
        copies(&other(its), &format!("{copy}-2"));
        commits_now(&format!("{copy}-2"));
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        fs::File::open(Path::new(copy).parent().unwrap()).unwrap().set_modified(long_ago).unwrap();
    }));
}

#[test]
fn nobody_is_asked_about_what_is_elsewhere_too() {
    // As it was cloned, with what git ignores, a file that is gone, and what was pushed.
    assert!(!asks(|_, _| ()));
    assert!(!asks(|_, copy| {
        fs::write(Path::new(copy).join(".git/info/exclude"), "target/\n").unwrap();
        fs::create_dir_all(Path::new(copy).join("target")).unwrap();
        writes(copy, "target/new");
    }));
    assert!(!asks(|its, copy| {
        commits(its, copy);
        its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/tried"));
    }));
    // Brought over as a file or as a commit, whatever it's called there.
    assert!(!asks(|its, copy| {
        let main = its.main();
        writes(&main, "fixed");
        its.git("add fixed");
        commits(its, &main);
        writes(copy, "new");
    }));
    assert!(!asks(|its, copy| {
        commits(its, copy);
        its.git(&format!("-C {copy} push -q {} HEAD:refs/heads/tried", its.main()));
        its.git(&format!("-C {copy} remote remove origin"));
    }));
    assert!(!asks(|its, copy| {
        writes(copy, "new");
        its.git(&format!("-C {copy} add new"));
        its.git(&format!("-C {copy} commit -q -m new"));
        its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/tried"));
        fs::remove_file(Path::new(copy).join("new")).unwrap();
    }));
    // It was fetched once, and git has cleaned up since then.
    assert!(!asks(|_, copy| {
        let gone = format!("{}\t\tbranch 'x' of https://example.com/other\n", "1".repeat(40));
        fs::write(Path::new(copy).join(".git/FETCH_HEAD"), gone).unwrap();
    }));
    // A repository that was made up for a trial, and what isn't one at all.
    assert!(!asks(|its, copy| {
        its.git(&format!("init -q {copy}-2"));
        commits_now(&format!("{copy}-2"));
        writes(&format!("{copy}-2"), "new");
        its.git(&format!("clone -q {copy}-2 {copy}-3"));
        commits_now(&format!("{copy}-3"));
        // Both can get something from each other.
        its.git(&format!("-C {copy}-2 remote add origin {copy}-3"));
    }));
    // The one that it began with is deleted by now, whatever way it's written.
    for address in ["{copy}-2", "../none/../copy-2"] {
        assert!(!asks(|its, copy| {
            its.git(&format!("init -q {copy}-2"));
            commits_now(&format!("{copy}-2"));
            its.git(&format!("clone -q {copy}-2 {copy}-3"));
            commits_now(&format!("{copy}-3"));
            its.git(&format!("-C {copy}-3 remote set-url origin {}", address.replace("{copy}", copy)));
            fs::remove_dir_all(format!("{copy}-2")).unwrap();
        }));
    }
    // The part of a clone that is a repository of its own, and whose folder is gone.
    assert!(!asks(|its, copy| {
        fs::remove_dir_all(has_lib(its, copy)).unwrap();
    }));
    // Pushed over the network, but not by the name that the clone began with.
    assert!(!asks(|its, copy| {
        commits(its, copy);
        its.git(&format!("-C {copy} remote add server https://example.com/app.git"));
        its.git(&format!("-C {copy} update-ref refs/remotes/server/main HEAD"));
    }));
    assert!(!asks(|_, copy| {
        fs::create_dir_all(format!("{copy}-2")).unwrap();
        fs::write(format!("{copy}-2/.git"), "gitdir: ../../nowhere\n").unwrap();
    }));
}

/// The lead has one, and the worker has a clone of it. They go by their numbers, so the lead's is once the first and once the second.
fn two(lead_is: u32, made: impl Fn(&Topic, &str, &str)) -> (Topic, PathBuf, PathBuf) {
    let (its, _) = finished();
    its.has_notes("feat-x-tests", &notes(WORKER));
    let tree = its.tree("feat/x");
    let (lead, worker) = (its.had(LEAD, &tree, lead_is), its.had(WORKER, &tree, 3 - lead_is));
    made(&its, &lead.join("origin").to_string_lossy(), &worker.join("copy").to_string_lossy());
    (its, lead, worker)
}

/// What is made up there is no less so once the other one is gone.
#[test]
fn what_was_made_up_in_one_folder_is_that_in_another_one_too() {
    for (lead_is, is_open) in [(1, false), (2, false), (1, true), (2, true)] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.git(&format!("init -q {origin}"));
            commits_now(origin);
            its.cloned(origin, Path::new(copy));
            commits_now(copy);
            // Each needs the other one, and still they go.
            if !is_open {
                its.git(&format!("-C {origin} remote add origin {copy}"));
            }
        });
        if is_open {
            its.open(&worker.join("copy"));
            let said = its.passes("--remove w1");
            said.has("w1 feat-x: removed").has(&format!("{} stays: a process uses it", worker.display()));
            said.has(&format!("{} stays: {} can have something from it, and stays", lead.display(), worker.display()));
            assert!(lead.join("origin/.git").exists());
            its.open(Path::new("/"));
        }
        its.passes(if is_open { "--remove-done" } else { "--remove w1" }).has(FREED).lacks("stays");
        assert!(!lead.exists() && !worker.exists());
        its.has_settled();
    }
}

/// It has none of its commits itself.
#[test]
fn a_clone_that_stays_keeps_what_it_lends_from() {
    for lead_is in [1, 2] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.cloned(&its.main(), Path::new(origin));
            its.git(&format!("clone -q --shared {origin} {copy}"));
            its.git(&format!("-C {copy} remote remove origin"));
            fs::remove_dir_all(Path::new(copy).join(".git/logs")).unwrap();
        });
        its.open(&worker.join("copy"));
        its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
        its.git(&format!("-C {} log -1", worker.join("copy").display()));
        assert!(lead.exists());
    }
}

/// Also if it's that of a session that Heel doesn't know, or if its folder for them is a link.
#[test]
fn nothing_goes_that_another_one_has_its_commits_in() {
    let (its, lead) = finished();
    let stranger = its.had(ANOTHER, &its.tree("feat/x"), 2);
    let from = its.cloned(&its.main(), &lead.join("from"));
    its.git(&format!("clone -q --shared {from} {}", stranger.join("copy").display()));
    let stays = format!("{} stays: {} can have something from it, and stays", lead.display(), stranger.display());
    its.passes("--remove w1").has("w1 feat-x: removed").has(&stays).lacks("0002/scratchpad stays: its session");
    its.git(&format!("-C {} log -1", stranger.join("copy").display()));
    fs::remove_dir_all(stranger.join("copy")).unwrap();
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!lead.exists() && stranger.exists());

    for lead_is in [1, 2] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.cloned(&its.main(), Path::new(origin));
            its.cloned(&its.main(), Path::new(copy));
            fs::remove_dir_all(format!("{copy}/.git/objects")).unwrap();
            symlink(format!("{origin}/.git/objects"), format!("{copy}/.git/objects")).unwrap();
        });
        its.open(&worker.join("copy"));
        its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
        its.git(&format!("-C {} log -1", worker.join("copy").display()));
        assert!(lead.exists());
    }
}

/// Nobody can ask that one where it has its files from.
#[test]
fn nothing_goes_that_one_with_odd_settings_can_need() {
    let (its, lead, worker) = two(1, |its, origin, copy| {
        its.cloned(&its.main(), Path::new(origin));
        its.cloned(&format!("--no-checkout {origin}"), Path::new(copy));
        its.git(&format!("-C {copy} config http.proxy x"));
    });
    its.open(&worker.join("copy"));
    its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
    assert!(lead.exists() && worker.exists());
    // Nothing is needed of one without a repository.
    assert!(!its.prints(LEAD).exists());

    // But for where it's told to have its files.
    let (its, lead, worker) = two(1, |its, origin, copy| {
        its.cloned(&its.main(), Path::new(copy));
        its.git(&format!("-C {copy} config http.proxy x"));
        its.git(&format!("-C {copy} config core.worktree {origin}"));
        fs::create_dir(origin).unwrap();
        writes(origin, "tried");
    });
    its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
    assert!(lead.exists());

    // And for where a newer git is told to keep its commits.
    let (its, lead, worker) = two(1, |its, origin, copy| {
        its.cloned(&its.main(), Path::new(copy));
        its.git(&format!("-C {copy} config extensions.objectStorage files://{origin}"));
    });
    its.open(&worker.join("copy"));
    its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
    assert!(lead.exists());
}

/// Where nobody can look there can be one that needs another one.
#[test]
fn nothing_goes_that_something_can_need_where_nobody_can_look() {
    for lead_is in [1, 2] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.cloned(&its.main(), Path::new(origin));
            let none = Path::new(copy).with_file_name("none");
            its.cloned(&format!("--shared {origin}"), &none.join("copy"));
            fs::set_permissions(&none, fs::Permissions::from_mode(0o000)).unwrap();
        });
        its.open(&worker.join("none"));
        its.passes("--remove w1").has(&format!("{} can have something from it, and stays", worker.display()));
        assert!(lead.exists());
        fs::set_permissions(worker.join("none"), fs::Permissions::from_mode(0o700)).unwrap();
    }
}

/// At first none of them may go: one for good, and the other one until its session has ended.
#[test]
fn what_one_needs_is_known_though_none_may_go_yet() {
    for lead_is in [1, 2] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.cloned(&its.main(), Path::new(origin));
            its.git(&format!("clone -q --shared {origin} {copy}"));
        });
        its.begins("w2", "feat/y");
        its.notes("feat/y", "feat-y", &notes(WORKER).to_string());
        its.is_open(700, LEAD);
        let (session, mut looks) = (its.folder().join(".claude/sessions/700.json"), 0);
        its.meanwhile(move |_| {
            looks += 1;
            if looks == 3 {
                fs::remove_file(&session).unwrap();
            }
        });
        let said = its.passes("--remove w1");
        said.has(&format!("{} stays: its conversation goes on in another worktree", worker.display()));
        said.has(&format!("{} stays: {} can have something from it, and stays", lead.display(), worker.display()));
        its.git(&format!("-C {} log -1", worker.join("copy").display()));
    }
}

/// What it says it has is in the folder that would go.
#[test]
fn nothing_goes_that_a_repository_elsewhere_has_its_commits_in() {
    for is_project in [false, true] {
        let (its, scratchpad) = finished();
        let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
        commits(&its, &copy);
        let mut other = its.folder().join("other.git");
        if is_project {
            other = Path::new(&its.main()).join(".git");
            fs::create_dir_all(other.join("objects/info")).unwrap();
            fs::write(other.join("objects/info/alternates"), format!("{copy}/.git/objects\n")).unwrap();
        } else {
            its.git(&format!("clone -q --bare --shared {copy} {}", other.display()));
            its.git(&format!("-C {copy} remote add other {}", other.display()));
        }
        let stays = format!("{} has something from {copy}/.git/objects", other.canonicalize().unwrap().display());
        its.passes("--remove w1").has("w1 feat-x: removed").has(&stays);
        assert!(scratchpad.exists());
    }
}

/// Something is written into the clone as it's about to go. By then the other one has to be there still.
#[test]
fn the_one_that_needs_another_one_goes_first() {
    for lead_is in [1, 2] {
        let (its, lead, worker) = two(lead_is, |its, origin, copy| {
            its.cloned(&its.main(), Path::new(origin));
            its.git(&format!("clone -q --shared {origin} {copy}"));
        });
        for talk in [LEAD, WORKER] {
            fs::remove_dir_all(its.prints(talk)).unwrap();
        }
        let (new, from) = (worker.join("new"), lead.clone());
        before_it_deletes(&its, move || {
            assert!(from.exists());
            fs::write(&new, "new").unwrap();
        });
        its.passes("--remove w1").has(FREED).lacks("stays");
        assert!(!lead.exists() && !worker.exists());
    }
}

// --- What comes meanwhile ---

/// Right before the next one of them goes. The first look at what is in use is before all of them.
fn before_it_deletes(its: &Topic, mut does: impl FnMut() + 'static) {
    let mut looks = 0;
    its.fails_when(move |call| {
        looks += usize::from(call.starts_with("lsof"));
        if looks == 2 && call.starts_with("lsof") {
            // Its new name is known by then.
            assert!(fs::read_to_string(crate::state().join("temp-folders.json")).unwrap().contains(".heel-deletes-"));
            does();
        }
        false
    });
}

#[test]
fn what_is_written_after_the_look_at_it_is_looked_at_too() {
    // That counts, or it doesn't. And a file can be as long as it was.
    for (file, goes) in [("copy/new", false), ("new", true), ("copy/old", false)] {
        let (its, scratchpad) = finished();
        fs::remove_dir_all(its.prints(LEAD)).unwrap();
        let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
        fs::write(Path::new(&copy).join("old"), "old").unwrap();
        its.git(&format!("-C {copy} add old"));
        commits(&its, &copy);
        its.git(&format!("-C {copy} push -q origin HEAD:refs/heads/old"));
        let new = scratchpad.join(file);
        before_it_deletes(&its, move || fs::write(&new, "new").unwrap());
        let said = its.passes("--remove w1");
        if goes {
            said.has(FREED).lacks("stays");
        } else {
            said.has("stays: this is only in a temporary folder").has(if file == "copy/new" { ": ?? new" } else { ":  M old" });
            said.lacks("freed");
        }
        assert_eq!(scratchpad.exists(), !goes);
    }
    // A later round doesn't wait for it.
    let (its, scratchpad) = finished();
    fs::remove_dir_all(its.prints(LEAD)).unwrap();
    its.open(&scratchpad);
    its.passes("--remove w1").has("stays: a process uses it");
    its.open(Path::new("/"));
    let new = scratchpad.join("new");
    before_it_deletes(&its, move || fs::write(&new, "new").unwrap());
    its.passes("--remove-done").has("stays: something was written there just now").lacks("freed");
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
}

/// What is left then can't be judged any more. But it was, and it has a name of its own: where it was there can be something new.
#[test]
fn what_is_left_of_one_that_was_cut_off_goes_too() {
    let (its, scratchpad) = finished();
    let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
    commits(&its, &copy);
    its.open(&scratchpad);
    let state = its.fails("--check w1", 1).state();
    its.passes(&format!("--drop w1 {state}")).has("stays: a process uses it");
    let (aside, mine) = (format!("{}.heel-deletes-1", scratchpad.display()), its.folder().join("mine"));
    fs::create_dir_all(Path::new(&aside).join("copy/.git/objects")).unwrap();
    fs::create_dir(&mine).unwrap();
    let mut all: Value = serde_json::from_str(&its.waits_for()).unwrap();
    all[0]["going"] = json!([aside, mine, format!("{aside}2")]);
    fs::write(crate::state().join("temp-folders.json"), all.to_string()).unwrap();

    its.open(Path::new(&aside));
    its.passes("--remove-done").has(&format!("{aside} stays: a process uses it")).has(SOME);
    assert!(Path::new(&aside).exists() && !scratchpad.exists());
    its.open(Path::new("/"));
    // Its session goes on there.
    fs::create_dir(&scratchpad).unwrap();
    commits_now(&its.cloned(&its.main(), &scratchpad.join("copy")));
    its.passes("--remove-done").has(SOME).has(&format!("{} stays: this is only in", scratchpad.display())).lacks(&aside);
    assert!(!Path::new(&aside).exists() && scratchpad.exists() && mine.exists());
}

/// Another sweep began with one of them meanwhile, and was cut off. This one finds nothing in the old place any more.
#[test]
fn one_that_another_sweep_began_with_is_not_forgotten() {
    let (its, scratchpad) = finished();
    fs::remove_dir_all(its.prints(LEAD)).unwrap();
    let (from, aside) = (scratchpad.clone(), PathBuf::from(format!("{}.heel-deletes-1", scratchpad.display())));
    let to = aside.clone();
    before_it_deletes(&its, move || {
        let file = crate::state().join("temp-folders.json");
        let mut all: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        all[0]["going"] = json!([to]);
        fs::write(file, all.to_string()).unwrap();
        fs::rename(&from, &to).unwrap();
    });
    its.passes("--remove w1").has("w1 feat-x: removed").lacks("freed");
    assert!(aside.exists());
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!aside.exists());
    its.has_settled();
}

/// Two that were made up have something from each other, and only one of them is gone yet.
#[test]
fn what_was_made_up_is_that_too_if_its_source_went_before() {
    let (its, lead, worker) = two(1, |its, origin, copy| {
        for (one, other) in [(origin, copy), (copy, origin)] {
            its.git(&format!("init -q {one}"));
            commits_now(one);
            its.git(&format!("-C {one} remote add origin {other}"));
        }
    });
    its.open(&worker);
    its.passes("--remove w1").has("stays: a process uses it");
    fs::remove_dir_all(&lead).unwrap();
    its.open(Path::new("/"));
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!worker.exists());
}

/// The same with one that couldn't be deleted. Only a Mac has such a file for everybody.
#[test]
fn one_that_cannot_be_deleted_is_named_until_it_can() {
    let (its, scratchpad) = finished();
    let parent = scratchpad.parent().unwrap().to_owned();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).unwrap();
    its.passes("--remove w1").has(&format!("{} stays: it can't be deleted", scratchpad.display()));
    assert!(scratchpad.join("notes.md").exists());
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).unwrap();
    if cfg!(target_os = "macos") {
        let marks = |how: &str, file: PathBuf| assert!(Command::new("chflags").arg(how).arg(file).status().unwrap().success());
        marks("uchg", scratchpad.join("notes.md"));
        let said = its.passes("--remove-done");
        let left = fs::read_dir(&parent).unwrap().next().unwrap().unwrap().path();
        marks("nouchg", left.join("notes.md"));
        said.has(&format!("{} stays: it can't be deleted", left.display()));
        assert!(
            left.starts_with(format!("{}.heel-deletes-", scratchpad.display()).rsplit_once('/').unwrap().0) && left != scratchpad
        );
    }
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
    its.has_settled();
}

/// Somebody can go on with that conversation by themselves, while the folder of another one still has to wait.
#[test]
fn one_that_is_there_again_is_looked_at_again() {
    let (its, lead, worker) = two(1, |_, _, _| ());
    its.open(&worker);
    its.passes("--remove w1").has(SOME).has(&format!("{} stays: a process uses it", worker.display()));
    assert!(!lead.exists());
    fs::create_dir(&lead).unwrap();
    commits_now(&its.cloned(&its.main(), &lead.join("copy")));
    its.open(Path::new("/"));
    its.passes("--remove-done").has(SOME).has(&format!("{} stays: this is only in a temporary folder", lead.display()));
    assert!(lead.exists() && !worker.exists());
}

/// The hourly one and somebody's own can be there at once.
#[test]
fn nothing_is_said_of_one_that_another_sweep_has_deleted() {
    let (its, scratchpad) = finished();
    let gone = scratchpad.clone();
    before_it_deletes(&its, move || fs::remove_dir_all(&gone).unwrap());
    its.passes("--remove w1").has("w1 feat-x: removed").lacks("stays");
    its.has_settled();
}

// --- And clones ---

/// As a build gets them: whole, or only at a tag. Or without any name for it, as what checks a pull request does.
#[test]
fn nobody_is_asked_about_clones_of_other_projects() {
    let clones = ["", "--single-branch ", "--branch v1 ", "--depth 1 --branch v1 "];
    let fetches = ["v1", "v2", "HEAD", "refs/tags/v1:refs/heads/mine"];
    let all_of_them = |its: &Topic, at: &Path, is_afar: bool, changes: bool| {
        let (other, mut all) = (other(its), vec![]);
        for how in clones {
            all.push(format!("{}-{}", at.display(), all.len()));
            its.git(&format!("clone -q {how}file://{other} {}", all.last().unwrap()));
        }
        its.git(&format!("-C {} switch -q --detach v1", all[0]));
        for what in fetches {
            let copy = format!("{}-{}", at.display(), all.len());
            its.git(&format!("init -q {copy}"));
            its.git(&format!("-C {copy} remote add origin file://{other}"));
            its.git(&format!("-C {copy} fetch -q --no-tags --depth 1 origin {what}"));
            its.git(&format!("-C {copy} checkout -q --detach FETCH_HEAD"));
            // Where it has a name, it can be another one that was fetched last.
            if what.ends_with("mine") {
                its.git(&format!("-C {copy} switch -q mine"));
                its.git(&format!("-C {copy} fetch -q --no-tags origin HEAD"));
            }
            all.push(copy);
        }
        // Into another worktree.
        let (from, copy) = (format!("{}-from", at.display()), format!("{}-{}", at.display(), all.len()));
        its.git(&format!("clone -q --no-tags --single-branch file://{other} {from}"));
        its.git(&format!("-C {from} worktree add -q --detach {copy}"));
        its.git(&format!("-C {copy} fetch -q --no-tags origin v1"));
        its.git(&format!("-C {copy} checkout -q --detach FETCH_HEAD"));
        if is_afar {
            is_from_afar(&other, &from);
            fs::rename(format!("{other}-gone"), &other).unwrap();
        }
        all.push(copy);
        all.iter().filter(|_| changes).for_each(|copy| commits(its, copy));
        all.iter().filter(|_| is_afar).for_each(|copy| is_from_afar(&other, copy));
        all
    };
    for is_afar in [false, true] {
        assert!(!asks(|its, copy| drop(all_of_them(its, Path::new(copy), is_afar, false))), "{is_afar}");
        let (its, scratchpad) = finished();
        let all = all_of_them(&its, &scratchpad.join("copy"), is_afar, true);
        let said = its.fails("--check w1", 1);
        said.has(&format!("sessions, {}:\n", all.len()));
        let is_named = |copy: &&String| said.lines().any(|line| line.contains(*copy) && line.ends_with(" tried"));
        assert_eq!(all.iter().filter(is_named).count(), all.len() - 1, "{is_afar}");
        // That one is named by the clone that it's a worktree of.
        said.has("copy-from: ");
    }
}

/// As a build gets its packages: all of one without any files, and from there the files of each version.
#[test]
fn a_bare_clone_counts_once_something_has_come_into_it() {
    type Does = fn(&Topic, &str);
    let all: [(Does, bool); 5] = [
        (|_, _| (), false),
        // As git does where somebody adds to a clone of it what it has already.
        (
            |_, all| {
                for one in fs::read_dir(format!("{all}/objects/pack")).unwrap().map(|one| one.unwrap().path()) {
                    if one.extension().is_some_and(|kind| kind == "pack") {
                        fs::File::open(one).unwrap().set_modified(std::time::SystemTime::now()).unwrap();
                    }
                }
            },
            false,
        ),
        (|its, all| commits(its, &format!("{all}-v1")), true),
        // From a clone that is gone by now.
        (|its, all| comes(its, all), true),
        (
            |its, all| {
                comes(its, all);
                its.git(&format!("-C {all} pack-refs --all"));
            },
            true,
        ),
    ];
    // Packed anew it's as it was, but for when.
    let all: Vec<(Does, bool)> = all
        .into_iter()
        .chain([
            (
                (|its, all| {
                    comes(its, all);
                    its.git(&format!("-C {all} pack-refs --all"));
                    its.git(&format!("-C {all} symbolic-ref HEAD refs/heads/tried"));
                }) as Does,
                true,
            ),
            (
                |its, all| {
                    comes(its, all);
                    its.git(&format!("-C {all} gc -q"));
                    its.git(&format!("-C {all} symbolic-ref HEAD refs/heads/tried"));
                },
                true,
            ),
        ])
        .collect();
    fn comes(its: &Topic, all: &str) {
        commits(its, &format!("{all}-v1"));
        its.git(&format!("-C {all}-v1 push -q {all} HEAD:refs/heads/tried"));
        fs::remove_dir_all(format!("{all}-v1")).unwrap();
    }
    for how in ["--mirror", "--bare"] {
        for (n, (does, is_lost)) in all.iter().enumerate() {
            let asks = asks(|its, copy| {
                let (other, all) = (other(its), format!("{copy}-all"));
                its.git(&format!("clone -q {how} file://{other} {all}"));
                is_from_afar(&other, &all);
                its.git(&format!("clone -q --shared --no-checkout {all} {all}-v1"));
                its.git(&format!("-C {all}-v1 checkout -q --detach v1"));
                does(its, &all);
            });
            assert_eq!(asks, *is_lost, "{how} {n}");
        }
    }
}

/// As SwiftPM does.
fn builds(its: &Topic, tree: &str) {
    let (other, all, one) = (other(its), format!("{tree}/.build/repositories/lib"), format!("{tree}/.build/checkouts/lib"));
    its.git(&format!("clone -q --mirror file://{other} {all}"));
    is_from_afar(&other, &all);
    its.git(&format!("clone -q --shared --no-checkout {all} {one}"));
    its.git(&format!("-C {one} checkout -q --detach v1"));
    writes(&one, "built");
}

fn ignores(git: &str) {
    fs::create_dir_all(format!("{git}/info")).unwrap();
    fs::write(format!("{git}/info/exclude"), ".build/\n").unwrap();
}

/// What its settings are like is told first. Else it would count as a package like any other, whose commits went with the worktree.
#[test]
fn a_package_with_odd_settings_stays() {
    let (its, scratchpad) = finished();
    let (tree, copy) = (its.tree("feat/x"), scratchpad.join("copy"));
    ignores(&format!("{}/.git", its.main()));
    builds(&its, &tree);
    copies(&tree, &copy.to_string_lossy());
    its.git(&format!("-C {}/.build/checkouts/lib config gpg.program x", copy.display()));
    its.passes("--remove w1").has("its settings: gpg.program isn't known here");
    // A later round has said it already.
    its.passes("--remove-done").is("");
    assert!(!Path::new(&tree).exists() && copy.exists());
}

/// They are in a folder that git ignores, as in the topic's own worktree, whose packages nobody asks about either. In a copy of that nothing
/// says any more that they came over the network, and once it's gone they can't be read.
#[test]
fn nobody_is_asked_about_the_packages_of_a_build() {
    type Does = fn(&Topic, &str);
    let all: [(Does, bool); 11] = [
        (
            |its, copy| {
                let tree = its.tree("feat/x");
                ignores(&format!("{}/.git", its.main()));
                builds(its, &tree);
                copies(&tree, &format!("{copy}-2"));
            },
            false,
        ),
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                builds(its, copy);
                copies(copy, &format!("{copy}-2"));
            },
            false,
        ),
        // It isn't ignored there.
        (|its, copy| builds(its, copy), true),
        (
            |its, copy| {
                let (other, one) = (other(its), format!("{copy}/lib"));
                its.git(&format!("clone -q file://{other} {one}"));
                is_from_afar(&other, &one);
                commits(its, &one);
            },
            true,
        ),
        // Nor is a part of the clone itself, though it's in a folder of git's that has such a name.
        (
            |its, copy| {
                fs::write(format!("{copy}/.git/info/exclude"), "modules/\n").unwrap();
                commits(its, &has_lib(its, copy));
            },
            true,
        ),
        // Or somebody has committed something in it.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                builds(its, copy);
                commits(its, &format!("{copy}/.build/checkouts/lib"));
            },
            true,
        ),
        // Or there is a stash, whatever it's called.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                builds(its, copy);
                let lib = format!("{copy}/.build/checkouts/lib");
                writes(&lib, "new");
                its.git(&format!("-C {lib} add new"));
                let stash = its.git(&format!("-C {lib} stash create"));
                its.git(&format!("-C {lib} stash store -m mine {stash}"));
            },
            true,
        ),
        // Or it has lost its log, which would say that.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                builds(its, copy);
                let lib = format!("{copy}/.build/checkouts/lib");
                commits(its, &lib);
                its.git(&format!("-C {lib} reflog expire --expire=now --all"));
            },
            true,
        ),
        // Or it has files elsewhere.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                builds(its, copy);
                its.git(&format!("-C {copy}/.build/checkouts/lib worktree add -q --detach {copy}-2"));
                commits(its, &format!("{copy}-2"));
            },
            true,
        ),
        // Or nobody can tell whether it's a clone of the project: that one doesn't have its last commit yet.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                let (from, one) = (its.cloned(&its.main(), &its.folder().join("other")), format!("{copy}/.build/app"));
                commits(its, &from);
                its.git(&format!("clone -q --depth 1 file://{from} {one}"));
                is_from_afar(&from, &one);
                commits(its, &one);
            },
            true,
        ),
        // Or it's a clone of the project.
        (
            |its, copy| {
                ignores(&format!("{copy}/.git"));
                commits(its, &its.cloned(&its.main(), &Path::new(copy).join(".build/copy")));
            },
            true,
        ),
    ];
    for (n, (does, is_lost)) in all.into_iter().enumerate() {
        assert_eq!(asks(does), is_lost, "{n}");
    }
}

/// As something to test with.
#[test]
fn a_repository_can_be_files_of_a_clone() {
    for changes in [false, true] {
        let asks = asks(|its, copy| {
            let other = other(its);
            its.git(&format!("clone -q --bare {other} fixtures/app.git"));
            its.git("-C fixtures/app.git branch tried v1");
            its.git("-C fixtures/app.git remote remove origin");
            // Made where it's from.
            let log = format!(
                "{0} {0} Test <test@example.com> 1 +0000\tcommit: tried\n",
                its.git("-C fixtures/app.git rev-parse v1^{commit}")
            );
            fs::create_dir_all(Path::new(&its.main()).join("fixtures/app.git/logs")).unwrap();
            fs::write(Path::new(&its.main()).join("fixtures/app.git/logs/HEAD"), log).unwrap();
            // With an index, though it has no files. That one also has the project's commits.
            its.git("clone -q --bare . fixtures/own.git");
            its.git("-C fixtures/own.git branch tried");
            fs::copy(Path::new(&its.main()).join(".git/index"), Path::new(&its.main()).join("fixtures/own.git/index")).unwrap();
            // One more that came without its "refs", as git has no empty folders.
            its.git("clone -q --bare fixtures/app.git fixtures/packed.git");
            fs::remove_dir_all(Path::new(&its.main()).join("fixtures/packed.git/refs")).unwrap();
            its.git("add fixtures");
            commits(its, &its.main());
            its.git(&format!("-C {copy} pull -q"));
            assert!(Path::new(copy).join("fixtures/app.git/refs/heads/tried").exists());
            if changes {
                its.git(&format!("-C {copy}/fixtures/app.git fetch -q {} HEAD:refs/heads/more", its.main()));
            }
        });
        assert_eq!(asks, changes);
    }
}

/// It has each branch as it was then, and nobody has to look for these commits where the worktree was.
#[test]
fn a_clone_of_the_worktree_goes_with_it() {
    let (its, scratchpad) = finished();
    its.begins("w2", "feat/y");
    its.commit("feat/y");
    its.cloned(&its.tree("feat/x"), &scratchpad.join("copy"));
    its.git(&format!("-C {} commit -q --amend --allow-empty -m again", its.tree("feat/y")));
    its.passes("--remove w1").has("w1 feat-x: removed").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

#[test]
fn each_stash_is_named_once() {
    let (its, scratchpad) = finished();
    let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
    for n in [1, 2] {
        fs::write(Path::new(&copy).join("new"), n.to_string()).unwrap();
        its.git(&format!("-C {copy} stash push -q -u -m try-{n}"));
    }
    let said = its.fails("--check w1", 1);
    said.has("sessions, 2:\n").has(" On main: try-1\n").has(" On main: try-2\n").lacks("index on");
}

/// After the last look at it, as its panes close. What the user agreed to may go, and nothing else.
#[test]
fn what_comes_there_at_the_last_moment_stays() {
    for agreed in [false, true] {
        let (its, scratchpad) = finished();
        let copy = its.cloned(&its.main(), &scratchpad.join("copy"));
        let new = Path::new(&copy).join("new");
        let mut words = "--remove w1".to_owned();
        if agreed {
            fs::write(&new, "old").unwrap();
            words = format!("--drop w1 {}", its.fails("--check w1", 1).state());
        }
        let file = new.clone();
        its.fails_when(move |call| {
            if call.contains("worktree remove") {
                fs::write(&file, "newer").unwrap();
            }
            false
        });
        let stays = format!("{} stays: this is only in a temporary folder of its sessions: {copy}: ?? new", scratchpad.display());
        its.passes(&words).has("w1 feat-x: removed").has(&stays).has(SOME);
        assert_eq!(fs::read_to_string(&new).unwrap(), "newer");
        // The user looks at it, and is done with it.
        its.fails_when(|_| false);
        fs::remove_file(&new).unwrap();
        its.passes("--remove-done").has(FREED).lacks("stays");
        assert!(!scratchpad.exists());
        its.has_settled();
    }
}

/// Each question to git gets no answer once.
#[test]
fn whatever_fails_what_is_only_there_stays() {
    whatever_fails(|its, copy| {
        its.cloned(&its.main(), Path::new(copy));
        commits(its, copy);
    });
    whatever_fails(|its, copy| {
        copies(&its.tree("feat/x"), copy);
        writes(copy, "new");
    });
    fn has_files_elsewhere(its: &Topic, copy: &str) {
        let files = format!("{copy}-files");
        its.cloned(&its.main(), Path::new(copy));
        its.git(&format!("-C {copy} config core.worktree {files}"));
        fs::create_dir(&files).unwrap();
        writes(&files, "new");
    }
    whatever_fails(has_files_elsewhere);
    // That one each time.
    let (its, scratchpad) = finished();
    has_files_elsewhere(&its, &scratchpad.join("copy").to_string_lossy());
    its.fails_when(|call| call.contains("core.worktree"));
    its.passes("--remove w1").has("w1 feat-x: removed").has(&format!("{} stays", scratchpad.display()));
    assert!(scratchpad.join("copy-files/new").exists());
}

fn whatever_fails(does: impl Fn(&Topic, &str)) {
    let mut nth = 0;
    loop {
        nth += 1;
        let (its, scratchpad) = finished();
        let copy = scratchpad.join("copy").to_string_lossy().into_owned();
        does(&its, &copy);
        let failed = Rc::new(Cell::new(false));
        let (mut at, fails) = (0, failed.clone());
        its.fails_when(move |call| {
            at += usize::from(call.contains("--git-dir"));
            let now = at == nth && !fails.get();
            fails.set(fails.get() || now);
            now
        });
        its.runs("--remove w1");
        assert!(Path::new(&copy).join(".git").exists(), "the {nth}.");
        if !failed.get() {
            break;
        }
    }
    assert!(nth > 3, "{nth}");
}

/// Something is committed in one of the packages in a copy of the worktree, right before that goes. After that no list of its commits can be
/// read any more, and only its log says it.
#[test]
fn whatever_fails_a_commit_in_a_package_stays() {
    for nth in 1.. {
        let (its, scratchpad) = finished();
        let (tree, copy) = (its.tree("feat/x"), scratchpad.join("copy").to_string_lossy().into_owned());
        ignores(&format!("{}/.git", its.main()));
        builds(&its, &tree);
        copies(&tree, &copy);
        let (lib, failed) = (format!("{copy}/.build/checkouts/lib"), Rc::new(Cell::new(false)));
        let (at, fails, mut is_gone, mut n) = (lib.clone(), failed.clone(), false, 0);
        its.fails_when(move |call| {
            if call.contains("worktree remove") && !is_gone {
                commits_now(&at);
                is_gone = true;
            }
            n += usize::from(is_gone && call.contains("--git-dir") && call.contains("lib"));
            let now = n == nth && !fails.get();
            fails.set(fails.get() || now);
            now
        });
        its.runs("--remove w1").has("w1 feat-x: removed");
        assert!(Path::new(&lib).join(".git").exists(), "the {nth}.");
        if !failed.get() {
            assert!(nth > 3, "{nth}");
            break;
        }
    }
}

// --- What leads elsewhere ---

#[test]
fn a_link_is_never_followed() {
    let (its, scratchpad) = finished();
    let mine = its.folder().join("mine");
    fs::create_dir_all(mine.join("folder")).unwrap();
    fs::write(mine.join("folder/file"), "mine").unwrap();
    symlink(mine.join("folder"), scratchpad.join("folder")).unwrap();
    symlink(mine.join("folder/file"), scratchpad.join("file")).unwrap();
    symlink(&scratchpad, scratchpad.join("round")).unwrap();
    fs::hard_link(mine.join("folder/file"), scratchpad.join("same")).unwrap();
    its.passes("--remove w1").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
    assert_eq!(fs::read_to_string(mine.join("folder/file")).unwrap(), "mine");

    // Where the folder itself should be there is a link, whoever made it.
    let (its, scratchpad) = finished();
    fs::remove_dir_all(&scratchpad).unwrap();
    fs::create_dir_all(its.folder().join("mine")).unwrap();
    fs::write(its.folder().join("mine/file"), "mine").unwrap();
    symlink(its.folder().join("mine"), &scratchpad).unwrap();
    its.passes("--remove w1").has("w1 feat-x: removed");
    assert!(its.folder().join("mine/file").exists() && scratchpad.is_symlink());
}

/// The one of a repository elsewhere, and a repository there with one elsewhere.
#[test]
fn a_worktree_that_leads_out_keeps_the_folder() {
    let (its, scratchpad) = finished();
    let (tree, main) = (scratchpad.join("tree").to_string_lossy().into_owned(), its.main());
    its.git(&format!("worktree add -q --detach {tree}"));
    let said = its.passes("--remove w1");
    said.has("w1 feat-x: removed").has(&format!("{} stays: {tree} is a worktree of ", scratchpad.display()));
    assert!(Path::new(&tree).join(".git").exists());
    its.git(&format!("worktree remove {tree}"));
    its.passes("--remove-done").has(FREED);

    let (its, scratchpad) = finished();
    let copy = its.cloned(&main.replace(&main, &its.main()), &scratchpad.join("copy"));
    let tree = its.folder().join("tree").to_string_lossy().into_owned();
    its.git(&format!("-C {copy} worktree add -q --detach {tree}"));
    its.passes("--remove w1").has("w1 feat-x: removed").has(" is a worktree of ");
    assert!(Path::new(&copy).join(".git").exists());
}

/// As a build or a test leaves them.
#[test]
fn folders_that_nobody_may_write_to_go_too() {
    let (its, scratchpad) = finished();
    for (name, mode) in [("read", 0o555), ("none", 0o000)] {
        fs::create_dir_all(scratchpad.join(name).join("a")).unwrap();
        fs::write(scratchpad.join(name).join("a/file"), "").unwrap();
        for folder in [scratchpad.join(name).join("a"), scratchpad.join(name)] {
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    }
    its.passes("--remove w1").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

// --- Whose it is ---

/// The user has opened one there themselves, or it's from before Heel wrote down each conversation.
#[test]
fn one_that_heel_does_not_know_stays_and_is_named() {
    let (its, _) = finished();
    let scratchpad = its.had(ANOTHER, &its.tree("feat/x"), 2);
    its.had(BEFORE, &its.main(), 3);
    let why = "stays: a session had it that began there, and no agent of Heel's is known to have had that one";
    let said = its.passes("--remove w1");
    said.has(&format!("w1 feat-x: {} {why}", scratchpad.display())).has(FREED).lacks("0003/scratchpad");
    assert!(scratchpad.exists() && its.prints(ANOTHER).exists());
    its.has_settled();
    its.passes("--remove-done").is("");

    // It went on from the one of Heel's, and has the same folder.
    let (its, scratchpad) = finished();
    its.had(ANOTHER, &its.tree("feat/x"), 1);
    let said = its.passes("--remove w1");
    said.has(&format!("{} stays: a session that isn't Heel's had it too", scratchpad.display())).has(SOME);
    said.lacks(&format!("{} {why}", scratchpad.display()));
    assert!(scratchpad.join("notes.md").exists() && !its.prints(LEAD).exists());
}

/// Its worktree is in the same place as the one of a topic that is gone, whose session still runs.
#[test]
fn a_topic_can_have_the_name_of_one_whose_folders_wait() {
    let (its, before) = finished();
    its.is_open(700, LEAD);
    its.passes("--remove w1").has("stays: its session still runs");
    its.begins("w2", "feat/x");
    its.has_notes("feat-x", &notes(WORKER));
    its.commit("feat/x");
    its.lands("feat/x");
    let scratchpad = its.had(WORKER, &its.tree("feat/x"), 2);
    its.passes("--remove w2").has("w2 feat-x: removed").has(FREED).lacks("no agent of Heel's");
    assert!(before.exists() && !scratchpad.exists());
    its.state().processes.clear();
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!before.exists());
    its.has_settled();
}

/// Claude Code deletes old conversations. And a line can be broken, as after a power cut.
#[test]
fn a_folder_that_no_conversation_names_any_more_is_named() {
    let (its, scratchpad) = finished();
    its.is_open(700, LEAD);
    its.passes("--remove w1").has("stays: its session still runs");
    its.state().processes.clear();
    fs::remove_file(its.record(LEAD)).unwrap();
    let why = "stays: nothing says any more which session it belongs to, as its conversation is gone";
    its.passes("--remove-done").has(&format!("{} {why}", scratchpad.display())).has(SOME);
    assert!(scratchpad.exists() && !its.prints(LEAD).exists());
    its.passes("--remove-done").is("");
    fs::remove_dir_all(&scratchpad).unwrap();
    its.passes("--remove-done").is("");
    its.has_settled();

    let (its, scratchpad) = finished();
    let record = fs::read_to_string(its.record(LEAD)).unwrap();
    fs::write(its.record(LEAD), record.trim_end().trim_end_matches('}')).unwrap();
    let said = its.passes("--remove w1");
    said.has(&format!("w1 feat-x: {LEAD} can have a temporary folder, which stays: the line of this conversation that names it"));
    assert!(scratchpad.exists());
}

/// It ended a moment after its worktree was gone, and its hook made the folder for its file anew.
#[test]
fn what_a_hook_writes_later_keeps_nothing() {
    let (its, scratchpad) = finished();
    its.is_open(700, LEAD);
    its.passes("--remove w1").has("stays: its session still runs");
    its.state().processes.clear();
    let late = Path::new(&its.main()).join(".git/worktrees/feat-x/turns/feat-x.json");
    fs::create_dir_all(late.parent().unwrap()).unwrap();
    fs::write(&late, notes(LEAD).to_string()).unwrap();
    its.passes("--remove-done").has(FREED).lacks("stays");
    assert!(!scratchpad.exists());
}

/// Somebody went on with a conversation in another topic, or brought one along from elsewhere.
#[test]
fn a_conversation_that_is_another_topics_too_keeps_its_folders() {
    let (its, scratchpad) = finished();
    its.begins("w2", "feat/y");
    its.commit("feat/y");
    its.notes("feat/y", "feat-y", &notes(LEAD).to_string());
    its.passes("--remove w1").has("w1 feat-x: removed").has("stays: its conversation goes on in another worktree");
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
    // That one doesn't take them with it, as it began elsewhere.
    its.git(&format!("-C {} push -q origin HEAD:main", its.tree("feat/y")));
    let said = its.passes("--remove w2");
    said.has("w2 feat-y: removed").has(FREED);
    said.has(&format!("w2 feat-y: {} doesn't go with it: its session began elsewhere", scratchpad.display()));

    // Two of them had the same one, and only one goes on.
    let (its, scratchpad) = finished();
    its.has_notes("feat-x", &with(notes(LEAD), "sessions_before", json!([BEFORE])));
    its.had(BEFORE, &its.tree("feat/x"), 1);
    its.begins("w2", "feat/y");
    its.notes("feat/y", "feat-y", &notes(BEFORE).to_string());
    its.passes("--remove w1").has("w1 feat-x: removed").has(&format!("{} stays: its conversation goes on", scratchpad.display()));
    assert!(scratchpad.join("notes.md").exists() && !its.prints(LEAD).exists() && its.prints(BEFORE).exists());

    let its = merged();
    its.has_notes("feat-x", &notes(LEAD));
    let scratchpad = its.had(LEAD, &its.main(), 1);
    let said = its.passes("--remove w1");
    said.has(&format!("w1 feat-x: {} doesn't go with it: its session began elsewhere", scratchpad.display())).lacks("freed");
    assert!(scratchpad.exists() && its.prints(LEAD).exists());
    its.has_settled();
}

// --- What is written down meanwhile ---

/// This program can be ended at any moment, and other projects have theirs in the same file.
#[test]
fn a_later_round_does_the_rest() {
    let (its, scratchpad) = finished();
    its.is_open(700, LEAD);
    its.passes("--remove w1").has("stays");
    let change = |change: &dyn Fn(&mut Value)| {
        let mut all: Value = serde_json::from_str(&its.waits_for()).unwrap();
        change(&mut all);
        fs::write(crate::state().join("temp-folders.json"), all.to_string()).unwrap();
    };
    its.state().processes.clear();
    // It was ended right after the worktree went.
    change(&|all| {
        all[0]["gone"] = Value::Null;
        all[0]["said"] = json!([]);
        let other = json!({"id": "w9", "repo": "/other/.git", "trees": ["/other-x", "/other-x"], "talks": [LEAD], "gone": 1});
        all.as_array_mut().unwrap().push(other);
    });
    its.passes("--remove-done").has(FREED);
    assert!(!scratchpad.exists());
    change(&|all| {
        assert_eq!((all.as_array().unwrap().len(), &all[0]["id"]), (1, &json!("w9")));
    });
}

/// As after a power cut. It's put aside, or no topic could go any more.
#[test]
fn a_broken_list_keeps_no_topic() {
    let breaks = |with: &str| {
        let file = crate::state().join("temp-folders.json");
        fs::create_dir_all(crate::state()).unwrap();
        fs::write(&file, with).unwrap();
        file.with_extension("json.broken")
    };
    for broken in ["", "{}"] {
        let (its, scratchpad) = finished();
        let aside = breaks(broken);
        let said = its.passes("--remove w1");
        said.has("w1 feat-x: removed").has(FREED);
        said.has("temp-folders.json.broken now, and the temporary folders that only it knew of stay");
        assert!(!scratchpad.exists());
        assert_eq!(fs::read_to_string(aside).unwrap(), broken);
        its.has_settled();
    }
    let (its, _) = finished();
    its.is_now("w1", "working");
    breaks("");
    its.fails("--remove-done", 1).has("temp-folders.json.broken now");
    its.passes("--remove-done").is("");
}

/// There is room once the worktree is gone, and the topic has to go for that.
#[test]
fn a_full_disk_keeps_no_topic() {
    let (its, scratchpad) = finished();
    let state = crate::state();
    fs::create_dir_all(&state).unwrap();
    let may = |mode| fs::set_permissions(&state, fs::Permissions::from_mode(mode)).unwrap();
    may(0o555);
    let (at, tree) = (state.clone(), its.tree("feat/x"));
    its.after_each_call(move |_| {
        if !Path::new(&tree).exists() {
            fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        }
    });
    let said = its.runs("--remove w1");
    may(0o755);
    said.has("w1 feat-x: removed").has(FREED);
    assert!(!scratchpad.exists());
}
