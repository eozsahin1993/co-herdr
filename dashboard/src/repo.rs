//! The repository that Heel runs in here, as all its topics share it: what it's called, what is set for it, and where its worktrees
//! are.

use crate::agents;
use crate::ask::{git, herdr, Result};
use crate::settings::data::editor::Editor;
use crate::settings::data::place::Place;
use crate::settings::logic::catalog::{limit, Key};
use crate::settings::logic::commands::Told;
use crate::settings::logic::in_force::Project;
use crate::shared::agent::Agent;
use crate::shared::topic::Space;

pub struct Repo {
    /// Its git folder.
    pub common: String,
    /// What it's called, as its settings are.
    pub name: String,
}

impl Repo {
    pub fn here() -> Result<Self> {
        let common = String::from_utf8_lossy(&git::common()?).into_owned();
        let name = common.rsplit('/').nth(1).unwrap_or_default().to_owned();
        Ok(Repo { common, name })
    }

    fn told(&self, key: Key) -> std::result::Result<Vec<Told>, String> {
        Editor::new(Place::here(), &Project::named(&self.name)).settings().get(key.name())
    }

    /// What is set there, "" if nothing is. What there is to know about that is said. If it can't be read, that is said too: a limit
    /// or a permission mode must not be left out in silence.
    pub fn setting(&self, key: Key) -> std::result::Result<String, String> {
        let told = self.told(key).map_err(|why| {
            eprintln!("settings.sh: {why}");
            format!("can't read {} in the settings of {}", key.name(), self.name)
        })?;
        for told in &told {
            if let Told::Warned(what) = told {
                eprintln!("{what}");
            }
        }
        Ok(value(told))
    }

    /// What its leads and workers run on, as far as that can be told.
    pub fn seen_agent(&self) -> &'static dyn agents::Agent {
        agents::seen(self.told(Key::Agent).ok().map(value).as_deref())
    }

    /// How many leads and workers may be busy at once. None without a limit.
    pub fn limit(&self) -> std::result::Result<Option<usize>, String> {
        Ok(limit(&self.setting(Key::Workers)?))
    }

    /// Its main checkout, which its git folder is in.
    pub fn checkout(&self) -> &str {
        self.common.rsplit_once('/').map_or(".", |(folder, _)| folder)
    }

    /// Where the topic of that name has its worktree, or will have it.
    pub fn worktree(&self, name: &str) -> String {
        crate::home().join(".herdr/worktrees").join(&self.name).join(name).to_string_lossy().into_owned()
    }

    /// Whether it's there, and this repository's. One in a folder of the same name has its own in the same place.
    pub fn has_worktree(&self, name: &str) -> bool {
        let common = git::run(&["-C", &self.worktree(name), "rev-parse", "--path-format=absolute", "--git-common-dir"]);
        common.is_ok_and(|common| common.trim_end_matches('\n') == self.common)
    }

    /// The agents in the worktrees of its topics. herdr's names count for all projects, and another one can have a topic of the same
    /// name.
    pub fn agents(&self) -> Result<Vec<Agent>> {
        let spaces = herdr::spaces()?;
        Ok(self.of_its(&spaces, herdr::agents()?))
    }

    /// Of all those, the ones in its topics.
    pub fn of_its(&self, spaces: &[Space], agents: Vec<Agent>) -> Vec<Agent> {
        let ours: Vec<_> = spaces.iter().filter(|space| space.is_topic(Some(&self.common))).map(|space| &space.id).collect();
        agents.into_iter().filter(|agent| agent.space.is_some() && ours.contains(&&agent.space)).collect()
    }
}

fn value(told: Vec<Told>) -> String {
    let mut said = told.into_iter().filter_map(|told| if let Told::Said(value) = told { Some(value) } else { None });
    said.next_back().unwrap_or_default()
}
