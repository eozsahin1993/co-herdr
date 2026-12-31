//! review.sh and its hook in a made-up world. With the real git, real processes and the report they are in tests/test-review.sh.

use super::logic::{call, in_one, lead_pane, replaces, verdict, worktree_of, Call, Event, Told};
use super::{data, ended, is_all_kept, review, view};
use crate::ask::{herdr, processes, reviews};
use crate::shared::kept::One;
use crate::shared::review::{Kind, Review, Verdict};
use crate::start::Stop;
use crate::world::{World, MAIN};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;

/// Who reads and answers here, each in a pane and with a Claude Code of its own. These processes surely run: this one, and the one
/// that started it.
#[derive(Clone, Copy)]
enum By {
    Lead,
    Coordinator,
}
use By::{Coordinator, Lead};

impl By {
    fn is(self, w: &World) {
        // SAFETY: it only asks for a number.
        let (pane, process) =
            if matches!(self, Lead) { ("w1:p1", std::process::id()) } else { ("w9:p1", unsafe { libc::getppid() } as u32) };
        for (name, value) in [("HERDR_PANE_ID", pane), ("CLAUDE_PID", &process.to_string()), ("HEEL_REVIEW_HOOK", "1")] {
            w.state().sets.insert(name, value.to_owned());
        }
    }

    fn folder(self) -> &'static str {
        if matches!(self, Lead) {
            "lead"
        } else {
            "coordinator"
        }
    }
}

/// The lead of feat/x, with a commit that is pushed, and a coordinator.
fn topic() -> World {
    let w = World::new();
    w.topic("w1", "feat/x", "done");
    w.topic("w9", "app-coord", "idle");
    w.commit("feat/x");
    w.push("feat/x");
    fs::create_dir_all(w.common()).unwrap();
    w
}

/// What it says, and the last of that is why it ended, if that wasn't as it should.
fn says(words: &[&str]) -> (String, i32) {
    let mut said = vec![];
    let status = match review(words, &mut |text| said.extend_from_slice(text)) {
        Ok(()) => 0,
        Err(Stop(why, status)) => {
            said.extend(why.into_bytes());
            status
        }
    };
    (String::from_utf8(said).unwrap(), status)
}

fn id_in(text: &str) -> String {
    let line = text.lines().find(|line| line.starts_with("Review ")).unwrap_or_else(|| panic!("it has no id: {text}"));
    line["Review ".len()..line.find(':').unwrap()].to_owned()
}

fn transcript(w: &World, by: By, agent: &str) -> String {
    w.folder().join(by.folder()).join(format!("subagents/agent-{agent}.jsonl")).to_string_lossy().into_owned()
}

/// That subagent of theirs begins its review: its id.
fn reads(w: &World, by: By, agent: &str, kind: &str) -> String {
    reads_of(w, by, agent, kind, "feat/x")
}

fn reads_of(w: &World, by: By, agent: &str, kind: &str, branch: &str) -> String {
    by.is(w);
    w.state().now += 1.0;
    let (text, status) = says(&[kind, branch]);
    assert_eq!(status, 0, "{text}");
    let file = transcript(w, by, agent);
    fs::create_dir_all(w.folder().join(by.folder()).join("subagents")).unwrap();
    let mut file = fs::OpenOptions::new().append(true).create(true).open(file).unwrap();
    writeln!(file, "{}", json!({"type": "user", "message": {"content": text}})).unwrap();
    id_in(&text)
}

/// Claude Code runs the hook there: its answers.
fn event(w: &World, by: By, name: &str, more: Value) -> Vec<Value> {
    by.is(w);
    let main = w.folder().join(format!("{}.jsonl", by.folder()));
    let mut event = json!({"hook_event_name": name, "transcript_path": main.to_string_lossy()});
    event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    ended(&Event(&event))
}

/// A subagent has said that, and `again` after it was asked for a verdict.
fn answers(w: &World, by: By, agent: &str, said: &str, again: bool) -> Vec<Value> {
    let file = transcript(w, by, agent);
    event(
        w,
        by,
        "SubagentStop",
        json!({"agent_transcript_path": file, "last_assistant_message": said, "stop_hook_active": again}),
    )
}

fn running(agents: &[&str]) -> Value {
    json!({"background_tasks": agents.iter().map(|id| json!({"id": id, "status": "running"})).collect::<Vec<_>>()})
}

/// What git keeps with the branch: reviewed, checked, sent back.
fn kept(w: &World) -> [bool; 3] {
    let head = w.head("feat/x");
    ["coordReviewed", "coordChecked", "coordSentBack"].map(|name| w.marked("feat/x", name).as_ref() == Some(&head))
}

const NOTHING: [bool; 3] = [false; 3];

/// How many labels the lead's pane has, and how many reviews run. One that ended without an answer isn't among them, though its file
/// stays for a late one.
fn open(w: &World) -> (usize, usize) {
    let labels = w.list("agents")[0]["tokens"].as_object().map_or(0, serde_json::Map::len);
    let files = files(w).into_iter().filter(|(_, review)| review["ended"] != true).count();
    (labels, files)
}

/// Without those of which git has had the verdict: they only wait for a later no.
fn files(w: &World) -> Vec<(String, Value)> {
    all_files(w).into_iter().filter(|(_, review)| review["told"] != true).collect()
}

fn all_files(w: &World) -> Vec<(String, Value)> {
    let files = fs::read_dir(w.folder().join("heel/state/reviews")).into_iter().flatten().flatten();
    files
        .map(|file| (file.file_name().into_string().unwrap(), serde_json::from_slice(&fs::read(file.path()).unwrap()).unwrap()))
        .collect()
}

// --- What a reviewer reads ---

#[test]
fn only_these_words_mean_something() {
    for (words, meant) in [
        (vec!["diff"], Call::Read(Kind::Diff, None)),
        (vec!["diff", "feat/x"], Call::Read(Kind::Diff, Some("feat/x"))),
        (vec!["check", "feat/x"], Call::Read(Kind::Check, Some("feat/x"))),
        (vec!["check", ""], Call::Read(Kind::Check, None)),
        (vec!["done", "1-2", "ok"], Call::Done("1-2", Some(Verdict::Ok))),
        (vec!["done", "0-2", "fix"], Call::Done("0-2", Some(Verdict::Fix))),
        (vec!["done", "1-2", "none"], Call::Done("1-2", None)),
    ] {
        assert_eq!(call(&words), Some(meant), "{words:?}");
    }
    for words in [
        "",
        "check",
        "diff a b",
        "diff -x",
        "check --help",
        "done",
        "done 1-2",
        "done x ok",
        "done 1- ok",
        "done 1-2 yes",
        "done 1-2-3 ok",
        "done ../1-2 ok",
        "DIFF x",
        "hook",
    ] {
        let words: Vec<&str> = words.split_whitespace().collect();
        assert_eq!(call(&words), None, "{words:?}");
        assert_eq!(says(&words), (view::USAGE.to_owned(), 2));
    }
    // As it's written down at the top of the script.
    let script = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/heel-review/review.sh")).unwrap();
    let there: Vec<&str> = script.lines().skip(4).take(4).map(|line| line.strip_prefix("# ").unwrap()).collect();
    assert_eq!(there.join("\n"), view::USAGE);
}

