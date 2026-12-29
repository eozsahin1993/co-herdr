//! What the settings read, ask and write: which project it is, their files, and the agents that they are for.

pub mod agents;
pub mod files;
pub mod table;
pub mod watch;

use crate::settings::logic::catalog::Key;
use crate::settings::logic::lines::text;
use crate::settings::Settings;
use crate::system::{run_within, TooLong};
use agents::Agents;
use files::Result;
use std::os::unix::fs::MetadataExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{env, fs, io};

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
}

/// Which project a folder is: the repo that it's in, by its main checkout's folder name, or the folder itself outside a repo.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    /// Whether it's one without any settings yet.
    pub is_one: bool,
}

impl Project {
    pub fn named(name: &str) -> Self {
        Project { name: name.to_owned(), is_one: true }
    }

    /// This folder. With `here`, it's a project even outside a repo. It fails if git can't say whether it's in one: by the
    /// folder's name, a worktree would be another project, without the settings of its own.
    pub fn here(here: bool) -> Result<Self> {
        let name = |path: &str| path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_owned();
        let git =
            Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).stdin(Stdio::null()).output();
        match git {
            Ok(said) if said.status.success() => {
                let common = text(&said.stdout);
                let common = common.trim_end_matches('\n');
                return Ok(Project::named(&name(common.rsplit_once('/').map_or("", |(folder, _)| folder))));
            }
            Ok(said) if said.status.code().is_some() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("git was stopped before it said which project this is, so nothing was done".to_owned()),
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

impl Settings {
    /// The queued topics that have a place now, after a change of the limit on busy agents: no lead's turn ends then, which
    /// would tell the coordinator. Only of the repo that this runs in, as another one's can't be found by its name.
    pub fn can_start(&mut self, key: Key) -> Result<Vec<String>, TooLong> {
        if key != Key::Workers || !Project::here(false).is_ok_and(|here| here.name == self.files.project) {
            return Ok(Vec::new());
        }
        self.files.unlock(); // all is written, and nobody has to wait for this
        let ready = run_within(self.patience, "bash", &[&self.queue, "--next"])?;
        Ok(ready.unwrap_or_default().lines().map(str::to_owned).collect())
    }
}
