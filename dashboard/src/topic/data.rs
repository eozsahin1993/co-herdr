//! What is kept with a topic's branch in git's settings.

use crate::ask::git::{Branches, Marks, HERE};
use crate::ask::lock::{locked, repo_number};
use crate::ask::Result;
use crate::shared::topic::Branch;
use crate::time::now;

/// Where a branch is: here, and as pushed, which is looked up at the remote if it isn't known here at all.
pub struct Place {
    pub here: Option<String>,
    pub pushed: Option<String>,
}

pub fn look(branch: &str) -> Option<Place> {
    let here = HERE.commit(&format!("refs/heads/{branch}"));
    let pushed = HERE.commit(&format!("refs/remotes/origin/{branch}"));
    let there = || HERE.at_remote(branch).ok().flatten();
    let pushed = if here.is_none() { pushed.or_else(there) } else { pushed };
    (here.is_some() || pushed.is_some()).then_some(Place { here, pushed })
}

/// All that is kept with it.
pub fn topic(branch: &str) -> Result<Branch> {
    Ok(Branches::surely_ask()?.named(branch))
}

/// Keeps each of those with it, or nothing any more.
pub fn keep(branch: &str, marks: &[(&str, Option<&str>)]) -> Result<()> {
    marks.iter().try_for_each(|(name, value)| HERE.surely_set_mark(branch, name, *value))
}

pub fn seconds() -> String {
    format!("{:.0}", now().floor())
}

/// Why one can't wait for another. There are no chains, and so no two that wait for each other.
pub enum No {
    /// The other one waits itself, for that.
    Waits(String),
    /// That one waits for it.
    Awaited(String),
}

/// From now on it waits for that one. Under a lock, as two of these at once would each find nothing.
pub fn wait_for(branch: &str, other: &str) -> Result<std::result::Result<(), No>> {
    locked(&format!("waits.{}", repo_number()?), || {
        let marks = Marks::ask()?;
        if let Some(its) = marks.of(other, "coordWaits") {
            return Ok(Err(No::Waits(its.to_owned())));
        }
        // By the name that it had when the other began to wait, too.
        let old = marks.of(branch, "coordName");
        let awaited = marks.all("coordWaits").find(|(_, its)| *its == branch || Some(*its) == old);
        if let Some((by, _)) = awaited {
            return Ok(Err(No::Awaited(by.to_owned())));
        }
        keep(branch, &[("coordWaitsDone", None), ("coordWaitsAt", Some(&seconds())), ("coordWaits", Some(other))])?;
        keep(other, &[("coordName", Some(other))])?;
        Ok(Ok(()))
    })?
}
