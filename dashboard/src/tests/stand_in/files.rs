//! What a made-up herdr and GitHub go by: files with names, which a test writes and reads as it likes. A shell test has them in
//! its folder $FAKE. A test in Rust has them in memory, so that each has its own. What each file is for is said where it's read.

use serde_json::{Deserializer, Value};
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, thread};

#[derive(Default)]
pub struct Files {
    folder: Option<PathBuf>,
    texts: HashMap<String, String>,
    lists: HashMap<String, Vec<Value>>,
    /// For a test in Rust that has repos of its own: the folder that the real git runs in, and its environment.
    pub git: Option<(PathBuf, BTreeMap<OsString, OsString>)>,
}

impl Files {
    /// Those in a folder. `Files::default()` has them in memory.
    #[allow(dead_code)] // only the program with the commands has one
    pub fn of(folder: impl Into<PathBuf>) -> Self {
        Files { folder: Some(folder.into()), ..Files::default() }
    }

    /// Before whatever touches the home folder, git or a process. A shell test has a home and repos of its own, and scripts that it
    /// runs itself. Around a test in Rust all of these are real, so it fails here.
    pub fn only_in_shell(&self) {
        assert!(
            self.folder.is_some(),
            "only a shell test may do that: around one in Rust, the home, git and the processes are real"
        );
    }

    /// Whether the home folder, git and the processes around it are real ones that no test may touch.
    pub fn is_made_up(&self) -> bool {
        self.folder.is_none() && self.git.is_none()
    }

    /// The real git: that of a shell test, or for one in Rust with repos of its own one that knows only those.
    pub fn git(&self) -> Command {
        let mut git = Command::new("git");
        match &self.git {
            Some((folder, environment)) => drop(git.current_dir(folder).env_clear().envs(environment)),
            None => self.only_in_shell(),
        }
        git
    }

    /// Whether that process is there. Around a test in Rust they are made up: all are, but for those in `ended`.
    pub fn runs(&self, process: i64) -> bool {
        if self.folder.is_none() {
            return !self.text("ended").unwrap_or_default().lines().any(|ended| ended == process.to_string());
        }
        // SAFETY: signal 0 only asks whether it's there.
        unsafe { libc::kill(process as libc::pid_t, 0) == 0 }
    }

    /// $FAKE, which only a shell test has.
    pub fn folder(&self) -> &Path {
        self.only_in_shell();
        self.folder.as_deref().expect("it's there")
    }

    /// The environment of a shell test. Empty in a test in Rust, where it would be that of whoever runs the tests.
    pub fn set(&self) -> BTreeMap<String, String> {
        if self.folder.is_some() {
            env::vars().collect()
        } else {
            BTreeMap::new()
        }
    }

    pub fn text(&self, name: &str) -> Option<String> {
        match &self.folder {
            Some(folder) => fs::read(folder.join(name)).ok().map(|text| String::from_utf8_lossy(&text).into_owned()),
            None => self.texts.get(name).cloned(),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        match &self.folder {
            Some(folder) => folder.join(name).exists(),
            None => self.texts.contains_key(name) || self.lists.contains_key(name),
        }
    }

    /// Write it, all at once.
    pub fn put(&mut self, name: &str, text: &str) {
        let Some(folder) = &self.folder else {
            self.texts.insert(name.to_owned(), text.to_owned());
            return;
        };
        let new = folder.join(format!("{name}.new-{}", std::process::id()));
        fs::write(&new, text).and_then(|()| fs::rename(&new, folder.join(name))).expect("can't write in $FAKE");
    }

    pub fn remove(&mut self, name: &str) {
        match &self.folder {
            Some(folder) => drop(fs::remove_file(folder.join(name))),
            None => drop((self.texts.remove(name), self.lists.remove(name))),
        }
    }

    /// One more line at its end.
    pub fn add_line(&mut self, name: &str, line: &str) {
        let Some(folder) = &self.folder else {
            let text = self.texts.entry(name.to_owned()).or_default();
            text.push_str(line);
            text.push('\n');
            return;
        };
        let file = fs::OpenOptions::new().append(true).create(true).open(folder.join(name));
        file.and_then(|mut file| file.write_all(format!("{line}\n").as_bytes())).expect("can't write in $FAKE");
    }

    /// The JSON in it, one after the other. None are there without the file.
    pub fn list(&self, name: &str) -> Vec<Value> {
        if self.folder.is_none() {
            return self.lists.get(name).cloned().unwrap_or_default();
        }
        let text = self.text(name).unwrap_or_default();
        let list: Result<Vec<Value>, _> = Deserializer::from_str(&text).into_iter().collect();
        list.unwrap_or_else(|error| panic!("$FAKE/{name} isn't JSON: {error}"))
    }

    /// One more at the end of that list.
    pub fn push(&mut self, name: &str, one: Value) {
        match self.folder {
            Some(_) => self.add_line(name, &one.to_string()),
            None => self.in_memory(name).push(one),
        }
    }

    /// That list, for a test in Rust to look at and to change.
    pub fn in_memory(&mut self, name: &str) -> &mut Vec<Value> {
        assert!(self.folder.is_none(), "it's in a file: use change()");
        self.lists.entry(name.to_owned()).or_default()
    }

    /// Change that list. One at a time, as several sessions can come back at once.
    pub fn change<T>(&mut self, name: &str, change: impl FnOnce(&mut Vec<Value>) -> T) -> T {
        let Some(folder) = self.folder.clone() else {
            return change(self.in_memory(name));
        };
        let _lock = Lock::new(&folder);
        let mut list = self.list(name);
        let done = change(&mut list);
        if list.is_empty() && !self.has(name) {
            return done;
        }
        self.put(name, &list.iter().map(|one| format!("{one}\n")).collect::<String>());
        done
    }
}

/// A folder that only one can make, until it's gone.
struct Lock(PathBuf);

impl Lock {
    fn new(folder: &Path) -> Self {
        let lock = folder.join("lock");
        while fs::create_dir(&lock).is_err() {
            assert!(folder.is_dir(), "the test is over");
            thread::sleep(Duration::from_millis(5));
        }
        Lock(lock)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}