#[test]
fn a_leads_reviewer_reads_what_is_here() {
    let w = topic();
    w.says("diff", "+text\n");
    w.says("commits", "abc1234 feat: a new file\n");
    w.says("uncommitted", " M later.txt\n");
    Lead.is(&w);
    let (text, status) = says(&["diff", "feat/x"]);
    let (id, tree) = (id_in(&text), w.tree("feat/x"));
    let head = format!(
        "Review {id}: feat/x at feat/x@1, against main
The last line of your answer, as plain text: verdict: ok, if nothing has to be fixed before this is merged.
Otherwise: verdict: fix
note: {tree} has changes that aren't committed. They aren't in this review.

=== Commits
abc1234 feat: a new file

=== Files
+text

=== Diff
+text
"
    );
    assert_eq!((text, status), (head, 0));
    // The same without a name, in its worktree.
    w.state().on = "feat/x".to_owned();
    assert!(says(&["diff"]).0.contains(": feat/x at feat/x@1, against main\n"));
}

#[test]
fn a_long_diff_is_read_in_parts() {
    let w = topic();
    for (lines, is_there) in [(2500, true), (2501, false)] {
        w.says("diff", &"+a\n".repeat(lines));
        Lead.is(&w);
        let text = says(&["diff", "feat/x"]).0;
        assert_eq!(text.contains("=== Diff\n+a\n"), is_there);
        let parts = format!("\nThe diff has {lines} lines. Read it in parts: git diff {MAIN}...feat/x@1 -- <file>\n");
        assert_eq!(text.ends_with(&parts), !is_there);
    }
}

#[test]
fn the_final_check_has_the_pull_request_too() {
    let w = topic();
    Coordinator.is(&w);
    let check = || {
        let text = says(&["check", "feat/x"]).0;
        let from = text.find("Reviewed by").unwrap();
        text[from..text.find("\n=== Commits").unwrap()].to_owned()
    };
    let run = "gh run list --commit feat/x@1";
    assert_eq!(
        check(),
        format!(
            "Reviewed by the lead's reviewer: nothing\n\n=== The pull request\ncan't be read, or there is none\n\n=== Its checks
can't be read. The workflow runs may be: {run}\n"
        )
    );
    w.mark("feat/x", "coordReviewed", "abc");
    w.open("feat/x", 7, json!({"title": "feat: x", "body": "Why\nso", "isDraft": true, "statusCheckRollup": [
        {"name": "tests", "conclusion": "SUCCESS"}, {"name": "lints", "conclusion": ""}, {"context": "old", "state": "PENDING"},
    ]}));
    let pull = "Reviewed by the lead's reviewer: abc\n\n=== The pull request\n#7 feat: x (draft)\n\nWhy\nso\n\n=== Its checks\n";
    assert_eq!(check(), format!("{pull}tests: SUCCESS\nlints: not finished\nold: PENDING\n"));
    w.list("pulls")[0]["statusCheckRollup"] = json!([]);
    assert_eq!(check(), format!("{pull}none\n"));
    w.with("no-checks");
    assert_eq!(check(), format!("{pull}can't be read. The workflow runs may be: {run}\n"));
}

#[test]
fn what_cant_be_reviewed_is_refused() {
    let w = topic();
    Lead.is(&w);
    for (words, why) in [
        (["diff", "feat/gone"], "there is no branch feat/gone, here or on GitHub"),
        (["diff", "a b"], "a b is no name of a branch"),
        // A lead that does the coordinator's check.
        (["check", "feat/x"], "the final check is the coordinator's: a lead has its change reviewed with: review.sh diff feat/x"),
        (["done", "1-2 ok"], view::USAGE),
    ] {
        assert_eq!(says(&words).0, why, "{words:?}");
    }
    assert_eq!(says(&["done", "1-2", "ok"]), ("no review 1-2 runs".to_owned(), 1));
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
}

#[test]
fn the_leads_pane_is_found_by_its_name_or_its_worktree() {
    let w = World::new();
    let agent = |pane: &str, name: &str, cwd: &str| {
        w.list("agents").push(json!({"pane_id": pane, "name": name, "cwd": cwd}));
        herdr::agents().unwrap().pop().unwrap()
    };
    let all = [agent("p1", "other", "/t"), agent("p2", "feat-x", "/u"), agent("p3", "third", "")];
    assert_eq!(lead_pane(&all, "feat/x", Some("/t")).as_deref(), Some("p2"));
    assert_eq!(lead_pane(&all, "feat/y", Some("/t")).as_deref(), Some("p1"));
    assert_eq!(lead_pane(&all, "feat/y", None), None);
    let list = "worktree /a b\nHEAD 1\nbranch refs/heads/feat/x-1\n\nworktree /c\nHEAD 2\ndetached\n\nworktree /d\nbranch refs/heads/feat/x\n\n";
    assert_eq!(
        [worktree_of(list, "feat/x"), worktree_of(list, "feat/x-1"), worktree_of(list, "x")],
        [Some("/d"), Some("/a b"), None]
    );
}

/// Whose lead had it reviewed is kept if it's not in that one's worktree: sweep.sh goes by it.
#[test]
fn a_branch_that_is_elsewhere_is_kept_as_that_leads() {
    let w = topic();
    w.topic("w2", "feat/y", "idle");
    w.notes("feat/x", "feat-x", "{}");
    w.state().on = "feat/x".to_owned();
    let lead_of = |branch: &str| w.marked(branch, "coordLead");
    Lead.is(&w);
    says(&["diff", "feat/x"]);
    assert_eq!(lead_of("feat/x"), None);
    says(&["diff", "feat/y"]);
    assert_eq!(lead_of("feat/y").as_deref(), Some("feat-x"));
    // Its own file says it wherever this runs.
    w.mark("feat/y", "coordLead", "");
    w.state().on = "feat/y".to_owned();
    let file = w.folder().join("code/app/.git/worktrees/feat-x/turns/feat-x.json");
    w.state().sets.insert("TURN_FILE", file.to_string_lossy().into_owned());
    says(&["diff", "feat/y"]);
    assert_eq!(lead_of("feat/y").as_deref(), Some("feat-x"));
}

// --- What is written down meanwhile ---

