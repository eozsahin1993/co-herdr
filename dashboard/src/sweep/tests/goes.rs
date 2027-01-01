//! What goes with a topic, and what keeps it at the last moment, with the real git.

use super::git::{merged, topic, Topic};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::thread::scope;

const REMOVED: &str = "w1 feat-x: removed, local branch deleted, remote branch deleted";

#[test]
fn a_done_worktree_goes_with_its_branches() {
    let its = merged();
    its.passes("--remove w1").has(REMOVED);
    assert!(!Path::new(&its.tree("feat/x")).exists() && !its.has_branch("feat/x"));
    assert_eq!(its.at_remote("feat/x"), "");
    assert!(its.list("workspaces").is_empty());
}

#[test]
fn the_address_of_the_remote_can_begin_at_the_worktree() {
    let its = merged();
    its.git("remote set-url origin ../../origin.git");
    its.passes("--remove w1").has(REMOVED);
}

/// Git doesn't know by itself whether that file is meant or the commit.
#[test]
fn a_project_can_have_a_file_named_head() {
    let its = topic();
    its.puts("HEAD", "a\n");
    its.git_there("add HEAD");
    its.git_there("commit -q -m named");
    its.lands("feat/x");
    its.push("feat/x");
    its.puts("HEAD", "b\n");
    let said = its.fails("--check w1", 1);
    said.has(" M HEAD");
    // What is in it counts too.
    its.puts("HEAD", "c\n");
    drops(&its, &said.state()).has("it has changed since");
    its.git_there("commit -q -a -m tried");
    its.fails("--check w1", 1).has(" tried");
    its.git_there("reset -q --hard HEAD~1 --");
    its.passes("--remove w1").has(REMOVED);
}

/// git itself doesn't take the branch of a squash merge for merged.
#[test]
fn a_squash_merged_branch_goes_too() {
    let its = topic();
    its.commit("feat/x");
    its.merged("feat/x", 7, json!({"headRefOid": its.head("feat/x")}));
    its.passes("--remove w1").has("w1 feat-x: removed, local branch deleted");
    assert!(!its.has_branch("feat/x"));
}

#[test]
fn what_is_open_stays_and_the_others_go() {
    let its = merged();
    its.is_now("w1", "working");
    its.begins("w2", "feat/y");
    its.commit("feat/y");
    let said = its.passes("--remove w1 w2 w9");
    said.has("w1 feat-x: keep (its lead or a worker is working), left alone");
    said.has("w2 feat-y: ask (commits in no merged pull request), left alone");
    said.has("w9: not a topic's worktree of this repo, left alone");
    its.is_there();
    its.is_now("w1", "idle");
    its.passes("--remove w9 w1").has("w1 feat-x: removed");
}

#[test]
fn a_topic_goes_by_its_label_or_its_branch() {
    let its = merged();
    its.begins("w2", "feat/y");
    its.commit("feat/y");
    its.lands("feat/y");
    its.passes("--remove feat-x feat/y").has("w1 feat-x: removed").has("w2 feat-y: removed");
}

/// Two of one name: neither is a safe guess.
#[test]
fn a_name_that_two_have_removes_nothing() {
    let its = merged();
    its.new_branch("feat/y");
    its.opens("w2", &its.tree("feat/y"), "feat-x");
    its.passes("--remove feat-x").has("feat-x: not a topic's worktree");
    its.is_there();
    its.fails("--remove", 2).has("usage: sweep.sh");
}

/// A build folder, and a file that the main checkout has too, aren't worth a word.
#[test]
fn only_the_ignored_files_of_its_own_are_named() {
    let its = topic();
    its.puts(".gitignore", ".env\nlocal.db\nbuilt/\n");
    its.git_there("add .gitignore");
    its.commit("feat/x");
    its.lands("feat/x");
    for (name, text) in [("built/a", ""), (".env", "same"), ("local.db", "mine")] {
        its.puts(name, text);
    }
    fs::write(Path::new(&its.main()).join(".env"), "same").unwrap();
    its.passes("--check w1").is("feat-x: done (all in main), with ignored files that only it has: local.db");
    let said = its.passes("--remove w1");
    said.has("w1 feat-x: removed").has("ignored files that only it had: local.db").lacks(".env").lacks("built");
}

