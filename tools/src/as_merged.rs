//! For the workflows, right after the checkout: what a push to a branch is checked as, which is with main merged in, as
//! GitHub itself does it for a pull request. Some mistakes only show in that merge. Elsewhere it does nothing.
//!
//!     tools/run.sh as-merged [<path>...]    with paths as git takes them, it also writes touched=true or touched=false to
//!                                           $GITHUB_OUTPUT: whether anything there is changed by this branch, or on main by this push
//!
//! For the steps after it, $HEEL_SINCE is the commit that a branch's changes are since. There is none for main and a release, where
//! all is to be checked: if two topics clash on main, the next push there, about something else, must not look green.
//!
//! The jobs of a run have to agree on what they check, also when main moves on meanwhile. So it's main as it was at the
//! push, by $PUSHED_AT and the time of its commits. That holds as only GitHub's merges go to main, which are made when they get
//! there: a commit made earlier and pushed straight to main during a run could be in some of its jobs only. $BEFORE is what main was
//! before a push to it. Both are in the env of the workflows that need them.

use crate::run::{adds_to, asked, commit_of, git, goes, needs, quietly, short, Done, Stop};
use std::env;

pub fn run(paths: &[&str]) -> Done {
    let (event, by) = (needs("GITHUB_EVENT_NAME")?, needs("GITHUB_REF")?);
    let on_main = by == "refs/heads/main";
    let from = match event.as_str() {
        "push" if on_main && paths.is_empty() => None,
        "push" if on_main => {
            gets(&["origin", &needs("GITHUB_SHA")?])?;
            env::var("BEFORE").ok().and_then(|before| commit_of(&before))
        }
        "push" if by.starts_with("refs/heads/") => Some(merges_main()?),
        "pull_request" => {
            gets(&["origin", &needs("GITHUB_SHA")?])?;
            Some(asked(&mut git(&["rev-parse", "HEAD^1"])).ok_or_else(Stop::said)?)
        }
        _ => None,
    };
    if let Some(from) = from.as_ref().filter(|_| !on_main) {
        adds_to("GITHUB_ENV", &format!("HEEL_SINCE={from}"))?;
    }
    if paths.is_empty() {
        return Ok(());
    }
    // In doubt, as after a push by hand to run it, all counts as changed.
    let touched = from.is_none_or(|from| !goes(git(&["diff", "--quiet", &from, "HEAD", "--"]).args(paths)));
    println!("touched={touched}");
    adds_to("GITHUB_OUTPUT", &format!("touched={touched}"))
}

/// That, with all of the history, of which the checkout has only the last commit.
fn gets(what: &[&str]) -> Done {
    let is_shallow = asked(&mut git(&["rev-parse", "--is-shallow-repository"])).is_some_and(|said| said == "true");
    let all: &[&str] = if is_shallow { &["--unshallow"] } else { &[] };
    if goes(git(&["fetch", "--quiet", "--no-tags"]).args(all).args(what)) {
        Ok(())
    } else {
        Err(Stop::said())
    }
}

/// What main was at the push is merged in. It gives the commit that the branch's own changes are since.
fn merges_main() -> Done<String> {
    gets(&["origin", &needs("GITHUB_SHA")?, "+refs/heads/main:refs/remotes/origin/main"])?;
    let pushed = needs("PUSHED_AT")?;
    let Some(main) = main_at(&pushed) else {
        println!("::error::can't tell what main was at the push, {pushed}");
        return Err(Stop::said());
    };
    if !merges(&main) {
        let files = clashes();
        let files = if files.is_empty() { files } else { format!(", because of {files}") };
        println!(
            "::error::Nothing was checked: main ({}) can't be merged into this branch{files}. Merge main into it, and push that.",
            short(&main)
        );
        return Err(Stop::said());
    }
    println!("checked with main at {} merged in", short(&main));
    asked(&mut git(&["merge-base", &main, "HEAD"])).ok_or_else(Stop::said)
}

/// What main was then, by the time of its commits, in seconds.
pub fn main_at(time: &str) -> Option<String> {
    asked(&mut git(&["rev-list", "-1", "--first-parent", &format!("--min-age={time}"), "origin/main"]))
        .filter(|main| !main.is_empty())
}

/// Merge that into what is checked out, as nobody.
pub fn merges(main: &str) -> bool {
    let nobody = ["-c", "user.name=ci", "-c", "user.email=ci@localhost"];
    quietly(git(&nobody).args(["merge", "--quiet", "--no-edit", main])).is_some()
}

/// The files that a merge which failed left undone.
pub fn clashes() -> String {
    asked(&mut git(&["diff", "--name-only", "--diff-filter=U"])).unwrap_or_default().replace('\n', " ")
}