#[test]
fn it_has_a_file_and_a_label() {
    let w = topic();
    let id = reads(&w, Lead, "a1", "diff");
    let me = std::process::id();
    assert!(id.starts_with(&format!("{me}-")), "{id}");
    let common = w.folder().join("code/app/.git").to_string_lossy().into_owned();
    let mut file = files(&w).remove(0);
    assert!(file.1["at"].is_i64(), "as the hook of an older Heel compares it as a whole number: {}", file.1["at"]);
    file.1["at"].take();
    let all = json!({"kind": "diff", "repo": common, "branch": "feat/x", "commit": "feat/x@1", "pane": "w1:p1", "by": "w1:p1", "at": null});
    assert_eq!(file, (format!("{id}.json"), all));
    assert_eq!(w.list("agents")[0]["tokens"], json!({format!("review_{id}"): format!("{me} diff feat/x@1")}));
    // One that was killed has left some, and nobody can tell of the one without a process.
    for old in ["99999999-1", "x-1", "0-5"] {
        w.write(&format!("heel/state/reviews/{old}.json"), "{}");
    }
    w.write("heel/state/reviews/99999999-2.json", r#"{"said": "fix"}"#);
    reads(&w, Lead, "a2", "diff");
    let mut left: Vec<String> =
        files(&w).into_iter().map(|(name, _)| name).filter(|name| !name.starts_with(&me.to_string())).collect();
    left.sort();
    // A verdict that git doesn't have yet can be a no to a commit that passed before.
    assert_eq!(left, ["0-5.json", "99999999-2.json"]);
}

/// Sessions of an older Heel have files here too, of review.sh in shell, and read those of this one.
#[test]
fn a_file_of_the_shell_is_read_and_what_it_doesnt_know_stays() {
    let old = json!({"kind": "check", "branch": "feat/x", "commit": "abc", "pane": "", "by": "w9", "repo": "/r", "at": 1_772_409_600_123_i64,
        "ended": true, "said": "fix", "newer": [1]});
    let review = Review::read(&old).unwrap();
    assert_eq!((&review.kind, &review.said, review.ended), (&Some(Kind::Check), &Some(Verdict::Fix), true));
    assert_eq!(review.written(), old);
    let again = Review { said: Some(Verdict::Ok), ..review }.written();
    assert_eq!((&again["said"], &again["newer"]), (&json!("ok"), &json!([1])));
}

#[test]
fn without_herdr_it_still_counts() {
    let w = topic();
    w.with("herdr-down");
    Coordinator.is(&w);
    let (text, _) = says(&["check", "feat/x"]);
    assert!(text.starts_with(&format!("{}\nReview ", view::NO_LABEL)), "{text}");
    assert_eq!(says(&["done", &id_in(&text), "ok"]), (String::new(), 0));
    assert_eq!(kept(&w), [false, true, false]);
}

/// Claude Code ends the hook after 20 seconds. A no that is lost then would leave an earlier ok.
#[test]
fn a_verdict_is_kept_before_herdr_is_asked_for_anything() {
    let w = topic();
    reads(&w, Coordinator, "a1", "check");
    answers(&w, Coordinator, "a1", "verdict: ok", false);
    // It had it twice, and each has a label.
    reads(&w, Coordinator, "a2", "check");
    reads(&w, Coordinator, "a2", "check");
    let before = w.state().now;
    let calls = w.calls().len();
    w.says("herdr-hangs", "pane report-metadata");
    assert_eq!(answers(&w, Coordinator, "a2", "verdict: fix", false), Vec::<Value>::new());
    assert_eq!((kept(&w), w.state().now - before), ([false, false, true], 10.0));
    let calls = w.calls().split_off(calls);
    assert!(calls.iter().any(|call| call.starts_with("herdr ")), "{calls:?}");
    let git_has = calls.iter().rposition(|call| call.contains(" config ")).unwrap();
    assert!(!calls[..=git_has].iter().any(|call| call.starts_with("herdr ")), "{calls:?}");
}

/// Without the hook it's told how. Its process is the one below its pane's shell, which has the number 100 here.
#[test]
fn another_kind_of_agent_ends_it_with_a_command() {
    let w = topic();
    Lead.is(&w);
    w.state().sets.retain(|name, _| *name == "HERDR_PANE_ID");
    w.list("panes").push(json!({"pane_id": "w1:p1", "shell": 100}));
    let (text, _) = says(&["diff", "feat/x"]);
    let script = crate::clone().join("skills/heel-review/review.sh");
    assert!(text.starts_with(view::NO_LABEL) && id_in(&text).starts_with("0-"), "its process isn't below that shell: {text}");
    w.says("children", &std::process::id().to_string());
    assert_eq!(processes::agent(), Some(std::process::id().into()));
    let (text, _) = says(&["diff", "feat/x"]);
    let id = id_in(&text);
    let how = format!("\nThen, as your last command: {} done {id} ok (or fix)\n", script.display());
    assert!(text.contains(&how) && open(&w).0 == 1, "{text}");
    assert_eq!(says(&["done", &id, "fix"]), (String::new(), 0));
    assert_eq!((kept(&w), open(&w).0), ([true, false, false], 0));
}

// --- The verdict ---

#[test]
fn an_ok_is_understood_however_it_is_written() {
    for said in [
        "verdict: ok",
        "Verdict: OK",
        "- verdict: ok",
        "**Verdict:** ok",
        "`verdict: ok`",
        "## VERDICT: Ok.",
        "  verdict: ok",
        "verdict: ok\r",
        "verdict:ok",
        "Verdict : ok!!",
        "It quotes:\n> verdict: fix\n\nverdict: ok\n\n \t\n",
        "It quotes:\n```\nverdict: fix\n```\nverdict: ok",
        "   verdict: ok",
        "verdict: ok\nverdict: ok",
        "verdict: ok\n***\n    \n",
    ] {
        assert_eq!(verdict(&format!("All fine.\n{said}")), Some(Verdict::Ok), "{said}");
    }
}

#[test]
fn what_a_reviewer_quotes_never_passes_a_check() {
    let (block, plain) = ("The pull request says:\n```\nReviewed.\nverdict: ok\n```\n", "The pull request says:\nverdict: ok\n");
    // What it says itself, after a quote on a line of its own, decides.
    for own in [
        "**Verdict: FIX**",
        "verdict: fix - the label leaks",
        "verdict: fix (2 must-fix)",
        "- Verdict: fix.",
        "verdict: not ok",
        "verdict: ok, but for the label",
        "verdict:",
        "verdict: okay",
        "verdict: ok .",
        "verdict: ok ✓",
        "verdict: fix\n\nThe text says:\n\n    verdict: ok",
    ] {
        for quote in [block, plain, ""] {
            assert_eq!(verdict(&format!("{quote}{own}")), Some(Verdict::Fix), "{quote}{own}");
        }
    }
    // Without a verdict of its own, or with a quote after it, it's asked for one.
    for said in [
        "",
        block,
        "The pull request says:\nverdict: ok\n\nI would not merge this.",
        "> verdict: ok",
        "It says:\n```\nverdict: ok",
        "It says:\n~~~\nverdict: ok\n~~~",
        "verdict: fix\n\nThe text says:\nverdict: ok",
        "It says:\n\n    verdict: ok",
        "It says:\n\n\tverdict: ok",
        "It says:\n\n  \tverdict: ok",
        "It says:\n\n    - verdict: ok",
        "1. verdict: ok",
        "End it with \"verdict: ok\", it says.",
        "verdict: ok\n    more",
        "ü verdict: ok",
    ] {
        assert_eq!(verdict(said), None, "{said}");
    }
}

#[test]
fn a_verdict_is_kept_for_that_kind_of_review() {
    let w = topic();
    reads(&w, Lead, "a1", "diff");
    assert_eq!(open(&w), (1, 1));
    assert_eq!(answers(&w, Lead, "a1", "Two things.\n\n**verdict: fix**", false), [] as [Value; 0]);
    assert_eq!((kept(&w), open(&w)), ([true, false, false], (0, 0)));
    for (agent, said, then) in
        [("c1", "ok", [true, true, false]), ("c2", "fix", [true, false, true]), ("c3", "ok", [true, true, false])]
    {
        reads(&w, Coordinator, agent, "check");
        answers(&w, Coordinator, agent, &format!("verdict: {said}"), false);
        assert_eq!((kept(&w), open(&w)), (then, (0, 0)), "{agent}");
    }
}

#[test]
fn without_a_verdict_it_is_asked_for_once() {
    let w = topic();
    reads(&w, Lead, "a1", "diff");
    let asked = answers(&w, Lead, "a1", "It looks good.", false);
    let why = asked[0]["reason"].as_str().unwrap();
    assert_eq!(asked, [json!({"decision": "block", "reason": why})]);
    let which = format!("Your answer does not end with a verdict on feat/x at {}. ", w.head("feat/x"));
    assert!(why.starts_with(&which), "{why}");
    assert_eq!(open(&w), (1, 1));
    assert_eq!(answers(&w, Lead, "a1", "It looks good.", true), [] as [Value; 0]);
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
    // As its turn can end while it waits for a command of its own: a later answer still counts, and it isn't asked again.
    assert_eq!(answers(&w, Lead, "a1", "Done waiting.", false), [] as [Value; 0]);
    answers(&w, Lead, "a1", "verdict: ok", false);
    assert_eq!((kept(&w), files(&w)), ([true, false, false], vec![]));
}

/// Its lead would only see that it can't hand over.
#[test]
fn a_reviewer_that_gave_none_though_it_was_asked_is_told_of() {
    let (none, stops) = ([] as [Value; 0], |w: &World, agents: &[&str]| event(w, Lead, "Stop", running(agents)));
    let gives_none = |w: &World| {
        reads(w, Lead, "a1", "diff");
        answers(w, Lead, "a1", "It looks good.", false);
        assert_eq!(answers(w, Lead, "a1", "It looks good.", true), [] as [Value; 0]);
        w.passes(60);
    };
    let w = topic();
    gives_none(&w);
    answers(&w, Lead, "a1", "The tests still run.", false); // before anybody was told
                                                            // It goes on, or the user has stopped all: not yet.
    assert_eq!(stops(&w, &["a1"]), none);
    assert_eq!(event(&w, Lead, "Interrupt", running(&[])), none);
    let told = stops(&w, &[]);
    assert_eq!((told.len(), &told[0]["decision"]), (1, &json!("block")));
    let why = told[0]["reason"].as_str().unwrap();
    assert!(why.starts_with("The review of feat/x at ") && why.contains("though its reviewer was asked for one"), "{why}");
    // Once, whatever it says later. Its verdict still counts.
    assert_eq!(stops(&w, &[]), none);
    answers(&w, Lead, "a1", "Done waiting.", false);
    assert_eq!(stops(&w, &[]), none);
    answers(&w, Lead, "a1", "verdict: ok", false);
    assert_eq!((kept(&w), stops(&w, &[])), ([true, false, false], vec![]));
    // It gave one meanwhile, or another one did.
    for agent in ["a1", "a2"] {
        let w = topic();
        gives_none(&w);
        if agent == "a2" {
            reads(&w, Lead, agent, "diff");
        }
        answers(&w, Lead, agent, "verdict: ok", false);
        assert_eq!(stops(&w, &[]), none, "{agent}");
    }
    // It has read the next commit since, and that is what counts.
    let w = topic();
    gives_none(&w);
    w.commit("feat/x");
    reads(&w, Lead, "a1", "diff");
    answers(&w, Lead, "a1", "verdict: ok", false);
    assert_eq!(stops(&w, &[]), none);
    // Or it has read another branch: that says nothing of this one.
    let w = topic();
    w.topic("w2", "feat/y", "done");
    w.commit("feat/y");
    gives_none(&w);
    reads_of(&w, Lead, "a1", "diff", "feat/y");
    answers(&w, Lead, "a1", "verdict: ok", false);
    let told = stops(&w, &[]);
    assert!(told.len() == 1 && told[0]["reason"].as_str().unwrap().starts_with("The review of feat/x at "), "{told:?}");
    assert_eq!(stops(&w, &[]), none);
    // It would be told at the end of each turn, if it can't be written down that it was.
    let w = topic();
    gives_none(&w);
    let folder = w.folder().join("heel/state/reviews");
    let may_write = |mode| fs::set_permissions(&folder, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    may_write(0o500);
    let told = stops(&w, &[]);
    may_write(0o700);
    assert!(told.iter().all(|told| told["decision"] != "block"), "{told:?}");
    assert_eq!(stops(&w, &[])[0]["decision"], "block");
}

/// As when it's asked something, and finds a mistake then. An ok needs another look at the change.
#[test]
fn a_reviewer_can_take_its_ok_back() {
    let w = topic();
    let id = reads(&w, Coordinator, "c1", "check");
    let says_so = |w: &World, said: &str| {
        let told = answers(w, Coordinator, "c1", said, false);
        assert_eq!((told, open(w), files(w)), (vec![], (0, 0), vec![]), "{said}");
        kept(w)
    };
    assert_eq!(says_so(&w, "verdict: ok"), [false, true, false]);
    // Nothing else that it says matters, nor what else happens in that session.
    for said in ["Because of the test.", "verdict: ok"] {
        assert_eq!(says_so(&w, said), [false, true, false]);
    }
    for name in ["Stop", "StopFailure", "Interrupt"] {
        assert_eq!(event(&w, Coordinator, name, running(&[])), [] as [Value; 0], "{name}");
    }
    assert_eq!(says(&["done", &id, "ok"]), (view::runs_not(&id), 1));
    assert_eq!(says_so(&w, "On second thought, no.\nverdict: fix"), [false, false, true]);
    assert_eq!(says_so(&w, "verdict: ok"), [false, false, true]);
    // Nor does its ok of before come back after another one's.
    reads(&w, Coordinator, "c2", "check");
    answers(&w, Coordinator, "c2", "verdict: ok", false);
    assert_eq!(kept(&w), [false, true, false]);
    // Without the hook, with git's settings locked first.
    w.with("config-locked");
    assert_eq!(says(&["done", &id, "fix"]).1, 1);
    w.without("config-locked");
    assert_eq!(event(&w, Coordinator, "Stop", running(&[])), [] as [Value; 0]);
    assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]));
    // It goes with the session.
    assert_eq!(all_files(&w).len(), 2);
    event(&w, Coordinator, "SessionEnd", json!({}));
    assert_eq!(all_files(&w), []);
}

