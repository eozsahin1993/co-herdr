use super::list::Check;
use super::touched::{nearest, Change, ALSO, OF_THE_TOOLS};
use std::path::{Path, PathBuf};

/// Which of these files of checks go with a change of that file, by their names alone.
fn of(file: &str, suites: &[&str]) -> Vec<String> {
    let check = |suite: &&str| Check { suite: suite.to_string(), name: "one".to_owned(), program: Some(PathBuf::new()) };
    let change = Change::of(&[file.to_owned()], "");
    nearest(suites.iter().map(check).collect(), &change).into_iter().map(|check| check.suite).collect()
}

#[test]
fn a_change_has_the_checks_of_its_name() {
    let all = ["get", "install", "run", "version", "version-program"];
    assert_eq!(of("dashboard/src/get/mod.rs", &all), ["get"]);
    assert_eq!(of("get.sh", &all), ["get"]);
    assert_eq!(of("dashboard/src/update/logic.rs", &all), ["version"]);
    assert_eq!(of("dashboard/fetch.sh", &all), ["install", "version"]);
    assert_eq!(of("tests/checks/get.rs", &all), ["get"]);
    assert_eq!(of("tests/checks/version.rs", &all), ["version"]);
    // What is called like something of the tools, but isn't of them.
    assert_eq!(of("dashboard/tests/program/run.rs", &all), [""; 0]);
    assert_eq!(of("docs/get.md", &all), [""; 0]);
}

#[test]
fn a_change_of_the_tools_has_all_checks_of_those() {
    let all = ["as-merged", "get", "release", "run", "workflows"];
    for file in [
        "tools/src/main.rs",
        "tools/Cargo.toml",
        "release/notes.sh",
        ".github/workflows/panes.yml",
        "tests/run.sh",
        "tests/try.sh",
    ] {
        let mut picked = of(file, &all);
        picked.sort();
        assert_eq!(picked, ["as-merged", "release", "run", "workflows"], "{file}");
    }
    assert_eq!(of("tools/src/tried.rs", &all)[0], "as-merged");
    assert_eq!(of("tools/src/checks/pool.rs", &all)[0], "run");
    assert_eq!(of(".github/workflows/release.yml", &all)[..2], ["release", "workflows"]);
}

#[test]
fn what_the_checks_are_written_with_has_all_of_them() {
    let all = ["as-merged", "get", "run"];
    assert_eq!(of("tests/checks/check.rs", &all), all);
    assert_eq!(of("tests/checks/get.rs", &all), ["get"]);
}

/// One that is gone would be missed by nobody.
#[test]
fn the_lists_name_only_what_is_there() {
    let root = Path::new("..");
    let is_there = |suite: &str| {
        let (rust, shell) = (suite.replace('-', "_") + ".rs", format!("test-{suite}.sh"));
        root.join("tests/checks").join(rust).exists() || root.join("tests").join(shell).exists()
    };
    for suite in ALSO.iter().flat_map(|(_, suites)| suites.iter()).chain(&OF_THE_TOOLS) {
        assert!(is_there(suite), "no file of checks is called {suite}");
    }
    let folders = [".", "bin", "dashboard", "dashboard/src", "tests", "tools/src", "tools/src/checks"];
    for (name, _) in ALSO {
        let is_it = |folder: &&str| {
            let files = [name.to_owned(), format!("{name}.sh"), name.replace('-', "_") + ".rs"];
            files.iter().any(|file| root.join(folder).join(file).exists())
        };
        assert!(folders.iter().any(is_it), "nothing is called {name}");
    }
}
