//! An install into a made-up home folder, from a made-up clone. With the real install.sh, git and programs it's in
//! tests/checks/install.rs and tests/test-version.sh.

mod home;
mod words;

use super::{install, logic, Last};
use crate::installed::Places;
use crate::resume::Said;
use crate::start::Stop;
use crate::world::World;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// A machine that has all it needs but Heel, and a clone of that at main, which nobody has installed from.
fn fresh() -> World {
    let w = World::new();
    for (name, text) in [
        ("clone/bin/heel", "#!/bin/sh\n"),
        ("clone/roles/coordinator.md", "role\n"),
        ("clone/skills/heel/SKILL.md", "skill\n"),
        ("clone/skills/heel-watch/SKILL.md", "skill\n"),
        ("clone/skills/README.md", "no skill\n"),
        ("clone/dashboard/bin/unused", ""),
        (".claude/skills/herdr/SKILL.md", "herdr's\n"),
    ] {
        w.write(name, text);
    }
    w.script("clone/dashboard/fetch.sh", "#!/bin/sh\necho \"ok       the program$1\"\n");
    w.says("clone-on", "main\n");
    w.says("commands", "/sbin/init\n");
    let bin = path(&w, ".local/bin");
    w.state().sets.insert("PATH", format!("/usr/bin:{bin}"));
    w
}

/// The same, installed from a clone that follows main.
fn installed() -> World {
    let w = fresh();
    assert_eq!(heel(&w, &["--main"]).0, Ok(Last::Ends));
    w
}

fn at(w: &World, name: &str) -> PathBuf {
    w.folder().join(name)
}

fn path(w: &World, name: &str) -> String {
    at(w, name).to_string_lossy().into_owned()
}

fn places(w: &World) -> Places {
    Places { home: w.folder().clone(), data: at(w, "heel"), at_home: at(w, ".config/heel"), state: at(w, ".local/state/heel") }
}

/// How it ends, and all that it says, without the path of the home folder.
fn heel(w: &World, words: &[&str]) -> (Result<Last, i32>, String) {
    let mut said = Said::new(false);
    let call = logic::call(words).unwrap();
    let ended = install(&path(w, "clone"), &places(w), &call, &mut said).map_err(|Stop(why, status)| {
        said.lines.push(why);
        status
    });
    (ended, said.lines.join("\n").replace(&*w.folder().to_string_lossy(), "~"))
}

/// It's done, and says that.
#[track_caller]
fn says(w: &World, words: &[&str]) -> String {
    let (ended, said) = heel(w, words);
    assert_eq!(ended, Ok(Last::Ends), "{said}");
    said
}

/// The lines about what isn't right already.
fn news(said: &str) -> Vec<&str> {
    said.lines().filter(|line| !line.starts_with("ok  ") && !line.starts_with("optional ")).collect()
}

/// Where that link leads.
fn leads(w: &World, name: &str) -> String {
    fs::read_link(at(w, name))
        .map_or("nowhere".to_owned(), |to| to.to_string_lossy().replace(&*w.folder().to_string_lossy(), "~"))
}

fn link(w: &World, to: &str, name: &str) {
    let to = to.strip_prefix("~/").map_or(PathBuf::from(to), |name| at(w, name));
    let name = at(w, name);
    fs::create_dir_all(name.parent().unwrap()).unwrap();
    symlink(to, name).unwrap();
}

fn read(w: &World, name: &str) -> String {
    fs::read_to_string(at(w, name)).unwrap()
}

/// All in the home folder: each path, with the text of a file or where a link leads.
fn all(w: &World) -> Vec<String> {
    fn below(folder: &Path, all: &mut Vec<String>) {
        for file in fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()) {
            let name = file.to_string_lossy().into_owned();
            if let Ok(to) = fs::read_link(&file) {
                all.push(format!("{name} -> {}", to.display()));
            } else if file.is_dir() {
                all.push(name);
                below(&file, all);
            } else {
                all.push(format!("{name}: {}", fs::read_to_string(&file).unwrap()));
            }
        }
    }
    let mut found = vec![];
    below(w.folder(), &mut found);
    found.sort();
    found
}

/// A dry run changes nothing, whatever it says.
#[track_caller]
fn would(w: &World, words: &[&str]) -> String {
    let before = all(w);
    let (_, said) = heel(w, &[words, &["--dry-run"]].concat());
    assert_eq!(all(w), before);
    said
}
