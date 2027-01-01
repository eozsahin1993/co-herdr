//! The one place that asks what is around: herdr, git and GitHub, and any other command. An answer comes within a time limit or
//! not at all, and what comes instead says what failed: `gh pr list: not logged in`.
//!
//! herdr.rs, git.rs and github.rs give what they were told as the types of ../shared/. Nobody else runs these three:
//! dashboard/tests/sources/windows.rs looks for it.

pub mod beside;
pub mod git;
pub mod github;
mod harmless;
pub mod herdr;
pub mod lock;
pub mod processes;
pub mod queue;
pub mod reviews;
mod terminal;
mod tied;
pub mod turns;

pub mod prompt;

use crate::time::ticks;
use serde_json::Value;
use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use std::{env, fmt};
pub use terminal::Terminal;
pub use tied::Halts;
use tied::Tied;

/// How long a command may take.
const LIMIT: Duration = Duration::from_secs(30);
/// The same for one that has no limit.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// How much is kept of what a command says went wrong.
const WORDS: usize = 65_536;

/// What gave no answer, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    /// In the words of who would type it: "gh pr list".
    pub what: String,
    pub why: Why,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// There is no such command here.
    NotThere,
    /// It's there, or herdr's socket is, but can't be used.
    Broken(String),
    TooLong(Duration),
    /// Another process has the lock for it, and has had it for long. With what to do if there is none.
    Held(String),
    /// It ended with that status, or None if it was stopped, and said that.
    Ended(Option<i32>, String),
    /// herdr said no: its code for that, and its words.
    Refused(String, String),
    /// It answered something else than was asked for.
    Odd,
}

pub type Result<T> = std::result::Result<T, Failed>;

impl Failed {
    pub fn new(what: impl Into<String>, why: Why) -> Self {
        Failed { what: what.into(), why }
    }

    /// What a script ends with that can't go on without it: its own status, as with `set -e` in shell.
    pub fn status(&self) -> i32 {
        match self.why {
            Why::Ended(Some(status), _) => status,
            Why::NotThere => 127,
            _ => 1,
        }
    }

    /// Whether it said that.
    pub fn says(&self, text: &str) -> bool {
        matches!(&self.why, Why::Ended(_, words) if words.contains(text))
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.what, self.why)
    }
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let first = |words: &str| crate::text::clean(words.lines().find(|line| !line.trim().is_empty()).unwrap_or_default());
        match self {
            Why::NotThere => write!(f, "that isn't installed, or not on the PATH"),
            Why::Broken(words) | Why::Held(words) => write!(f, "{words}"),
            Why::TooLong(limit) => write!(f, "no answer within {} seconds", limit.as_secs()),
            Why::Ended(_, words) | Why::Refused(_, words) if !first(words).is_empty() => write!(f, "{}", first(words)),
            Why::Ended(Some(status), _) => write!(f, "it ended with status {status}, without a word"),
            Why::Ended(None, _) => write!(f, "it was stopped"),
            Why::Refused(code, _) => write!(f, "herdr said {code}"),
            Why::Odd => write!(f, "its answer can't be read"),
        }
    }
}

/// The process group of a command. Only one of its own can be ended as a whole, with all that the command started. Such a one has no
/// terminal either: see apart.
#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    /// The one of this program, so that Ctrl-C in the terminal reaches both.
    Ours,
    /// One of its own, which goes on when Ctrl-C is pressed.
    Own,
    /// One of its own, and what ends this program ends it too. Only for one command at a time.
    Tied,
}

/// Gives a command a session, and so a process group, of its own. In a group that isn't in front, one that asks something on the terminal
/// would be stopped by the system, and whoever waits for it would wait for ever. Without a terminal, asking fails at once.
fn apart(command: &mut Command) {
    let begins = || if unsafe { libc::setsid() } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
    // SAFETY: setsid is allowed between fork and exec, and nothing else is done there.
    unsafe { command.pre_exec(begins) };
}

/// How long one word of a command can be, in bytes. On Linux each may have so many, and all of them together far more: that much isn't
/// asked for, as a program built with musl is told too little, whatever the kernel takes.
#[cfg(target_os = "linux")]
pub fn longest_word() -> usize {
    128 * 1024 - 1
}

