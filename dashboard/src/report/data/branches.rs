//! What git has of the topics' branches.

use crate::report::logic::agents::Branch;
use crate::report::logic::project::Project;
use crate::system::run;

/// What git says of all branches at once, a line each.
pub struct Branches {
    project: Project,
    /// Those that are in the default one: see Project::in_default().
    merged: Vec<String>,
    /// Settings, as "branch.<branch>.<name> <value>".
    marks: String,
    /// As "<branch> <commit>".
    pushed: String,
}

impl Branches {
    pub fn ask(project: Project) -> Self {
        let merged = project.in_default();
        // git gives a setting's name in lower case.
        let marks = run("git", &["config", "--get-regexp", r"^branch\..*\.coord[a-z]+$"]).unwrap_or_default();
        let refs = ["for-each-ref", "refs/remotes/origin", "--format=%(refname:lstrip=3) %(objectname)"];
        let pushed = run("git", &refs).unwrap_or_default();
        Branches { project, merged, marks, pushed }
    }

    /// The one that the worktree in that folder is on.
    pub fn of(&self, path: &str) -> Branch {
        let head = run("git", &["-C", path, "rev-parse", "HEAD", "--symbolic-full-name", "HEAD"]).unwrap_or_default();
        let (head, name) = head.trim().split_once('\n').unwrap_or_default();
        let name = name.strip_prefix("refs/heads/").unwrap_or_default(); // none if it's detached
        let of = |lines: &str, start: &str| {
            lines.lines().find_map(|line| line.strip_prefix(start)).filter(|_| !name.is_empty()).unwrap_or_default().to_owned()
        };
        let mark = |mark: &str| of(&self.marks, &format!("branch.{name}.{mark} "));
        Branch {
            name: name.to_owned(),
            head: head.to_owned(),
            pushed: of(&self.pushed, &format!("{name} ")),
            work: self.project.work(name, &self.merged),
            checked: mark("coordchecked"),
            reviewed: mark("coordreviewed"),
            reviewer: mark("coordreview"),
            merge_words: mark("coordmergewords"),
            hold: mark("coordhold"),
            waits: mark("coordwaits"),
            waits_at: mark("coordwaitsat"),
        }
    }
}
