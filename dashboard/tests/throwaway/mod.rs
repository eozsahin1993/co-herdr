//! What each test in program/ and real/ has: a folder of its own with a home, the project "app", which is a clone of a bare repository
//! beside it, and an environment in which nothing is the caller's but the PATH, behind the made-up herdr, gh and claude. And for what
//! goes by way of Heel's scripts, a clone of Heel, whose program is the one that cargo has just built.

#[path = "../../src/tests/real_git.rs"]
mod real_git;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;
use std::{env, fs};

pub type Sets = BTreeMap<OsString, OsString>;

/// This checkout, as cargo says it now: what it said as it built this can be of another checkout, where several are built into one
/// folder. The same for the program.
pub fn root() -> PathBuf {
    let dashboard = env::var_os("CARGO_MANIFEST_DIR").expect("cargo runs these");
    fs::canonicalize(Path::new(&dashboard).join("..")).expect("it's there")
}

/// With HEEL_PROGRAM it's that one, such as the one that is about to be published.
pub fn program() -> PathBuf {
    let built = || env::var_os("CARGO_BIN_EXE_heel").unwrap_or_else(|| env!("CARGO_BIN_EXE_heel").into());
    env::var_os("HEEL_PROGRAM").unwrap_or_else(built).into()
}

/// The program with the made-up commands. tests/stand-in.sh builds it when it has to.
fn stand_in() -> &'static OsString {
    static PROGRAM: OnceLock<OsString> = OnceLock::new();
    let asks = || said(&mut Command::new(root().join("tests/stand-in.sh"))).into();
    PROGRAM.get_or_init(|| env::var_os("HEEL_STAND_IN").unwrap_or_else(asks))
}

/// What a command prints that has to go well.
fn said(command: &mut Command) -> String {
    let end = command.stderr(Stdio::inherit()).output().expect("it can be run");
    assert!(end.status.success(), "{command:?} failed");
    String::from_utf8_lossy(&end.stdout).trim_end().to_owned()
}

/// A new folder with all of it, and its environment. Whoever takes it, takes it away.
pub fn new() -> (PathBuf, Sets) {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let stand_in = stand_in(); // before there is a folder that nobody would take away if that fails
    let name = format!("heel-test-{}-{}", std::process::id(), MADE.fetch_add(1, Relaxed));
    let folder = env::temp_dir().canonicalize().expect("there is a folder for what is only for now").join(name);
    fs::create_dir(&folder).expect("can't make a folder"); // it fails if it's there, so it's never another one's
    let mut sets = real_git::lay_out(&folder, None);
    // What a test puts in bin/ goes before the made-up commands.
    let first = [folder.join("bin"), root().join("tests/fakes")];
    let path = env::join_paths(first.into_iter().chain(env::split_paths(&sets[&OsString::from("PATH")]))).unwrap();
    for (name, value) in [
        ("PATH", path),
        ("GIT_CONFIG_GLOBAL", folder.join(".gitconfig").into()),
        ("HOME", folder.join("home").into()),
        ("XDG_CONFIG_HOME", folder.join("home/.config").into()),
        ("TMPDIR", folder.join("tmp").into()),
        ("FAKE", folder.join("fake").into()),
        ("HEEL_STAND_IN", stand_in.clone()),
        ("HEEL_ONLY_IN", folder.clone().into()),
        ("HEEL_PROC", folder.join("proc").into()),
        ("HERDR_ENV", "1".into()),
    ] {
        sets.insert(name.into(), value);
    }
    for made in ["home/.claude/skills", "home/.config", "tmp", "fake", "bin"] {
        fs::create_dir_all(folder.join(made)).expect("can't make a folder");
    }
    fs::write(folder.join("fake/calls"), "").expect("can't write");
    (folder, sets)
}

/// A command of that name there, in front of any other one. By another process, as no file can be run on Linux that one still has open to
/// write, also if it only got it from this one.
pub fn has_command(folder: &Path, name: &str, script: &str) {
    let writes = r#"printf %s "$1" >"$0" && chmod 755 "$0""#;
    said(Command::new("/bin/sh").args(["-c", writes]).arg(folder.join("bin").join(name)).arg(script));
}

/// A clone of Heel in heel/, and where its program is, which that one is copied to. It goes by its sources to tell the program's name, so
/// without any it has another name than anywhere else. By another process, as above.
pub fn clones_heel(folder: &Path, sets: &Sets, program: &Path) -> PathBuf {
    static NAME: OnceLock<String> = OnceLock::new();
    let runs = |script: &str| {
        let mut bash = Command::new("bash");
        bash.args(["-c", script, "_"]).args([&root(), program]).env_clear().envs(sets).current_dir(folder);
        said(&mut bash)
    };
    let copies = r#"set -e
        mkdir -p heel/dashboard/src/settings heel/dashboard/bin
        : >heel/dashboard/src/main.rs && : >heel/dashboard/src/settings/mod.rs
        cp -R "$1/agents" "$1/bin" "$1/skills" "$1/herdr-plugin.toml" heel
        cp -RP "$1"/dashboard/*.sh "$1"/dashboard/Cargo.* heel/dashboard"#;
    runs(copies);
    let name = NAME.get_or_init(|| runs(r#"source heel/dashboard/binary.sh && echo "${program##*/}""#));
    let its = folder.join("heel/dashboard/bin").join(name);
    // A link where that can be, as a Mac looks at each new program before it runs it.
    if fs::hard_link(program, &its).is_err() {
        runs(&format!(r#"cp "$2" heel/dashboard/bin/{name}"#));
    }
    its
}