/// How long one word of a command can be, in bytes. The limit is for all of them and the environment, and this leaves some for the others.
#[cfg(not(target_os = "linux"))]
pub fn longest_word() -> usize {
    // SAFETY: it only asks for a number.
    let all = usize::try_from(unsafe { libc::sysconf(libc::_SC_ARG_MAX) }).unwrap_or(256 * 1024);
    let environment: usize = std::env::vars_os().map(|(name, value)| name.len() + value.len() + 10).sum();
    all.saturating_sub(environment + 16 * 1024)
}

/// How a command ended.
#[derive(Default)]
pub struct End {
    /// None if it was stopped.
    pub status: Option<i32>,
    pub out: Vec<u8>,
    /// The beginning of what it said on the side, where errors go.
    pub words: String,
}

/// From now on this program is in that folder, and so is all that it asks: gh, and the settings. False if it can't go there. In a
/// test's made-up world it's one project that all is asked of.
pub fn goes_to(folder: &Path) -> bool {
    cfg!(test) && folder.is_dir() || std::env::set_current_dir(folder).is_ok()
}

/// What a command prints. It fails if that does.
pub fn run(command: &str, args: &[&str]) -> Result<String> {
    Ok(text(&output(command, args)?))
}

/// The same for one that takes as long as it takes, as when an agent starts, and ends by itself.
pub fn run_to_its_end(command: &str, args: &[&str]) -> Result<String> {
    Ok(text(&output_within(DAY, command, args)?))
}

/// How it ends, for one that takes as long as it takes. It has no terminal, and what ends this program ends it too.
pub fn end_tied(command: &str, args: &[&str]) -> Result<End> {
    end_within(DAY, Group::Tied, None, command, args)
}

/// Has it print for itself, but for its output, of which each line goes to `hears`. Fails if it does.
pub fn heard(command: &str, args: &[&str], mut hears: impl FnMut(String)) -> Result<()> {
    let failed = |why| Failed::new(named(command, args), why);
    let started = Command::new(command).args(args).stdout(Stdio::piped()).spawn();
    let mut child = started.map_err(|error| failed(broken(&error)))?;
    let lines = child.stdout.take().into_iter().flat_map(|out| BufReader::new(out).split(b'\n'));
    lines.map_while(io::Result::ok).for_each(|line| hears(text(&line)));
    match child.wait().map(|status| status.code()) {
        Ok(Some(0)) => Ok(()),
        Ok(status) => Err(failed(Why::Ended(status, String::new()))),
        Err(error) => Err(failed(Why::Broken(error.to_string()))),
    }
}

/// What the environment has under that name, as herdr and whoever starts an agent set it. None if that is empty.
pub fn set(name: &str) -> Option<String> {
    #[cfg(test)]
    let value = crate::world::sets(name); // never those of the session that the tests are run in
    #[cfg(not(test))]
    let value = std::env::var(name).ok();
    value.filter(|value| !value.is_empty())
}

/// From here on, this program is in that folder. For a script, as `cd`.
pub fn enter(folder: &str) -> Result<()> {
    #[cfg(test)]
    if crate::world::enters(folder) {
        return Ok(());
    }
    std::env::set_current_dir(folder).map_err(|error| Failed::new(format!("cd {folder}"), Why::Broken(error.to_string())))
}

/// The folder that this program is in, without a link in its path. None if it's gone.
pub fn folder() -> Option<String> {
    #[cfg(test)]
    if let Some(folder) = crate::world::folder() {
        return Some(folder);
    }
    let folder = std::env::current_dir().and_then(std::fs::canonicalize).ok()?;
    Some(folder.to_string_lossy().into_owned())
}

/// Whether there is such a command.
pub fn has(command: &str) -> bool {
    #[cfg(test)]
    if let Some(has) = crate::world::has(command) {
        return has;
    }
    path_of(command).is_some()
}

/// Where that command is, by the PATH.
pub fn path_of(command: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&path).map(|folder| folder.join(command)).find(|file| is_program(file));
    found
}

