//! A home folder for one test, and the program in it.

use crate::real_git;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs};

/// It's gone with this, and so is what the test made in it.
pub struct Home {
    folder: PathBuf,
    /// The whole environment of what runs there. Nothing of whoever runs the tests is in it but the PATH, behind the made-up commands.
    pub sets: RefCell<BTreeMap<OsString, OsString>>,
    /// The folder that the program is run in.
    at: RefCell<PathBuf>,
    /// What runs beside the program until the test is over.
    beside: RefCell<Vec<Child>>,
}

/// What it said, and how it ended.
#[derive(Debug)]
pub struct Said {
    pub out: String,
    pub words: String,
    /// None if a signal ended it.
    pub status: Option<i32>,
}

impl Said {
    fn of(end: &Output) -> Self {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end_matches('\n').to_owned();
        Said { out: text(&end.stdout), words: text(&end.stderr), status: end.status.code() }
    }

    /// On either side.
    #[track_caller]
    pub fn has(&self, text: &str) -> &Self {
        assert!(self.out.contains(text) || self.words.contains(text), "no {text:?} in {self:#?}");
        self
    }

    #[track_caller]
    pub fn lacks(&self, text: &str) -> &Self {
        assert!(!self.out.contains(text) && !self.words.contains(text), "{text:?} in {self:#?}");
        self
    }
}

impl Home {
    /// In the project "app", a clone of a bare repository.
    pub fn new() -> Self {
        let stand_in = Path::new(env!("CARGO_BIN_EXE_heel")).with_file_name("examples").join("stand-in");
        assert!(
            stand_in.is_file(),
            "the made-up herdr isn't built: cargo build --example stand-in, or cargo test without --test"
        );
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("heel-home-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let folder = env::temp_dir().canonicalize().unwrap().join(name);
        fs::create_dir(&folder).unwrap();
        let mut sets = real_git::lay_out(&folder, None);
        let of_repo = |path: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path);
        let path = env::split_paths(&sets["PATH".as_ref() as &std::ffi::OsStr]).collect::<Vec<_>>();
        let path = env::join_paths([of_repo("tests/fakes")].into_iter().chain(path)).unwrap();
        for (name, value) in [
            ("PATH", path),
            ("GIT_CONFIG_GLOBAL", folder.join(".gitconfig").into()),
            ("HOME", folder.join("home").into()),
            ("XDG_CONFIG_HOME", folder.join("home/.config").into()),
            ("TMPDIR", folder.join("tmp").into()),
            ("FAKE", folder.join("fake").into()),
            ("HEEL_STAND_IN", stand_in.into()),
            ("HEEL_ONLY_IN", folder.clone().into()),
            ("HEEL_PROC", folder.join("proc").into()),
            ("HERDR_ENV", "1".into()),
        ] {
            sets.insert(name.into(), value);
        }
        for made in ["home/.claude", "tmp", "fake"] {
            fs::create_dir_all(folder.join(made)).unwrap();
        }
        fs::write(folder.join("fake/calls"), "").unwrap();
        let at = RefCell::new(folder.join("code/app"));
        let home = Home { at, sets: RefCell::new(sets), beside: RefCell::default(), folder };
        // No test needs the network, and Heel no Python. So what would use one fails, also where a script of the clone looks for a
        // program that isn't built.
        for unwanted in ["curl", "python3"] {
            home.has_command(unwanted, &format!("#!/bin/sh\necho \"{unwanted} $*\" >>\"$FAKE/unknown\"\nexit 6\n"));
        }
        home
    }

    /// A path in this test's folder.
    pub fn path(&self, path: &str) -> PathBuf {
        self.folder.join(path)
    }

