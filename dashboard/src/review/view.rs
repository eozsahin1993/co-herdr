//! What review.sh and its hook say.

use super::logic::begins;
use crate::shared::pull::{Outcome, Words};
use crate::shared::review::{Kind, Review};

/// As at the top of mod.rs.
pub const USAGE: &str = "  review.sh diff [<branch>]     for a lead's reviewer: the commits and the diff, as they are here
  review.sh check <branch>      for the coordinator's final check: the same as pushed, with the pull request
  review.sh done <id> <verdict> ends it with ok or fix, or with none if there was no answer. In Claude
                                Code hook.sh does that. Elsewhere the reviewer: `diff` and `check` say so";

/// Nobody has to say any more that a review runs: the reviewer reads the change with review.sh, and that says it.
pub fn does_nothing(at_its_end: bool, review: &str) -> String {
    if at_its_end {
        return "This does nothing any more: review.sh, which the reviewer runs, keeps what was reviewed.".to_owned();
    }
    format!(
        "This does nothing any more. Tell the reviewer to read the change with this, which also shows it in the report and keeps the commit:
  a lead's reviewer: {review} diff <branch>
  the coordinator's final check: {review} check <branch>. Without it, may-merge.sh says no"
    )
}

pub fn no_name(branch: &str) -> String {
    format!("{branch} is no name of a branch")
}

pub fn no_branch(branch: &str) -> String {
    format!("there is no branch {branch}, here or on GitHub")
}

pub fn no_default(branch: &str) -> String {
    format!("can't find the default branch {branch}")
}

pub fn is_coordinators(branch: &str) -> String {
    format!("the final check is the coordinator's: a lead has its change reviewed with: review.sh diff {branch}")
}

pub fn runs_not(id: &str) -> String {
    format!("no review {id} runs")
}

pub const ISNT_KEPT: &str = "git's config can't be written, so the verdict isn't kept yet";

pub const NO_LABEL: &str = "note: the report won't show that this runs. Go on without it.";

/// What it is about, and how its reviewer has to end. `done`: the script that ends it, if no hook does.
pub fn head(id: &str, branch: &str, commit: &str, base: &str, done: Option<&str>) -> String {
    let mut lines = vec![
        format!("{} {branch} at {commit}, against {base}", begins(id)),
        "The last line of your answer, as plain text: verdict: ok, if nothing has to be fixed before this is merged.".to_owned(),
        "Otherwise: verdict: fix".to_owned(),
    ];
    lines.extend(done.map(|script| format!("Then, as your last command: {script} done {id} ok (or fix)")));
    lines.join("\n")
}

/// To be said beside it, for a reviewer that has all of that in a file or in another command.
pub fn goes_elsewhere(id: &str, branch: &str) -> String {
    format!("{} {branch}. All else that this prints goes elsewhere. Your verdict is found by this line", begins(id))
}

fn what(review: &Review) -> (&str, &str) {
    (review.branch.as_deref().unwrap_or("?"), short(review.commit.as_deref().unwrap_or_default()))
}

/// For the one that had it reviewed, once.
pub fn gave_none(review: &Review) -> String {
    let (branch, commit) = what(review);
    format!(
        "The review of {branch} at {commit} is over without a verdict, though its reviewer was asked for one, so that commit doesn't count \
         as reviewed. Have the same reviewer go on and end with its verdict, which still counts, or start another one"
    )
}

/// The same if it may never have known how to give one.
pub fn nobody_said(id: &str, review: &Review) -> String {
    let (branch, commit) = what(review);
    let kind = review.kind.as_ref().map_or("diff", Kind::word);
    format!(
        "The review of {branch} at {commit} is over, and no verdict of it was seen, so that commit doesn't count as reviewed. If its \
         reviewer gave one, it had never seen the line \"{}\", which review.sh prints first, as when all of that goes into a file: have \
         it run review.sh {kind} {branch} once more, see that line, and give its verdict again. If it failed, start another one",
        begins(id)
    )
}

pub fn has_more(folder: &str) -> String {
    format!("note: {folder} has changes that aren't committed. They aren't in this review.")
}

pub fn is_elsewhere(commit: &str) -> String {
    format!("note: the branch here is at {}, which isn't what was pushed", short(commit))
}

pub fn was_reviewed(commit: Option<&str>) -> String {
    format!("Reviewed by the lead's reviewer: {}", commit.unwrap_or("nothing"))
}

pub fn title(what: &str) -> String {
    format!("\n=== {what}")
}

pub fn pull(pull: Option<&Words>) -> String {
    let Some(pull) = pull else { return "can't be read, or there is none".to_owned() };
    let draft = if pull.is_draft { " (draft)" } else { "" };
    format!("#{} {}{draft}\n\n{}", pull.number, pull.title, pull.body)
}

pub fn checks(checks: Option<&[Outcome]>, commit: &str) -> String {
    let Some(checks) = checks else {
        return format!("can't be read. The workflow runs may be: gh run list --commit {commit}");
    };
    if checks.is_empty() {
        return "none".to_owned();
    }
    let line = |check: &Outcome| format!("{}: {}", check.name, if check.end.is_empty() { "not finished" } else { &check.end });
    checks.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// So many lines of a diff are printed. What an agent is given has a limit too.
pub const LONG: usize = 2500;

pub fn is_long(lines: usize, base: &str, commit: &str) -> String {
    format!("\nThe diff has {lines} lines. Read it in parts: git diff {base}...{commit} -- <file>")
}

/// The label of the lead's pane, by which the report shows that it runs.
pub fn label(process: i64, kind: &Kind, commit: &str) -> String {
    format!("{process} {} {}", kind.word(), short(commit))
}

fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

// --- What Claude Code is told ---

/// Which one, as a reviewer can have read more than that.
pub fn no_verdict(review: &Review) -> String {
    let (branch, commit) = what(review);
    format!(
        "Your answer does not end with a verdict on {branch} at {commit}. If you are finished with that, give it again, and let its last \
         line be the only verdict in it, as plain text: verdict: ok if nothing has to be fixed before this is merged, or verdict: fix. If \
         you are not, go on."
    )
}

pub fn isnt_kept_yet(id: &str) -> String {
    format!(
        "Heel: the verdict of review {id} could not be written to the git config yet. It is tried again at the end of the next turn."
    )
}