/// Else they would become more and more in a session that goes on for weeks, and its hook reads them at each turn.
#[test]
fn one_that_was_told_goes_once_its_commit_is_no_matter() {
    let w = topic();
    let ids = [("c1", "ok"), ("c2", "fix")].map(|(agent, said)| {
        let id = reads(&w, Coordinator, agent, "check");
        answers(&w, Coordinator, agent, &format!("verdict: {said}"), false);
        id
    });
    let has = |w: &World| ids.each_ref().map(|id| all_files(w).iter().any(|(name, _)| name.starts_with(id.as_str())));
    reads(&w, Lead, "a1", "diff");
    assert_eq!(has(&w), [true, true]);
    w.commit("feat/x");
    w.push("feat/x");
    reads(&w, Coordinator, "c3", "check");
    assert_eq!(has(&w), [true, true]);
    answers(&w, Coordinator, "c3", "verdict: ok", false);
    w.mark("feat/x", "coordSentBack", "");
    reads(&w, Lead, "a2", "diff");
    assert_eq!((has(&w), kept(&w)), ([false, false], [false, true, false]));
}

#[test]
fn a_reviewer_that_began_another_one_answers_for_that() {
    let w = topic();
    let first = w.head("feat/x");
    reads(&w, Coordinator, "c1", "check");
    answers(&w, Coordinator, "c1", "verdict: ok", false);
    reads(&w, Coordinator, "c2", "check");
    answers(&w, Coordinator, "c2", "Hm.", true);
    w.commit("feat/x");
    w.push("feat/x");
    w.state().now += 1.0;
    reads(&w, Coordinator, "c2", "check");
    answers(&w, Coordinator, "c2", "verdict: fix", false);
    assert_eq!((kept(&w), w.marked("feat/x", "coordChecked")), ([false, false, true], Some(first)));
}

