//! The commands that all of it asks: git, gh and the like. What goes wrong in one is said by itself, on stderr.

use std::ffi::OsStr;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

/// It ends here, with that status and why. Without a word if that was said already.
#[derive(Debug)]
pub struct Stop {
    pub why: String,
    pub status: u8,
}

pub type Done<T = ()> = Result<T, Stop>;

impl Stop {
    pub fn new(why: impl Into<String>, status: u8) -> Self {
        Stop { why: why.into(), status }
    }

    /// Why was said already.
    pub fn said() -> Self {
        Stop::new("", 1)
    }
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Stop::new(error.to_string(), 1)
    }
}

pub fn command<S: AsRef<OsStr>>(name: &str, words: impl IntoIterator<Item = S>) -> Command {
    let mut command = Command::new(name);
    command.args(words);
    command
}

/// What it said, without the ends of its last lines, as in `$(...)`. None if it failed.
pub fn asked(command: &mut Command) -> Option<String> {
    said_by(command.stderr(Stdio::inherit())).map_err(|error| cant(command, &error)).ok()?
}

/// The same, and nothing is said if it fails.
pub fn quietly(command: &mut Command) -> Option<String> {
    said_by(command.stderr(Stdio::null())).ok()?
}

/// The same, or why it failed: what it said on stderr, with as many lines as that has.
pub fn says_why(command: &mut Command) -> Result<String, String> {
    let out =
        command.stdin(Stdio::null()).output().map_err(|error| format!("{}: {error}", command.get_program().to_string_lossy()))?;
    if out.status.success() {
        Ok(text(&out.stdout))
    } else {
        Err(text(&out.stderr))
    }
}

/// Whether there is such a command.
pub fn is_there(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    let is_one = |file: PathBuf| fs::metadata(file).is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0);
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|folder| is_one(folder.join(name)))
}

fn said_by(command: &mut Command) -> io::Result<Option<String>> {
    let out = command.stdin(Stdio::null()).output()?;
    Ok(out.status.success().then(|| text(&out.stdout)))
}

fn text(said: &[u8]) -> String {
    String::from_utf8_lossy(said).trim_end_matches('\n').to_owned()
}

/// Whether it goes well. What it prints is shown.
pub fn goes(command: &mut Command) -> bool {
    command.status().map_err(|error| cant(command, &error)).is_ok_and(|status| status.success())
}

/// As `asked`, with that text for it to read.
pub fn asked_with(input: &[u8], command: &mut Command) -> Option<String> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|error| cant(command, &error)).ok()?;
    let written = child.stdin.take().expect("it's a pipe").write_all(input);
    let out = child.wait_with_output().ok()?;
    (written.is_ok() && out.status.success()).then(|| text(&out.stdout))
}

fn cant(command: &Command, error: &io::Error) {
    eprintln!("{} can't be run: {error}", command.get_program().to_string_lossy());
}

pub fn git(words: &[&str]) -> Command {
    command("git", words)
}

/// A commit by its full name, or None if there is no such one here.
pub fn commit_of(name: &str) -> Option<String> {
    quietly(&mut git(&["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")]))
}

/// Its first characters, as in what is said of it.
pub fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// What it was called with, or it ends here.
pub fn needs(name: &str) -> Done<String> {
    env::var(name).map_err(|_| Stop::new(format!("${name} isn't set"), 1))
}

/// By `sleep`, so that a test can have one that doesn't.
pub fn pause(seconds: u32) {
    goes(&mut command("sleep", [seconds.to_string()]));
}

/// Whether it was told to stop, as by Ctrl-C.
static IS_TO_STOP: AtomicBool = AtomicBool::new(false);

/// From here on it isn't ended by INT, TERM and HUP: it ends itself at the next `waits`, and clears away what it has made.
pub fn ends_by_itself() {
    extern "C" {
        fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    }
    extern "C" fn stops(_: i32) {
        IS_TO_STOP.store(true, Ordering::Relaxed);
    }
    // INT, TERM and HUP have these numbers on every Unix.
    for number in [2, 15, 1] {
        // SAFETY: that is the C library's own function, which the standard library is linked with, and all that the handler does is
        // to set a flag.
        unsafe { signal(number, stops) };
    }
}

/// For that long, or until it's told to stop: then it ends.
pub fn waits(time: Duration) -> Done {
    let began = Instant::now();
    while !IS_TO_STOP.load(Ordering::Relaxed) {
        let Some(left) = time.checked_sub(began.elapsed()).filter(|left| !left.is_zero()) else { return Ok(()) };
        thread::sleep(left.min(Duration::from_millis(50)));
    }
    Err(Stop::said())
}

/// What git sets for a hook is about the push that waits, and not for what is asked here.
pub fn forgets_the_hook() -> Done {
    let names = asked(&mut git(&["rev-parse", "--local-env-vars"])).ok_or_else(Stop::said)?;
    names.lines().for_each(|name| env::remove_var(name));
    Ok(())
}

/// That command gets the environment that tools/run.sh was called with, and not what cargo has set for the tools themselves.
pub fn as_called(command: &mut Command) -> &mut Command {
    const OF_CARGO: [&str; 6] =
        ["CARGO", "CARGO_BIN_NAME", "CARGO_CRATE_NAME", "CARGO_MANIFEST_DIR", "CARGO_MANIFEST_PATH", "CARGO_PRIMARY_PACKAGE"];
    for (name, _) in env::vars_os() {
        let known = name.to_string_lossy();
        if OF_CARGO.contains(&&*known) || known.starts_with("CARGO_PKG_") {
            command.env_remove(&name);
        }
    }
    match env::var_os("HEEL_TOOLCHAIN").filter(|name| !name.is_empty()) {
        Some(name) => command.env("RUSTUP_TOOLCHAIN", name),
        None => command.env_remove("RUSTUP_TOOLCHAIN"),
    };
    command.env_remove("HEEL_TOOLCHAIN")
}

/// The checkout that this belongs to. Cargo says where it is, also when what it has built is used for another checkout.
pub fn root() -> PathBuf {
    let tools = env::var_os("CARGO_MANIFEST_DIR").expect("tools/run.sh calls this with cargo");
    Path::new(&tools).parent().expect("it's in tools/").to_owned()
}

/// What the ready-made program of that checkout is named after, as dashboard/binary.sh has it.
pub fn key_of(checkout: &Path) -> Done<String> {
    let script = r#"source "$1/dashboard/binary.sh"; echo "$program_key""#;
    asked(command("bash", ["-c", script, "_"]).arg(checkout))
        .filter(|key| !key.is_empty())
        .ok_or_else(|| Stop::new(format!("can't tell what the program of {} is named after", checkout.display()), 1))
}

/// One more line at the end of the file that a variable names, as GitHub's $GITHUB_OUTPUT.
pub fn adds_to(variable: &str, line: &str) -> Done {
    let mut file = fs::OpenOptions::new().append(true).create(true).open(needs(variable)?)?;
    Ok(writeln!(file, "{line}")?)
}

/// A new folder, which is gone afterwards.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Done<Self> {
        let of = env::temp_dir();
        for n in 0..100 {
            let folder = of.join(format!("heel-tools.{}-{n}", process::id()));
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(Folder(folder)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(Stop::new(format!("no folder can be made in {}: {error}", of.display()), 1)),
            }
        }
        Err(Stop::new(format!("no folder can be made in {}", of.display()), 1))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
