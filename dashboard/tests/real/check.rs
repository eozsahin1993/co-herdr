//! What each check has: a folder of its own with a home, a repo with a local origin, and a clone of Heel whose program is the one that
//! cargo has just built. The made-up herdr, gh and claude are first on the PATH. All of it is gone afterwards, and what it runs sees
//! nothing of the caller's environment.
//!
//! A command is written as in a shell, `BEFORE=x heel topic 'feat/x'`, but nothing in it is replaced. Or it's a list, one for each word.
//! `heel` is the program itself. A script is named by its path in the clone, `skills/heel-watch/hook.sh`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read as _, Seek as _, Write as _};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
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

/// This checkout, and the program that cargo has built of it. As cargo says it now: what it said as it built this can be of another
/// checkout, where several are built into one folder.
fn root() -> PathBuf {
    let dashboard = env::var_os("CARGO_MANIFEST_DIR").expect("cargo runs these");
    fs::canonicalize(Path::new(&dashboard).join("..")).expect("it's there")
}

fn program() -> String {
    env::var("CARGO_BIN_EXE_heel").unwrap_or_else(|_| env!("CARGO_BIN_EXE_heel").to_owned())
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

/// What a command prints that is needed before there is a check.
fn asks(command: &mut Command) -> String {
    let out = command.stderr(Stdio::inherit()).output().expect("it can be run");
    assert!(out.status.success(), "{command:?} failed");
    String::from_utf8_lossy(&out.stdout).trim_end().to_owned()
}

/// The program with the made-up herdr, gh and claude. tests/stand-in.sh builds it when it has to.
fn stand_in() -> &'static str {
    static PROGRAM: OnceLock<String> = OnceLock::new();
    PROGRAM
        .get_or_init(|| env::var("HEEL_STAND_IN").unwrap_or_else(|_| asks(&mut Command::new(root().join("tests/stand-in.sh")))))
}

/// A clone called "app" and its origin. Without git's own maintenance, which would go on while they are copied.
const MAKES_REPOS: &str = r#"
set -e
mkdir code && git config --global maintenance.auto false && git config --global receive.autogc false
git init -q --bare origin.git && git -C origin.git symbolic-ref HEAD refs/heads/main
git init -q code/app && cd code/app && git symbolic-ref HEAD refs/heads/main
git commit -q --allow-empty -m first && git remote add origin ../../origin.git
git push -q -u origin main && git remote set-head origin main
"#;

/// They are made once, as that takes git several times as long as copying them, and stay in the folder of what cargo builds: with
/// another number when this makes something else.
fn repos() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        // Beside target/debug/, for the same reason as above.
        let built = program();
        let folder = Path::new(&built).ancestors().nth(2).expect("cargo built it in there").join("tmp/real-1");
        if !folder.exists() {
            let new = folder.with_extension(process::id().to_string());
            fs::create_dir_all(new.join("home")).expect("can't make the repos");
            let set = Check::environment(&new);
            asks(Command::new("sh").args(["-c", MAKES_REPOS]).env_clear().envs(set).current_dir(&new));
            // Into its place at once. If another run was faster, that one's will do.
            if fs::rename(&new, &folder).is_err() {
                let _ = fs::remove_dir_all(&new);
            }
        }
        folder
    })
}

/// A check's own copies of them, and a clone of Heel with nearly empty sources: only a program's name goes by them. By another process, as
/// nothing can be run on Linux that this one still has open to write, or has handed on that way to another check's command.
const COPIES: &str = r#"
set -e
repos=$1 root=$2
mkdir -p home/.claude/skills home/.config bin fake heel/dashboard/bin heel/dashboard/src/settings
: >fake/calls && : >heel/dashboard/src/main.rs && : >heel/dashboard/src/settings/mod.rs
cp -R "$repos/code" "$repos/origin.git" .
cp -R "$root/agents" "$root/bin" "$root/skills" heel/
cp -RP "$root"/dashboard/*.sh "$root"/dashboard/Cargo.* heel/dashboard/
git -C code/app remote set-url origin "$PWD/origin.git"
"#;

impl Check {
    pub fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        static KEY: OnceLock<String> = OnceLock::new();
        let of = fs::canonicalize(env::temp_dir()).expect("there is a folder for what is only for now");
        let t = of.join(format!("heel-real.{}.{}", process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&t).expect("can't make a folder"); // it fails if it's there, so it's never another one's
        let repo = t.join("code/app");
        let check = Check { folder: t.clone().into(), repo, set: Self::environment(&t).into(), out: String::new().into(), t };
        check.passes(["sh", "-c", COPIES, "_", &repos().to_string_lossy(), &root().to_string_lossy()]);
        let key = || check.asks(["bash", "-c", r#"source heel/dashboard/binary.sh; echo "$program_key""#]);
        let program = check.at(&format!("heel/dashboard/bin/heel-{}", KEY.get_or_init(key)));
        // A link, as a Mac looks at each new program before it runs it.
        if fs::hard_link(self::program(), &program).is_err() {
            check.passes(["cp", &self::program(), &program]);
        }
        check.set("HEEL", program);
        check.cd(check.repo.clone());
        check
    }

    fn environment(t: &Path) -> BTreeMap<String, String> {
        let mut set: BTreeMap<String, String> = BTreeMap::new();
        // The system keeps what is its own. Nothing else of the caller's gets here.
        for name in ["PATH", "TMPDIR", "LANG", "TERM"] {
            set.extend(env::var(name).map(|value| (name.to_owned(), value)));
        }
        let at = |name: &str| t.join(name).to_string_lossy().into_owned();
        // What a check puts in `bin` goes before the made-up commands.
        let path = format!("{}:{}:{}", at("bin"), root().join("tests/fakes").display(), set["PATH"]);
        for (name, value) in [
            ("PATH", path),
            ("HOME", at("home")),
            ("XDG_CONFIG_HOME", at("home/.config")),
            ("FAKE", at("fake")),
            ("HEEL_ONLY_IN", at("").trim_end_matches('/').to_owned()),
            ("HEEL_PROC", at("proc")),
            ("HERDR_ENV", "1".to_owned()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("HEEL_STAND_IN", stand_in().to_owned()),
        ] {
            set.insert(name.to_owned(), value);
        }
        for who in ["AUTHOR", "COMMITTER"] {
            set.insert(format!("GIT_{who}_NAME"), "Test".to_owned());
            set.insert(format!("GIT_{who}_EMAIL"), "test@example.com".to_owned());
        }
        set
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
        root().join("tests/fakes").join(name).to_string_lossy().into_owned()
    }

    pub fn set(&self, name: &str, value: impl Into<String>) {
        self.set.borrow_mut().insert(name.to_owned(), value.into());
    }

    pub fn unset(&self, name: &str) {
        self.set.borrow_mut().remove(name);
    }

    /// What is set for the commands, or "".
    pub fn is_set(&self, name: &str) -> String {
        self.set.borrow().get(name).cloned().unwrap_or_default()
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

    /// A command, found before the made-up one of that name. By another process, as with the clone's.
    pub fn script(&self, name: &str, text: &str) {
        self.with(text, ["sh", "-c", r#"cat >"$0" && chmod 755 "$0""#, &self.at(&format!("bin/{name}"))]);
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
