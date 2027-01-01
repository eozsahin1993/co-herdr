//! Which checks there are, by asking the files themselves: a new one needs to be named nowhere else, but for a file
//! about the tools: that goes into OF_THE_TOOLS in touched.rs.

use super::pool::Step;
use super::{Run, SAID_IN_JSON};
use crate::run::{as_called, asked, command, Done};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

pub struct Check {
    /// What its file is named after, without `test-` and with a dash between the words: "before-push".
    pub suite: String,
    /// The name of its function.
    pub name: String,
    /// The program that has those in Rust. Those in shell have their file.
    pub(super) program: Option<PathBuf>,
}

impl Check {
    pub fn id(&self) -> String {
        format!("{}:{}", self.suite, self.name)
    }

    pub fn is_rust(&self) -> bool {
        self.program.is_some()
    }

    pub fn file(&self) -> PathBuf {
        if self.is_rust() {
            Path::new("tests/checks").join(self.suite.replace('-', "_") + ".rs")
        } else {
            shell_file(&self.suite)
        }
    }

    /// It alone, in a process of its own. `ready` is the folder of the run, for what is made once for all.
    pub fn step(&self, ready: &Path) -> Step {
        let mut runs = match &self.program {
            Some(program) => {
                let name = format!("{}::{}", self.suite.replace('-', "_"), self.name);
                command(&program.to_string_lossy(), [&name, "--exact", "--nocapture", "--test-threads=1"])
            }
            None => command("bash", [self.file()]),
        };
        as_called(&mut runs).env("HEEL_CHECK", &self.name).env("HEEL_READY", ready);
        if self.is_rust() {
            // What cargo sets for a test that it runs itself.
            runs.env("CARGO_MANIFEST_DIR", fs::canonicalize("tools").unwrap_or_default());
        }
        let name = format!("{}: {}", self.suite, self.name.replace('_', " "));
        let tidies = if self.is_rust() { what_a_test_said } else { |said| said };
        Step { name, id: self.id(), command: runs, is_a_check: true, tidies }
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

fn shell_file(suite: &str) -> PathBuf {
    format!("tests/test-{suite}.sh").into()
}

/// The files with the most in them first, so that none of the long ones is left to run alone at the end.
pub fn all(run: &mut Run) -> Done<Vec<Check>> {
    let files = fs::read_dir("tests").into_iter().flatten().flatten();
    let suite = |name: String| Some(name.strip_prefix("test-")?.strip_suffix(".sh")?.to_owned());
    let mut suites: Vec<(u64, String)> = files
        .filter_map(|file| {
            Some((file.metadata().map_or(0, |about| about.len()), suite(file.file_name().to_string_lossy().into_owned())?))
        })
        .collect();
    suites.sort_by(|one, other| other.cmp(one));
    let mut checks = in_rust(run)?;
    checks.extend(in_shell(suites.into_iter().map(|(_, suite)| suite).collect(), run));
    Ok(checks)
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
    let mut suites: Vec<String> = names.iter().map(|(suite, _)| suite.clone()).collect();
    suites.sort();
    suites.dedup();
    // A test can have some of its checks here and some there.
    let is_in_rust = |suite: &String| Path::new("tests/checks").join(suite.replace('-', "_") + ".rs").exists();
    let mut there = if suites.iter().any(is_in_rust) { in_rust(run)? } else { Vec::new() };
    suites.retain(|suite| shell_file(suite).exists());
    there.extend(in_shell(suites, run));
    let mut found = Vec::new();
    for (suite, check) in names {
        let is_it = |one: &Check| one.suite == suite && check.is_none_or(|check| one.name == check);
        let (mine, rest): (Vec<_>, Vec<_>) = there.into_iter().partition(is_it);
        there = rest;
        if mine.is_empty() && !found.iter().any(is_it) && !run.has_failed(&suite) {
            run.fails(match check {
                Some(check) => format!("run.sh: there is no check {suite}:{check}"),
                None => format!("run.sh: there is no test {suite}"),
            });
        }
        found.extend(mine);
    }
    Ok(found)
}

/// Those in tests/checks/, which are built first.
fn in_rust(run: &mut Run) -> Done<Vec<Check>> {
    if !Path::new("tests/checks/main.rs").exists() {
        return Ok(Vec::new());
    }
    let mut build = command("cargo", ["test", "--no-run", "--quiet", "--locked", "--test", "checks", SAID_IN_JSON]);
    build.current_dir("tools");
    let Some(said) = run.waits_for(Step::new("the build of tests/checks", build))? else {
        return Ok(Vec::new());
    };
    let program = said.lines().filter(|line| line.contains(r#""name":"checks""#)).find_map(|line| {
        let (path, _) = line.split_once(r#""executable":""#)?.1.split_once('"')?;
        Some(PathBuf::from(path))
    });
    let names =
        program.as_ref().and_then(|program| asked(&mut command(&program.to_string_lossy(), ["--list", "--format=terse"])));
    let (Some(program), Some(names)) = (program, names) else {
        run.fails("tests/checks: nothing says which checks there are".to_owned());
        return Ok(Vec::new());
    };
    let check = |line: &str| {
        let (suite, name) = line.strip_suffix(": test")?.split_once("::")?;
        Some(Check { suite: suite.replace('_', "-"), name: name.to_owned(), program: Some(program.clone()) })
    };
    Ok(names.lines().filter_map(check).collect())
}

/// Those of these files. One that breaks, or that never comes to `finish`, fails: nothing else would say how its checks went.
fn in_shell(suites: Vec<String>, run: &mut Run) -> Vec<Check> {
    let ready = run.ready().to_owned();
    let lists = |suite: &String| {
        let mut lists = command("bash", [shell_file(suite)]);
        as_called(&mut lists).env("HEEL_CHECK", "?").env("HEEL_READY", &ready);
        lists.stdin(Stdio::null()).output()
    };
    let mut found = Vec::new();
    for some in suites.chunks(run.at_once()) {
        let said: Vec<_> = thread::scope(|scope| {
            let all: Vec<_> = some.iter().map(|suite| scope.spawn(|| lists(suite))).collect();
            all.into_iter().map(|one| one.join().expect("it only asks")).collect()
        });
        for (suite, said) in some.iter().zip(said) {
            let file = shell_file(suite).display().to_string();
            let said = match said {
                Ok(said) if said.status.success() => String::from_utf8_lossy(&said.stdout).into_owned(),
                Ok(said) => {
                    print!("{}", String::from_utf8_lossy(&said.stderr));
                    let status = said.status.code().map_or_else(|| "by a signal".to_owned(), |status| status.to_string());
                    run.fails(format!("{file}: exited {status}"));
                    continue;
                }
                Err(error) => {
                    run.fails(format!("{file}: bash can't be run: {error}"));
                    continue;
                }
            };
            let Some(names) = said.strip_suffix("finish\n") else {
                run.fails(format!("{file}: ended without finish, so nothing says how its checks went"));
                continue;
            };
            found.extend(names.lines().map(|name| Check { suite: suite.clone(), name: name.to_owned(), program: None }));
        }
    }
    found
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