/// Whether that file is there and can be run.
pub fn is_program(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

/// From here on, whoever is started doesn't get these from the environment. For a script, before it does anything else.
pub fn forget(names: &[&str]) {
    #[cfg(test)]
    if crate::world::forgets(names) {
        return;
    }
    names.iter().for_each(|name| std::env::remove_var(name));
}

/// From here on, whoever is started has these in its environment. For a script, before it does anything else.
pub fn sets(all: &[(&'static str, &str)]) {
    #[cfg(test)]
    if crate::world::gives(all) {
        return;
    }
    all.iter().for_each(|(name, value)| std::env::set_var(name, value));
}

/// From here on that folder is the first on the PATH. Whether it was on it before.
pub fn puts_first_on_path(folder: &Path) -> bool {
    // As it is: a folder on it can be in no encoding at all.
    #[cfg(test)]
    let before = std::ffi::OsString::from(set("PATH").unwrap_or_default());
    #[cfg(not(test))]
    let before = env::var_os("PATH").unwrap_or_default();
    let was_there = env::split_paths(&before).any(|one| one == folder);
    if let Ok(path) = env::join_paths([folder.to_owned()].into_iter().chain(env::split_paths(&before))) {
        #[cfg(test)]
        sets(&[("PATH", &path.to_string_lossy())]);
        #[cfg(not(test))]
        env::set_var("PATH", path);
    }
    was_there
}

/// What it prints, as it is: a name of a folder can be in no encoding at all.
fn output(command: &str, args: &[&str]) -> Result<Vec<u8>> {
    output_within(LIMIT, command, args)
}

fn output_within(limit: Duration, command: &str, args: &[&str]) -> Result<Vec<u8>> {
    passed(command, args, end_within(limit, Group::Ours, None, command, args)?)
}

/// What a command prints that reads this. What is on a screen and the like is never among its words: those can be seen by anyone on
/// this computer.
pub fn run_on(input: &str, command: &str, args: &[&str]) -> Result<String> {
    Ok(text(&passed(command, args, end_within(LIMIT, Group::Ours, Some(input), command, args)?)?))
}

/// Goes on as that command, in place of this program: it prints for itself, and ends as it likes. Returns only if that can't be
/// started. No test's made-up world knows of it.
pub fn go_on_as(command: &str, args: &[&str]) -> Failed {
    let _ = io::stdout().flush();
    Failed::new(named(command, args), broken(&Command::new(command).args(args).exec()))
}

/// The same with that to read, and with that variable set. What it reads is in a file that has no name any more, not in a pipe: that holds only so
/// much, and nobody is left to fill it.
pub fn go_on_with(input: &[u8], (name, value): (&str, &str), command: &str, args: &[&str]) -> Failed {
    match unnamed(&env::temp_dir(), input) {
        Ok(input) => {
            let failed = Command::new(command).args(args).env(name, value).stdin(input).exec();
            Failed::new(named(command, args), broken(&failed))
        }
        Err(error) => Failed::new("a temporary file", Why::Broken(error.to_string())),
    }
}

/// A file that has that in it and no name, at its beginning. If that folder can't be used, it's in one that each computer has, as
/// for a shell.
fn unnamed(folder: &Path, text: &[u8]) -> io::Result<File> {
    let within = |folder: &Path| {
        // Another program can have one of that name there, or have left it.
        let open = |n: u32| {
            let path = folder.join(format!("heel-{}-{n}", std::process::id()));
            let file = File::options().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
            fs::remove_file(&path).map(|()| file)
        };
        let is_free = |made: &io::Result<File>| !matches!(made, Err(error) if error.kind() == io::ErrorKind::AlreadyExists);
        let mut file = (0..100).map(open).find(is_free).unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))?;
        file.write_all(text)?;
        file.rewind()?;
        Ok(file)
    };
    within(folder).or_else(|_| within(Path::new("/tmp"))).or_else(|_| within(Path::new("/var/tmp")))
}

/// Whether somebody sees what this program prints, and can answer.
pub fn is_in_terminal() -> bool {
    #[cfg(test)]
    if let Some(is_there) = crate::world::is_in_terminal() {
        return is_there;
    }
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// Whether somebody can answer, even if what this program prints goes through a pipe first.
pub fn can_be_answered() -> bool {
    #[cfg(test)]
    if let Some(is_there) = crate::world::is_in_terminal() {
        return is_there;
    }
    io::stdin().is_terminal()
}

/// Whether somebody sees what it prints, even if they can't answer there, as behind a pipe.
pub fn prints_to_terminal() -> bool {
    #[cfg(test)]
    if let Some(is_there) = crate::world::is_in_terminal() {
        return is_there;
    }
    io::stdout().is_terminal()
}

/// What the user types then, or None if there is nobody.
pub fn user(question: &str) -> Option<String> {
    #[cfg(test)]
    if let Some(answer) = crate::world::types(question) {
        return answer;
    }
    let _ = write!(io::stdout(), "{question}");
    io::stdout().flush().ok()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer).ok()?;
    answer.ends_with('\n').then_some(answer)
}

/// While it's there, Ctrl-C ends only the command in the terminal that this program waits for, if that wants it to. What this program
/// does by itself then, it does right after that. With `takes_it`, Ctrl-C was only for that command.
struct Patient {
    was: libc::sigaction,
    takes_it: bool,
}

/// Whether it was pressed meanwhile.
static PRESSED: AtomicBool = AtomicBool::new(false);

impl Patient {
    fn new(takes_it: bool) -> Self {
        extern "C" fn nothing(_: libc::c_int) {
            PRESSED.store(true, Relaxed);
        }
        PRESSED.store(false, Relaxed);
        // SAFETY: structures that are filled before they are read, and a handler that only sets a flag. Unlike a signal that is ignored, one
        // with a handler is as always again in the command that is started.
        unsafe {
            let (mut now, mut was): (libc::sigaction, libc::sigaction) = (std::mem::zeroed(), std::mem::zeroed());
            now.sa_sigaction = nothing as extern "C" fn(libc::c_int) as libc::sighandler_t;
            now.sa_flags = libc::SA_RESTART;
            if libc::sigaction(libc::SIGINT, std::ptr::null(), &mut was) == 0 && was.sa_sigaction != libc::SIG_IGN {
                libc::sigaction(libc::SIGINT, &now, std::ptr::null_mut());
            }
            Patient { was, takes_it }
        }
    }
}

impl Drop for Patient {
    fn drop(&mut self) {
        let has_its_own = ![libc::SIG_DFL, libc::SIG_IGN].contains(&self.was.sa_sigaction);
        // SAFETY: what was there before, and a signal that this program has a handler for.
        unsafe {
            libc::sigaction(libc::SIGINT, &self.was, std::ptr::null_mut());
            if has_its_own && !self.takes_it && PRESSED.load(Relaxed) {
                libc::raise(libc::SIGINT);
            }
        }
    }
}

/// Has it talk with the user, in this terminal, in that folder if there is one, and for as long as they take. Fails if that does.
pub fn in_terminal(folder: Option<&str>, command: &str, args: &[&str]) -> Result<()> {
    talks(folder, command, args, false)
}

/// The same for one that has the whole terminal, Ctrl-C too, which it says in its status. What it says went wrong isn't shown.
pub fn has_terminal(folder: &str, command: &str, args: &[&str]) -> Result<()> {
    talks(Some(folder), command, args, true)
}

fn talks(folder: Option<&str>, command: &str, args: &[&str], has_it_all: bool) -> Result<()> {
    let status = |status| match status {
        Some(0) => Ok(()),
        status => Err(Failed::new(named(command, args), Why::Ended(status, String::new()))),
    };
    #[cfg(test)]
    if let Some(ended) = crate::world::in_terminal(folder, command, args) {
        return status(Some(ended));
    }
    let _ = io::stdout().flush();
    let mut started = Command::new(command);
    started.args(args);
    if let Some(folder) = folder {
        started.current_dir(folder).env("PWD", folder); // as a shell does that has gone there
    }
    if has_it_all {
        started.stderr(Stdio::null());
    }
    let _patient = Patient::new(has_it_all);
    status(started.status().map_err(|error| Failed::new(named(command, args), broken(&error)))?.code())
}

/// Has it write all that it prints to that file, and do its work in that folder, for as long as it takes. What ends this program ends
/// it too. It has no terminal, so one that asks something there fails and says so. Fails if it does.
pub fn printed_to(file: &Path, folder: &str, command: &str, args: &[&str]) -> Result<()> {
    #[cfg(test)]
    crate::world::is_in(folder);
    let failed = |why| Failed::new(named(command, args), why);
    let both = fs::File::create(file).and_then(|file| Ok((file.try_clone()?, file)));
    let (out, words) = both.map_err(|error| Failed::new(file.to_string_lossy(), Why::Broken(error.to_string())))?;
    let mut started = Command::new(command);
    started.args(args).current_dir(folder).env("PWD", folder).stdin(Stdio::null()).stdout(out).stderr(words);
    apart(&mut started);
    let tied = Tied::new();
    let mut child = started.spawn().map_err(|error| failed(broken(&error)))?;
    tied.to(child.id() as libc::pid_t);
    match child.wait().map(|status| status.code()) {
        Ok(Some(0)) => Ok(()),
        Ok(status) => Err(failed(Why::Ended(status, String::new()))),
        Err(error) => Err(failed(Why::Broken(error.to_string()))),
    }
}

/// Before it asks once more.
pub fn pause(moment: Duration) {
    #[cfg(test)]
    if crate::world::waits(moment) {
        return;
    }
    std::thread::sleep(moment);
}

/// Why it couldn't be started.
fn broken(error: &io::Error) -> Why {
    match error.kind() {
        io::ErrorKind::NotFound => Why::NotThere,
        _ => Why::Broken(error.to_string()),
    }
}

/// What it prints, also if it fails.
pub fn says(command: &str, args: &[&str]) -> Result<String> {
    Ok(text(&end_within(LIMIT, Group::Ours, None, command, args)?.out))
}

/// What it prints, for one that may take only so long. Then all that it started ends with it, which would keep a lock else.
pub fn run_within(limit: Duration, command: &str, args: &[&str]) -> Result<String> {
    Ok(text(&passed(command, args, end_within(limit, Group::Own, None, command, args)?)?))
}

/// For one that may not be stopped halfway: what would end this program waits for its end, and if this one is killed all the same, that
/// one goes on. What it says goes to a file without a name, as it would fail with its next word on a pipe that nobody reads any more.
/// Gives back what went where errors go: one that ends well can have something to say too.
pub fn runs_whatever_comes(command: &str, args: &[&str]) -> Result<String> {
    let failed = |why| Failed::new(named(command, args), why);
    #[cfg(test)]
    if let Some(end) = crate::world::end_of(command, args, None, DAY) {
        let end = end.map_err(failed)?;
        let words = end.words.clone();
        return passed(command, args, end).map(|_| words);
    }
    let odd = |error: io::Error| failed(Why::Broken(error.to_string()));
    let mut said = unnamed(&env::temp_dir(), b"").map_err(odd)?;
    let mut started = Command::new(command);
    started.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(said.try_clone().map_err(odd)?);
    apart(&mut started);
    // Never tied to that one, so a signal comes to this program once this is gone.
    let _later = Tied::new();
    let status = started.status().map_err(|error| failed(broken(&error)))?.code();
    let mut words = Vec::new();
    let read = said.rewind().and_then(|()| said.take(WORDS as u64).read_to_end(&mut words));
    read.map_err(odd)?;
    let words = text(&words);
    passed(command, args, End { status, out: Vec::new(), words: words.clone() }).map(|_| words)
}

/// What it prints, as JSON.
pub fn json(command: &str, args: &[&str]) -> Result<Value> {
    serde_json::from_str(&run(command, args)?).map_err(|_| Failed::new(named(command, args), Why::Odd))
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

fn passed(command: &str, args: &[&str], end: End) -> Result<Vec<u8>> {
    match end.status {
        Some(0) => Ok(end.out),
        status => Err(Failed::new(named(command, args), Why::Ended(status, end.words))),
    }
}

/// What a command is called where someone reads it: with its first words, and not with what it's about, which can be long, or
/// nobody else's to read.
fn named(command: &str, args: &[&str]) -> String {
    let is_word = |arg: &&&str| {
        arg.starts_with(|c: char| c.is_ascii_lowercase()) && arg.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
    };
    let args = if let ["-C", _, rest @ ..] = args { rest } else { args };
    let mut name = command.rsplit('/').next().unwrap_or(command).to_owned();
    for word in args.iter().take_while(is_word).take(2) {
        name = name + " " + word;
    }
    name
}

thread_local! {
    /// When all that this thread asks has to have its answer: see all_within.
    static UNTIL: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Does that, where someone waits only so long for all of it. Once that time is over, nothing in it is asked any more: each command
/// fails at once, as one does that gives no answer. So it comes to its end even if herdr hangs, or is slow each time.
pub fn all_within<T>(limit: Duration, work: impl FnOnce() -> T) -> T {
    let before = UNTIL.replace(Some(ticks() + limit.as_secs_f64()));
    let done = work();
    UNTIL.set(before);
    done
}

/// How much of that limit is left, by what else has to be done within a time.
fn within(limit: Duration) -> Duration {
    let left = UNTIL.get().map(|until| Duration::try_from_secs_f64(until - ticks()).unwrap_or_default());
    left.map_or(limit, |left| left.min(limit))
}

/// How it ends, with all that it says, also if it fails. For one that may take only so long.
pub fn end_within(limit: Duration, group: Group, input: Option<&str>, command: &str, args: &[&str]) -> Result<End> {
    let limit = within(limit);
    if limit.is_zero() {
        return Err(Failed::new(named(command, args), Why::TooLong(limit)));
    }
    #[cfg(test)]
    if let Some(end) = crate::world::end_of(command, args, input, limit) {
        return end.map_err(|why| Failed::new(named(command, args), why));
    }
    let mut started = Command::new(command);
    started.args(args);
    end_on(input, started, limit, group).map_err(|why| Failed::new(named(command, args), why))
}

/// The same for a command with words that are no text, as a name of a folder can be. No test's made-up world knows of it.
pub fn end_of(started: Command, limit: Duration, group: Group) -> std::result::Result<End, Why> {
    end_on(None, started, limit, group)
}

fn end_on(input: Option<&str>, mut started: Command, limit: Duration, group: Group) -> std::result::Result<End, Why> {
    let until = Instant::now() + limit;
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    started.stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped());
    if group != Group::Ours {
        apart(&mut started);
    }
    let tied = (group == Group::Tied).then(Tied::new);
    let mut child = started.spawn().map_err(|error| broken(&error))?;
    if let Some(tied) = &tied {
        tied.to(child.id() as libc::pid_t);
    }
    if let (Some(input), Some(mut stdin)) = (input.map(str::to_owned), child.stdin.take()) {
        // On the side, as it can print before it has read all. If it ends before that, nobody needs the rest.
        std::thread::spawn(move || drop(stdin.write_all(input.as_bytes())));
    }
    let heard = listen(&mut child, until);
    if heard.is_none() {
        if group != Group::Ours {
            // Its number is still its own: it isn't waited for yet.
            unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
        }
        let _ = child.kill();
    }
    let status: io::Result<ExitStatus> = child.wait();
    let (out, words) = heard.ok_or(Why::TooLong(limit))?;
    let status = status.map_err(|error| Why::Broken(error.to_string()))?;
    Ok(End { status: status.code(), out, words: text(&words) })
}

/// All that it prints, and the beginning of what it says on the side. None if that takes too long. It's over once it has printed
/// all and has ended: what it left running, as ssh does, can hold the other pipe for ever, and it can close both and go on itself.
fn listen(child: &mut Child, until: Instant) -> Option<(Vec<u8>, Vec<u8>)> {
    let (mut stdout, mut stderr) = (child.stdout.take()?, child.stderr.take()?);
    let on = |pipe| libc::pollfd { fd: pipe, events: libc::POLLIN, revents: 0 };
    let mut pipes = [on(stdout.as_raw_fd()), on(stderr.as_raw_fd())];
    let (mut out, mut words, mut part) = (Vec::new(), Vec::new(), [0; 8192]);
    // A pipe that has ended has the number -1, which poll leaves out.
    while pipes[0].fd >= 0 || pipes[1].fd >= 0 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        // Once all is printed it ends in a moment, and mostly the other pipe with it.
        let printed = pipes[0].fd < 0;
        let wait = if printed { left.min(Duration::from_millis(10)) } else { left };
        let wait = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX).max(1);
        // SAFETY: two of them, which stay where they are during the call.
        let ready = unsafe { libc::poll(pipes.as_mut_ptr(), 2, wait) };
        if ready < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return None;
        }
        if ready == 0 && printed && !matches!(child.try_wait(), Ok(None)) {
            break;
        }
        if ready <= 0 {
            continue;
        }
        let length = read(&mut stdout, &mut pipes[0], &mut part);
        out.extend_from_slice(&part[..length]);
        let length = read(&mut stderr, &mut pipes[1], &mut part);
        words.extend_from_slice(&part[..length.min(WORDS - words.len())]);
    }
    let mut pause = Duration::from_micros(50); // mostly it has ended by now, or does in a moment
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(10));
    }
    Some((out, words))
}