/// A short one, between two looks at it: herdr counts those that ended.
#[test]
fn a_topic_whose_lead_had_another_turn_meanwhile_stays() {
    let its = merged();
    its.in_tab("w1", 1, "feat-x", "idle");
    its.passes_after("w1:p1 4", "--remove w1").has("w1 feat-x: its lead had another turn meanwhile, left alone");
    its.is_there();
    its.passes_after("w1:p1 none", "--remove w1").has(REMOVED);
}

/// After the last look at it. Only a drop has git take it with all that is there.
#[test]
fn a_file_that_came_at_the_last_moment_keeps_it() {
    let its = merged();
    let new = Path::new(&its.tree("feat/x")).join("new");
    let file = new.clone();
    its.fails_when(move |call| {
        if call.contains("worktree remove") {
            fs::write(&file, "").unwrap();
        }
        false
    });
    its.runs("--remove w1").lacks("removed");
    assert!(new.exists() && its.has_branch("feat/x") && !its.at_remote("feat/x").is_empty());
}

// --- The hourly round ---

#[test]
fn the_hourly_round_takes_only_the_done_ones() {
    let its = merged();
    its.in_tab("w1", 1, "feat-x", "done");
    its.begins("w2", "feat/y");
    its.in_tab("w2", 1, "feat-y", "idle");
    its.commit("feat/y");
    its.passes("--remove-done").is(REMOVED);
}

/// herdr gives a workspace with no agent the status unknown.
#[test]
fn the_hourly_round_takes_one_whose_agent_is_gone() {
    let its = merged();
    its.is_now("w1", "unknown");
    its.passes("--remove-done").has("w1 feat-x: removed");
}

/// Each agent counts, whatever the workspace's own status was in the list: that may be old, or another tab's.
#[test]
fn any_agent_that_is_busy_keeps_it() {
    for status in ["working", "blocked", "unknown"] {
        let its = merged();
        its.in_tab("w1", 1, "feat-x", "idle");
        its.in_tab("w1", 2, "feat-x-docs", status);
        its.stays_by_itself();
        if status != "unknown" {
            its.passes("--remove w1").has("w1 feat-x: keep (an agent in it is working or blocked), left alone");
            its.is_there();
        }
    }
}

#[test]
fn the_hourly_round_goes_on_after_one_that_fails() {
    let its = merged();
    its.opens("w0", "/deleted/by-hand", "feat-w");
    its.list("workspaces").rotate_right(1);
    its.runs("--remove-done").has("w1 feat-x: removed");
}

/// That it's on hold, that it or what builds on it has an open pull request, that its lead goes on elsewhere, or that somebody is busy in
/// it.
#[test]
fn nothing_goes_while_the_one_thing_that_keeps_it_cannot_be_told() {
    type Keep = fn(&Topic);
    let keeps: [(&str, Keep); 6] = [
        ("herdr agent list", |its| {
            its.in_tab("w1", 1, "feat-x", "idle");
            its.in_tab("w1", 2, "feat-x-docs", "working");
        }),
        ("herdr pane list", |its| its.shows("w1", "x", "⏵⏵ auto mode on · 1 shell")),
        ("coordHold", |its| its.mark("feat/x", "coordHold", "true")),
        ("--state open --head feat/x", |its| its.open("feat/x", 7, json!({}))),
        ("--state open --base feat/x", |its| its.open("feat/z", 7, json!({"baseRefName": "feat/x"}))),
        ("/feat/y", |its| {
            its.git_there("switch -q -c feat/y");
            its.commit("feat/x");
            its.git_there("switch -q feat/x");
            its.open("feat/y", 8, json!({}));
        }),
    ];
    for (asks, keep) in keeps {
        let its = merged();
        its.state().sets.remove("HERDR_SOCKET_PATH"); // so that herdr is asked by its command
        keep(&its);
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = asked.clone();
        its.fails_when(move |call| {
            let fails = call.contains(asks);
            count.set(count.get() + i32::from(fails));
            fails
        });
        for words in ["--remove-done", "--remove w1"] {
            its.runs(words).lacks("removed");
            its.is_there();
        }
        assert!(asked.get() >= 2, "nobody asked for it: {asks}");
        its.fails_when(|_| false);
        its.stays();
    }
}

