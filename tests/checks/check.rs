//! What each check has: a new home folder, a repo with a local origin, and the made-up herdr, gh and claude first on the PATH. All of
//! it is in a folder of its own that is gone afterwards. What it runs sees nothing of the caller's environment.
//!
//! A command is written as in a shell, `BEFORE=x git log 'a word'`, but nothing in it is replaced. Or it's a list, one for each word.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use std::{env, process, thread};

pub struct Check {
    /// The folder with all of it.
    pub t: PathBuf,
    /// The clone called "app", where commands run unless `cd` said something else.
    pub repo: PathBuf,
    folder: RefCell<PathBuf>,
    set: RefCell<BTreeMap<String, String>>,
    /// What the last command said, on both streams, without the ends of its last lines.
    out: RefCell<String>,
}

/// This checkout.
pub fn root() -> PathBuf {
    let tools = env::var_os("CARGO_MANIFEST_DIR").expect("cargo runs the checks");
    fs::canonicalize(Path::new(&tools).join("..")).expect("it's there")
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

impl Words for &String {
    fn words(self) -> Vec<String> {
        self.as_str().words()
    }
}

impl Words for String {
    fn words(self) -> Vec<String> {
        self.as_str().words()
    }
}

impl<const N: usize> Words for [&str; N] {
    fn words(self) -> Vec<String> {
        self.map(str::to_owned).into()
    }
}

impl<const N: usize> Words for [&String; N] {
    fn words(self) -> Vec<String> {
        self.map(String::to_owned).into()
    }
}

impl Words for &[&str] {
    fn words(self) -> Vec<String> {
        self.iter().map(|word| (*word).to_owned()).collect()
    }
}

/// The program with the made-up herdr, gh and claude. tests/stand-in.sh builds it when it has to.
fn stand_in() -> &'static str {
    static PROGRAM: OnceLock<String> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        if let Ok(program) = env::var("HEEL_STAND_IN") {
            return program; // tests/run.sh has looked for all
        }
        let out = Command::new(root().join("tests/stand-in.sh")).stderr(Stdio::inherit()).output().expect("it's there");
        assert!(out.status.success(), "couldn't build the made-up herdr and gh");
        String::from_utf8_lossy(&out.stdout).trim_end().to_owned()
    })
}

/// A clone and its origin, made once, as that takes git several times as long as copying them. They stay in the folder of what cargo
/// builds: with another number when this makes something else.
fn ready_made() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("repos-1");
        if folder.exists() {
            return folder;
        }
        let new = folder.with_extension(process::id().to_string());
        fs::create_dir_all(new.join("code")).expect("can't make the repos");
        let check = Check::bare(new.clone());
        for (at, words) in [
            ("", "git init -q --bare origin.git"),
            ("origin.git", "git symbolic-ref HEAD refs/heads/main"),
            ("", "git init -q code/app"),
            ("code/app", "git symbolic-ref HEAD refs/heads/main"),
            ("code/app", "git commit -q --allow-empty -m first"),
            ("code/app", "git remote add origin ../../origin.git"),
            ("code/app", "git push -q -u origin main"),
            ("code/app", "git remote set-head origin main"),
        ] {
            check.cd(new.join(at));
            check.passes(words);
        }
        // Into its place at once. If another run was faster, that one's will do, and this check clears its own away.
        if fs::rename(&new, &folder).is_ok() {
            std::mem::forget(check);
        }
        folder
    })
}

impl Check {
    pub fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let of = fs::canonicalize(env::temp_dir()).expect("there is a folder for what is only for now");
        let t = of.join(format!("heel-check.{}.{}", process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&t).expect("can't make a folder"); // it fails if it's there, so it's never another one's
        let check = Check::bare(t);
        for folder in ["home/.claude/skills", "fake", "code"] {
            fs::create_dir_all(check.t.join(folder)).expect("can't make a folder");
        }
        check.write("fake/calls", "");
        for one in ["code", "origin.git"] {
            let copied = Command::new("cp").arg("-R").arg(ready_made().join(one)).arg(&check.t).status();
            assert!(copied.is_ok_and(|status| status.success()), "couldn't copy the repos");
        }
        check.passes(["git", "remote", "set-url", "origin", &check.at("origin.git")]);
        check
    }

