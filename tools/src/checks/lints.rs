//! The format, the lints and the tests of the Rust. Only the checks in tests/checks/ aren't here, as CI deals those out.

use super::pool::{Pool, Step};
use super::touched::Change;
use crate::run::{as_called, command};
use std::path::Path;

pub fn all(pool: &Pool) {
    for folder in ["dashboard", "tools"].into_iter().filter(|folder| Path::new(folder).join("Cargo.toml").exists()) {
        pool.starts(rust(folder), None);
    }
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