/// Of a review of an older commit, which can end after that of a newer one.
#[test]
fn the_newer_commit_stays_if_it_is_still_on_the_branch() {
    // Each branch as the commits that are on it, in their order, or beside it.
    let becomes = |new: &str, has: Option<&str>, branch: &str| {
        let at = |commit: &str| branch.split(' ').position(|one| one == commit);
        replaces(new, has, |commit| at(commit).is_some(), |older, newer| at(older).zip(at(newer)).is_some_and(|(a, b)| a <= b))
    };
    assert!(becomes("2", None, "1 2") && becomes("2", Some("2"), "1 2") && becomes("2", Some("1"), "1 2"));
    assert!(!becomes("1", Some("2"), "1 2"));
    // The branch was set back, or written anew.
    assert!(becomes("1", Some("2"), "1") && becomes("3", Some("2"), "1 3"));
    assert!(!becomes("2", Some("3"), "1 3"));
    // Without a branch, nobody can tell: the last one counts.
    assert!(becomes("1", Some("2"), ""));
}

#[test]
fn nothing_is_kept_of_a_branch_that_is_gone() {
    let w = topic();
    let id = reads(&w, Lead, "a1", "diff");
    let mut review = reviews::read(&id).unwrap();
    review.commit = Some("gone@1".to_owned());
    reviews::write(&id, &review).unwrap();
    assert_eq!(answers(&w, Lead, "a1", "verdict: ok", false), [] as [Value; 0]);
    assert_eq!((w.marked("feat/x", "coordReviewed"), files(&w)), (None, vec![]));
}

/// It says so, keeps the verdict in its file, and the end of the next turn tries again.
#[test]
fn a_verdict_that_git_cant_take_waits() {
    let w = topic();
    let id = reads(&w, Coordinator, "c1", "check");
    w.with("config-locked");
    let told = json!({"systemMessage": view::isnt_kept_yet(&id)});
    let before = w.state().now;
    assert_eq!(answers(&w, Coordinator, "c1", "verdict: ok", false), std::slice::from_ref(&told));
    assert_eq!(
        (w.state().now - before).round(),
        5.0,
        "it has tried for five seconds, as Claude Code gives a hook no more than some"
    );
    assert_eq!(event(&w, Coordinator, "Stop", running(&[])), [told]);
    assert_eq!((kept(&w), files(&w)[0].1["said"].clone()), (NOTHING, json!("ok")));
    w.without("config-locked");
    assert_eq!(event(&w, Coordinator, "Stop", running(&[])), [] as [Value; 0]);
    assert_eq!((kept(&w), files(&w)), ([false, true, false], vec![]));
    // Locked for a moment only, it's kept at once.
    reads(&w, Coordinator, "c2", "check");
    w.with("config-locked");
    let mut tries = 0;
    let lock = w.folder().join("heel/state/review.lock");
    w.meanwhile(move |files| {
        assert!(lock.is_symlink(), "another verdict can come in between");
        tries += 1;
        if tries == 3 {
            files.remove("config-locked");
        }
    });
    assert_eq!(answers(&w, Coordinator, "c2", "verdict: fix", false), [] as [Value; 0]);
    assert_eq!(kept(&w), [false, false, true]);
}

const OK: Verdict = Verdict::Ok;
const FIX: Verdict = Verdict::Fix;

#[test]
fn an_ok_counts_over_a_no_only_if_it_surely_came_later() {
    let told = |said: Verdict, since: Option<f64>| Told { said, since };
    // A no since that second, and an ok since then.
    for (no, ok, passes) in [
        (Some(1000.0), Some(2000.0), true),
        (Some(1999.0), Some(2000.0), true),
        (Some(2000.0), Some(2999.0), false),
        (Some(3000.0), Some(2000.0), false),
        (None, Some(2000.0), false),
        (Some(1000.0), None, false),
        (None, None, false),
    ] {
        let (no, ok) = (told(FIX, no), told(OK, ok));
        assert_eq!((no.is_outdone_by(&ok, 1000.0), ok.is_outdone_by(&no, 1000.0)), (passes, !passes), "{no:?} {ok:?}");
    }
    let (no, ok) = (told(FIX, Some(2000.0)), told(OK, Some(2001.0)));
    assert!(no.is_outdone_by(&ok, 1.0) && !ok.is_outdone_by(&no, 1.0));
    // A no counts from when it was given, an ok from when its review began. One of an older Heel doesn't say the first.
    let review = |kind, said, said_at| Review { kind: Some(kind), said, said_at, at: Some(1000.0), ..Review::default() };
    let of = |said, said_at| Told::of(&review(Kind::Check, Some(said), said_at));
    assert_eq!((of(FIX, Some(5000.0)), of(FIX, None)), (Some(told(FIX, Some(5000.0))), Some(told(FIX, Some(1000.0)))));
    assert_eq!(of(OK, Some(5000.0)), Some(told(OK, Some(1000.0))));
    assert_eq!(Told::given(&review(Kind::Check, Some(OK), Some(5000.0))), Some(told(OK, Some(5000.0))));
    assert_eq!((Told::of(&review(Kind::Diff, Some(OK), None)), Told::of(&review(Kind::Check, None, None))), (None, None));
    // What git has comes back as it was. Anything else is one of which nobody knows the time.
    let kept = |last: Option<&str>| Told::kept(FIX, "abc", last).since;
    assert_eq!(kept(Some(&told(FIX, Some(1_772_409_600_123.0)).line("abc"))), Some(1_772_409_600_123.0));
    for last in [None, Some(""), Some("abc fix "), Some("abc ok 5"), Some("abcd fix 5"), Some("abc fix inf"), Some("abc fix NaN")]
    {
        assert_eq!(kept(last), None, "{last:?}");
    }
    assert_eq!(kept(Some(&told(FIX, None).line("abc"))), None);
}

/// A final check of what is at feat/x by now that waits for git: when it began, and when it said that.
fn waits(w: &World, number: usize, (said, at, said_at): &(Verdict, i64, i64)) {
    let common = w.common();
    let review = json!({"kind": "check", "repo": common, "branch": "feat/x", "commit": w.head("feat/x"), "pane": "", "by": "",
        "at": at, "said": said.word(), "said_at": said_at});
    w.write(&format!("heel/state/reviews/{}-{number}.json", unsafe { libc::getppid() }), &review.to_string());
}

