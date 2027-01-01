//! What Heel's sources have to keep to, by reading them: who may know whom, who asks, where colors are from, and
//! what the scripts in shell do. Nothing is run.

mod code;
mod colors;
mod shell;
mod windows;

use std::fs;
use std::path::{Path, PathBuf};

/// The clone's own folder.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_owned()
}

/// What is in that file. It can be anything that someone has in their clone, so not all of it has to be text.
fn text_of(path: &Path) -> String {
    String::from_utf8_lossy(&fs::read(path).unwrap()).into_owned()
}

/// Every file in that folder of the clone but for those of tests, by its path in there, in order.
fn files_in(folder: &str) -> Vec<(String, String)> {
    let (mut files, root) = (vec![], root().join(folder));
    add(&root, &root, &mut files);
    files.sort();
    files
}

fn add(root: &Path, folder: &Path, files: &mut Vec<(String, String)>) {
    for one in fs::read_dir(folder).unwrap() {
        let path = one.unwrap().path();
        if path.file_name().is_some_and(|name| name.to_str().unwrap().starts_with('.')) {
            continue; // what a Mac leaves in a folder
        }
        if !path.is_dir() {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().to_owned();
            files.push((name, text_of(&path)));
        } else if !path.ends_with("tests") {
            add(root, &path, files);
        }
    }
}
