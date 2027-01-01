//! What each check has: what is in ../throwaway/, with a clone of Heel in it. All of it is gone afterwards.
//!
//! A command is written as in a shell, `BEFORE=x heel topic 'feat/x'`, but nothing in it is replaced. Or it's a list, one for each word.
//! `heel` is the program itself. A script is named by its path in the clone, `skills/heel-watch/hook.sh`.

use crate::throwaway::{self, Sets};
use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read as _, Seek as _, Write as _};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub struct Check {
    /// The folder with all of it.
    pub t: PathBuf,
    /// The clone called "app", where commands run unless `cd` said something else.
    pub repo: PathBuf,
    folder: RefCell<PathBuf>,
    set: RefCell<Sets>,
    /// What the last command said, on both streams, without the ends of its last lines.
    out: RefCell<String>,
}

pub trait Words {
    fn words(self) -> Vec<String>;
}

impl Words for &str {
    fn words(self) -> Vec<String> {
        let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
        for one in self.chars() {
            match quote {
                Some(end) if one == end => quote = None,
                None if one == '\'' || one == '"' => {
                    quote = Some(one);
                    word.get_or_insert_with(String::new);
                }
                None if one.is_whitespace() => words.extend(word.take()),
                _ => word.get_or_insert_with(String::new).push(one),
            }
        }
        assert!(quote.is_none(), "a quote is open: {self}");
        words.extend(word);
        words
    }
}

impl<const N: usize> Words for [&str; N] {
    fn words(self) -> Vec<String> {
        self.map(str::to_owned).into()
    }
}

impl Words for &[&str] {
    fn words(self) -> Vec<String> {
        self.iter().map(|word| (*word).to_owned()).collect()
    }
}

impl Check {
    pub fn new() -> Self {
        let (t, set) = throwaway::new();
        let repo = t.join("code/app");
        let check = Check { folder: repo.clone().into(), t, repo, set: set.into(), out: String::new().into() };
        let program = throwaway::clones_heel(&check.t, &check.set.borrow(), &throwaway::program());
        check.set("HEEL", program);
        check
    }

    // --- Around it ---

    /// The path of something in its folder.
    pub fn at(&self, name: &str) -> String {
        self.t.join(name).to_string_lossy().into_owned()
    }

    /// What is run from now on, runs there.
    pub fn cd(&self, folder: impl AsRef<Path>) {
        let folder = self.folder.borrow().join(folder);
        self.folder.replace(folder);
    }

    /// Runs that there, and then it's again where it was.
    pub fn within<T>(&self, folder: &Path, runs: impl FnOnce() -> T) -> T {
        let was = self.folder.replace(folder.to_owned());
        let done = runs();
        self.folder.replace(was);
        done
    }

    /// Where the made-up command of that name is, for one of the check's own that goes before it.
    pub fn made_up(&self, name: &str) -> String {
        throwaway::root().join("tests/fakes").join(name).to_string_lossy().into_owned()
    }

    pub fn set(&self, name: &str, value: impl Into<OsString>) {
        self.set.borrow_mut().insert(name.into(), value.into());
    }

    pub fn unset(&self, name: &str) {
        self.set.borrow_mut().remove(OsStr::new(name));
    }

    /// What is set for the commands, or "".
    pub fn is_set(&self, name: &str) -> String {
        self.set.borrow().get(OsStr::new(name)).map(|value| value.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// A file in its folder, or by its whole path, with the folders that it's in. Never one that somebody reads half of.
    pub fn write(&self, name: impl AsRef<Path>, text: impl AsRef<[u8]>) {
        let file = self.t.join(name);
        fs::create_dir_all(file.parent().expect("it's in a folder")).expect("can't make its folder");
        let new = file.with_extension("new");
        fs::write(&new, text)
            .and_then(|()| fs::rename(&new, &file))
            .unwrap_or_else(|error| panic!("can't write {}: {error}", file.display()));
    }

    /// A command, found before the made-up one of that name.
    pub fn script(&self, name: &str, text: &str) {
        throwaway::has_command(&self.t, name, text);
    }

    /// One more line at the end of a file.
    pub fn adds(&self, name: &str, line: &str) {
        let mut file = File::options().append(true).create(true).open(self.t.join(name)).expect("can't write");
        writeln!(file, "{line}").expect("can't write");
    }

    pub fn remove(&self, name: &str) {
        fs::remove_file(self.t.join(name)).expect("it was there");
    }

    /// What is in a file, or nothing.
    pub fn text(&self, name: impl AsRef<Path>) -> String {
        fs::read(self.t.join(name)).map(|text| String::from_utf8_lossy(&text).into_owned()).unwrap_or_default()
    }

    pub fn has_file(&self, name: impl AsRef<Path>) -> bool {
        self.t.join(name).symlink_metadata().is_ok()
    }

    // --- What it runs ---

    /// It goes on beside the check until `ends`.
    pub fn starts(&self, words: impl Words) -> Started<'_> {
        self.starts_with("", words)
    }

    /// And it reads that.
    pub fn starts_with(&self, given: &str, words: impl Words) -> Started<'_> {
        self.begins(given, words, false)
    }

