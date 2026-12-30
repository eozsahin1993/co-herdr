//! tell-agent.sh in a made-up world. What the hook does with it is in dashboard/src/hook/tests/orders.rs, and both together with the real
//! scripts in tests/test-tell-agent.sh.

use super::data::Its;
use super::logic::from;
use super::{tells, No, Told};
use crate::ask::turns;
use crate::shared::turn::{Notes, Order};
use crate::world::{World, BEGIN};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const TEXT: &str = "From the coordinator: do it";

/// The lead of feat/x in that state, with a hook, and that in its file.
fn lead(status: &str, orders: &Value) -> (World, PathBuf) {
    let w = World::new();
    w.topic("w1", "feat/x", status);
    w.agent("w1:p1", json!({"cwd": w.tree("feat/x"), "agent": "claude"}));
    let all = json!({"version": 1, "agent": "feat-x", "role": "lead", "pid": std::process::id(), "orders": orders});
    w.notes("feat/x", "feat-x", &all.to_string());
    let file = PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json");
    (w, file)
}

fn orders(file: &Path) -> Vec<Order> {
    let Notes::Some(record) = turns::notes(file) else { panic!("it can't be read") };
    record.orders
}

/// The number, whether it's kept, and whether it was read.
fn all(file: &Path) -> Vec<(i64, bool, bool)> {
    orders(file).iter().map(|order| (order.n.unwrap(), order.kept, order.read.is_some())).collect()
}

fn typed(w: &World) -> usize {
    w.called("herdr agent prompt feat-x")
}

/// While this waits, its hook sees what was typed.
fn is_seen(w: &World, file: &Path) {
    let file = file.to_owned();
    w.meanwhile(move |_| {
        let mut all: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        all["orders"].as_array_mut().unwrap().iter_mut().for_each(|order| order["read"] = json!(BEGIN));
        fs::write(&file, all.to_string()).unwrap();
    });
}

#[test]
fn it_says_who_its_from_once() {
    for (is_a_lead, text, said) in [
        (false, "do it", TEXT),
        (false, "\n From the coordinator: do it\n", TEXT),
        (true, "do it", "From your lead: do it"),
        (true, "From your lead: do it", "From your lead: do it"),
        (true, TEXT, "From your lead: From the coordinator: do it"),
    ] {
        assert_eq!(from(is_a_lead, text), said);
    }
}

#[test]
fn an_idle_one_has_read_it_or_not() {
    let (w, file) = lead("idle", &json!([{"n": 3, "read": 5}, {"n": 4, "text": "a"}]));
    is_seen(&w, &file);
    assert_eq!(tells("feat-x", TEXT), Ok(Told::Read));
    assert_eq!(w.called("herdr agent prompt feat-x From the coordinator: do it"), 1);
    // In place of what was read before.
    assert_eq!(all(&file), [(4, false, true), (5, false, true)]);
    let (w, file) = lead("done", &json!([]));
    assert_eq!(tells("feat-x", TEXT), Err(No::Unread));
    assert_eq!((typed(&w), all(&file)), (1, vec![(1, false, false)]));
    assert_eq!((orders(&file)[0].text.as_deref(), orders(&file)[0].at), (Some(TEXT), Some(BEGIN)));
    assert!((9.9..11.0).contains(&(w.state().now - BEGIN)), "it waits for ten seconds");
}

#[test]
fn one_that_works_gets_to_it_by_itself() {
    let (w, file) = lead("working", &json!([]));
    assert_eq!(tells("feat-x", TEXT), Ok(Told::Queued));
    assert_eq!((typed(&w), all(&file)), (1, vec![(1, false, false)]));
}

/// Before that, or just as it's typed.
#[test]
fn for_a_blocked_one_its_kept() {
    let (w, file) = lead("blocked", &json!([]));
    assert_eq!(tells("feat-x", TEXT), Ok(Told::Kept));
    assert_eq!((typed(&w), all(&file)), (0, vec![(1, true, false)]));
    let (w, file) = lead("idle", &json!([]));
    w.says("prompt-fails", "blocked");
    assert_eq!(tells("feat-x", TEXT), Ok(Told::Kept));
    assert_eq!((typed(&w), all(&file)), (1, vec![(1, true, false)]));
}

/// So nobody gives it that later, when it has been told again.
#[test]
fn what_couldnt_be_sent_isnt_kept() {
    let (w, file) = lead("idle", &json!([{"n": 1, "kept": true}]));
    w.with("prompt-fails");
    assert_eq!(tells("feat-x", TEXT), Err(No::Failed("herdr agent prompt: agent_blocked".to_owned())));
    assert_eq!(all(&file), [(1, true, false)]);
    assert_eq!(tells("feat-y", TEXT), Err(No::Gone));
    // herdr has it no more once it's written down.
    let (w, file) = lead("idle", &json!([]));
    w.says("herdr-misses", "1");
    assert_eq!(tells("feat-x", TEXT), Err(No::Gone));
    assert_eq!((typed(&w), all(&file)), (0, vec![]));
}

/// Its hook gave it that, right after it was written down.
#[test]
fn it_never_gets_it_twice() {
    let (_w, file) = lead("idle", &json!([]));
    let its = Its::find("feat-x").unwrap();
    let n = its.writes(TEXT).unwrap();
    assert_eq!(its.unless_read(n, |order| order.kept = false), Ok(true));
    turns::change(&file, |record| record.orders[0].read = Some(BEGIN)).unwrap();
    assert_eq!(its.unless_read(n, |order| order.kept = true), Ok(false));
    assert_eq!(its.has_no(n, No::Gone), Ok(Told::Read));
    assert_eq!(all(&file), [(1, false, true)]);
}

/// As the first one can be lost. Else its hook would give it that too.
#[test]
fn the_same_again_takes_the_place_of_the_first() {
    let (_w, file) = lead("blocked", &json!([{"n": 1, "text": "a", "kept": true}]));
    for n in [2, 3] {
        assert_eq!(tells("feat-x", TEXT), Ok(Told::Kept));
        assert_eq!(all(&file), [(1, true, false), (n, true, false)]);
    }
}

/// It was kept, and so came before the first one. When that comes, its hook has to say which was later.
#[test]
fn what_was_read_stays_while_an_earlier_one_can_come() {
    let (_w, file) = lead("working", &json!([{"n": 1, "read": 5}, {"n": 2, "text": "a"}, {"n": 3, "text": "b", "read": 6}]));
    assert_eq!(tells("feat-x", TEXT), Ok(Told::Queued));
    assert_eq!(all(&file), [(2, false, false), (3, false, true), (4, false, false)]);
}

/// Then nobody would ever say that it was read.
#[test]
fn without_a_hook_its_just_typed() {
    for pid in [json!(null), json!(0)] {
        let (w, file) = lead("blocked", &json!([]));
        w.notes("feat/x", "feat-x", &json!({"version": 1, "pid": pid}).to_string());
        assert_eq!(tells("feat-x", TEXT), Ok(Told::Typed));
        assert_eq!((typed(&w), all(&file)), (1, vec![]));
    }
}
