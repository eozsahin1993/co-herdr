//! git: the repository, its worktrees and branches, and what the skills keep with a branch in its settings.

use super::{Result, Why, DAY};
use crate::shared::topic::Branch;
use std::time::Duration;

/// What git prints for that.
pub fn run(args: &[&str]) -> Result<String> {
    super::run("git", args)
}

/// The git folder that all worktrees of the repository here share, as it is.
pub fn common() -> Result<Vec<u8>> {
    let mut path = super::output("git", &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    path.truncate(path.trim_ascii_end().len());
    Ok(path)
}

/// The repository's worktrees, as git lists them: the first one is the main checkout.
pub fn worktrees() -> Result<String> {
    run(&["worktree", "list", "--porcelain"])
}

/// Whether there is a branch of that name. A list of them can have it in other letters where files are found in both, as on a Mac.
pub fn has(branch: &str) -> bool {
    run(&["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok()
}

/// The branch that the worktree in that folder is on, and the commit that it's at, each "" without one.
pub fn at(path: &str) -> (String, String) {
    let Ok(both) = run(&["-C", path, "rev-parse", "HEAD", "--symbolic-full-name", "HEAD"]) else {
        // It has no commit yet, or there is no worktree.
        return (run(&["-C", path, "branch", "--show-current"]).unwrap_or_default().trim_end().to_owned(), String::new());
    };
    let (head, name) = both.trim().split_once('\n').unwrap_or_default();
    let name = name.strip_prefix("refs/heads/").unwrap_or_default(); // none if it's detached
    (name.to_owned(), head.to_owned())
}

/// Gets all that its remote has by now, for as long as that takes.
pub fn fetch() -> Result<()> {
    super::run_to_its_end("git", &["fetch", "--quiet", "origin"]).map(drop)
}

/// Gets one branch of its remote. Nothing is said if that has none of the name.
pub fn fetch_one(branch: &str) {
    let what = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    let _ = super::run_to_its_end("git", &["fetch", "-q", "origin", &what]);
}

/// The branch of its remote that new ones begin at.
pub fn default_branch() -> String {
    let head = run(&["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]).unwrap_or("main".to_owned());
    let head = head.trim_end_matches('\n');
    head.strip_prefix("origin/").unwrap_or(head).to_owned()
}

/// Whether a branch could be called that.
pub fn is_name(branch: &str) -> bool {
    run(&["check-ref-format", "--branch", branch]).is_ok()
}

/// What a branch changes, since it left that other commit: with `--stat` for a list of the files. It's as git prints it, in whatever
/// encoding the files are, and however long that takes.
pub fn changes(base: &str, commit: &str, how: &[&str]) -> Result<Vec<u8>> {
    let range = format!("{base}...{commit}");
    super::output_within(DAY, "git", &[&["diff"], how, &[&range]].concat())
}

/// The commits of a branch that the other one doesn't have, a line for each.
pub fn commits(base: &str, commit: &str) -> Result<Vec<u8>> {
    super::output_within(DAY, "git", &["log", "--oneline", "--no-decorate", &format!("{base}..{commit}")])
}

/// Another git can have the settings locked for a moment: so often it's tried again, and that far apart.
const TRIES: usize = 25;
const MOMENT: Duration = Duration::from_millis(200);

/// A repository, by its git folder or one of its worktrees, wherever this runs.
pub struct At<'a>(pub &'a str);

impl At<'_> {
    pub fn run(&self, args: &[&str]) -> Result<String> {
        run(&[&["-C", self.0], args].concat())
    }

    /// The commit that a name stands for, if there is one.
    pub fn commit(&self, name: &str) -> Option<String> {
        Some(self.run(&["rev-parse", "--verify", "--quiet", name]).ok()?.trim_end().to_owned())
    }

    /// Whether it has that commit. Fails if it can't be told.
    pub fn has_commit(&self, commit: &str) -> Result<bool> {
        match self.run(&["rev-parse", "--verify", "--quiet", &format!("{commit}^{{commit}}")]) {
            Err(failed) if !matches!(failed.why, Why::Ended(Some(_), _)) => Err(failed),
            found => Ok(found.is_ok()),
        }
    }

    /// Whether the later commit has the earlier one in it, or is the same.
    pub fn is_in(&self, earlier: &str, later: &str) -> bool {
        self.run(&["merge-base", "--is-ancestor", earlier, later]).is_ok()
    }

    /// How many commits the later one has that the earlier one hasn't.
    pub fn count(&self, earlier: &str, later: &str) -> usize {
        let count = self.run(&["rev-list", "--count", &format!("{earlier}..{later}")]);
        count.ok().and_then(|count| count.trim().parse().ok()).unwrap_or_default()
    }

    /// How many files have changes that aren't committed, or aren't known to git.
    pub fn changed(&self) -> Result<usize> {
        Ok(self.run(&["status", "--porcelain"])?.lines().count())
    }

    /// Whether there is a remote at all.
    pub fn has_remote(&self) -> bool {
        self.run(&["remote"]).is_ok_and(|remotes| !remotes.trim().is_empty())
    }

    /// What is kept with a branch under that name, such as coordReviewed.
    pub fn mark(&self, branch: &str, name: &str) -> Option<String> {
        let mark = self.run(&["config", "--get", &format!("branch.{branch}.{name}")]).ok()?;
        Some(mark.trim_end_matches('\n').to_owned()).filter(|mark| !mark.is_empty())
    }

    /// Keeps that with it, or nothing any more.
    pub fn set_mark(&self, branch: &str, name: &str, value: Option<&str>) -> Result<()> {
        let name = format!("branch.{branch}.{name}");
        // A recent git waits a second for the lock itself: with that, all tries would take longer than Claude Code gives a hook.
        let set = |args: &[&str]| self.run(&[&["-c", "core.configLockTimeout=0", "config"], args].concat()).map(drop);
        match value {
            Some(value) => set(&["--replace-all", &name, value]),
            None => match set(&["--unset-all", &name]) {
                Err(failed) if matches!(failed.why, Why::Ended(Some(5), _)) => Ok(()), // it isn't there
                done => done,
            },
        }
    }

    /// The same, for what must not be lost.
    pub fn surely_set_mark(&self, branch: &str, name: &str, value: Option<&str>) -> Result<()> {
        for _ in 1..TRIES {
            if self.set_mark(branch, name, value).is_ok() {
                return Ok(());
            }
            super::pause(MOMENT);
        }
        self.set_mark(branch, name, value)
    }
}

/// The commit that the remote has of that branch now, or None if it hasn't.
pub fn pushed(branch: &str) -> Result<Option<String>> {
    let said = run(&["ls-remote", "origin", &format!("refs/heads/{branch}")])?;
    Ok(said.split('\t').next().filter(|commit| !commit.is_empty()).map(str::to_owned))
}

/// When that commit was made.
pub fn made(commit: &str) -> Option<f64> {
    run(&["show", "-s", "--format=%ct", commit]).ok()?.trim().parse().ok()
}

/// What git says of all branches at once, a line each.
pub struct Branches {
    /// Settings, as "branch.<branch>.<name> <value>".
    marks: String,
    /// As "<branch> <commit>".
    pushed: String,
}

impl Branches {
    pub fn ask() -> Self {
        // git gives a setting's name in lower case, and fails if there is none.
        let marks = run(&["config", "--get-regexp", r"^branch\..*\.coord[a-z]+$"]).unwrap_or_default();
        let refs = ["for-each-ref", "refs/remotes/origin", "--format=%(refname:lstrip=3) %(objectname)"];
        let pushed = run(&refs).unwrap_or_default();
        Branches { marks, pushed }
    }

    /// The one that the worktree in that folder is on.
    pub fn of(&self, path: &str) -> Branch {
        let (name, head) = at(path);
        Branch { head, ..self.named(&name) }
    }

    /// The names of all that one of these is kept with, such as coordhold. The branch can be gone.
    pub fn marked(&self, marks: &[&str]) -> Vec<&str> {
        let its = self.marks.lines().filter_map(|line| line.split(' ').next()?.strip_prefix("branch.")?.rsplit_once('.'));
        its.filter(|(_, mark)| marks.contains(mark)).map(|(name, _)| name).collect()
    }

    /// The one of that name, there or not, without its last commit.
    pub fn named(&self, name: &str) -> Branch {
        // Of several, the last one counts.
        let of = |lines: &str, start: &str| {
            let its = lines.lines().rev().find_map(|line| line.strip_prefix(start));
            its.filter(|_| !name.is_empty()).unwrap_or_default().to_owned()
        };
        let mark = |mark: &str| of(&self.marks, &format!("branch.{name}.{mark} "));
        Branch {
            name: name.to_owned(),
            head: String::new(),
            pushed: of(&self.pushed, &format!("{name} ")),
            checked: mark("coordchecked"),
            reviewed: mark("coordreviewed"),
            reviewer: mark("coordreview"),
            review_words: mark("coordreviewwords"),
            merge_words: mark("coordmergewords"),
            merge_when: mark("coordmergewhen"),
            hold: mark("coordhold"),
            hold_why: mark("coordholdwhy"),
            waits: mark("coordwaits"),
            waits_at: mark("coordwaitsat"),
        }
    }
}
