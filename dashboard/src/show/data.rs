//! Where it runs.

use crate::ask::{self, git};
use crate::{clone, home};

pub fn in_repo() -> bool {
    git::common().is_ok()
}

/// "" if it's gone.
pub fn folder() -> String {
    ask::folder().unwrap_or_default()
}

/// The one that the agents run, or else this clone's.
pub fn settings_script() -> String {
    let script = "skills/heel-settings/settings.sh";
    let theirs = home().join(".claude").join(script);
    (if ask::is_program(&theirs) { theirs } else { clone().join(script) }).to_string_lossy().into_owned()
}
