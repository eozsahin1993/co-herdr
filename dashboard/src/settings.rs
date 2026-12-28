//! The settings in force in a project, which the coh-settings skill keeps: its settings.sh reads them.

use crate::system::{run, stamp, Stamp};
use std::env;
use std::path::PathBuf;

pub struct Settings {
    project: String,
    script: String,
    /// The settings files, the one for all projects and this project's, as they were when last read.
    read: Option<Vec<(String, Stamp)>>,
}

/// The settings.sh of the clone this program is in, at dashboard/bin/.
pub fn script() -> String {
    let program = env::current_exe().and_then(|path| path.canonicalize()).unwrap_or_default();
    let clone = program.ancestors().nth(3).map(PathBuf::from).unwrap_or_default();
    clone.join("skills/coh-settings/settings.sh").to_string_lossy().into_owned()
}

impl Settings {
    pub fn new(project: &str) -> Self {
        Settings { project: project.to_owned(), script: script(), read: None }
    }

    pub fn run(&self, args: &[&str]) -> Option<String> {
        run(&self.script, &[&["--project", self.project.as_str()], args].concat())
    }

    /// The value of a setting in force, or "" if it has none. None if the files are the same as the last time,
    /// so that nothing is started for it, or if it can't be read: then the next call tries again.
    pub fn news(&mut self, key: &str) -> Option<String> {
        if self.read.as_ref().is_some_and(|files| files.iter().all(|(path, before)| *before == stamp(path))) {
            return None;
        }
        let files = self.run(&["files"]).unwrap_or_default();
        // From before they are read, so that a change meanwhile isn't missed.
        let before: Vec<_> = files.lines().map(|path| (path.to_owned(), stamp(path))).collect();
        let value = self.run(&["get", key]);
        self.read = (!before.is_empty() && value.is_some()).then_some(before);
        value.map(|value| value.trim().to_owned())
    }
}

/// Whether the panes move, as `Animations` says: they do unless it's off.
pub fn animated(value: &str) -> bool {
    !value.eq_ignore_ascii_case("off")
}
