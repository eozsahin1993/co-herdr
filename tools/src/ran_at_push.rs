//! For perf.yml, the only checks that a pull request from this repo runs itself: whether the others ran at the push of its last
//! commit, $HEAD_SHA of $HEAD_REF. For the pull request they show as skipped, which counts as green, so without this nobody would
//! see that nothing was checked. There is no run for a branch from before CI ran at a push, for a push with [skip ci] in any of
//! its commits, for one by a workflow, and when GitHub loses it. How the run went is its own to say. Needs GH_TOKEN, to read actions.

use crate::run::{asked, command, needs, pause, short, Done, Stop};

pub fn run() -> Done {
    let (commit, branch) = (needs("HEAD_SHA")?, needs("HEAD_REF")?);
    let commit_short = short(&commit);
    // One may only be late.
    for wait in [0, 5, 10, 15, 30] {
        pause(wait);
        let runs = ["run", "list", "--workflow", "checks.yml", "--event", "push", "--branch", &branch, "--commit", &commit];
        let Some(found) = asked(command("gh", runs).args(["--json", "databaseId", "--jq", "length"])) else {
            println!("::error::Can't tell whether the checks ran at the push of {commit_short}: gh failed, as said above. Run this job again.");
            return Err(Stop::said());
        };
        if found != "0" {
            println!("the checks ran at the push of {commit_short}");
            return Ok(());
        }
    }
    println!(
        "::error::No checks ran at the push of {commit_short}, so nothing was checked. Merge main into {branch}, or add an empty commit \
         if it has main already, without [skip ci] in any commit, and push that."
    );
    Err(Stop::said())
}
