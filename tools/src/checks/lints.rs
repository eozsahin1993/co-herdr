//! ShellCheck, and the format, the lints and the tests of the Rust. Only the checks in tests/checks/ aren't here: they are dealt out with
//! those in shell.

use super::pool::{Pool, Step};
use super::touched::Change;
use crate::run::{as_called, command};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn all(pool: &Pool) {
    for folder in ["dashboard", "tools"].into_iter().filter(|folder| Path::new(folder).join("Cargo.toml").exists()) {
        pool.starts(rust(folder), None);
    }
    shellcheck(pool);
}

/// Those of the Rust that changed.
pub fn those_of(change: &Change, pool: &Pool) {
    for folder in
        [change.is_in_the_program.then_some("dashboard"), change.is_in_the_tools.then_some("tools")].into_iter().flatten()
    {
        pool.starts(rust(folder), None);
    }
}

/// With the Rust that the caller has, as each version of it warns about something else.
fn rust(folder: &str) -> Vec<Step> {
    // The tests of the tools are those in tools/src/, as the others are checks.
    let (of, tests): (_, &[&str]) = if folder == "tools" { (" of the tools", &["--bins"]) } else { ("", &[]) };
    let step = |name: &str, words: &[&str]| {
        let mut cargo = command("cargo", words);
        as_called(&mut cargo).current_dir(folder);
        Step::new(format!("{name}{of}"), cargo)
    };
    vec![
        step("cargo fmt", &["fmt", "--check"]),
        step("cargo clippy", &["clippy", "--quiet", "--locked", "--all-targets", "--", "-D", "warnings"]),
        step("cargo test", &[&["test", "--quiet", "--locked"], tests].concat()),
    ]
}

/// The files that are in shell, without the links to bin/starter.sh, which would be read once for each.
fn scripts() -> Vec<PathBuf> {
    let in_folder = |folder: PathBuf| fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path());
    let is_shell = |file: &PathBuf| file.extension().is_some_and(|end| end == "sh");
    let skills = in_folder("skills".into())
        .filter(|folder| folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with("heel")));
    let folders = ["bin", "agents", "release", "dashboard", "tools", "tests"].map(PathBuf::from).into_iter().chain(skills);
    let alone = ["get.sh", "install.sh", "bin/heel"].map(PathBuf::from).into_iter().filter(|file| file.exists());
    let mut all: Vec<PathBuf> =
        alone.chain(folders.flat_map(in_folder).filter(is_shell)).chain(in_folder("tests/fakes".into())).collect();
    all.retain(|file| !file.is_symlink());
    all.sort();
    all
}

fn shellcheck(pool: &Pool) {
    let finds = "tests/shellcheck.sh";
    if !Path::new(finds).exists() {
        return; // it's for the shell of a repository that has some
    }
    let fails = |why: &str| {
        let mut fails = command("sh", ["-c", "echo \"$1\"; exit 1", "_"]);
        fails.arg(why.trim_end());
        pool.starts(vec![Step::new("shellcheck", fails)], None);
    };
    // Its first line is where it is. What it says of that version comes with the first one that it checks.
    let (path, note) = match Command::new(finds).output() {
        Ok(out) if out.status.success() => {
            (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
        }
        Ok(out) => return fails(&String::from_utf8_lossy(&out.stderr)),
        Err(error) => return fails(&format!("{finds} can't be started: {error}")),
    };
    if !note.is_empty() {
        println!("{}", note.trim_end());
    }
    for script in scripts() {
        let mut lint = command(path.trim_end(), ["-x"]);
        if script.starts_with("tests") && script.extension().is_some() {
            lint.arg("--exclude=SC2317,SC2329"); // functions run by name, through `check`: ShellCheck can't see that
        }
        lint.arg(&script);
        pool.starts(vec![Step::new(format!("shellcheck: {}", script.display()), lint)], None);
    }
}
