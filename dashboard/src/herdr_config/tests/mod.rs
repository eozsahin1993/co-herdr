//! `heel sidebar` and `heel key` in a made-up world, with a real config in its home folder. What needs the real scripts, a terminal
//! or a socket is in dashboard/tests/program/sidebar.rs and tests/test-key.sh.

mod key;
mod sidebar;
mod write;

use super::{Done, Stop};
use crate::world::World;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A world with that as herdr's config, and where that is.
fn world(config: &str) -> (World, PathBuf) {
    let w = World::new();
    let path = w.folder().join(".config/herdr/config.toml");
    is_now(&path, config);
    (w, path)
}

/// From now on the config is that, and there's nothing beside it.
fn is_now(config: &Path, text: &str) {
    let folder = config.parent().unwrap();
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).unwrap();
    fs::write(config, text).unwrap();
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

/// What is in its folder.
fn beside(config: &Path) -> Vec<String> {
    let all = fs::read_dir(config.parent().unwrap()).unwrap();
    let mut all: Vec<String> = all.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

/// The config still says that, and nothing was put beside it.
#[track_caller]
fn untouched(config: &Path, text: &str) {
    assert_eq!(read(config), text);
    assert_eq!(beside(config), ["config.toml"]);
}

fn backup(config: &Path) -> PathBuf {
    config.with_file_name("config.toml.before-heel")
}

fn may(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// Root may write anything, as in a container.
fn is_root() -> bool {
    // SAFETY: it only asks.
    unsafe { libc::geteuid() == 0 }
}

/// What it says, whether it can do it or not, and its status.
fn end(done: Done) -> (String, i32) {
    match done {
        Ok(text) => (text, 0),
        Err(Stop::Said(text)) => (text, 1),
        Err(Stop::Wrong(text, status)) => (text, status),
    }
}

#[track_caller]
fn has(text: &str, all: &[&str]) {
    for one in all {
        assert!(text.contains(one), "it doesn't say {one:?}:\n{text}");
    }
}

#[track_caller]
fn lacks(text: &str, one: &str) {
    assert!(!text.contains(one), "it says {one:?}:\n{text}");
}
