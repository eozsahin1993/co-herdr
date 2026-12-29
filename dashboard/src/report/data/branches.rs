//! What git has of the topics' branches.

use super::project::{Project, Work};
use crate::system::run;

/// The branch that a worktree is on, with what the skills keep with it.
#[derive(Default)]
pub struct Branch {
    /// "" if it's on none.
    pub name: String,
    /// Its last commit.
    pub head: String,
    /// As it was last pushed from here.
    pub pushed: String,
    /// How far it is, if GitHub can't say it: see Project::work().
    pub work: Work,
    /// The last commit that passed the coordinator's final check, and the last one that agents have reviewed.
    pub checked: String,
    pub reviewed: String,
    /// Who else reviews it.
    pub reviewer: String,
    /// With which words the user said that it can be merged.
    pub merge_words: String,
    pub hold: String,
    /// The branch of the topic that it waits for, and since when.
    pub waits: String,
    pub waits_at: String,
}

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
