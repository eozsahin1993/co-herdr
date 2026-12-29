//! What the panes follow of the settings, without starting anything.

use super::files::path;
use super::place::{Place, Project};
use crate::settings::logic::catalog::Key;
use crate::settings::logic::in_force::Settings;
use crate::system::{stamp, Stamp};

/// A setting in force in a project, for a pane that follows it.
pub struct Watch {
    project: Project,
    /// The settings files, the one for all projects and this project's, as they were when last read.
    read: Option<[Stamp; 2]>,
}

impl Watch {
    pub fn new(project: &str) -> Self {
        Watch { project: Project::named(project), read: None }
    }

    fn settings(&self) -> Settings {
        Settings::new(Place::here(), &self.project)
    }

    /// The items of the list "Next up", with their numbers. None if it can't be read, or if no project was found.
    pub fn next(&self) -> Option<Vec<String>> {
        if self.project.name.is_empty() {
            return None;
        }
        self.settings().next_up().ok()
    }

    /// The value in force, or "" if it has none. None if the files are the same as the last time, or if it can't be read:
    /// then the next call tries again.
    pub fn news(&mut self, key: Key) -> Option<String> {
        let settings = self.settings();
        // From before they are read, so that a change meanwhile isn't missed.
        let now = [&settings.files.shared, &settings.files.own].map(|name| stamp(path(name)));
        if self.read == Some(now) {
            return None;
        }
        let value = settings.in_force(key).ok();
        self.read = value.is_some().then_some(now);
        value.map(|(value, _)| value.trim().to_owned())
    }
}