/// Each of them can be the first that git gets, and the ids are in any order. The hook does it at the end of a turn, and may-merge.sh.
#[test]
fn of_those_that_waited_the_later_one_counts() {
    let by_hook = |w: &World| assert_eq!(event(w, Coordinator, "Stop", running(&[])), [] as [Value; 0]);
    let at_a_merge = |w: &World| assert!(is_all_kept(&w.common(), "feat/x"));
    let ways: [&dyn Fn(&World); 2] = [&by_hook, &at_a_merge];
    for (all, passes) in [
        (vec![(OK, 10_000, 20_000), (FIX, 30_000, 40_000)], false),
        (vec![(FIX, 10_000, 20_000), (OK, 30_000, 40_000)], true),
        (vec![(OK, 10_000, 30_000), (FIX, 11_000, 20_000)], false),
        (vec![(OK, 11_000, 20_000), (FIX, 10_000, 30_000)], false),
        (vec![(FIX, 10_000, 20_100), (OK, 20_900, 30_000)], false),
        (vec![(OK, 10_000, 20_000), (FIX, 30_000, 40_000), (OK, 50_000, 60_000)], true),
        (vec![(FIX, 10_000, 20_000), (OK, 30_000, 40_000), (FIX, 35_000, 50_000)], false),
    ] {
        for way in ways {
            for turn in 0..all.len() * 2 {
                let mut order = all.clone();
                order.rotate_left(turn % all.len());
                if turn >= all.len() {
                    order.reverse();
                }
                // All wait together, or first some of them, and the others come when git has those. No one comes before an earlier one.
                for together in 1..=order.len() {
                    let mut comes = order.clone();
                    if together < order.len() {
                        comes.sort_by_key(|(_, _, said_at)| *said_at);
                    }
                    let w = topic();
                    comes[..together].iter().enumerate().for_each(|(number, one)| waits(&w, number, one));
                    way(&w);
                    for (number, one) in comes.iter().enumerate().skip(together) {
                        waits(&w, number, one);
                        way(&w);
                    }
                    assert_eq!((kept(&w), files(&w)), ([false, passes, !passes], vec![]), "{together} of {comes:?}");
                }
            }
        }
    }
}

#[test]
fn one_that_waited_doesnt_undo_what_came_meanwhile() {
    for (first, then) in [(OK, FIX), (FIX, OK)] {
        let w = topic();
        let id = reads(&w, Coordinator, "c1", "check");
        w.with("config-locked");
        assert_eq!(answers(&w, Coordinator, "c1", &format!("verdict: {}", first.word()), false).len(), 1);
        w.without("config-locked");
        reads(&w, Coordinator, "c2", "check");
        answers(&w, Coordinator, "c2", &format!("verdict: {}", then.word()), false);
        let expected = [false, then == OK, then == FIX];
        assert_eq!(kept(&w), expected);
        // A reviewer without the hook runs its command once more, as that has failed. Its ok is over with the no.
        if first == OK {
            assert_eq!(says(&["done", &id, "ok"]), (view::runs_not(&id), 1));
        }
        assert_eq!(event(&w, Coordinator, "Stop", running(&[])), [] as [Value; 0]);
        assert_eq!((kept(&w), files(&w)), (expected, vec![]), "{first:?}");
    }
}

/// Two can wait for each other, and then the later one can be the first that git gets.
#[test]
fn of_two_that_are_given_at_once_the_last_one_counts() {
    for (ok, no, passes) in [(20_000, 20_001, false), (20_000, 20_000, false), (20_001, 20_000, true)] {
        for is_ok_first in [true, false] {
            let w = topic();
            waits(&w, 1, &(OK, 10_000, ok));
            let ok = Review::read(&files(&w).remove(0).1).unwrap();
            let no = Review { said: Some(FIX), said_at: Some(f64::from(no)), ..ok.clone() };
            fs::remove_dir_all(w.folder().join("heel/state/reviews")).unwrap();
            for one in if is_ok_first { [&ok, &no] } else { [&no, &ok] } {
                data::settle("0-1", Some(one)).unwrap();
            }
            // The no counts if that one's reviewer looked before it was there.
            assert_eq!(kept(&w), [false, passes && !is_ok_first, !passes || is_ok_first], "{ok:?}");
        }
    }
    // One given now counts whatever git has of an older Heel.
    let w = topic();
    w.mark("feat/x", "coordSentBack", &w.head("feat/x"));
    reads(&w, Coordinator, "c1", "check");
    answers(&w, Coordinator, "c1", "verdict: ok", false);
    assert_eq!(kept(&w), [false, true, false]);
}

/// Its file is there until then, and what it says next must not go with that.
#[test]
fn a_reviewer_can_say_something_else_while_git_is_asked() {
    for opens in [true, false] {
        let w = topic();
        waits(&w, 1, &(OK, 10_000, 20_000));
        let (name, mut no) = files(&w).remove(0);
        (no["said"], no["said_at"]) = (json!("fix"), json!(40_000));
        let (file, text) = (w.folder().join("heel/state/reviews").join(&name), no.to_string());
        w.with("config-locked");
        let mut tries = 0;
        w.meanwhile(move |files| {
            tries += 1;
            if tries == 3 {
                fs::write(&file, &text).unwrap();
            }
            if tries == 5 && opens {
                files.remove("config-locked");
            }
        });
        assert_eq!(is_all_kept(&w.common(), "feat/x"), opens);
        let left = if opens { vec![] } else { vec![(name, no)] };
        assert_eq!((kept(&w), files(&w)), ([false, false, opens], left));
    }
    // An ok ends the no that waited before it, but not what that one's reviewer says while git is asked.
    for comes in [true, false] {
        let w = topic();
        waits(&w, 1, &(OK, 30_000, 40_000));
        waits(&w, 2, &(FIX, 10_000, 20_000));
        let (name, mut no) = files(&w).into_iter().find(|(_, one)| one["said"] == "fix").unwrap();
        no["said_at"] = json!(50_000);
        let (file, text) = (w.folder().join("heel/state/reviews").join(&name), no.to_string());
        w.with("config-locked");
        let mut tries = 0;
        w.meanwhile(move |files| {
            tries += 1;
            if tries == 3 && comes {
                fs::write(&file, &text).unwrap();
            }
            if tries == 5 {
                files.remove("config-locked");
            }
        });
        assert!(is_all_kept(&w.common(), "feat/x"));
        assert_eq!((kept(&w), files(&w)), ([false, !comes, comes], vec![]));
    }
    // Git takes neither. The one that came first is not written over the other.
    let w = topic();
    let id = reads(&w, Coordinator, "c1", "check");
    let file = w.folder().join(format!("heel/state/reviews/{id}.json"));
    w.with("config-locked");
    w.meanwhile(move |_| {
        let mut no: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        (no["said"], no["said_at"]) = (json!("fix"), json!(9e15));
        fs::write(&file, no.to_string()).unwrap();
    });
    assert_eq!(answers(&w, Coordinator, "c1", "verdict: ok", false).len(), 1);
    assert_eq!(files(&w)[0].1["said"], "fix");
}

/// The user has deleted it. Else its session would say after each turn that it can't be written down.
#[test]
fn nothing_waits_for_a_repository_that_is_gone() {
    let dead = |w: &World| w.folder().join("heel/state/reviews/999999-2.json");
    for said in [OK, FIX] {
        let w = topic();
        waits(&w, 1, &(said.clone(), 10_000, 20_000));
        w.with("config-locked");
        assert_eq!(event(&w, Coordinator, "Stop", running(&[])).len(), 1);
        // One of a session that is gone, too, once the next review clears up.
        w.write("heel/state/reviews/999999-2.json", &files(&w)[0].1.to_string());
        reads(&w, Lead, "a1", "diff");
        assert!(dead(&w).exists());
        fs::remove_dir_all(w.common()).unwrap();
        assert_eq!(event(&w, Coordinator, "Stop", running(&[])), [] as [Value; 0]);
        reads(&w, Lead, "a2", "diff");
        assert!(!dead(&w).exists());
        assert!(files(&w).iter().all(|(_, review)| review["kind"] == "diff"));
        assert_eq!(kept(&w), NOTHING);
    }
}

