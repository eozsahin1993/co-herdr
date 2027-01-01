//! The temporary folders of a topic's sessions, with the real git, in a made-up folder for temporary files. What isn't surely theirs, is
//! in use, or has something that is nowhere else is never deleted.

use super::git::{merged, with, Topic};
use crate::ask::git::Stray;
use crate::world::World;
use serde_json::{json, Value};
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const LEAD: &str = "00000000-0000-4000-8000-00000000000a";
const WORKER: &str = "00000000-0000-4000-8000-00000000000b";
const BEFORE: &str = "00000000-0000-4000-8000-00000000000c";
const ANOTHER: &str = "00000000-0000-4000-8000-00000000000d";
const FREED: &str = "feat-x: the temporary folders of its sessions are deleted, which freed";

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
    its.passes("--remove w1").has(&format!("{} stays: a process uses it", scratchpad.display())).has(FREED);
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

/// Another repository of the user's. Only its tag leads to its last commit.
fn other(its: &Topic) -> String {
    let other = its.folder().join("other").to_string_lossy().into_owned();
    its.git(&format!("init -q {other}"));
    commits(its, &other);
    its.git(&format!("-C {other} switch -q --detach"));
    commits(its, &other);
    its.git(&format!("-C {other} tag v1"));
    its.git(&format!("-C {other} switch -q -"));
    other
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
    // Nobody has looked at where a link leads.
    assert!(asks(|its, copy| {
        copies(&its.tree("feat/x"), &format!("{copy}-2"));
        symlink("nowhere", format!("{copy}-2/link")).unwrap();
    }));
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
    let all = [
        (worktree, " is a worktree of "),
        (broken, " leads to /nowhere/.git, which isn't there"),
        (half, "half: its repository can't be read"),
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
    commits(&its, &from);
    let new = its.git(&format!("-C {from} rev-parse HEAD"));
    let (git, new) = (format!("{copy}/.git"), new.trim());
    assert!(!Stray(&git).has_commit(new));
    // Anybody else who asks gets it.
    its.git(&format!("-C {copy} cat-file -e {new}"));
    assert!(Stray(&git).has_commit(new));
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
    // Somebody can have pushed it to a mirror, and nothing tells it from the others there.
    assert!(asks(|its, copy| {
        its.git(&format!("clone -q --mirror {} {copy}-2", other(its)));
        its.git(&format!("clone -q {copy}-2 {copy}-3"));
        commits(its, &format!("{copy}-3"));
        its.git(&format!("-C {copy}-3 push -q origin HEAD:refs/heads/tried"));
        fs::remove_dir_all(format!("{copy}-3")).unwrap();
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
    // A repository that was made up for a trial, and what isn't one at all.
    assert!(!asks(|its, copy| {
        its.git(&format!("init -q {copy}-2"));
        commits(its, &format!("{copy}-2"));
        writes(&format!("{copy}-2"), "new");
        its.git(&format!("clone -q {copy}-2 {copy}-3"));
        commits(its, &format!("{copy}-3"));
    }));
    assert!(!asks(|_, copy| {
        fs::create_dir_all(format!("{copy}-2")).unwrap();
        fs::write(format!("{copy}-2/.git"), "gitdir: ../../nowhere\n").unwrap();
    }));
}

/// As a build gets them: whole, or only at a tag.
#[test]
fn nobody_is_asked_about_clones_of_other_projects() {
    for how in ["", "--single-branch ", "--branch v1 ", "--depth 1 --branch v1 "] {
        assert!(!asks(|its, copy| drop(its.git(&format!("clone -q {how}file://{} {copy}-2", other(its))))), "{how}");
    }
    // Or without any name for it, as what checks a pull request does.
    for what in ["v1", "HEAD", "refs/tags/v1:refs/heads/mine"] {
        for changes in [false, true] {
            let asks = asks(|its, copy| {
                let (other, copy) = (other(its), format!("{copy}-2"));
                its.git(&format!("init -q {copy}"));
                its.git(&format!("-C {copy} remote add origin file://{other}"));
                its.git(&format!("-C {copy} fetch -q --no-tags --depth 1 origin {what}"));
                its.git(&format!("-C {copy} checkout -q --detach FETCH_HEAD"));
                if changes {
                    commits(its, &copy);
                }
            });
            assert_eq!(asks, changes, "{what}");
        }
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
        its.passes(&words).has("w1 feat-x: removed").has(&stays).has(FREED);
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
            at += usize::from(call.contains("--git-dir") || call.contains("rev-list --all"));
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
    said.has(&format!("{} stays: a session that isn't Heel's had it too", scratchpad.display())).has(FREED);
    said.lacks(&format!("{} {why}", scratchpad.display()));
    assert!(scratchpad.join("notes.md").exists() && !its.prints(LEAD).exists());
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
