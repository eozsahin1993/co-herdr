//! What git runs before a push, and how it gets there.

use crate::at_github::commit_in;
use crate::run::{asked, command, commit_of, git, goes, quietly, short, Done, Stop};
use crate::tried::commit_of_a_try;
use std::io::{self, Read as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::{env, fs, process};

const HOOK: &str = r#"#!/bin/sh
# From tests/before-push.sh --install: a push of Claude's goes out only after its quick checks. Your own never asks them.
[ "${CLAUDECODE:-}" = 1 ] || exit 0
top=$(git rev-parse --show-toplevel) && [ -x "$top/tests/before-push.sh" ] || exit 0
exec "$top/tests/before-push.sh" --hook "$@"
"#;

/// In the repo's own hooks folder, and not by git's core.hooksPath: that would hold for each repo that a session clones too, and
/// run what is in there. The hook asks nothing of a push in a terminal of one's own.
pub fn installs() -> Done {
    let folder = asked(&mut git(&["rev-parse", "--path-format=absolute", "--git-common-dir"])).ok_or_else(Stop::said)?;
    let folder = PathBuf::from(folder).join("hooks");
    let hook = folder.join("pre-push");
    let theirs = quietly(&mut git(&["config", "--get", "core.hooksPath"])).unwrap_or_default();
    let is_ours = || {
        let text = fs::read(&hook).map(|text| String::from_utf8_lossy(&text).into_owned());
        !hook.exists() || text.is_ok_and(|text| text.contains("tests/before-push.sh --install"))
    };
    if !theirs.is_empty() || !is_ours() {
        println!("This repo has git hooks of the user's own, so no quick checks run by themselves: run tests/before-push.sh before each push.");
        return Ok(());
    }
    // Into its place at once: a push may read it meanwhile.
    fs::create_dir_all(&folder)?;
    let new = folder.join(format!("pre-push.{}", process::id()));
    fs::write(&new, HOOK)?;
    fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    Ok(fs::rename(new, hook)?)
}

fn isnt_pushed(why: &str) -> Done {
    eprintln!("{why}");
    Err(Stop::said())
}

/// "<local ref> <commit> <remote ref> <what's there>" for each. Not for a tag, whose checks are the release's, nor to delete a branch.
/// And a branch of at_github.rs is there to be checked. No other may look like one: it would go out unchecked, and a try's runs never
/// fail.
pub fn run(remote: Option<&str>) -> Done {
    let mut lines = String::new();
    io::stdin().read_to_string(&mut lines)?;
    let is_none = |commit: &str| commit.bytes().all(|one| one == b'0');
    let mut checked = Vec::new();
    for line in lines.lines() {
        let [from, commit, to, there] = line.split(' ').collect::<Vec<_>>()[..] else { continue };
        let Some(branch) = to.strip_prefix("refs/heads/").filter(|_| !is_none(commit)) else { continue };
        if branch.starts_with("try/") {
            if !is_a_try(commit, to) {
                return isnt_pushed(&format!(
                    "Not pushed: try/ is only for the branches that tests/try.sh makes by itself. Give {branch} another name"
                ));
            }
            continue;
        }
        let there = Some(there).filter(|there| !is_none(there) && quietly(&mut git(&["cat-file", "-e", there])).is_some());
        // All that they say goes to stderr, and none of them gets what git says here.
        let mut quick = command(&env::current_exe()?.to_string_lossy(), ["before-push", commit]);
        quick.args(there).env("HEEL_REMOTE", remote.unwrap_or_default());
        if !goes(quick.stdin(process::Stdio::null()).stdout(io::stderr())) {
            return isnt_pushed(&format!(
                "\nNot pushed: {} failed its quick checks, as said above. CI would fail too. Fix them, commit, and push again.\nOne test file alone: tests/run.sh <name>. All of these: tests/before-push.sh",
                short(commit)
            ));
        }
        checked.push((from, commit));
        // Main itself is checked as it is there.
        if branch == "main" {
            continue;
        }
        let mut all = command("tests/try.sh", [commit]);
        if !goes(all.args(remote).stdin(process::Stdio::null()).stdout(io::stderr())) {
            return isnt_pushed(&format!(
                "\nNot pushed: {} has not passed all checks at GitHub, as said above. Fix what failed, commit, and push again.\nOne test file alone: tests/run.sh <name>",
                short(commit)
            ));
        }
    }
    // Over https git looks up only now what the name stands for, and would push a commit that came meanwhile, with nothing checked.
    for (from, commit) in checked {
        let is = commit_of(from).unwrap_or_default();
        if is != commit {
            return isnt_pushed(&format!(
                "\nNot pushed: {} was checked, but {} is at {} by now, which git would push instead. Push again, and commit nothing while a push runs.",
                short(commit),
                from.strip_prefix("refs/heads/").unwrap_or(from),
                short(&is)
            ));
        }
    }
    Ok(())
}

/// Whether that branch is one that at_github.rs would make, with the commit that it would push.
fn is_a_try(commit: &str, branch: &str) -> bool {
    let Some(of) = commit_of(&format!("{commit}^")) else { return false };
    commit_in(branch).is_some_and(|name| name == short(&of)) && commit_of_a_try(&of).as_deref() == Some(commit)
}
