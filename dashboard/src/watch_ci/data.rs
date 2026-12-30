//! What is asked for it: git for the commit that GitHub has of a branch, and GitHub for the runs of that.

use super::logic::{Comes, Its, Looks, Next};
use crate::ask::{git, github, Failed, Result};
use crate::time::pause;
use std::env;
use std::thread::sleep;
use std::time::Duration;

/// One call of it.
pub struct Wait {
    repo: String,
    branches: Vec<String>,
    /// How long it waits before the next look: before the first one a moment, as a push takes that to start its runs.
    pub rest: Duration,
    /// And before each later one.
    pub every: Duration,
    looks: Looks,
    /// Why the last look didn't find out all that it asked, if that's so.
    pub failed: Option<Failed>,
}

impl Wait {
    pub fn begins(branches: &[&str]) -> Result<Self> {
        Ok(Wait { repo: github::repo()?, ..Self::later(branches) })
    }

    /// The same, but it asks nothing before its first look. So it goes on if GitHub gives no answer now.
    pub fn later(branches: &[&str]) -> Self {
        let most = env::var("WAIT_LOOKS").ok().and_then(|looks| looks.parse().ok()).unwrap_or(5);
        Wait {
            repo: String::new(),
            branches: branches.iter().map(|branch| (*branch).to_owned()).collect(),
            rest: pause("WAIT_FIRST", 30),
            every: pause("WAIT_EVERY", 90),
            looks: Looks::new(most),
            failed: None,
        }
    }

    pub fn rests(&mut self) {
        sleep(self.rest);
        self.rest = self.every;
    }

    pub fn looks(&mut self) -> Next {
        if self.repo.is_empty() {
            match github::repo() {
                Ok(repo) => self.repo = repo,
                Err(failed) => {
                    self.failed = Some(failed);
                    return self.looks.after(vec![]);
                }
            }
        }
        let found: Vec<Result<Option<Its<Comes>>>> = self.branches.iter().map(|branch| self.of(branch)).collect();
        self.failed = found.iter().find_map(|end| end.as_ref().err().cloned());
        self.looks.after(found.into_iter().filter_map(|end| end.ok().flatten()).collect())
    }

    /// How far CI is on the commit that GitHub has of that branch. None without one, or without a run.
    fn of(&self, branch: &str) -> Result<Option<Its<Comes>>> {
        let Some(commit) = git::pushed(branch)? else { return Ok(None) };
        let runs = github::runs(&["-R", &self.repo, "--branch", branch, "--commit", &commit])?;
        let comes = Comes::of(&runs.iter().collect::<Vec<_>>(), branch);
        Ok(comes.map(|comes| Its { branch: branch.to_owned(), commit, comes }))
    }
}
