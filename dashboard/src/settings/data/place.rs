//! Where the settings are, and whose: which project a folder is.

use super::agents::Agents;
use crate::ask::{git, run_within, Why};
use crate::settings::logic::in_force::{Project, Result};
use crate::settings::logic::lines::text;
use std::os::unix::fs::MetadataExt;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{env, fs};

/// Where all of the settings are, the agents they are for, and the script that knows the queued topics.
#[derive(Clone)]
pub struct Place {
    pub data: String,
    pub agents: Arc<Agents>,
    pub queue: String,
    /// How long that script may take: it asks herdr, which can hang.
    pub patience: Duration,
}

impl Place {
    /// Of the clone that this program is in.
    pub fn new(data: &str, apart: bool) -> Self {
        let [agents, queue] =
            ["agents", "skills/heel-kickoff/queue.sh"].map(|name| crate::clone().join(name).to_string_lossy().into_owned());
        Place {
            data: data.to_owned(),
            agents: Arc::new(Agents::new(&agents, data, apart)),
            queue,
            patience: Duration::from_secs(5),
        }
    }

    /// For the panes.
    pub fn here() -> &'static Self {
        #[cfg(test)]
        if let Some(place) = crate::world::place() {
            return place;
        }
        static HERE: OnceLock<Place> = OnceLock::new();
        HERE.get_or_init(|| Place::new(crate::data(), true))
    }

    /// The queued topics of that project that have a place now, None if herdr doesn't answer. Only of the repo that this runs
    /// in, as another one's can't be found by its name.
    pub fn can_start(&self, project: &str) -> Option<Vec<String>> {
        if !Project::here(false).is_ok_and(|here| here.name == project) {
            return Some(Vec::new());
        }
        match run_within(self.patience, "bash", &[&self.queue, "--next"]) {
            Err(failed) if matches!(failed.why, Why::TooLong(_)) => None,
            ready => Some(ready.unwrap_or_default().lines().map(str::to_owned).collect()),
        }
    }
}

impl Project {
    /// This folder. With `here`, it's a project even outside a repo. It fails if git can't say whether it's in one: by the
    /// folder's name, a worktree would be another project, without the settings of its own.
    pub fn here(here: bool) -> Result<Self> {
        let name = |path: &str| path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_owned();
        match git::common().map_err(|failed| failed.why) {
            Ok(common) => return Ok(Project::named(&name(text(&common).rsplit_once('/').map_or("", |(folder, _)| folder)))),
            Err(Why::Ended(Some(_), _) | Why::NotThere) => {}
            Err(_) => return Err("git was stopped before it said which project this is, so nothing was done".to_owned()),
        }
        // By the name that the user reached it with, which can be a link's.
        let real = env::current_dir().unwrap_or_default();
        let same = |path: &String| {
            let (one, other) = (fs::metadata(path), fs::metadata(&real));
            path.starts_with('/')
                && one.is_ok_and(|one| other.is_ok_and(|other| (one.dev(), one.ino()) == (other.dev(), other.ino())))
        };
        let folder = env::var("PWD").ok().filter(same).unwrap_or_else(|| real.to_string_lossy().into_owned());
        Ok(Project { name: name(&folder), is_one: here })
    }
}
