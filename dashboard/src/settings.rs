//! The project's settings, which the coh-settings skill keeps: its settings.sh reads them.

use crate::system::{run, stamp, Stamp};
use std::env;
use std::path::PathBuf;

pub struct Settings {
    project: String,
    script: String,
    /// The settings file, as it was when last read.
    read: Option<(String, Stamp)>,
}

impl Settings {
    /// With the settings.sh of the clone this program is in, at dashboard/bin/.
    pub fn new(project: &str) -> Self {
        let program = env::current_exe().and_then(|path| path.canonicalize()).unwrap_or_default();
        let clone = program.ancestors().nth(3).map(PathBuf::from).unwrap_or_default();
        let script = clone.join("skills/coh-settings/settings.sh").to_string_lossy().into_owned();
        Settings { project: project.to_owned(), script, read: None }
    }

    pub fn run(&self, args: &[&str]) -> Option<String> {
        run(&self.script, &[&["--project", self.project.as_str()], args].concat())
    }

    /// The value of a setting, or "" if it isn't set. None if the file is the same as the last time,
    /// so that nothing is started for it, or if it can't be read: then the next call tries again.
    pub fn news(&mut self, key: &str) -> Option<String> {
        if self.read.as_ref().is_some_and(|(path, before)| *before == stamp(path)) {
            return None;
        }
        let path = self.run(&["path"]).unwrap_or_default().trim().to_owned();
        let before = stamp(&path); // from before it is read, so that a change meanwhile isn't missed
        let value = self.run(&["get", key]);
        self.read = (!path.is_empty() && value.is_some()).then_some((path, before));
        value.map(|value| value.trim().to_owned())
    }
}

/// Whether the panes move, as `Animations` says: they do unless it's off.
pub fn animated(value: &str) -> bool {
    !value.eq_ignore_ascii_case("off")
}
