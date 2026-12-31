//! What is asked for it: git, herdr and GitHub, what the agents' hooks wrote down, and the reviews. It's also what leaves the mark that
//! bin/guard.sh goes by.

use super::logic::{lead_of, maybe_leads, works_at_push, If, No, Source};
use crate::ask::git::{self, Branches, HERE};
use crate::ask::{github, herdr, turns, Failed, Result};
use crate::shared::ci::{Last, Went};
use crate::shared::pull::Pull;
use crate::shared::topic::Branch;
use crate::shared::turn::{answers, talks, unread, Its, Talk};
use crate::time::now;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

/// The commit that somebody means with that.
pub fn commit(given: &str) -> Option<String> {
    HERE.commit(&format!("{given}^{{commit}}"))
}

pub fn topic(branch: &str) -> Result<Branch> {
    Ok(Branches::surely_ask()?.named(branch))
}

/// The other names here of what is at that commit, if there is no branch of its own name: git takes a review along to a new one.
pub fn other_names(branch: &str, commit: &str) -> Option<Vec<String>> {
    (!git::has(branch)).then(|| HERE.with_commit(commit))
}

/// The agents of the repository, by what their hooks wrote down, whether they are still there or not.
pub struct Agents {
    common: String,
    here: String,
    all: Vec<Its>,
}

impl Agents {
    pub fn look(common: &str, branch: &str) -> Result<Self> {
        let here = git::branches()?;
        // It can be only on GitHub.
        let all = turns::all(Path::new(common), &here.lines().chain([branch]).collect());
        Ok(Agents { common: common.to_owned(), here, all })
    }

    pub fn talks(&self) -> Vec<Talk> {
        talks(&self.all, now())
    }

    pub fn answers(&self) -> Vec<Talk> {
        answers(&self.all, now())
    }

    pub fn unread(&self) -> Vec<Talk> {
        unread(&self.all, now())
    }

    fn has_hooks(&self, agent: &str) -> bool {
        let its = self.all.iter().find(|its| its.agent == agent);
        its.is_some_and(|its| turns::last_known(Path::new(&its.file)).record().is_some_and(turns::has_hooks))
    }

    /// Those without the hook that can be a lead of this branch: one with that name, wherever it is, or in a worktree that has had the
    /// branch, whatever it's called. With the lead's own hook there, another one is none.
    pub fn without_hook(&self, branch: &str) -> Vec<If> {
        let (Ok(agents), Ok(spaces)) = (herdr::agents(), herdr::spaces()) else { return vec![If::NoHerdr] };
        let (lead, here) = (lead_of(branch), self.here.lines().collect::<HashSet<_>>());
        let can_be = |name: Option<&str>, tree: &str| {
            if name == Some(&lead) {
                return true;
            }
            let folder = tree.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
            turns::had_by(Path::new(tree), folder, &here).iter().any(|had| had == branch) && !self.has_hooks(folder)
        };
        let found = maybe_leads(&agents, &spaces, &self.common, &lead).into_iter().filter_map(|maybe| {
            let name = maybe.agent.name.as_deref().filter(|name| !name.is_empty());
            let is_one = can_be(name, maybe.tree) && !name.is_some_and(|name| self.has_hooks(name));
            let pane = || maybe.agent.pane.clone().unwrap_or("-".to_owned());
            is_one.then(|| If::NoHook(name.map(str::to_owned).ok_or_else(pane)))
        });
        found.collect()
    }
}

/// Its open pull request. A fork's branch can have the same name: that's not this topic's, unless there is no other.
pub fn pull(branch: &str) -> std::result::Result<Pull, No> {
    let args = ["--state", "open", "--head", branch, "--json", "number,headRefOid,isDraft,isCrossRepository"];
    let pulls = github::pulls(&args).map_err(|failed| cant_read(Source::Pulls, &failed))?;
    pulls.into_iter().min_by_key(|pull| pull.fork).ok_or(No::Unopened)
}

/// More about it, for whoever reads that.
fn cant_read(what: Source, why: &Failed) -> No {
    eprintln!("may-merge.sh: {why}");
    No::CantRead(what)
}

/// What the heel-review skill's review.sh has kept: only it writes these down. If it was cut off, both can be there: then it's no.
pub fn not_checked(branch: &str, checked: &str) -> Option<No> {
    let passed = HERE.mark(branch, "coordChecked");
    let is_sent_back = HERE.surely_mark(branch, "coordSentBack").map_or(true, |back| back.as_deref() == Some(checked));
    let other = passed.clone().filter(|passed| passed != checked);
    (is_sent_back || passed.is_none() || other.is_some()).then(|| No::NotChecked { checked: checked.to_owned(), passed: other })
}

/// The same of the lead's review, under the first of these names that has one.
pub fn not_reviewed(branch: &str, names: &[String], checked: &str) -> Option<No> {
    let found = names.iter().find_map(|name| Some((name, HERE.mark(name, "coordReviewed")?)));
    match found {
        // That review doesn't stand for this one: what came after can have taken back just what was wrong here.
        Some((of, reviewed)) if of == branch && reviewed != checked && HERE.is_in(checked, &reviewed) => {
            let here = HERE.commit(&format!("refs/heads/{branch}")).as_deref() == Some(checked);
            Some(No::SetBack { reviewed, checked: checked.to_owned(), here })
        }
        Some((_, reviewed)) if HERE.is_in(&reviewed, checked) => None,
        found => Some(No::NotReviewed(found.map(|(_, reviewed)| reviewed))),
    }
}

pub fn went(branch: &str, head: &str) -> std::result::Result<Went, No> {
    github::went(branch, head).map_err(|failed| cant_read(Source::Runs, &failed))
}

/// Whether a workflow of which all was skipped has left out its work here.
pub fn left_out(run: &Last) -> std::result::Result<bool, No> {
    let runs = github::runs(&["--workflow", &run.of]).map_err(|failed| cant_read(Source::Runs, &failed))?;
    Ok(works_at_push(&runs, &git::default_branch()))
}

// --- The mark ---

/// Those that are older go.
const OLD: Duration = Duration::from_secs(60 * 60);

pub fn marks() -> PathBuf {
    crate::state().join("may-merge")
}

/// No merge of that commit gets through any more. Fails if it still can.
pub fn forget(commit: &str) -> io::Result<()> {
    match fs::remove_file(marks().join(commit)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// A merge of that commit gets through, for ten minutes.
pub fn let_through(commit: &str) -> io::Result<()> {
    let marks = marks();
    fs::create_dir_all(&marks)?;
    for mark in fs::read_dir(&marks)?.flatten() {
        let is_old =
            |about: fs::Metadata| about.is_file() && about.modified().is_ok_and(|at| at.elapsed().is_ok_and(|age| age > OLD));
        if mark.metadata().is_ok_and(is_old) {
            let _ = fs::remove_file(mark.path());
        }
    }
    fs::write(marks.join(commit), "")
}