    /// Only the folder, for one that is there already.
    fn bare(t: PathBuf) -> Self {
        let mut set: BTreeMap<String, String> = BTreeMap::new();
        // Cargo and the system keep what is theirs, and tools/run.sh goes by GITHUB_ACTIONS: without it, it would get another Rust there, and
        // say so. Nothing else of the caller's gets here.
        let theirs = ["PATH", "TMPDIR", "LANG", "TERM", "CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_MANIFEST_DIR"];
        for name in theirs.into_iter().chain(["GITHUB_ACTIONS"]) {
            set.extend(env::var(name).map(|value| (name.to_owned(), value)));
        }
        let home = env::var("HOME").unwrap_or_default();
        for (name, folder) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
            set.entry(name.to_owned()).or_insert_with(|| format!("{home}/{folder}"));
        }
        let at = |name: &str| t.join(name).to_string_lossy().into_owned();
        let path = format!("{}:{}", root().join("tests/fakes").display(), set["PATH"]);
        for (name, value) in [
            ("PATH", path),
            ("HOME", at("home")),
            ("XDG_CONFIG_HOME", at("home/.config")),
            ("FAKE", at("fake")),
            ("HEEL_ONLY_IN", at("")),
            ("HEEL_PROC", at("proc")),
            ("HERDR_ENV", "1".to_owned()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("HEEL_STAND_IN", stand_in().to_owned()),
        ] {
            set.insert(name.to_owned(), value);
        }
        // git's own maintenance would go on in the background, in a folder that a check copies, compares or removes meanwhile.
        let off = [("maintenance.auto", "false"), ("gc.auto", "0"), ("receive.autogc", "false")];
        set.insert("GIT_CONFIG_COUNT".to_owned(), off.len().to_string());
        for (at, (name, value)) in off.into_iter().enumerate() {
            set.insert(format!("GIT_CONFIG_KEY_{at}"), name.to_owned());
            set.insert(format!("GIT_CONFIG_VALUE_{at}"), value.to_owned());
        }
        for who in ["AUTHOR", "COMMITTER"] {
            set.insert(format!("GIT_{who}_NAME"), "Test".to_owned());
            set.insert(format!("GIT_{who}_EMAIL"), "test@example.com".to_owned());
        }
        let repo = t.join("code/app");
        Check { folder: repo.clone().into(), t, repo, set: set.into(), out: String::new().into() }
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

    pub fn set(&self, name: &str, value: impl Into<String>) {
        self.set.borrow_mut().insert(name.to_owned(), value.into());
    }

    pub fn unset(&self, name: &str) {
        self.set.borrow_mut().remove(name);
    }

    /// What is set to that for the commands.
    pub fn var(&self, name: &str) -> String {
        self.set.borrow().get(name).cloned().unwrap_or_default()
    }

    /// A file in its folder, or by its whole path, with the folders that it's in.
    pub fn write(&self, name: impl AsRef<Path>, text: impl AsRef<[u8]>) {
        let file = self.t.join(name);
        fs::create_dir_all(file.parent().expect("it's in a folder")).expect("can't make its folder");
        fs::write(&file, text).unwrap_or_else(|error| panic!("can't write {}: {error}", file.display()));
    }

    /// The same, as a command.
    pub fn script(&self, name: impl AsRef<Path>, text: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        self.write(&name, text);
        fs::set_permissions(self.t.join(name), fs::Permissions::from_mode(0o755)).expect("it's there");
    }

    /// One more line at the end of a file.
    pub fn adds(&self, name: &str, line: &str) {
        let mut file = File::options().append(true).create(true).open(self.t.join(name)).expect("can't write");
        writeln!(file, "{line}").expect("can't write");
    }

    /// What is in a file, or nothing.
    pub fn text(&self, name: impl AsRef<Path>) -> String {
        fs::read(self.t.join(name)).map(|text| String::from_utf8_lossy(&text).into_owned()).unwrap_or_default()
    }

    pub fn has_file(&self, name: impl AsRef<Path>) -> bool {
        self.t.join(name).symlink_metadata().is_ok()
    }

    // --- What it runs ---

    /// The tools as they are built for these checks, and not by way of cargo again: what `tools` stands for in a command.
    pub fn tools(&self) -> &'static str {
        env!("CARGO_BIN_EXE_heel-tools")
    }

