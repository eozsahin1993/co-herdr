//! What the guard is given, and the two files that let something through: the user's /heel yourself, and the yes for a merge.

use super::logic::{Commit, Env};
use crate::may_merge::data::marks;
use std::io::{self, Read};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;
use std::{env, fs};

pub fn given() -> Vec<u8> {
    let mut given = Vec::new();
    let _ = io::stdin().read_to_end(&mut given); // half of it is no JSON, and then the tool runs
    given
}

/// The variables that the tool will have, too.
pub fn env() -> Env {
    env::vars_os().map(|(name, value)| (name.into_vec(), value.into_vec())).collect()
}

/// Which session this is.
pub fn session() -> String {
    env::var("CLAUDE_CODE_SESSION_ID").ok().filter(|id| !id.is_empty()).unwrap_or_else(|| "unknown".to_owned())
}

fn free(session: &str) -> PathBuf {
    crate::state().join(format!("yourself-{session}"))
}

/// Until when nothing is refused in that session, as it's written down.
pub fn free_until(session: &str) -> Option<String> {
    fs::read(free(session)).ok().map(|text| String::from_utf8_lossy(&text).into_owned())
}

/// If that fails, the guard stays.
pub fn set_free(session: &str, until: f64) {
    let _ = fs::create_dir_all(crate::state()).and_then(|()| fs::write(free(session), format!("{until:.0}\n")));
}

pub fn no_longer_free(session: &str) {
    let _ = fs::remove_file(free(session));
}

/// When may-merge.sh said yes to a merge of that commit the last time, in seconds since 1970.
pub fn yes_at(commit: &Commit) -> Option<f64> {
    let yes = marks();
    let at = |file: PathBuf| {
        let file = fs::symlink_metadata(file).ok().filter(fs::Metadata::is_file)?;
        file.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|since| since.as_secs_f64())
    };
    match commit {
        Commit::Named(commit) => at(yes.join(commit)),
        Commit::Any => fs::read_dir(yes).ok()?.flatten().filter_map(|file| at(file.path())).max_by(f64::total_cmp),
        Commit::None => None,
    }
}
