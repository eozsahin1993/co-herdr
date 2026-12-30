//! What git and GitHub say of the topics that wait, and what is kept of that.

use super::logic::{name_now, said, Merge, Said, Stands, Wait};
use crate::ask::git::{self, Marks, HERE};
use crate::ask::{github, Result};
use std::cell::OnceCell;

/// How many pull requests of a stack are followed down.
const DEEP: usize = 19;

/// The repository that this runs in.
#[derive(Default)]
pub struct Repo {
    into: OnceCell<Option<String>>,
}

/// A branch that something waits for, as it is here.
struct Its {
    head: String,
    /// When it was made. One that ended earlier was about another branch of that name.
    began: Option<f64>,
}

impl Its {
    /// Whether a pull request that ended then, at that commit, was about this one: it had all that is here, or more, such as from GitHub's
    /// "Update branch".
    fn was(&self, commit: &str, at: f64) -> bool {
        if commit == self.head {
            return true;
        }
        if self.began.is_none_or(|began| at < began) {
            return false;
        }
        let has = || HERE.has_commit(commit).unwrap_or(false);
        if !has() {
            HERE.fetch_commit(commit);
        }
        if has() {
            HERE.is_in(&self.head, commit)
        } else {
            git::made(&self.head).is_some_and(|made| made <= at) // that one can't be had: then nothing newer may be here
        }
    }
}

