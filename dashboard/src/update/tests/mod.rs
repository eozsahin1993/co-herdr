//! What an update goes to, and what it says. With the real git, install.sh and programs it is in tests/checks/version.rs.

use super::logic::{self, builds, call, follows, newest_ready, Builds, Commit, Follow, Got, Wrong};
use super::view;
use serde_json::json;

#[test]
fn it_takes_one_flag() {
    assert_eq!(call(&[]), Ok(None));
    assert_eq!(call(&[""]), Ok(None));
    assert_eq!(call(&["--main"]), Ok(Some(Follow::Main)));
    assert_eq!(call(&["--release"]), Ok(Some(Follow::Releases)));
    assert_eq!(call(&["v0.4.0"]), Err(Wrong::Word("v0.4.0")));
    assert_eq!(call(&["--main", "--release"]), Err(Wrong::More("--release")));
    assert_eq!(view::wrong(&Wrong::Word("now")), "heel: update doesn't know now. See: heel help update");
    assert_eq!(view::wrong(&Wrong::More("now")), "heel: update takes one flag, not also now. See: heel help update");
}

#[test]
fn what_is_checked_out_says_what_it_follows() {
    assert_eq!(follows(Some("main"), false), Some(Follow::Main));
    assert_eq!(follows(Some("main"), true), Some(Follow::Main));
    assert_eq!(follows(None, true), Some(Follow::Releases));
    // A commit of its own, or a branch, also where that is at a version.
    assert_eq!(follows(None, false), None);
    assert_eq!(follows(Some("feat/mine"), true), None);
}

#[test]
fn a_machine_without_a_ready_made_program_doesnt_wait_for_one() {
    let said = "getting  Heel's program\nmissing  Heel's program: why\n         What to do\n";
    assert_eq!(logic::got(Some(0), said), Got::It);
    assert_eq!(logic::got(Some(3), said), Got::It);
    assert_eq!(logic::got(Some(4), said), Got::NotYet("missing  Heel's program: why".to_owned()));
    assert_eq!(logic::got(Some(1), "bash: odd\n"), Got::Cant("bash: odd".to_owned()));
    assert_eq!(logic::got(None, ""), Got::Cant(String::new()));
}

fn commits(of: &[(&str, &str)]) -> Vec<Commit> {
    of.iter().map(|(commit, sources)| ((*commit).to_owned(), Some((*sources).to_owned()))).collect()
}

#[test]
fn it_goes_to_the_newest_commit_that_has_its_program() {
    let new = commits(&[("d", "3"), ("c", "2"), ("b", "2"), ("a", "1")]);
    let mut asked = vec![];
    let newest = newest_ready(&new, Some("here"), |commit| {
        asked.push(commit.to_owned());
        if commit == "a" {
            Got::It
        } else {
            Got::NotYet(commit.to_owned())
        }
    });
    assert_eq!(newest, Ok("a".to_owned()));
    assert_eq!(asked, ["d", "c", "a"]); // b has the same sources as c, so the same program
}

#[test]
fn without_one_it_stays_where_it_may() {
    let new = commits(&[("b", "2"), ("a", "1")]);
    let not_yet = |commit: &str| Got::NotYet(commit.to_owned());
    assert_eq!(newest_ready(&new, Some("here"), not_yet), Ok("here".to_owned()));
    // From a branch of one's own there is nothing to stay at. The reason is that of the newest.
    assert_eq!(newest_ready(&new, None, not_yet), Err(Got::NotYet("b".to_owned())));
    // What can't be had isn't passed over for an older one.
    let cant = Got::Cant("offline".to_owned());
    assert_eq!(newest_ready(&new, Some("here"), |_| cant.clone()), Err(cant.clone()));
    // Which files a commit has can be unknown. Then it's asked for by itself.
    let new = vec![("b".to_owned(), None), ("a".to_owned(), None)];
    let one = |commit: &str| if commit == "a" { Got::It } else { Got::NotYet(String::new()) };
    assert_eq!(newest_ready(&new, None, one), Ok("a".to_owned()));
}

#[test]
fn github_says_how_it_gets_on() {
    let new = ["b".to_owned(), "c".to_owned()];
    let run = |commit: &str, status: &str, conclusion: Option<&str>| json!({"head_sha": commit, "status": status, "conclusion": conclusion});
    let says = |runs: &[serde_json::Value]| builds(&json!({ "workflow_runs": runs }), &new);
    let failed = run("b", "completed", Some("failure"));
    assert_eq!(says(&[failed.clone(), run("c", "queued", None)]), Some(Builds::Runs));
    assert_eq!(says(&[failed, run("c", "completed", Some("success"))]), Some(Builds::Failed));
    assert_eq!(says(&[run("c", "completed", Some("skipped"))]), Some(Builds::None));
    assert_eq!(says(&[run("a", "in_progress", None)]), Some(Builds::None)); // of another commit
    assert_eq!(builds(&json!({"message": "rate limit"}), &new), None);
}

#[test]
fn it_says_how_it_went() {
    let (before, now) = ("Heel 0.4.0", "Heel 0.5.0");
    let coming = view::coming(None);
    assert_eq!(view::done(before, before, None, Some("v0.4.0")), "up to date: Heel 0.4.0");
    assert_eq!(view::done(before, before, Some(coming), None), format!("still at Heel 0.4.0. {coming}"));
    assert_eq!(view::done(before, now, Some(coming), None), format!("updated to Heel 0.5.0, from: Heel 0.4.0. {coming}"));
    let news = "https://github.com/eozsahin1993/herdr-heel/releases/tag/v0.5.0";
    let updated = format!("updated to Heel 0.5.0, from: Heel 0.4.0\nwhat's new: {news}");
    assert_eq!(view::done(before, now, None, Some("v0.5.0")), updated);
    assert!(logic::is_news("linked   ~/.local/bin/heel") && !logic::is_news("ok       ~/.local/bin/heel"));
}