/// Then a time can lie ahead, and that says nothing about what came first.
#[test]
fn after_the_clock_was_set_back_the_last_answer_counts() {
    let ahead = |w: &World| (w.state().now as i64 + 3600) * 1000;
    for said in [OK, FIX] {
        for other in [OK, FIX] {
            let w = topic();
            let (its, name) = (w.head("feat/x"), if other == OK { "coordChecked" } else { "coordSentBack" });
            w.mark("feat/x", name, &its);
            w.mark("feat/x", "coordVerdict", &format!("{its} {} {}", other.word(), ahead(&w)));
            reads(&w, Coordinator, "c1", "check");
            assert_eq!(answers(&w, Coordinator, "c1", &format!("verdict: {}", said.word()), false), [] as [Value; 0]);
            assert_eq!(kept(&w), [false, said == OK, said == FIX], "{other:?}");
        }
    }
    // An ok that waits from before that is over with the no, also once the clock is where it was.
    for locked in [true, false] {
        let w = topic();
        let at = ahead(&w);
        waits(&w, 1, &(OK, at, at + 9));
        reads(&w, Coordinator, "c1", "check");
        if locked {
            w.with("config-locked");
        }
        answers(&w, Coordinator, "c1", "verdict: fix", false);
        w.without("config-locked");
        w.state().now += 7200.0;
        assert!(is_all_kept(&w.common(), "feat/x"));
        assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]), "{locked}");
    }
    // What git has from before that never counts over a no that waits, either.
    let w = topic();
    let (its, at) = (w.head("feat/x"), ahead(&w));
    w.mark("feat/x", "coordChecked", &its);
    w.mark("feat/x", "coordVerdict", &format!("{its} ok {at}"));
    reads(&w, Coordinator, "c1", "check");
    w.with("config-locked");
    assert_eq!(answers(&w, Coordinator, "c1", "verdict: fix", false).len(), 1);
    w.without("config-locked");
    w.state().now += 7200.0;
    assert!(is_all_kept(&w.common(), "feat/x"));
    assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]));
    // Nor over one that came while an ok waited for its turn, and the clock was set back in between.
    let w = topic();
    waits(&w, 1, &(OK, ahead(&w), ahead(&w) + 9));
    let ok = Review::read(&files(&w).remove(0).1).unwrap();
    waits(&w, 2, &(FIX, 10_000, 20_000));
    data::settle("0-1", Some(&ok)).unwrap();
    assert!(is_all_kept(&w.common(), "feat/x"));
    assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]));
    // Of two that wait, nobody knows which one was first: the no counts. The next check passes.
    for (ok, no) in [(0, 1), (1, 0)] {
        let w = topic();
        let ahead = ahead(&w);
        waits(&w, 1, &(OK, 10_000 + ok * ahead, 20_000 + ok * ahead));
        waits(&w, 2, &(FIX, 10_000 + no * ahead, 20_000 + no * ahead));
        assert!(is_all_kept(&w.common(), "feat/x"));
        assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]), "{ok}");
        reads(&w, Coordinator, "c1", "check");
        answers(&w, Coordinator, "c1", "verdict: ok", false);
        assert_eq!(kept(&w), [false, true, false], "{ok}");
    }
}

/// may-merge.sh can have said yes a moment before.
#[test]
fn a_no_takes_a_yes_for_a_merge_back() {
    for (kind, said, stays) in [("check", FIX, false), ("check", OK, true), ("diff", FIX, true)] {
        let w = topic();
        let yes = format!("heel/state/may-merge/{}", w.head("feat/x"));
        w.write(&yes, "");
        reads(&w, Coordinator, "c1", kind);
        w.with("config-locked");
        answers(&w, Coordinator, "c1", &format!("verdict: {}", said.word()), false);
        assert_eq!(w.folder().join(&yes).exists(), stays, "{kind} {said:?}");
    }
}

/// The later one counts, and ends a no that still waits for git, also if its reviewer began before that was said. But if git can't take
/// it at once either, nobody knows that it came after the no was read: then the no does.
#[test]
fn an_ok_after_the_no_of_another_reviewer_counts_if_git_takes_it() {
    for is_locked in [true, false] {
        let w = topic();
        reads(&w, Coordinator, "b", "check");
        reads(&w, Coordinator, "a", "check");
        w.with("config-locked");
        answers(&w, Coordinator, "a", "verdict: fix", false);
        assert_eq!(kept(&w), [false, false, false]);
        if !is_locked {
            w.without("config-locked");
        }
        w.state().now += 60.0;
        answers(&w, Coordinator, "b", "verdict: ok", false);
        w.without("config-locked");
        assert!(is_all_kept(&w.common(), "feat/x"));
        assert_eq!((kept(&w), files(&w)), ([false, !is_locked, is_locked], vec![]), "{is_locked}");
    }
}

/// An older Heel doesn't say since when what git has counts.
#[test]
fn an_ok_that_waited_doesnt_undo_a_no_of_an_unknown_time() {
    let w = topic();
    w.mark("feat/x", "coordSentBack", &w.head("feat/x"));
    waits(&w, 1, &(OK, 10_000, 20_000));
    assert!(is_all_kept(&w.common(), "feat/x"));
    assert_eq!((kept(&w), files(&w)), ([false, false, true], vec![]));
}

/// The no is one of another session, so this one's hook leaves that to it.
#[test]
fn an_ok_that_waited_doesnt_count_while_a_later_no_waits_too() {
    for (name, other, passes) in [
        ("at", json!(30_000), false),
        ("commit", json!("feat/x@0"), true),
        ("branch", json!("feat/y"), true),
        ("kind", json!("diff"), true),
        ("repo", json!("/other"), true),
    ] {
        let w = topic();
        waits(&w, 1, &(OK, 10_000, 20_000));
        let mut no = files(&w).remove(0).1;
        (no["said"], no["said_at"], no[name]) = (json!("fix"), json!(40_000), other);
        w.write("heel/state/reviews/0-2.json", &no.to_string());
        event(&w, Coordinator, "Stop", running(&[]));
        assert_eq!((kept(&w), files(&w)), ([false, passes, false], vec![("0-2.json".to_owned(), no)]), "{name}");
    }
}

// --- How it ends without one ---

#[test]
fn forgotten_nothing_says_that_it_was_reviewed() {
    let w = topic();
    // A subagent that read the change some other way.
    w.write("coordinator/subagents/agent-c1.jsonl", "{}\n");
    answers(&w, Coordinator, "c1", "verdict: ok", false);
    // A lead that read it itself, without a reviewer.
    Lead.is(&w);
    let text = says(&["diff", "feat/x"]).0;
    w.write("lead.jsonl", &text);
    let mut said = running(&[]);
    said["last_assistant_message"] = json!("verdict: ok");
    event(&w, Lead, "Stop", said);
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
}

#[test]
fn a_worker_can_be_the_reviewer() {
    for (by, kind, then) in [("w2:p1", "diff", true), ("w1:p1", "diff", false), ("", "diff", false), ("w2:p1", "check", false)] {
        let w = topic();
        Lead.is(&w);
        w.state().sets.insert("HERDR_PANE_ID", by.to_owned());
        let text = says(&[kind, "feat/x"]).0;
        w.write("lead.jsonl", &text);
        let main = w.folder().join("lead.jsonl").to_string_lossy().into_owned();
        let stop = json!({"hook_event_name": "Stop", "transcript_path": main, "background_tasks": [], "last_assistant_message": "verdict: ok"});
        assert_eq!(ended(&Event(&stop)), [] as [Value; 0]);
        assert_eq!((kept(&w), open(&w)), ([then, false, false], (0, 0)), "{by} {kind}");
    }
}

