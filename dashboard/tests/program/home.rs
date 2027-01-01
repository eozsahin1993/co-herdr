//! A home folder for one test, and the program in it.

use crate::throwaway::{self, Sets};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs};

/// What of a machine's own commands is there for a test: those that it has before anyone installs something on it, as far as Heel or a test
/// uses them, and git and jq, which Heel asks for.
const TOOLS: &str =
    "awk basename bash cat chmod cp cut date diff dirname env find git grep head jq kill ln ls mkdir mktemp mv ps readlink rm sed sh \
    sha256sum shasum sleep stat stty tail touch uname";

/// It's gone with this, and so is what the test made in it.
pub struct Home {
    folder: PathBuf,
    /// The whole environment of what runs there.
    pub sets: RefCell<Sets>,
    /// The folder that the program is run in.
    at: RefCell<PathBuf>,
    /// The one that `heel` runs.
    program: RefCell<PathBuf>,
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
        let (folder, mut sets) = throwaway::new();
        has_few_tools(&folder, &mut sets);
        let at = RefCell::new(folder.join("code/app"));
        let program = throwaway::program().into();
        let home = Home { at, sets: RefCell::new(sets), program, beside: RefCell::default(), folder };
        // No test needs the network, and Heel no Python. So what would use one fails, also where a script of the clone looks for a
        // program that isn't built.
        for unwanted in ["curl", "python3"] {
            home.has_command(unwanted, &format!("#!/bin/sh\necho \"{unwanted} $*\" >>\"$FAKE/unknown\"\nexit 6\n"));
        }
        home
    }

    /// A clone of Heel in heel/, for what goes on with one of its scripts. The program is in it, and `heel` is that one from here on.
    pub fn clones_heel(&self) {
        let its = throwaway::clones_heel(&self.folder, &self.sets.borrow(), &self.program.borrow());
        self.program.replace(its);
    }

    /// The same as install.sh leaves it, so that `bin/heel` finds the dashboard.
    pub fn is_installed(&self) {
        self.clones_heel();
        fs::create_dir_all(self.path("home/.config/heel")).unwrap();
        symlink(self.path("heel/dashboard"), self.path("home/.config/heel/dashboard")).unwrap();
    }

    /// One of the clone's scripts with those words.
    pub fn script(&self, path: &str, words: &[&str]) -> Command {
        let mut script = self.command(self.path("heel").join(path));
        script.args(words);
        script
    }

    /// The clone is as after an update whose program isn't there yet, and nobody can get it.
    pub fn has_no_program(&self) {
        let program = self.program.borrow();
        assert!(Path::new(&*program).starts_with(&self.folder), "clones_heel() comes first: this is cargo's own");
        fs::remove_file(&*program).unwrap();
        self.has_command("curl", "#!/bin/sh\nexit 6\n");
    }

    /// All that the made-up commands were asked and told.
    pub fn calls(&self) -> String {
        self.text_of("fake/calls")
    }

    #[track_caller]
    pub fn called(&self, call: &str) {
        assert!(self.calls().contains(call), "never called: {call}\n{}", self.calls());
    }

    #[track_caller]
    pub fn not_called(&self, call: &str) {
        assert!(!self.calls().contains(call), "called: {call}\n{}", self.calls());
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
        throwaway::has_command(&self.folder, name, script);
    }

    /// One more in that list of the made-up herdr or GitHub, such as `agents` or `pulls`.
    pub fn adds(&self, list: &str, one: &Value) {
        let mut file = fs::OpenOptions::new().create(true).append(true).open(self.path(&format!("fake/{list}"))).unwrap();
        writeln!(file, "{one}").unwrap();
    }

    /// What there is in that list, and what is to be there from now on.
    pub fn changes(&self, list: &str, change: impl FnOnce(&mut Vec<Value>)) {
        let (path, new) = (format!("fake/{list}"), format!("fake/{list}.new"));
        let mut all = self.text_of(&path).lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        change(&mut all);
        self.write(&new, &all.iter().map(|one| format!("{one}\n")).collect::<String>());
        fs::rename(self.path(&new), self.path(&path)).unwrap(); // nobody reads half of it
    }

    /// The only one of the project.
    pub fn setting(&self, line: &str) {
        self.write("home/.config/heel/projects/app.md", &format!("# app\n\n- {line}\n"));
    }

    /// A branch with a worktree: worktrees/feat-x for feat/x.
    pub fn tree(&self, branch: &str) -> PathBuf {
        let path = self.path(&format!("worktrees/{}", branch.replace('/', "-")));
        self.git(&format!("worktree add -q -b {branch} {} origin/main", path.display()));
        path
    }

    /// The same with a workspace, and nobody in it.
    pub fn space(&self, space: &str, branch: &str) {
        let (name, folder, path) = (branch.replace('/', "-"), self.at.borrow().clone(), self.tree(branch));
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
        let stand_in = self.sets.borrow()["HEEL_STAND_IN".as_ref() as &OsStr].clone();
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
    pub fn command(&self, name: impl AsRef<OsStr>) -> Command {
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
        let mut heel = self.command(&*self.program.borrow());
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

/// The PATH has only TOOLS behind the made-up commands. So no test comes upon what else its machine has, above all another Heel, and one
/// fails if Heel uses what a new machine lacks.
fn has_few_tools(folder: &Path, sets: &mut Sets) {
    let path = sets.get_mut("PATH".as_ref() as &OsStr).unwrap();
    let all: Vec<PathBuf> = env::split_paths(path).collect();
    let (made_up, its) = all.split_at(2);
    let tools = folder.join("tools");
    fs::create_dir(&tools).unwrap();
    for tool in TOOLS.split_whitespace() {
        // Not every machine has both shasum and sha256sum, and Heel takes either.
        if let Some(found) = its.iter().map(|folder| folder.join(tool)).find(|one| one.is_file()) {
            symlink(found, tools.join(tool)).unwrap();
        }
    }
    // git looks for its own parts beside where it was run.
    let parts = Command::new("git").arg("--exec-path").env("PATH", &*path).output().unwrap();
    *path = env::join_paths(made_up.iter().chain([&tools])).unwrap();
    sets.insert("GIT_EXEC_PATH".into(), String::from_utf8(parts.stdout).unwrap().trim_end().into());
}

/// What that gives, as soon as there is some. It has a minute, as a busy computer takes its time.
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
    let end = Instant::now() + Duration::from_secs(60);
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