    pub fn text_of(&self, path: &str) -> String {
        fs::read_to_string(self.path(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A command of that name, in front of any other one.
    pub fn has_command(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        self.write(&format!("bin/{name}"), script);
        fs::set_permissions(self.path(&format!("bin/{name}")), fs::Permissions::from_mode(0o755)).unwrap();
        let mut sets = self.sets.borrow_mut();
        let path = sets.get_mut("PATH".as_ref() as &std::ffi::OsStr).unwrap();
        let ours = self.folder.join("bin");
        if env::split_paths(path).next().as_deref() != Some(&ours) {
            *path = env::join_paths([ours].into_iter().chain(env::split_paths(path))).unwrap();
        }
    }

    /// One more in that list of the made-up herdr or GitHub, such as `agents` or `pulls`.
    pub fn adds(&self, list: &str, one: &Value) {
        let mut file = fs::OpenOptions::new().create(true).append(true).open(self.path(&format!("fake/{list}"))).unwrap();
        writeln!(file, "{one}").unwrap();
    }

    /// A branch with a worktree and a workspace, and nobody in it.
    pub fn space(&self, space: &str, branch: &str) {
        let (name, folder) = (branch.replace('/', "-"), self.at.borrow().clone());
        let path = self.path(&format!("worktrees/{name}"));
        let end = self.command("git").args(["worktree", "add", "-q", "-b", branch]).arg(&path).arg("origin/main").status();
        assert!(end.unwrap().success());
        let tree = json!({"is_linked_worktree": true, "repo_key": folder.join(".git"), "checkout_path": path});
        self.adds("workspaces", &json!({"workspace_id": space, "label": name, "worktree": tree}));
        self.adds("tabs", &json!({"workspace_id": space, "tab_id": format!("{space}:t1"), "number": 1}));
    }

    /// The same with its lead.
    pub fn topic(&self, space: &str, branch: &str, status: &str) {
        self.space(space, branch);
        self.adds(
            "agents",
            &json!({"workspace_id": space, "tab_id": format!("{space}:t1"), "pane_id": format!("{space}:p1"),
                "name": branch.replace('/', "-"), "agent_status": status}),
        );
    }

    /// That runs beside the program until the test is over. Its process.
    pub fn starts(&self, command: &mut Command) -> u32 {
        let child = command.spawn().unwrap();
        let process = child.id();
        self.beside.borrow_mut().push(child);
        process
    }

    /// herdr's socket is there from now on, for the pane that the program is in. It answers from the files in fake/, or always with what is in
    /// fake/socket-says. The pane is shown unless there is a fake/hidden.
    pub fn herdr_listens(&self) {
        let socket = self.path("s");
        self.sets
            .borrow_mut()
            .extend([("HERDR_SOCKET_PATH".into(), socket.clone().into()), ("HERDR_PANE_ID".into(), "here:p1".into())]);
        let stand_in = self.sets.borrow()["HEEL_STAND_IN".as_ref() as &std::ffi::OsStr].clone();
        self.starts(self.command(stand_in).arg("socket").arg(&socket));
        soon("a socket", || socket.exists().then_some(()));
    }

    /// From here on what runs is in that folder, by its path from the test's own or from /.
    pub fn goes_to(&self, folder: &str) {
        let folder = self.path(folder);
        if folder.starts_with(&self.folder) {
            fs::create_dir_all(&folder).unwrap();
        }
        *self.at.borrow_mut() = folder;
    }

    /// Any command there.
    pub fn command(&self, name: impl AsRef<std::ffi::OsStr>) -> Command {
        let (at, mut command) = (self.at.borrow(), Command::new(name));
        command.env_clear().envs(&*self.sets.borrow()).env("PWD", &*at).current_dir(&*at).stdin(Stdio::null());
        command
    }

    #[track_caller]
    pub fn git(&self, args: &str) -> String {
        let end = self.command("git").args(args.split(' ')).output().unwrap();
        assert!(end.status.success(), "git {args}: {}", String::from_utf8_lossy(&end.stderr));
        Said::of(&end).out
    }

    /// The program with those words.
    pub fn heel(&self, words: &[&str]) -> Command {
        let mut heel = self.command(env::var_os("HEEL_PROGRAM").unwrap_or_else(|| env!("CARGO_BIN_EXE_heel").into()));
        heel.args(words);
        heel
    }

    /// Runs it to its end.
    #[track_caller]
    pub fn ends(&self, command: &mut Command) -> Said {
        let said = Said::of(&command.output().unwrap());
        self.knows_all();
        said
    }

    #[track_caller]
    fn knows_all(&self) {
        assert_eq!(self.unknown(), "", "a made-up command got a call that it doesn't know");
    }

    fn unknown(&self) -> String {
        fs::read_to_string(self.path("fake/unknown")).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        for child in self.beside.get_mut() {
            drop(child.kill());
            drop(child.wait());
        }
        let unknown = self.unknown(); // also of what ran in a terminal
        drop(fs::remove_dir_all(&self.folder));
        assert!(unknown.is_empty() || std::thread::panicking(), "a made-up command got a call that it doesn't know: {unknown}");
    }
}

/// What that gives, as soon as there is some. It has 20 seconds, as a busy computer takes its time.
#[track_caller]
pub fn soon<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let found = soon_or(|| {
        let found = look();
        if found.is_none() {
            sleep(Duration::from_millis(20));
        }
        found
    });
    found.unwrap_or_else(|| panic!("never {what}"))
}

/// The same for what waits a moment by itself, and None if it never came.
pub fn soon_or<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        let found = look();
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The seconds since 1970.
pub fn now() -> u64 {
    SystemTime::UNIX_EPOCH.elapsed().unwrap().as_secs()
}

/// Whether that process is there.
pub fn runs(process: i32) -> bool {
    // SAFETY: signal 0 only asks for it.
    unsafe { libc::kill(process, 0) == 0 }
}
