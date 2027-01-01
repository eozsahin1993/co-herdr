//! Which checks there are, by asking the files themselves: a new one needs to be named nowhere else, but for a file
//! about the tools: that goes into OF_THE_TOOLS in touched.rs.

use super::pool::Step;
use super::{Run, SAID_IN_JSON};
use crate::run::{as_called, asked, command, Done};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Check {
    /// What its file in tests/checks/ is named after, with a dash between the words: "before-push".
    pub suite: String,
    /// The name of its function.
    pub name: String,
    /// The program that has all of them.
    pub(super) program: PathBuf,
}

impl Check {
    pub fn id(&self) -> String {
        format!("{}:{}", self.suite, self.name)
    }

    pub fn file(&self) -> PathBuf {
        file_of(&self.suite)
    }

    /// It alone, in a process of its own.
    pub fn step(&self) -> Step {
        let in_rust = format!("{}::{}", self.suite.replace('-', "_"), self.name);
        let mut runs = command(&self.program.to_string_lossy(), [&in_rust, "--exact", "--nocapture", "--test-threads=1"]);
        // What cargo sets for a test that it runs itself.
        as_called(&mut runs).env("CARGO_MANIFEST_DIR", fs::canonicalize("tools").unwrap_or_default());
        let name = format!("{}: {}", self.suite, self.name.replace('_', " "));
        Step { name, id: self.id(), command: runs, is_a_check: true, tidies: what_a_test_said }
    }
}

/// Without what Rust's own test program says about it.
fn what_a_test_said(said: String) -> String {
    let is_about = |line: &str| {
        line.is_empty()
            || line == "failures:"
            || line.starts_with("running 1 test")
            || line.starts_with("test result: ")
            || line.starts_with("note: run with `RUST_BACKTRACE=1`")
            || line.starts_with("test ") && (line.ends_with(" ... ok") || line.ends_with(" ... FAILED"))
            || line.starts_with("    ") && line.contains("::") && !line.trim_start().contains(' ')
    };
    said.lines().filter(|line| !is_about(line)).map(|line| format!("      {line}\n")).collect()
}

fn file_of(suite: &str) -> PathBuf {
    Path::new("tests/checks").join(suite.replace('-', "_") + ".rs")
}

/// Each as "<file>" or "<file>:<check>". What isn't there fails.
pub fn of(names: &[&str], run: &mut Run) -> Done<Vec<Check>> {
    let names: Vec<(String, Option<&str>)> = names
        .iter()
        .map(|name| match name.split_once(':') {
            Some((suite, check)) => (suite.replace('_', "-"), Some(check)),
            None => (name.replace('_', "-"), None),
        })
        .collect();
    // Nothing is built for a name that isn't there.
    let is_there = names.iter().any(|(suite, _)| file_of(suite).exists());
    let mut there = match if is_there { built(run)? } else { Some(Vec::new()) } {
        Some(there) => there,
        None => return Ok(Vec::new()), // that is said, and nobody knows which there are
    };
    let mut found = Vec::new();
    for (suite, check) in names {
        let is_it = |one: &Check| one.suite == suite && check.is_none_or(|check| one.name == check);
        let (mine, rest): (Vec<_>, Vec<_>) = there.into_iter().partition(is_it);
        there = rest;
        if mine.is_empty() && !found.iter().any(is_it) {
            run.fails(match check {
                Some(check) => format!("run.sh: there is no check {suite}:{check}"),
                None => format!("run.sh: there is no test {suite}"),
            });
        }
        found.extend(mine);
    }
    Ok(found)
}

/// All there are. Without them if they can't be built, which is said.
pub fn all(run: &mut Run) -> Done<Vec<Check>> {
    Ok(built(run)?.unwrap_or_default())
}

/// What is in tests/checks/, once that is built.
fn built(run: &mut Run) -> Done<Option<Vec<Check>>> {
    if !Path::new("tests/checks/main.rs").exists() {
        return Ok(Some(Vec::new()));
    }
    let mut build = command("cargo", ["test", "--no-run", "--quiet", "--locked", "--test", "checks", SAID_IN_JSON]);
    build.current_dir("tools");
    let Some(said) = run.waits_for(Step::new("the build of tests/checks", build))? else {
        return Ok(None);
    };
    let program = said.lines().filter(|line| line.contains(r#""name":"checks""#)).find_map(|line| {
        let (path, _) = line.split_once(r#""executable":""#)?.1.split_once('"')?;
        Some(PathBuf::from(path))
    });
    let names =
        program.as_ref().and_then(|program| asked(&mut command(&program.to_string_lossy(), ["--list", "--format=terse"])));
    let (Some(program), Some(names)) = (program, names) else {
        run.fails("tests/checks: nothing says which checks there are".to_owned());
        return Ok(None);
    };
    let check = |line: &str| {
        let (suite, name) = line.strip_suffix(": test")?.split_once("::")?;
        Some(Check { suite: suite.replace('_', "-"), name: name.to_owned(), program: program.clone() })
    };
    Ok(Some(names.lines().filter_map(check).collect()))
}

/// The real git, python3 and jq come first, for all that runs here. On macOS those in /usr/bin can be Apple's stubs, which look for
/// the real ones on every call: slowly, in a temp home folder.
pub fn has_the_real_tools() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    for tool in ["git", "python3", "jq"] {
        let is_stub =
            folders.iter().map(|folder| folder.join(tool)).find(|file| file.exists()) == Some(Path::new("/usr/bin").join(tool));
        let real = if is_stub { Command::new("xcrun").args(["-f", tool]).output().ok() } else { None };
        let real =
            real.filter(|out| out.status.success()).map(|out| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end()));
        if let Some(folder) = real.as_deref().and_then(Path::parent).filter(|folder| *folder != Path::new("/usr/bin")) {
            folders.insert(0, folder.to_owned());
        }
    }
    if let Ok(path) = std::env::join_paths(folders) {
        std::env::set_var("PATH", path);
    }
}
