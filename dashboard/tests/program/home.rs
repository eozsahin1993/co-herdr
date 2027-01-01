//! A home folder for one test, and the program in it.

use crate::real_git;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

/// It's gone with this, and so is what the test made in it.
pub struct Home {
    folder: PathBuf,
    /// The whole environment of what runs there. Nothing of whoever runs the tests is in it but the PATH, behind the made-up commands.
    pub sets: RefCell<BTreeMap<OsString, OsString>>,
    /// The folder that the program is run in.
    at: RefCell<PathBuf>,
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
        let home = Home { at: RefCell::new(folder.join("code/app")), sets: RefCell::new(sets), folder };
        // No test needs the network. What would use it fails, also where a script of the clone looks for a program that isn't built.
        home.has_command("curl", "#!/bin/sh\necho \"curl $*\" >>\"$FAKE/unknown\"\nexit 6\n");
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
        let unknown = fs::read_to_string(self.path("fake/unknown")).unwrap_or_default();
        assert_eq!(unknown, "", "a made-up command got a call that it doesn't know");
        said
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.folder));
    }
}

/// What that gives, as soon as there is some. It has 20 seconds, as a busy computer takes its time.
#[track_caller]
pub fn soon<T>(what: &str, look: impl Fn() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "never {what}");
        sleep(Duration::from_millis(20));
    }
}

/// Whether that process is there.
pub fn runs(process: i32) -> bool {
    // SAFETY: signal 0 only asks for it.
    unsafe { libc::kill(process, 0) == 0 }
}
