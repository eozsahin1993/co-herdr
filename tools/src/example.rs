//! What runs Heel as a whole, and is an example of its crate, as that has what opens a terminal and reads JSON. This builds it and hands
//! over to it:
//! - dashboard/src/tests/perf/: what the panes cost to run.
//! - dashboard/src/tests/from_nothing/: from nothing to a coordinator that says hello.

use crate::run::{as_called, asked, command, goes, root, Done, Stop};
use std::os::unix::process::CommandExt as _;

/// With the made-up herdr and gh.
pub fn perf(words: &[&str]) -> Done {
    let stand_in = root().join("tests/stand-in.sh");
    let stand_in = asked(as_called(&mut command(&stand_in.to_string_lossy(), [""; 0]))).ok_or_else(Stop::said)?;
    runs("perf", words, &[("HEEL_STAND_IN", &stand_in)])
}

pub fn from_nothing(words: &[&str]) -> Done {
    runs("from-nothing", words, &[])
}

fn runs(name: &str, words: &[&str], set: &[(&str, &str)]) -> Done {
    let manifest = root().join("dashboard/Cargo.toml");
    let cargo = |word: &str| {
        let mut cargo = command("cargo", [word, "--quiet", "--locked", "--example", name, "--manifest-path"]);
        as_called(cargo.arg(&manifest));
        cargo
    };
    // Built first: if that fails, it isn't a word about Heel.
    if !goes(&mut cargo("build")) {
        return Err(Stop::said());
    }
    // From here on it's that one, with its status and whatever signal it gets.
    Err(cargo("run").arg("--").args(words).envs(set.iter().copied()).exec().into())
}
