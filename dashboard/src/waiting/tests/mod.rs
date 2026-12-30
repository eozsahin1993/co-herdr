//! What waiting.sh goes by, and how it says it. What it finds in a repository, and what it keeps there, is in tests/test-waiting.sh, with
//! the real git.

use super::logic::{call, name_now, said, Call, Merge, Said, Stands, Wait};
use super::view::{fact, line, USAGE};
use crate::shared::pull::Pull;
use crate::time::parse;
use serde_json::{json, Value};
use std::{fs, slice};

#[test]
fn only_these_words_mean_something() {
    assert_eq!((call(&[]), call(&["--all"]), call(&["--facts"])), (Some(Call::Next), Some(Call::All), Some(Call::Facts)));
    assert_eq!(call(&["--of", "feat/x"]), Some(Call::Of("feat/x")));
    for wrong in [&["--of"][..], &["feat/x"], &["--all", "--facts"], &["--of", "feat/x", "feat/y"]] {
        assert_eq!(call(wrong), None, "{wrong:?}");
    }
}

#[test]
fn a_branch_is_found_by_the_name_that_it_had() {
    let is_here = |branch: &str| branch != "feat/gone";
    let now = |named: &[(&'static str, &str)]| name_now("feat/x", named, is_here);
    assert_eq!(now(&[]), "feat/x");
    assert_eq!(now(&[("feat/new", "feat/x"), ("feat/y", "feat/y")]), "feat/new");
    // One that is still called so is that one, whoever else says that it was: a branch copied from it does.
    assert_eq!(now(&[("feat/x", "feat/x"), ("feat/copy", "feat/x")]), "feat/x");
    assert_eq!(now(&[("feat/gone", "feat/x")]), "feat/x");
}

/// One as GitHub has it: its commit, and the hours of that day at which it was merged and closed.
fn pull(head: &str, merged: Option<u32>, closed: Option<u32>) -> Value {
    let at = |hour: Option<u32>| hour.map_or(Value::Null, |hour| json!(format!("2026-03-10T{hour:02}:00:00Z")));
    let as_it_was = merged.map_or(Value::Null, |_| json!({"oid": format!("{head}-merged")}));
    json!({"number": 1, "headRefOid": head, "mergedAt": at(merged), "closedAt": at(closed), "mergeCommit": as_it_was, "baseRefName": "main"})
}

/// What they say of a branch that something has waited for since noon. The one at the commit "same" was about it, whenever it ended.
fn says(all: &[Value]) -> Said {
    let noon = parse("2026-03-10T12:00:00Z").unwrap();
    said(all.iter().map(Pull::new).collect(), noon, |head, _| head == "same")
}

fn merged(commit: &str, hour: u32) -> Said {
    let at = parse(&format!("2026-03-10T{hour:02}:00:00Z")).unwrap();
    Said::Merged(Merge { commit: commit.into(), at, into: "main".into() })
}

#[test]
fn its_pull_requests_say_how_it_stands() {
    let (open, old, late) = (pull("a", None, None), pull("b", Some(9), Some(9)), pull("c", Some(14), Some(14)));
    assert_eq!(says(&[]), Said::Nothing);
    assert_eq!(says(slice::from_ref(&open)), Said::Open);
    // One of an earlier branch of that name tells nothing of this one.
    assert_eq!(says(slice::from_ref(&old)), Said::Nothing);
    assert_eq!(says(&[old.clone(), open.clone()]), Said::Open);
    assert_eq!(says(&[late.clone(), pull("d", Some(13), Some(13)), old]), merged("c-merged", 14));
    // Merged counts more than one that is open for more of it.
    assert_eq!(says(&[open.clone(), late]), merged("c-merged", 14));
    assert_eq!(says(&[pull("same", Some(9), Some(9))]), merged("same-merged", 9));
    // Closed without a merge, now or before that was about another one.
    assert_eq!(says(&[pull("a", None, Some(13))]), Said::Closed);
    assert_eq!(says(&[pull("a", None, Some(11))]), Said::Nothing);
    assert_eq!(says(&[pull("same", None, Some(11))]), Said::Closed);
    assert_eq!(says(&[pull("a", None, Some(13)), open]), Said::Open);
}

#[test]
fn a_fork_says_nothing_and_a_merge_can_have_no_commit_of_its_own() {
    let mut one = pull("a", Some(14), Some(14));
    one["mergeCommit"] = Value::Null;
    assert_eq!(says(&[one.clone()]), merged("a", 14));
    one["isCrossRepository"] = json!(true);
    assert_eq!(says(&[one]), Said::Nothing);
}

#[test]
fn it_says_what_to_do_with_each() {
    let wait =
        |stands| Wait { branch: "feat/b".into(), name: "feat/old".into(), other: "feat/a".into(), stands, was_known: false };
    let says = |stands| line(&wait(stands), false);
    let go = says(Stands::Merged("c1".into())).unwrap();
    assert!(go.starts_with("go    feat/b                           it waited for feat/a, which is merged now: "), "{go}");
    assert!(go.ends_with("Or if it needs to wait no longer: topic.sh feat/b go"), "{go}");
    for (stands, why) in [(Stands::Closed, "pull request was closed"), (Stands::Gone, "branch is gone")] {
        let ask = says(stands).unwrap();
        let start =
            format!("ask   feat/b                           it waits for feat/a, whose {why} without a merge: ask the user");
        assert!(ask.starts_with(&start), "{ask}");
    }
    for stands in [Stands::Open, Stands::Unknown] {
        assert_eq!(says(stands.clone()), None);
        assert_eq!(line(&wait(stands), true).unwrap(), "still feat/b                           it waits until feat/a is merged");
    }
    assert_eq!((says(Stands::Over), line(&wait(Stands::Over), true)), (None, None));
    assert_eq!(fact(&wait(Stands::Over)), "feat/b\tfeat/a\tover");
}

#[test]
fn the_usage_is_at_the_top_of_the_script() {
    let script = fs::read_to_string(crate::clone().join("skills/heel-watch/waiting.sh")).unwrap();
    let there: Vec<&str> =
        script.lines().filter_map(|line| line.strip_prefix("# ")).filter(|line| line.starts_with("  waiting.sh")).collect();
    assert_eq!(there.join("\n"), USAGE);
}