    /// And it's the first of a group of its own, so that all that it starts can be ended with it.
    pub fn starts_a_group(&self, given: &str, words: impl Words) -> Started<'_> {
        self.begins(given, words, true)
    }

    fn begins(&self, given: &str, words: impl Words, is_group: bool) -> Started<'_> {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let mut words = words.words();
        let is_set = |word: &String| {
            word.split_once('=')
                .is_some_and(|(name, _)| !name.is_empty() && name.bytes().all(|one| one.is_ascii_uppercase() || one == b'_'))
        };
        let first = words.iter().position(|word| !is_set(word)).expect("it has a command");
        let run = words.split_off(first);
        let program = match run[0].as_str() {
            "heel" => self.is_set("HEEL"),
            script if script.starts_with("skills/") || script.starts_with("bin/") => self.at(&format!("heel/{script}")),
            other => other.to_owned(),
        };
        // To a file, both streams as they come. Something that goes on in the background would hold a pipe open.
        let n = STARTED.fetch_add(1, Ordering::Relaxed);
        let file = |name: &str| {
            let name = self.t.join(format!(".{name}.{n}"));
            File::options().read(true).append(true).create_new(true).open(name).expect("can't write")
        };
        let (said, mut reads) = (file("said"), file("given"));
        reads.write_all(given.as_bytes()).and_then(|()| reads.rewind()).expect("can't write");
        let mut command = Command::new(&program);
        if is_group {
            command.process_group(0);
        }
        let child = command
            .args(&run[1..])
            .env_clear()
            .envs(&*self.set.borrow())
            .envs(words.iter().filter_map(|word| word.split_once('=')))
            .current_dir(&*self.folder.borrow())
            .stdin(reads)
            .stdout(said.try_clone().expect("it's open"))
            .stderr(said.try_clone().expect("it's open"))
            .spawn()
            .unwrap_or_else(|error| panic!("{program} can't be run: {error}"));
        Started { of: self, child, said }
    }

    #[track_caller]
    pub fn exits(&self, wanted: i32, words: impl Words) {
        self.ends_with(wanted, "", words);
    }

    /// It may fail, as git does where there is nothing to say.
    pub fn exits_any(&self, words: impl Words) {
        self.starts(words).ends();
    }

    #[track_caller]
    pub fn passes(&self, words: impl Words) {
        self.exits(0, words);
    }

    /// It must go well with that to read.
    #[track_caller]
    pub fn with(&self, given: &str, words: impl Words) {
        self.ends_with(0, given, words);
    }

    #[track_caller]
    pub fn ends_with(&self, wanted: i32, given: &str, words: impl Words) {
        let words = words.words();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let status = self.starts_with(given, &words[..]).ends();
        assert!(status == wanted, "exit status {status}, not {wanted}: {}\noutput: {}", words.join(" "), self.out());
    }

    /// What it prints, if it goes well.
    #[track_caller]
    pub fn asks(&self, words: impl Words) -> String {
        self.passes(words);
        self.out()
    }

    // --- What came of it ---

    pub fn out(&self) -> String {
        self.out.borrow().clone()
    }

    #[track_caller]
    pub fn has(&self, text: &str) {
        assert!(self.out().contains(text), "the output lacks: {text}\noutput: {}", self.out());
    }

    #[track_caller]
    pub fn lacks(&self, text: &str) {
        assert!(!self.out().contains(text), "the output has: {text}\noutput: {}", self.out());
    }

    /// What the made-up commands were asked.
    #[track_caller]
    pub fn called(&self, text: &str) {
        let calls = self.text("fake/calls");
        assert!(calls.contains(text), "never called: {text}\ncalls: {calls}");
    }

    #[track_caller]
    pub fn not_called(&self, text: &str) {
        assert!(!self.text("fake/calls").contains(text), "called: {text}");
    }

    /// The commit of that name.
    pub fn commit(&self, name: &str) -> String {
        self.asks(["git", "rev-parse", name])
    }
}

/// A command that goes on beside the check.
pub struct Started<'a> {
    of: &'a Check,
    child: Child,
    said: File,
}

impl Started<'_> {
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().expect("it's ours").is_none()
    }

    /// The session ends, or Claude Code's time for a hook is over: TERM for it, and with `all` for its group.
    pub fn is_ended(&self, all: bool) {
        let whom = format!("{}{}", if all { "-" } else { "" }, self.id());
        // By then it may be over.
        let _ = Command::new("bash").args(["-c", r#"kill -TERM -- "$1""#, "_", &whom]).stderr(Stdio::null()).status();
    }

    /// It gets that signal alone: with STOP it doesn't go on, until CONT.
    pub fn signal(&self, name: &str) {
        self.of.passes(["kill", &format!("-{name}"), &self.id().to_string()]);
    }

    /// Nothing that it could do about it. What it had said by then.
    pub fn kill(mut self) -> String {
        self.child.kill().expect("it's ours");
        self.child.wait().expect("it's ours");
        self.says()
    }

    fn says(&mut self) -> String {
        let mut out = Vec::new();
        self.said.rewind().and_then(|()| self.said.read_to_end(&mut out)).expect("it's open");
        String::from_utf8_lossy(&out).trim_end_matches('\n').to_owned()
    }

    /// Its exit status, once it's over. What it said is then in the check's `out()`.
    #[track_caller]
    pub fn ends(mut self) -> i32 {
        until("it's over", || !self.is_running());
        let status = self.child.wait().expect("it's ours");
        let out = self.says();
        self.of.out.replace(out);
        let unknown = self.of.text("fake/unknown");
        assert!(unknown.is_empty(), "a made-up command got a call that it doesn't know: {unknown}");
        status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
    }
}

impl Drop for Started<'_> {
    /// If the check failed meanwhile. One that has ended by then stays as it is.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Until that is so, for as long as a busy computer may take.
#[track_caller]
pub fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(60), "never: {what}");
        thread::sleep(Duration::from_millis(3));
    }
}

impl Drop for Check {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.t);
    }
}