    /// The program with the made-up commands, for what of it isn't on the PATH: a terminal, and Claude's API.
    pub fn stand_in(&self) -> &'static str {
        stand_in()
    }

    /// Its exit status. What it said is in `out()`.
    pub fn run(&self, words: impl Words) -> i32 {
        self.starts(words).ends()
    }

    /// The same, but it goes on beside the check until `ends`.
    pub fn starts(&self, words: impl Words) -> Started<'_> {
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let mut words = words.words();
        let is_set = |word: &String| {
            word.split_once('=')
                .is_some_and(|(name, _)| !name.is_empty() && name.bytes().all(|one| one.is_ascii_uppercase() || one == b'_'))
        };
        let first = words.iter().position(|word| !is_set(word)).expect("it has a command");
        let command = words.split_off(first);
        let program = if command[0] == "tools" { self.tools() } else { &command[0] };
        // To a file, both streams as they come. Something that goes on in the background would hold a pipe open.
        let name = self.t.join(format!(".said.{}", STARTED.fetch_add(1, Ordering::Relaxed)));
        let said = File::options().read(true).append(true).create_new(true).open(name).expect("can't write");
        let child = Command::new(program)
            .args(&command[1..])
            .env_clear()
            .envs(&*self.set.borrow())
            .envs(words.iter().filter_map(|word| word.split_once('=')))
            .current_dir(&*self.folder.borrow())
            .stdin(Stdio::null())
            .stdout(said.try_clone().expect("it's open"))
            .stderr(said.try_clone().expect("it's open"))
            .spawn()
            .unwrap_or_else(|error| panic!("{program} can't be run: {error}"));
        Started { of: self, child, said }
    }

    #[track_caller]
    pub fn exits(&self, wanted: i32, words: impl Words) {
        let words = words.words();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let status = self.run(&words[..]);
        assert!(status == wanted, "exit status {status}, not {wanted}: {}\noutput: {}", words.join(" "), self.out());
    }

    #[track_caller]
    pub fn passes(&self, words: impl Words) {
        self.exits(0, words);
    }

    /// What it prints, if it goes well.
    #[track_caller]
    pub fn asks(&self, words: impl Words) -> String {
        self.passes(words);
        self.out()
    }

    /// The same, and `out()` stays what the last one said: for a look at what that one did.
    #[track_caller]
    pub fn tells(&self, words: impl Words) -> String {
        let before = self.out();
        let said = self.asks(words);
        self.out.replace(before);
        said
    }

    pub fn git(&self, folder: impl AsRef<Path>, words: impl Words) -> String {
        let (folder, words) = (self.t.join(folder).to_string_lossy().into_owned(), words.words());
        let words: Vec<&str> = ["git", "-C", &folder].into_iter().chain(words.iter().map(String::as_str)).collect();
        self.tells(&words[..])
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

    /// One more line in one of the lists that the made-up commands go by.
    pub fn fake(&self, list: &str, line: &str) {
        self.adds(&format!("fake/{list}"), line);
    }

    /// The commit of that name.
    pub fn commit(&self, name: &str) -> String {
        self.asks(["git", "rev-parse", name])
    }

    pub fn short(&self, name: &str) -> String {
        self.asks(["git", "rev-parse", "--short=7", name])
    }
}

/// A command that goes on beside the check.
pub struct Started<'a> {
    of: &'a Check,
    child: Child,
    said: File,
}

impl Started<'_> {
    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().expect("it's ours").is_none()
    }

    /// It gets that signal: TERM, INT or HUP.
    pub fn gets(&self, signal: &str) {
        self.of.passes(["kill", &format!("-{signal}"), &self.child.id().to_string()]);
    }

    /// And so do all that it has started, if it has a group of its own: as after Ctrl-C in a terminal.
    pub fn and_all_get(&self, signal: &str) {
        self.of.passes(["kill", &format!("-{signal}"), "--", &format!("-{}", self.child.id())]);
    }

    /// Its exit status, once it's over. What it said is then in the check's `out()`.
    pub fn ends(mut self) -> i32 {
        let status = self.child.wait().expect("it's ours");
        let mut out = Vec::new();
        self.said.rewind().and_then(|()| self.said.read_to_end(&mut out)).expect("it's open");
        self.of.out.replace(String::from_utf8_lossy(&out).trim_end_matches('\n').to_owned());
        let unknown = self.of.text("fake/unknown");
        assert!(unknown.is_empty(), "a made-up command got a call that it doesn't know: {unknown}");
        use std::os::unix::process::ExitStatusExt as _;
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
    for _ in 0..1200 {
        if is_so() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("never: {what}");
}

impl Drop for Check {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.t).is_err() {
            // One that failed while a folder of its own was locked. Only folders are opened, and none that a link leads to.
            let _ = Command::new("find").arg(&self.t).args(["-type", "d", "-exec", "chmod", "u+rwx", "{}", ";"]).output();
            let _ = fs::remove_dir_all(&self.t);
        }
    }
}

/// The text of a file of the checkout, for a check of what it says. Such a one is among the first before a push, by this and `files`:
/// any change can break it.
pub fn of_the_repo(name: impl AsRef<Path>) -> String {
    let file = root().join(name);
    fs::read_to_string(&file).unwrap_or_else(|error| panic!("can't read {}: {error}", file.display()))
}

/// The files of a folder of the checkout with that ending, in order.
pub fn files(folder: &str, ending: &str) -> Vec<PathBuf> {
    let of = root().join(folder);
    let mut all: Vec<_> = fs::read_dir(of).expect("it's there").flatten().map(|one| one.path()).collect();
    all.retain(|one| one.extension().and_then(OsStr::to_str) == Some(ending));
    all.sort();
    all
}