/// What is there to read, and nothing if poll found none. At its end the pipe is out.
fn read(pipe: &mut impl Read, on: &mut libc::pollfd, part: &mut [u8]) -> usize {
    if on.fd < 0 || on.revents == 0 {
        return 0;
    }
    match pipe.read(part) {
        Err(error) if error.kind() == io::ErrorKind::Interrupted => 0,
        Ok(0) | Err(_) => {
            on.fd = -1;
            0
        }
        Ok(length) => length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    fn why(command: &str, args: &[&str]) -> String {
        run(command, args).unwrap_err().to_string()
    }

    #[test]
    fn what_a_command_prints_is_its_answer() {
        assert_eq!(run("sh", &["-c", "echo a; echo b >&2"]).as_deref(), Ok("a\n"));
        assert_eq!(says("sh", &["-c", "echo a; exit 3"]).as_deref(), Ok("a\n"));
        assert_eq!(json("echo", &["[1]"]), Ok(serde_json::json!([1])));
        // More than a pipe holds, on both at once.
        let much = "head -c 300000 /dev/zero; head -c 300000 /dev/zero >&2; head -c 300000 /dev/zero";
        assert_eq!(output("sh", &["-c", much]).unwrap().len(), 600_000);
        // The same for what it reads, and one that doesn't read it.
        let input = "a\n".repeat(300_000);
        assert_eq!(run_on(&input, "sh", &["-c", "echo b; cat"]).unwrap().len(), 600_002);
        assert_eq!(run_on(&input, "echo", &["a"]).as_deref(), Ok("a\n"));
    }

    /// Whatever its length, and nobody finds it by a name.
    #[test]
    fn what_another_goes_on_with_is_read_from_its_beginning() {
        let mut much = b"a\0b\xff\n".repeat(50_000);
        let folder = env::temp_dir();
        let mut file = unnamed(&folder, &much).unwrap();
        assert_eq!(file.metadata().unwrap().nlink(), 0);
        let mut read = Vec::new();
        file.read_to_end(&mut read).unwrap();
        assert!(read == much);
        much.clear();
        assert_eq!(unnamed(&folder, &much).unwrap().read_to_end(&mut read).unwrap(), 0);
        // and the next one has the same name
    }

    #[test]
    fn it_is_there_too_if_that_name_is_taken_or_the_folder_cant_be_used() {
        let folder = env::temp_dir().join(format!("heel-taken-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(format!("heel-{}-0", std::process::id())), "another's").unwrap();
        let text = |mut file: File| {
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            text
        };
        assert_eq!(text(unnamed(&folder, b"a").unwrap()), "a");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(text(unnamed(&folder, b"b").unwrap()), "b");
    }

    #[test]
    fn what_gives_none_says_why() {
        assert_eq!(why("sh", &["-c", "echo; echo 'not logged in' >&2; echo more >&2; exit 4"]), "sh: not logged in");
        assert_eq!(why("sh", &["-c", "exit 4"]), "sh: it ended with status 4, without a word");
        assert_eq!(why("sh", &["-c", "kill -9 $$"]), "sh: it was stopped");
        assert_eq!(why("/no/such/thing", &["pr", "list"]), "thing pr list: that isn't installed, or not on the PATH");
        assert_eq!(json("echo", &["pr", "[1"]).unwrap_err().to_string(), "echo pr: its answer can't be read");
        assert!(run("sh", &["-c", "echo one >&2; echo two >&2; exit 1"]).unwrap_err().says("two"));
        let status = |command: &str, args: &[&str]| run(command, args).unwrap_err().status();
        assert_eq!(
            [status("sh", &["-c", "exit 4"]), status("sh", &["-c", "kill -9 $$"]), status("/no/such/thing", &[])],
            [4, 1, 127]
        );
    }

    #[test]
    fn one_in_the_terminal_has_all_of_it() {
        let there = env!("CARGO_MANIFEST_DIR");
        assert_eq!(in_terminal(Some(there), "sh", &["-c", "[ -f Cargo.toml ] && [ \"$PWD\" = \"$0\" ]", there]), Ok(()));
        assert_eq!(in_terminal(None, "sh", &["-c", "exit 4"]).unwrap_err().status(), 4);
        let gone = format!("{there}/gone");
        assert!(in_terminal(Some(&gone), "sh", &["-c", "exit 0"]).is_err());
    }

    #[test]
    fn a_name_has_no_more_than_its_first_words() {
        for (args, name) in [
            (&["-C", "/a b", "rev-parse", "HEAD"][..], "git rev-parse"),
            (&["config", "--get", "a"], "git config"),
            (&["agent", "prompt", "feat-x", "my password"], "git agent prompt"),
            (&["agent", "Secret"], "git agent"),
            (&[], "git"),
        ] {
            assert_eq!(named("/usr/bin/git", args), name);
        }
    }

    #[test]
    fn it_ends_when_the_time_is_over_with_all_that_it_started() {
        let begun = Instant::now();
        let limit = Duration::from_millis(300);
        let mark = std::env::temp_dir().join(format!("heel-ask-{}", std::process::id()));
        let script = format!("(sleep 2; touch {}) & sleep 60", mark.display());
        let failed = run_within(limit, "sh", &["-c", &script]).unwrap_err();
        assert_eq!(failed.why, Why::TooLong(limit));
        let mut tied = Command::new("sh");
        tied.args(["-c", &script]);
        assert_eq!(end_of(tied, limit, Group::Tied).err(), Some(Why::TooLong(limit)));
        // One that has closed all and goes on, and one that never reads what it's given.
        let failed = run_within(limit, "sh", &["-c", "exec >&- 2>&-; sleep 60"]).unwrap_err();
        assert_eq!(failed.why, Why::TooLong(limit));
        let mut deaf = Command::new("sleep");
        deaf.arg("60");
        assert_eq!(end_on(Some(&"a".repeat(1_000_000)), deaf, limit, Group::Own).err(), Some(Why::TooLong(limit)));
        assert!(begun.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(2500));
        assert!(!mark.exists());
    }

    /// The second one isn't even started.
    #[test]
    fn all_of_a_work_can_have_one_limit() {
        let mark = env::temp_dir().join(format!("heel-all-within-{}", std::process::id()));
        let begun = Instant::now();
        let took_too_long = |done: Result<String>| matches!(done.unwrap_err().why, Why::TooLong(_));
        let both = all_within(Duration::from_millis(500), || {
            [run("sleep", &["60"]), run_to_its_end("touch", &[&mark.to_string_lossy()])].map(took_too_long)
        });
        assert_eq!(both, [true, true]);
        assert!(begun.elapsed() < Duration::from_secs(20) && !mark.exists());
        assert!(run("sleep", &["0.6"]).is_ok(), "it still counts after that");
    }

    /// In a group that isn't in front, the system stops one that reads from the terminal. In a session of its own it has none.
    #[test]
    fn one_that_can_be_ended_as_a_whole_has_no_terminal() {
        // It asks, as ssh does for a password, and then waits until it was looked at.
        let script = r#"read -r x </dev/tty || echo "can't ask"; echo $$ >"$0.new"; mv "$0.new" "$0"; until [ -e "$0.go" ]; do sleep 0.01; done"#;
        let has_its_own = |file: &Path, runs: &dyn Fn(&str)| {
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let began = Instant::now();
                    while !file.exists() {
                        assert!(began.elapsed() < Duration::from_secs(20), "it waits for the terminal");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    let process: libc::pid_t = fs::read_to_string(file).unwrap().trim().parse().unwrap();
                    // SAFETY: it only asks for a number.
                    let session = unsafe { libc::getsid(process) };
                    fs::write(file.with_extension("go"), "").unwrap();
                    assert_eq!(session, process, "{}", file.display());
                });
                runs(&file.to_string_lossy());
            });
        };
        let file = std::env::temp_dir().join(format!("heel-apart-{}", std::process::id()));
        has_its_own(&file, &|file| drop(run_within(LIMIT, "sh", &["-c", script, file]).unwrap()));
        for file in [file.with_extension("go"), file] {
            fs::remove_file(file).unwrap();
        }
        let w = crate::world::World::new();
        let (here, says) = (w.folder().to_string_lossy(), w.folder().join("says"));
        has_its_own(&w.folder().join("setup"), &|file| printed_to(&says, &here, "sh", &["-c", script, file]).unwrap());
        assert!(fs::read_to_string(&says).unwrap().ends_with("can't ask\n"));
    }

    #[test]
    fn the_longest_word_fits_into_a_command() {
        assert!(longest_word() >= 128 * 1024 - 1, "whatever the environment has");
        let most = longest_word();
        assert!(most > 100_000, "{most}");
        run("true", &["agent", "prompt", &"a".repeat(most)]).unwrap();
        let failed = run("true", &["agent", "prompt", &"a".repeat(most + 64 * 1024)]).unwrap_err();
        assert!(matches!(failed.why, Why::Broken(_)), "{failed}");
    }

    #[test]
    fn what_it_leaves_running_isnt_waited_for() {
        let begun = Instant::now();
        assert_eq!(run("sh", &["-c", "sleep 25 >/dev/null & echo a; echo b >&2"]).as_deref(), Ok("a\n"));
        assert!(begun.elapsed() < Duration::from_secs(20));
    }
}