/// Its lead has a pull request open from another branch. Each question to git, GitHub and herdr gets no answer once.
#[test]
fn whatever_fails_nothing_open_goes() {
    const SIDE_BY_SIDE: usize = 6;
    // The n-th fails, and then the one that comes that many later. How many it asked, once there was none any more.
    let from = |first: usize| {
        let its = merged();
        its.state().sets.remove("HERDR_SOCKET_PATH"); // so that herdr is asked by its command
        its.in_tab("w1", 1, "feat-x", "idle");
        its.git_there("switch -q -c feat/y");
        its.commit("feat/x");
        its.git_there("push -q origin feat/y");
        its.open("feat/y", 8, json!({}));
        its.git_there("switch -q feat/x");
        for nth in (first..90).step_by(SIDE_BY_SIDE) {
            let mut at = 0;
            let failed = std::rc::Rc::new(std::cell::RefCell::new(None));
            let fails = failed.clone();
            its.fails_when(move |call| {
                at += 1;
                if at == nth {
                    *fails.borrow_mut() = Some(call.to_owned());
                }
                at == nth
            });
            its.runs("--remove-done").lacks("removed");
            let Some(failed) = failed.take() else { return nth };
            assert!(Path::new(&its.tree("feat/x")).is_dir(), "it's gone, as this failed: {failed}");
            assert!(!its.was_called("worktree remove"), "it was to go, as this failed: {failed}");
        }
        panic!("it asked too often");
    };
    let asked: Vec<usize> = scope(|scope| {
        let all: Vec<_> = (1..=SIDE_BY_SIDE).map(|first| scope.spawn(move || from(first))).collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    assert!(asked.iter().all(|asked| *asked > 20), "{asked:?}");
}

// --- A drop ---

fn drops(its: &Topic, state: &str) -> super::git::Said {
    its.passes(&format!("--drop w1 {state}"))
}

#[test]
fn a_drop_takes_only_what_the_user_saw() {
    let its = topic();
    its.commit("feat/x");
    let seen = its.fails("--check w1", 1).state();
    its.commit("feat/x");
    drops(&its, &seen).has("it has changed since");
    its.is_there();
    let seen = its.fails("--check w1", 1).state();
    its.in_tab("w1", 1, "feat-x-tests", "working");
    drops(&its, &seen).has("an agent in it is working");
    its.is_there();
    its.list("agents").clear();
    drops(&its, &seen).has("w1 feat-x: removed, local branch deleted");
}

/// Each of these came after the user saw what would be lost.
#[test]
fn a_drop_stops_at_anything_that_came_since() {
    let its = topic();
    its.commit("feat/x");
    its.puts(".gitignore", ".env");
    its.puts("draft", "one");
    its.puts(".env", "one");
    let changes: [&dyn Fn(); 4] =
        [&|| its.puts("draft", "two"), &|| its.puts(".env", "two"), &|| its.mark("feat/x", "coordHold", "true"), &|| {
            its.open("feat/x", 7, json!({}))
        }];
    for change in changes {
        let seen = its.fails("--check w1", 1).state();
        change();
        drops(&its, &seen).has("it has changed since");
        its.is_there();
    }
    let seen = its.fails("--check w1", 1).state();
    drops(&its, &seen).has("w1 feat-x: removed");
}

/// Only its lead has to say whether that pull request is its own, and starts a job right after the first look.
#[test]
fn a_drop_leaves_one_that_is_in_use_by_now() {
    let its = super::beside::with_a_conversation();
    super::beside::linked(&its, &[("example/app", 8)]);
    its.shows("w1", "x", "⏵⏵ auto mode on");
    let looks = |calls: &str| calls.lines().filter(|call| call.starts_with("herdr pane read")).count();
    its.after_each_call(move |files| {
        if looks(&files.text("calls").unwrap_or_default()) == 1 {
            let screen = files.text("screen-w1").unwrap();
            files.put("screen-w1", &screen.replace("auto mode on\n", "auto mode on · 1 shell\n"));
        }
    });
    drops(&its, "123456789abc").has("left alone");
    its.is_there();
    assert!(looks(&its.files().text("calls").unwrap()) >= 2, "it looked only once");
}

/// The state doesn't tell, so the result does.
#[test]
fn a_drop_says_what_the_user_wrote_there_meanwhile() {
    let its = topic();
    its.commit("feat/x");
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 1_772_409_600}));
    let seen = its.fails("--check w1", 1).lacks("the user wrote").state();
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 1_772_409_600, "user_wrote": 1_772_409_900}));
    let said = drops(&its, &seen);
    said.has("w1 feat-x: removed");
    said.has("\nw1 feat-x: this went with it, and nobody had dealt with it: the user wrote to it at ");
}

