//! What is still in shell, as it's needed before the program is there, or is called by an old path.

use crate::{files_in, root, text_of};
use std::fs;

/// Each script of Heel's by its path, but for those of the tests. One that is only a link to another isn't one of its own.
fn scripts() -> Vec<(String, String)> {
    let in_folders = ["agents", "bin", "release", "skills"]
        .into_iter()
        .flat_map(|folder| files_in(folder).into_iter().map(move |(name, text)| (format!("{folder}/{name}"), text)));
    let beside = ["", "dashboard"].into_iter().flat_map(|folder| fs::read_dir(root().join(folder)).unwrap()).map(|one| {
        let path = one.unwrap().path();
        let name = path.strip_prefix(root()).unwrap().to_str().unwrap().to_owned();
        let text = if name.ends_with(".sh") { text_of(&path) } else { String::new() };
        (name, text)
    });
    let is_one = |(name, text): &(String, String)| {
        !root().join(name).is_symlink() && (name.ends_with(".sh") || text.starts_with("#!/usr/bin/env bash"))
    };
    in_folders.chain(beside).filter(is_one).collect()
}

/// With a CDPATH that the user exports, cd can go to another folder of that name, and says where it went.
#[test]
fn a_script_finds_its_folder_with_any_cdpath() {
    let all = scripts();
    for name in ["bin/heel", "dashboard/binary.sh", "get.sh", "skills/heel-watch/hook.sh"] {
        assert!(all.iter().any(|(script, _)| script == name), "{name} isn't looked at");
    }
    for (name, text) in all {
        let wrong = text.lines().find(|line| line.contains("$(cd "));
        assert_eq!(wrong, None, "{name}: it's $(CDPATH='' cd …)");
    }
}