fn here(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

fn there(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

impl Repo {
    /// All that wait, and how the other one stands. Nothing is changed.
    pub fn waits(&self) -> Result<Vec<Wait>> {
        let marks = Marks::ask()?;
        let named: Vec<(&str, &str)> = marks.all("coordName").collect();
        let its = marks.all("coordWaits").filter(|(branch, _)| git::has(branch));
        let wait = |(branch, name): (&str, &str)| {
            let other = name_now(name, &named, git::has);
            // Kept as soon as it's known: the other branch goes soon after its merge, and without GitHub nothing else tells.
            let known = marks.of(branch, "coordWaitsDone");
            let since = marks.of(branch, "coordWaitsAt").and_then(|at| at.parse().ok()).unwrap_or_default();
            let stands = known.map_or_else(|| self.stands(name, other, since), |commit| Stands::Merged(commit.to_owned()));
            let is_over = matches!(&stands, Stands::Merged(commit) if HERE.is_in(commit, &here(branch)));
            Wait {
                stands: if is_over { Stands::Over } else { stands },
                was_known: known.is_some(),
                branch: branch.to_owned(),
                name: name.to_owned(),
                other: other.to_owned(),
            }
        };
        Ok(its.map(wait).collect())
    }

    /// The default branch, as git has noted it down from the remote, or else as GitHub says. Without a remote, what the main checkout is
    /// on. None if it can't be told: what is checked out there may be any topic.
    pub fn default_branch(&self) -> Option<&str> {
        let ask = || {
            if let Some(known) = git::known_default() {
                return Some(known);
            }
            if !HERE.has_remote() {
                let all = git::worktrees().ok()?;
                let first = all.lines().take_while(|line| !line.is_empty());
                return first.filter_map(|line| line.strip_prefix("branch refs/heads/")).last().map(str::to_owned);
            }
            let usual = || ["main", "master"].into_iter().find(|usual| HERE.commit(&there(usual)).is_some());
            github::default_branch().ok().or_else(|| usual().map(str::to_owned))
        };
        self.into.get_or_init(ask).as_deref()
    }

    /// Whether the default branch, on the remote or here, has all of it, and there was something.
    fn has_all(&self, branch: &str, head: &str) -> bool {
        let Some(into) = self.default_branch().filter(|into| *into != branch) else { return false };
        // One that is no longer on it was thrown away.
        let was_made = || HERE.made_on(branch).iter().any(|made| HERE.is_in(made, head));
        [there(into), here(into)].iter().any(|into| HERE.is_in(head, into)) && was_made()
    }

    /// How that branch stands, which had that name at that time.
    pub fn stands(&self, name: &str, branch: &str, since: f64) -> Stands {
        let head = HERE.commit(&here(branch));
        let began = HERE.began(branch);
        let mut names = vec![branch, name];
        names.sort_unstable();
        names.dedup();
        let mut found = None;
        for name in names {
            let its = head.clone().or_else(|| HERE.commit(&there(name))).map(|head| Its { head, began });
            match on_github(name, since, its.as_ref()) {
                Err(failed) if github::is_elsewhere(&failed) => break,
                Err(_) => return Stands::Unknown,
                Ok(Said::Merged(merge)) => return self.landed(merge),
                Ok(Said::Nothing) => {}
                Ok(Said::Open) => found = Some(Stands::Open),
                Ok(Said::Closed) => found = Some(Stands::Closed),
            }
        }
        match (head, found) {
            (Some(head), _) if self.has_all(branch, &head) => Stands::Merged(head),
            (_, Some(found)) => found,
            (Some(_), None) => Stands::Open,
            (None, None) => match HERE.at_remote(branch) {
                Ok(there) => there.map_or(Stands::Gone, |_| Stands::Open),
                Err(_) if HERE.has_remote() => Stands::Unknown,
                Err(_) => Stands::Gone, // there is nothing else to ask
            },
        }
    }

    /// How one stands whose pull request was merged. In a stack that can be into another topic's branch: then it's merged only once that
    /// is, into the default one.
    fn landed(&self, mut merge: Merge) -> Stands {
        let Some(into) = self.default_branch() else { return Stands::Unknown };
        for _ in 0..DEEP {
            if merge.into.is_empty() || merge.into == into || HERE.is_in(&merge.commit, &there(into)) {
                break;
            }
            merge = match on_github(&merge.into, merge.at, None) {
                Err(_) => return Stands::Unknown,
                Ok(Said::Merged(next)) => next,
                Ok(Said::Open | Said::Nothing) => return Stands::Open,
                Ok(Said::Closed) => return Stands::Closed,
            };
        }
        Stands::Merged(merge.commit)
    }
}

fn on_github(branch: &str, since: f64, its: Option<&Its>) -> Result<Said> {
    let fields = "number,headRefOid,isCrossRepository,mergedAt,closedAt,mergeCommit,baseRefName";
    let pulls = github::pulls(&["--state", "all", "--head", branch, "--limit", "30", "--json", fields])?;
    Ok(said(pulls, since, |commit, at| its.is_some_and(|its| its.was(commit, at))))
}

// --- What is kept ---

/// Whether that still waits for the same one: topic.sh can have changed it since, as GitHub takes a moment.
fn still(wait: &Wait) -> bool {
    HERE.mark(&wait.branch, "coordWaits").as_deref() == Some(&wait.name)
}

/// What is new of it. Of one that is over, nothing is left.
pub fn keep(wait: &Wait) -> Result<()> {
    let Wait { branch, name, other, .. } = wait;
    if wait.was_known && wait.stands != Stands::Over || !still(wait) {
        return Ok(());
    }
    if wait.stands == Stands::Over {
        for mark in ["coordWaits", "coordWaitsAt", "coordWaitsDone"] {
            HERE.surely_set_mark(branch, mark, None)?;
        }
        // Another one can still wait for that, by either name.
        let is_awaited = Marks::ask()?.all("coordWaits").any(|(_, its)| its == name || its == other);
        return if is_awaited { Ok(()) } else { HERE.surely_set_mark(other, "coordName", None) };
    }
    if let Stands::Merged(commit) = &wait.stands {
        HERE.surely_set_mark(branch, "coordWaitsDone", Some(commit))?;
    }
    if name != other {
        HERE.surely_set_mark(other, "coordName", Some(other))?;
        HERE.surely_set_mark(branch, "coordWaits", Some(other))?;
    }
    Ok(())
}