/// The user's yes was that.
#[test]
fn but_not_of_a_lead_that_dropped_its_own() {
    let its = topic();
    its.in_tab("w1", 1, "feat-x", "idle");
    its.commit("feat/x");
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 1_772_409_600, "user_wrote": 1_772_409_900}));
    let seen = its.fails("--check w1", 1).state();
    let said = its.passes_after("w1:p1 none", &format!("--drop w1 {seen}"));
    said.has("w1 feat-x: removed").lacks("the user wrote");
}

/// A topic isn't dropped while a worker's file in it can't be read. That is said whatever else is open there, or the user is stuck.
#[test]
fn a_file_that_keeps_a_topic_is_named_whatever_else_is_open() {
    let its = topic();
    its.commit("feat/x");
    let why = format!("{} {}*", super::beside::UNREAD, its.file("feat-x-tests").display());
    let opens: [(&str, &dyn Fn()); 4] = [
        ("commits in no merged pull request", &|| {}),
        ("pull request #7 is open", &|| its.open("feat/x", 7, json!({}))),
        ("on hold", &|| its.mark("feat/x", "coordHold", "true")),
        ("uncommitted files", &|| its.puts("new", "")),
    ];
    for (open, happens) in opens {
        happens();
        let seen = its.fails("--check w1", 1).state();
        its.is_broken("feat-x-tests");
        let said = its.fails("--check w1", 1);
        said.has(&format!("feat-x: not finished ({open})")).has(&format!("it can't be dropped yet: {why}")).lacks("state:");
        drops(&its, &seen).has(&format!("w1 feat-x: it can't be dropped ({why}), left alone"));
        its.is_there();
        its.has_no_notes("feat-x-tests"); // as it says
    }
    let seen = its.fails("--check w1", 1).state();
    drops(&its, &seen).has("w1 feat-x: removed");
}

// --- Someone pushes to feat/x while its worktree is being removed ---

fn is_pushed_meanwhile(its: &Topic) {
    let mut other = Some(its.elsewhere());
    its.after_each_call(move |files| {
        if files.text("calls").unwrap_or_default().contains("worktree remove") {
            if let Some(other) = other.take() {
                assert!(files.git().args(["-C", &other, "push", "-q", "origin", "feat/x"]).status().unwrap().success());
            }
        }
    });
}

#[track_caller]
fn is_still_on_github(its: &Topic, said: &super::git::Said) {
    said.has("w1 feat-x: removed").has("remote branch kept: it got new commits meanwhile").lacks("remote branch deleted");
    let other = its.folder().join("other");
    assert_eq!(its.at_remote("feat/x"), its.git(&format!("-C {} rev-parse feat/x", other.display())));
}

#[test]
fn a_commit_pushed_meanwhile_stays_on_github() {
    for words in ["--remove w1", "--remove-done"] {
        let its = merged();
        is_pushed_meanwhile(&its);
        is_still_on_github(&its, &its.passes(words));
    }
}

/// There was no such branch on GitHub when it was looked at.
#[test]
fn and_when_the_branch_is_new_there() {
    let its = topic();
    its.commit("feat/x");
    its.lands("feat/x");
    is_pushed_meanwhile(&its);
    is_still_on_github(&its, &its.passes("--remove w1"));
}
