//! queue.sh in a made-up world. What start-lead.sh puts there and takes off is in lead/tests/, and all that needs the real git or a
//! process that is killed in dashboard/tests/program/queue.rs.

use super::{brief, drop, first, list, view};
use crate::ask::{lock, queue};
use crate::repo::Repo;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};
use std::fs;

/// With a limit of 1, and a lead that is so.
fn world(status: &str) -> World {
    let w = World::new();
    w.settings("- Workers: 1");
    w.topic("w1", "feat/a", status);
    w
}

fn entry(branch: &str) -> Value {
    json!({"branch": branch, "at": BEGIN, "brief": format!("do {branch}")})
}

/// With one blank for many.
fn lines(next: bool) -> Vec<String> {
    let lines = list(&Repo::here().unwrap(), next).unwrap();
    lines.iter().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

fn queued() -> Vec<String> {
    queue::read().unwrap().into_iter().filter_map(|entry| entry.branch).collect()
}

/// What each line begins with.
fn todo(next: bool) -> Vec<String> {
    lines(next).iter().map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect()
}

/// Who it is that starts one, as start-lead.sh writes it down: this process.
fn me() -> String {
    let me = std::process::id();
    format!("{me} {}", lock::started(me.try_into().unwrap()).unwrap())
}

/// The folder of the worktree of a topic, as herdr would make it.
fn worktree(w: &World, name: &str) -> String {
    let folder = w.folder().join(".herdr/worktrees/app").join(name);
    fs::create_dir_all(&folder).unwrap();
    folder.to_string_lossy().into_owned()
}

/// The user types that to a lead, as Claude Code records it, five seconds after BEGIN.
fn typed(w: &World, name: &str, text: &str) {
    let folder = worktree(w, name);
    let line = json!({"type": "user", "timestamp": "2026-03-10T00:00:05.250Z", "cwd": folder, "message": {"content": [{"type": "text", "text": text}]}});
    let dashes = folder.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    w.write(&format!(".claude/projects/{dashes}/two.jsonl"), &format!("{line}\n"));
}

/// The columns are as wide as they were, as coordinators read them.
#[test]
fn each_line_says_what_to_do_and_why() {
    let w = world("working");
    w.queue(&json!([entry("fix/x")]));
    let place = Repo::here().unwrap();
    assert_eq!(list(&place, false).unwrap(), [format!("queue fix/x{}limited by Busy at once (1)", " ".repeat(28))]);
    assert!(list(&place, true).unwrap().is_empty());
    w.agent("w1:p1", json!({"agent_status": "idle"}));
    for next in [false, true] {
        assert_eq!(lines(next), ["start fix/x there's a place for it now: start-lead.sh fix/x, which has its brief"]);
    }
}

/// It's all that is known of it, for as long as nobody writes its brief.
#[test]
fn one_without_its_brief_says_so() {
    let w = world("working");
    w.queue(&json!([{"branch": "fix/x", "at": BEGIN, "brief": ""}]));
    let how = "start-lead.sh fix/x --brief <file>";
    assert_eq!(lines(false), [format!("queue fix/x limited by Busy at once (1), and its brief isn't kept yet: {how}")]);
    w.agent("w1:p1", json!({"agent_status": "done"}));
    let why = "there's a place for it now, but its brief was never kept: write it, or ask the user again, then";
    assert_eq!(lines(true), [format!("start fix/x {why} {how}")]);
    assert_eq!(brief("fix/x").unwrap_err(), "fix/x is queued without a brief");
}

#[test]
fn as_many_can_start_as_there_are_places() {
    let w = world("blocked");
    w.queue(&json!([entry("fix/x"), entry("fix/y"), entry("fix/z")]));
    assert_eq!(todo(false), ["queue fix/x", "queue fix/y", "queue fix/z"]);
    w.settings("- Workers: 3");
    assert_eq!(todo(false), ["start fix/x", "start fix/y", "queue fix/z"]);
    assert_eq!(todo(true), ["start fix/x", "start fix/y"]);
    // Its workers count too, and nobody of another project.
    w.in_tab("w1", 2, "feat-a-tests", "working");
    w.goes_to("other");
    w.topic("w9", "feat/b", "working");
    w.goes_to("app");
    assert_eq!(todo(true), ["start fix/x"]);
    // More than may be, as after the limit was lowered.
    w.settings("- Workers: 1");
    assert!(todo(true).is_empty());
    w.settings("- Workers: none");
    assert_eq!(todo(true).len(), 3);
}

/// Then it has a place already, and the next one gets no other.
#[test]
fn one_whose_lead_is_there_without_its_brief_waits_for_that() {
    let w = world("idle");
    w.settings("- Workers: 2");
    w.queue(&json!([entry("fix/x"), entry("fix/y"), entry("fix/z")]));
    w.topic("w2", "fix/x", "blocked");
    let sends = "start-lead.sh fix/x sends it";
    let x = |why: &str, once: &str| format!("queue fix/x its lead {why}, and doesn't have its brief yet: once {once}, {sends}");
    assert_eq!(lines(false)[0], x("waits for an answer", "that is answered"));
    assert_eq!(todo(false), ["queue fix/x", "start fix/y", "queue fix/z"]);
    w.agent("w2:p1", json!({"agent_status": "working"}));
    assert_eq!(lines(false)[0], x("works on something else", "that turn is over"));
    w.agent("w2:p1", json!({"agent_status": "done"}));
    assert_eq!(todo(false), ["start fix/x", "start fix/y", "queue fix/z"]);
}

/// herdr's names count for all projects.
#[test]
fn a_lead_of_another_project_with_that_name_is_not_its() {
    let w = world("idle");
    w.queue(&json!([entry("fix/x")]));
    w.goes_to("other");
    w.topic("w9", "fix/x", "blocked");
    w.goes_to("app");
    assert_eq!(todo(false), ["start fix/x"]);
}

/// It has a place while it's being started, and only then.
#[test]
fn one_that_is_being_started_counts() {
    let w = world("idle");
    let mut x = entry("fix/x");
    x["by"] = json!(me());
    w.queue(&json!([x, entry("fix/y")]));
    assert_eq!(lines(false), ["queue fix/x it's being started now", "queue fix/y limited by Busy at once (1)"]);
    // Nor is it taken off meanwhile, whatever is known of its lead.
    typed(&w, "fix-x", "do fix/x");
    assert_eq!((todo(false).len(), queued().len()), (2, 2));
    // It was killed, and its number is another one's by now.
    x["by"] = json!(format!("{} then", std::process::id()));
    w.queue(&json!([x, entry("fix/y")]));
    assert_eq!(todo(false), ["start fix/y"]);
}

#[test]
fn a_start_that_was_cut_off_goes_on() {
    let w = world("idle");
    w.queue(&json!([entry("fix/x")]));
    worktree(&w, "fix-x");
    let how = "start-lead.sh fix/x goes on with it. If its lead has all it needs by now: queue.sh drop fix/x";
    assert_eq!(lines(true), [format!("start fix/x its start was cut off before it had its brief: {how}")]);
}

/// Its lead was started in another way, by one who forgot the queue.
#[test]
fn one_whose_lead_has_the_brief_already_is_taken_off() {
    let w = world("working");
    let all = json!([{"branch": "fix/x", "at": BEGIN, "brief": "From the coordinator:\n\n> x \"50%\"\n"}, entry("fix/y"), entry("fix/z")]);
    w.queue(&all);
    // In other words around it, and with other blanks. The lead can be gone by now.
    typed(&w, "fix-x", "Here it is: From the  coordinator: > x \"50%\" Go on");
    typed(&w, "fix-y", "do fix, but only the start of it");
    assert_eq!(todo(false), ["queue fix/y", "queue fix/z"]);
    assert_eq!(queued(), ["fix/y", "fix/z"]);
    // Not by what was said before it was queued.
    let mut later = all.clone();
    later[0]["at"] = json!(BEGIN + 60.0);
    w.queue(&later);
    assert_eq!(todo(false).len(), 3);
}

/// The note alone is enough, for an agent without a record of its own.
#[test]
fn one_that_was_sent_is_taken_off() {
    let w = world("idle");
    let mut x = entry("fix/x");
    x["sent"] = json!(true);
    w.queue(&json!([x, entry("fix/y")]));
    assert_eq!((todo(true), queued()), (vec!["start fix/y".to_owned()], vec!["fix/y".to_owned()]));
}

/// The user can have typed something there. Only without a brief there is nothing to lose.
#[test]
fn that_a_lead_works_or_has_committed_something_says_nothing_of_its_brief() {
    let w = world("idle");
    let without = |branch: &str| json!({"branch": branch, "at": BEGIN});
    let log = |w: &World, line: &str| {
        w.branch("fix/x", |branch| branch.log = vec!["branch: Created from HEAD".to_owned(), line.to_owned()])
    };
    w.settings("- Workers: none");
    w.topic("w2", "fix/x", "working");
    w.queue(&json!([entry("fix/x"), without("fix/y")]));
    log(&w, "commit: work");
    assert_eq!((todo(false).len(), queued().len()), (2, 2));
    w.queue(&json!([without("fix/x"), without("fix/y")]));
    assert_eq!(queued().len(), 2);
    assert_eq!((todo(false), queued()), (vec!["start fix/y".to_owned()], vec!["fix/y".to_owned()]));
    w.agent("w2:p1", json!({"agent_status": "idle"}));
    for (line, left) in [("commit (amend): work", 1), ("reset: moving to commit", 2)] {
        log(&w, line);
        w.queue(&json!([without("fix/x"), without("fix/y")]));
        assert_eq!((todo(false).len(), queued().len()), (left, left), "{line}");
    }
}

#[test]
fn the_user_can_put_one_first_or_drop_it() {
    let w = world("working");
    w.queue(&json!([entry("fix/x"), entry("fix/y"), entry("fix/z")]));
    assert_eq!(first("fix/z").unwrap(), "fix/z goes first");
    assert_eq!(queued(), ["fix/z", "fix/x", "fix/y"]);
    assert_eq!(drop("fix/x").unwrap(), "fix/x isn't queued any more");
    assert_eq!(queued(), ["fix/z", "fix/y"]);
    for gone in [drop("fix/x"), first("fix/x"), brief("fix/x")] {
        assert_eq!(gone.unwrap_err(), "fix/x isn't queued");
    }
    assert_eq!(brief("fix/y").unwrap(), "do fix/y");
    drop("fix/y").unwrap();
    drop("fix/z").unwrap();
    assert!(queue::file().is_some_and(|file| !file.exists()));
}

/// Nor is herdr asked.
#[test]
fn without_a_queue_there_is_nothing_to_say() {
    let w = world("idle");
    assert!(lines(false).is_empty());
    assert_eq!(drop("fix/x").unwrap_err(), "fix/x isn't queued");
    w.queue(&json!([]));
    fs::write(queue::file().unwrap(), "").unwrap();
    assert!(lines(false).is_empty());
    assert_eq!((w.called("herdr"), w.called("workspace.")), (0, 0));
}

/// Nothing can start by what isn't known.
#[test]
fn what_cant_be_read_is_said() {
    let w = world("idle");
    w.queue(&json!([entry("fix/x")]));
    let place = Repo::here().unwrap();
    w.with("herdr-down");
    let failed = list(&place, true).unwrap_err();
    assert!(failed.starts_with("herdr workspace list: "), "{failed}");
    assert_eq!(queued(), ["fix/x"]);
    w.without("herdr-down");
    fs::remove_file(w.folder().join("heel/projects/app.md")).unwrap();
    fs::create_dir(w.folder().join("heel/projects/app.md")).unwrap();
    assert_eq!(list(&place, true).unwrap_err(), "can't read Workers in the settings of app");
    w.write("heel/state/queue.abc.json", "[{");
    let failed = [list(&place, false).unwrap_err(), drop("fix/x").unwrap_err()];
    assert!(failed.iter().all(|failed| failed.starts_with("can't read the queued topics in")), "{failed:?}");
}

#[test]
fn the_usage_is_at_the_top_of_the_script() {
    let script = fs::read_to_string(crate::clone().join("skills/heel-kickoff/queue.sh")).unwrap();
    let there: Vec<&str> =
        script.lines().filter_map(|line| line.strip_prefix("# ")).filter(|line| line.starts_with("  queue.sh")).collect();
    assert_eq!(there.join("\n"), view::USAGE);
}