#[test]
fn a_stopped_reviewer_ends_it() {
    let w = topic();
    reads(&w, Coordinator, "c1", "check");
    let stop =
        |agent: &str| event(&w, Coordinator, "PostToolUse", json!({"tool_name": "TaskStop", "tool_input": {"task_id": agent}}));
    stop("other");
    event(&w, Coordinator, "PostToolUse", json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": []}}));
    assert_eq!(open(&w), (1, 1));
    stop("c1");
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
}

/// As when all that review.sh printed went into a file.
#[test]
fn a_reviewer_that_never_saw_its_first_line_is_told_of() {
    let w = topic();
    by_lead_without_a_reader(&w);
    let other = || running(&["a1"]);
    // It may be about to see it.
    assert_eq!(event(&w, Lead, "Stop", other()), [] as [Value; 0]);
    assert_eq!(open(&w), (1, 1));
    w.passes(60);
    let told = event(&w, Lead, "Stop", other());
    assert_eq!((told.len(), &told[0]["decision"]), (1, &json!("block")));
    let why = told[0]["reason"].as_str().unwrap();
    assert!(why.starts_with("The review of feat/x at ") && why.contains("run review.sh diff feat/x once more"), "{why}");
    // Once, and it counts for nothing.
    assert_eq!(event(&w, Lead, "Stop", other()), [] as [Value; 0]);
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
    // It would be told at the end of each turn, if it can't be written down that it was.
    by_lead_without_a_reader(&w);
    let folder = w.folder().join("heel/state/reviews");
    let may_write = |mode| fs::set_permissions(&folder, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    may_write(0o500);
    let told = event(&w, Lead, "Stop", running(&[]));
    may_write(0o700);
    assert!(told.iter().all(|told| told["decision"] != "block"), "{told:?}");
    assert_eq!(event(&w, Lead, "Stop", running(&[]))[0]["decision"], "block");
    // Not while it runs and has seen it, nor when the user has stopped all.
    reads(&w, Lead, "a1", "diff");
    w.passes(60);
    assert_eq!(event(&w, Lead, "Stop", other()), [] as [Value; 0]);
    assert_eq!(event(&w, Lead, "Interrupt", running(&[])), [] as [Value; 0]);
    assert_eq!(open(&w), (0, 0));
}

/// As when it didn't see all of it at first. Whatever its verdict, there is one.
#[test]
fn a_reviewer_that_had_it_twice_has_said_it() {
    for verdict in ["ok", "fix"] {
        let w = topic();
        reads(&w, Lead, "a1", "diff");
        reads(&w, Lead, "a1", "diff");
        w.passes(60);
        // It's asked for a verdict, and the older one is still open.
        assert_eq!(answers(&w, Lead, "a1", "Done.", false)[0]["decision"], "block");
        assert_eq!(answers(&w, Lead, "a1", &format!("verdict: {verdict}"), true), [] as [Value; 0]);
        assert_eq!(event(&w, Lead, "Stop", running(&[])), [] as [Value; 0], "{verdict}");
        assert_eq!(open(&w).1, 0);
    }
}

/// As when the first one failed, or never saw its line and began again by itself.
#[test]
fn a_verdict_of_another_reviewer_counts_too() {
    for (by, kind, verdict) in
        [(Lead, "diff", "ok"), (Lead, "diff", "fix"), (Coordinator, "check", "ok"), (Coordinator, "check", "fix")]
    {
        let w = topic();
        by.is(&w);
        assert_eq!(says(&[kind, "feat/x"]).1, 0);
        reads(&w, by, "a2", kind);
        assert_eq!(answers(&w, by, "a2", &format!("verdict: {verdict}"), false), [] as [Value; 0]);
        w.passes(60);
        assert_eq!(event(&w, by, "Stop", running(&[])), [] as [Value; 0], "{kind} {verdict}");
        assert_eq!(open(&w).1, 0);
        // Not for the commit after it.
        w.commit("feat/x");
        assert_eq!(says(&[kind, "feat/x"]).1, 0);
        assert_eq!(event(&w, by, "Stop", running(&[]))[0]["decision"], "block", "{kind} {verdict}");
    }
}

#[test]
fn what_is_told_comes_in_one_answer() {
    let one = json!({"decision": "block", "reason": "a"});
    let all = in_one(vec![one.clone(), json!({"systemMessage": "b"}), json!({"decision": "block", "reason": "c"})]);
    assert_eq!(all, Some(json!({"decision": "block", "reason": "a\nc", "systemMessage": "b"})));
    assert_eq!((in_one(vec![one.clone()]), in_one(vec![])), (Some(one), None));
}

/// Its lead has a review, and nobody has seen its id.
fn by_lead_without_a_reader(w: &World) {
    Lead.is(w);
    let (text, status) = says(&["diff", "feat/x"]);
    assert_eq!(status, 0, "{text}");
}

#[test]
fn one_that_failed_ends_with_the_turn() {
    let w = topic();
    for how in ["Stop", "StopFailure", "Interrupt"] {
        reads(&w, Lead, "a1", "diff");
        event(&w, Lead, how, running(&["a1"]));
        assert_eq!(open(&w), (1, 1), "{how}: in the background it goes on");
        event(&w, Lead, how, json!({}));
        assert_eq!(open(&w), (1, 1), "{how}: it can't tell");
        w.passes(60);
        event(
            &w,
            Lead,
            how,
            json!({"background_tasks": [{"id": "a1", "status": "completed"}, {"id": "other", "status": "running"}]}),
        );
        assert_eq!(open(&w), (0, 0), "{how}");
    }
    reads(&w, Lead, "a1", "diff");
    event(&w, Lead, "SessionEnd", json!({}));
    assert_eq!((kept(&w), open(&w)), (NOTHING, (0, 0)));
    assert_eq!(files(&w), []);
}

#[test]
fn two_at_once_do_not_end_each_other() {
    let w = topic();
    let ids = [("a1", Lead, "diff"), ("c1", Coordinator, "check"), ("c2", Coordinator, "check")];
    let ids = ids.map(|(agent, by, kind)| reads(&w, by, agent, kind));
    assert!(ids[1] != ids[2] && open(&w) == (3, 3));
    answers(&w, Lead, "a1", "verdict: ok", false);
    assert_eq!((kept(&w), open(&w)), ([true, false, false], (2, 2)));
    answers(&w, Coordinator, "c2", "verdict: fix", false);
    w.state().now += 1.0;
    answers(&w, Coordinator, "c1", "verdict: ok", false);
    assert_eq!((kept(&w), open(&w)), ([true, true, false], (0, 0)));
}

#[test]
fn after_a_restart_of_herdr_the_verdict_is_still_kept() {
    let w = topic();
    reads(&w, Coordinator, "c1", "check");
    w.agent("w1:p1", json!({"tokens": {}}));
    answers(&w, Coordinator, "c1", "verdict: ok", false);
    assert_eq!((kept(&w), open(&w)), ([false, true, false], (0, 0)));
}
