//! For the first job of each workflow that a push starts, after as_merged.rs: whether the try before that push (tests/try.sh) has
//! checked exactly this already. Then the other jobs have nothing to do, and the run is green by that. It writes green=true or
//! green=false to $GITHUB_OUTPUT.
//!
//!     tools/run.sh tried --commit <commit>    makes the commit that a try of that one pushes, and prints it
//!
//! That one is on top of it, with the same files and message, and always the same. GitHub shows what ran for a commit wherever that
//! commit is, so with the real one a try that was refused would leave its red mark on the pull request.
//!
//! It's green only by a try of this very commit with the same main, whose run of this same workflow passed in each of its jobs. The
//! run's own word isn't enough, as a failed job doesn't fail it there. In doubt it's false, and all runs as usual: also for a push
//! without a try, when GitHub doesn't answer, on main, for a version and for a pull request. Needs GH_TOKEN and $PUSHED_AT.

use crate::as_merged::main_at;
use crate::run::{adds_to, asked, asked_with, command, commit_of, git, needs, short, Done, Stop};
use std::env;

/// The one that a try of that commit pushes.
pub fn commit_of_a_try(commit: &str) -> Option<String> {
    let message = git(&["log", "-1", "--format=%B", commit]).output().ok().filter(|out| out.status.success())?.stdout;
    let mut makes = git(&["commit-tree", "-p", commit, &format!("{commit}^{{tree}}")]);
    for who in ["AUTHOR", "COMMITTER"] {
        makes.env(format!("GIT_{who}_NAME"), "try").env(format!("GIT_{who}_EMAIL"), "try@localhost");
        makes.env(format!("GIT_{who}_DATE"), "1800000000 +0000");
    }
    asked_with(&message, &mut makes)
}

pub fn prints_commit(commit: &str) -> Done {
    let commit = commit_of(commit).ok_or_else(|| Stop::new(format!("there is no commit {commit} here"), 1))?;
    println!("{}", commit_of_a_try(&commit).ok_or_else(Stop::said)?);
    Ok(())
}

pub fn run() -> Done {
    let green = is_green();
    adds_to("GITHUB_OUTPUT", &format!("green={}", matches!(green, Ok(true))))?;
    green.map(drop)
}

fn is_green() -> Done<bool> {
    let by = needs("GITHUB_REF")?;
    let is_a_branch = by.starts_with("refs/heads/") && by != "refs/heads/main" && !by.starts_with("refs/heads/try/");
    if needs("GITHUB_EVENT_NAME")? != "push" || !is_a_branch {
        return Ok(false);
    }
    let (repo, workflow, commit) = (needs("GITHUB_REPOSITORY")?, needs("GITHUB_WORKFLOW_REF")?, needs("GITHUB_SHA")?);
    let file = workflow.split('@').next().unwrap_or_default();
    let file = file.strip_prefix(&format!("{repo}/")).unwrap_or(file);
    let Some(main) = main_at(&needs("PUSHED_AT")?) else { return Ok(false) };
    let tried = commit_of_a_try(&commit).ok_or_else(Stop::said)?;

    // Each with the last moment that is surely before its push: the time in its name, by the clock of the one who pushed, or that of
    // its run. If main is still what it was then, it was checked with that.
    let runs = format!("repos/{repo}/actions/runs?event=push&head_sha={tried}&per_page=100");
    let those = r#".workflow_runs[]
        | select(.path == "FILE" and .conclusion == "success" and (.head_branch | test("^try/[0-9a-f]{7}-[0-9]{10}$")))
        | [.id, ([(.head_branch[-10:] | tonumber), (.created_at | fromdateiso8601)] | min), .html_url] | @tsv"#
        .replace("FILE", file);
    let Some(tries) = asked(&mut command("gh", ["api", &runs, "--jq", &those])) else {
        println!("::notice::GitHub doesn't say whether a try has checked this already, so all of it runs");
        return Ok(false);
    };
    for one in tries.lines() {
        let [id, at, link] = one.split('\t').collect::<Vec<_>>()[..] else { continue };
        if main_at(at).as_ref() != Some(&main) {
            continue;
        }
        let jobs = format!("repos/{repo}/actions/runs/{id}/jobs?per_page=100");
        let passed = r#"[.jobs[].conclusion] | all(. == "success" or . == "skipped") and any(. == "success")"#;
        if asked(&mut command("gh", ["api", &jobs, "--jq", passed])).as_deref() != Some("true") {
            continue;
        }
        let said = format!(
            "Nothing runs a second time: all of it has passed for {} with main at {}, in the try before this push: {link}",
            short(&commit),
            short(&main)
        );
        println!("::notice::{said}\n{said}");
        if env::var_os("GITHUB_STEP_SUMMARY").is_some() {
            adds_to("GITHUB_STEP_SUMMARY", &said)?;
        }
        return Ok(true);
    }
    Ok(false)
}
