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
        let head = run(&["-C", path, "rev-parse", "HEAD", "--symbolic-full-name", "HEAD"]).unwrap_or_default();
        let (head, name) = head.trim().split_once('\n').unwrap_or_default();
        let name = name.strip_prefix("refs/heads/").unwrap_or_default(); // none if it's detached
        Branch { head: head.to_owned(), ..self.named(name) }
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
