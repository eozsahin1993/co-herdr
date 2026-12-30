//! git: the repository, its worktrees and branches, and what the skills keep with a branch in its settings.

use super::Result;
use crate::shared::topic::Branch;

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

/// What is kept with that branch under that name, such as coordHold.
pub fn kept(path: &str, branch: &str, name: &str) -> Option<String> {
    let value = run(&["-C", path, "config", "--get", &format!("branch.{branch}.{name}")]).ok()?;
    Some(value.trim_end_matches('\n').to_owned())
}

/// Gets all that its remote has by now, for as long as that takes.
pub fn fetch() -> Result<()> {
    super::run_to_its_end("git", &["fetch", "--quiet", "origin"]).map(drop)
}

/// The branch of its remote that new ones begin at.
pub fn default_branch() -> String {
    let head = run(&["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]).unwrap_or("main".to_owned());
    let head = head.trim_end_matches('\n');
    head.strip_prefix("origin/").unwrap_or(head).to_owned()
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
