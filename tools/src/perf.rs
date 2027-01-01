//! What the panes cost to run. All of it is in dashboard/src/tests/perf/, an example of that crate, as it has what opens a terminal and
//! reads JSON. This builds it, and the made-up herdr and gh that it needs, and hands over to it.

use crate::run::{as_called, asked, command, goes, root, Done, Stop};
use std::os::unix::process::CommandExt as _;

pub fn run(words: &[&str]) -> Done {
    let (stand_in, manifest) = (root().join("tests/stand-in.sh"), root().join("dashboard/Cargo.toml"));
    let stand_in = asked(as_called(&mut command(&stand_in.to_string_lossy(), [""; 0]))).ok_or_else(Stop::said)?;
    let cargo = |word: &str| {
        let mut cargo = command("cargo", [word, "--quiet", "--locked", "--example", "perf", "--manifest-path"]);
        as_called(cargo.arg(&manifest));
        cargo
    };
    // Built first: if that fails, it isn't a word about the panes.
    if !goes(&mut cargo("build")) {
        return Err(Stop::said());
    }
    // From here on it's that one, with its status and whatever signal it gets.
    Err(cargo("run").arg("--").args(words).env("HEEL_STAND_IN", stand_in).exec().into())
}
