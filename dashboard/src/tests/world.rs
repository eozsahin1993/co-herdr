//! What is around the panes, made up for their tests: the time, herdr, GitHub, git, the processes, and a home folder. Each
//! test has a world of its own, on its own thread, so they all run side by side in one process, and nothing real is asked. The
//! time stands still until `passes` lets it go on, and then what runs again and again does, in no time.
//!
//! herdr, GitHub and Claude Code are those of the tests that run commands too, in stand_in/: here they have what they go by in memory.
//! git is made up only here, as those tests have the real one. Where it counts what git really does, a test has that one too, with repos of
//! its own: see World::with_git. What isn't known here fails the test. A real terminal and a socket that herdr could have are in
//! dashboard/tests/program/.

mod agents;
mod real_git;
mod stand_in;

pub use self::agents::{shell, MADE_UP};
pub use self::stand_in::files::Files;
use self::stand_in::{claude, github, herdr, said::Said};
use crate::ask::{End, Why};
use crate::pane::Screen;
use crate::report::Report;
use crate::settings::data::place::Place;
use crate::shown::Shown;
use serde_json::{json, Value};
use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs, io};

/// The commit that main is at, and with it each new branch.
pub const MAIN: &str = "c0";
/// When each world begins: 2026-03-10T00:00:00Z.
pub const BEGIN: f64 = 1_773_100_800.0;

#[derive(Default)]
pub struct Branch {
    pub name: String,
    /// The commit it's at, or "" if it has none yet.
    pub head: String,
    pushed: bool,
    /// What the scripts keep with it, as branch.<name>.<this>.
    marks: BTreeMap<String, String>,
    /// Its worktree is at that commit, but on no branch.
    pub detached: bool,
    /// What git's log of its worktree has, such as "checkout: moving from feat/x to feat/y".
    pub log: Vec<String>,
}

/// What the real herdr says if it doesn't run, where that matters. Else it's enough that it fails.
const NOT_RUNNING: &str = r#"{"id":"cli","error":{"code":"server_not_running","message":"no herdr server is running"}}"#;

/// A project's repository.
pub struct Repo {
    pub branches: Vec<Branch>,
    /// The address of its remote.
    pub remote: String,
    /// The workflows on its main branch.
    pub workflow: String,
    /// What it calls its file of queued topics.
    pub queue: Option<String>,
}

/// What the panes find when they ask. A test changes it as it likes.
pub struct State {
    pub now: f64,
    /// Where the repositories and their worktrees are, though there is nothing in them but what agents write down.
    root: String,
    /// The project that the pane runs in, and all there are. And the branch in whose worktree it is, "" in the main checkout.
    here: String,
    pub on: String,
    /// The folder that it's in, if that is neither of these two.
    pub folder: Option<String>,
    /// The commands that aren't installed.
    pub missing: Vec<&'static str>,
    pub repos: HashMap<String, Repo>,
    /// What herdr and GitHub go by, and what they were asked: see stand_in/.
    files: Files,
    /// What herdr sets in this pane.
    pub sets: HashMap<&'static str, String>,
    /// What was taken out of the environment for whoever is started.
    pub forgot: Vec<String>,
    /// Its process group.
    pub group: i64,
    /// A command, or herdr's socket or a request there, that nobody is ready for: whoever asks it breaks off, as at a mistake in the
    /// program.
    pub breaks: &'static str,
    pub processes: Vec<(u32, u32, String)>,
    /// What waiting.sh finds of a branch that another one waits for: what it's called now, and its state. Else it's open.
    /// With the state "", it says nothing of that wait.
    pub stands: HashMap<String, (String, String)>,
    /// What the heel-review skill's hook.sh answers.
    pub review_hook: String,
    /// What git was asked, and its answer.
    pub git: Vec<(Vec<String>, Option<String>)>,
    /// Those with a time: commits, for git show.
    pub made: HashMap<String, i64>,
    /// How many commands it has run.
    asked: u32,
    /// What happens in each moment that the program waits: see World::meanwhile.
    meanwhile: Option<Happens>,
    /// And after each command of herdr's: see World::after_each_call.
    after_each_call: Option<Happens>,
    /// Whether that command gives no answer: see World::fails_when.
    fails: Option<Fails>,
    /// What the program said on the side.
    pub warned: Vec<String>,
}

type Happens = Box<dyn FnMut(&mut Files)>;
type Fails = Box<dyn FnMut(&str) -> bool>;

/// Work that a thread would do again and again.
struct Job {
    here: String,
    shown: Arc<Shown>,
    /// When it was done last, and how long it waits since, also while nobody sees the pane.
    last: Option<(f64, (u64, u64))>,
    work: Box<dyn FnMut() -> (u64, u64)>,
}

#[derive(Clone)]
struct Here {
    folder: PathBuf,
    data: &'static str,
    place: &'static Place,
    state: Rc<RefCell<State>>,
    jobs: Rc<RefCell<Vec<Job>>>,
}

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

fn here<T>(get: impl FnOnce(&Here) -> T) -> Option<T> {
    HERE.with(|here| here.borrow().as_ref().map(get))
}

// --- What the program asks, in place of the real ones ---

pub fn now() -> Option<f64> {
    here(|here| here.state.borrow().now)
}

pub fn home() -> Option<PathBuf> {
    here(|here| here.folder.clone())
}

pub fn data() -> Option<&'static str> {
    here(|here| here.data).or(Some("/nowhere"))
}

pub fn place() -> Option<&'static Place> {
    here(|here| here.place)
}

pub fn sets(name: &str) -> Option<String> {
    here(|here| here.state.borrow().sets.get(name).cloned())?
}

/// The one that the program is in. None in a test without a world.
pub fn folder() -> Option<String> {
    here(|here| here.state.borrow().at())
}

/// Whether that command is installed. None in a test without a world.
pub fn has(command: &str) -> Option<bool> {
    here(|here| !here.state.borrow().missing.contains(&command))
}

/// The program goes to that folder. False in a test without a world.
pub fn enters(folder: &str) -> bool {
    here(|here| {
        let mut state = here.state.borrow_mut();
        state.folder = Some(folder.to_owned());
        let its = state.repo().branches.iter().find(|branch| state.tree(&branch.name) == folder);
        state.on = its.map(|branch| branch.name.clone()).unwrap_or_default();
    })
    .is_some()
}

/// The process group of the program. It's in front in a pane with `runs`.
pub fn group() -> Option<i64> {
    here(|here| here.state.borrow().group)
}

/// Whether that process, one of a pane or of `World::runs`, is there and can be told that. SIGTERM ends it, but for one in `goes-on`. What was sent is in
/// `signals`.
pub fn hears(process: i32, signal: i32) -> Option<bool> {
    here(|here| {
        let mut state = here.state.borrow_mut();
        let is_there = state.processes.iter().any(|(one, ..)| i64::from(*one) == i64::from(process))
            || state.files.list("panes").iter().any(|pane| pane["pid"] == process) && state.files.runs(process.into());
        if signal != 0 {
            state.files.add_line("signals", &format!("{signal} {process}"));
            if is_there && !state.files.has("goes-on") {
                state.files.add_line("ended", &process.to_string());
            }
        }
        is_there
    })
}

/// False in a test without a world.
pub fn forgets(names: &[&str]) -> bool {
    here(|here| {
        let mut state = here.state.borrow_mut();
        state.sets.retain(|name, _| !names.contains(name));
        state.forgot.extend(names.iter().map(|name| (*name).to_owned()));
    })
    .is_some()
}

/// The program has these in its environment from now on. False in a test without a world.
pub fn gives(all: &[(&'static str, &str)]) -> bool {
    here(|here| here.state.borrow_mut().sets.extend(all.iter().map(|(name, value)| (*name, (*value).to_owned())))).is_some()
}

/// None in a test without a world, and for a script that the test itself has put into its home folder: then the command is run.
pub fn end_of(command: &str, args: &[&str], input: Option<&str>, limit: Duration) -> Option<Result<End, Why>> {
    let (mut command, mut args, mut sets) = (command, args, &args[..0]);
    if let Some(at) = args.iter().position(|arg| !arg.contains('=')).filter(|at| command == "env" && args[*at] == "git") {
        (command, sets, args) = ("git", &args[..at], &args[at + 1..]);
    }
    // That one finds it in the real git itself, where there is one.
    let by_itself = |here: &Here| {
        let state = here.state.borrow();
        state.files.git.is_some() && state.stands.is_empty()
    };
    if command.ends_with("skills/heel-watch/waiting.sh") && here(by_itself)? {
        assert!(args == ["--facts"] && Path::new(command).is_file(), "{command} {args:?}");
        here(|here| here.state.borrow_mut().files.add_line("calls", &format!("{command} {}", args.join(" "))));
        let Ok(all) = crate::waiting::facts() else { return Some(Ok(End { status: Some(1), ..End::default() })) };
        let lines: String = all.iter().map(|wait| crate::waiting::view::fact(wait) + "\n").collect();
        return Some(Ok(End { status: Some(0), out: lines.into_bytes(), ..End::default() }));
    }
    here(|here| {
        let script = if command == "bash" { args.first().copied().unwrap_or_default() } else { command };
        if Path::new(script).starts_with(&here.folder) {
            return None;
        }
        let mut state = here.state.borrow_mut();
        // When a process started is asked of the real ones, as on Linux, where that is in a file.
        if let ("env", ["TZ=UTC", "LC_ALL=C", "ps", "-o", "lstart=", ..]) = (command, args) {
            return state.files.has("no-ps").then_some(Err(Why::NotThere));
        }
        assert!(state.breaks != command, "it breaks off here");
        // What goes on for ever would hold up the test for ever.
        state.asked += 1;
        assert!(state.asked < 10_000, "it goes on for ever");
        if matches!(command, "git" | "gh" | "herdr" | "lsof") && state.fails(&format!("{command} {}", args.join(" "))) {
            return Some(Ok(End { status: Some(if command == "git" { 128 } else { 1 }), ..End::default() }));
        }
        // These keep their own calls.
        if !matches!(command, "herdr" | "gh" | "claude") {
            state.files.add_line("calls", &format!("{command} {}", args.join(" ")));
        }
        if command == "git" && state.files.git.is_some() {
            return Some(Ok(state.real_git(sets, args, input)));
        }
        let said = match (command, args) {
            // `git-hangs`: it gives no answer to whether a folder is in a repository. `git-refuses`: it says that.
            ("git", [.., "--git-common-dir"]) if state.files.has("git-hangs") => {
                state.now += limit.as_secs_f64();
                return Some(Err(Why::TooLong(limit)));
            }
            ("git", _) => {
                let fails = || {
                    let is_none = args.contains(&"--git-common-dir");
                    let words = "fatal: not a git repository (or any of the parent directories): .git";
                    if is_none {
                        Said::fails(128, words)
                    } else {
                        Said::fails(1, "")
                    }
                };
                let refuses = state.files.text("git-refuses").filter(|_| args.contains(&"--git-common-dir"));
                let said = refuses.map(|words| Said::fails(128, &words)).or_else(|| state.sets_in_git(args));
                let said = said.or_else(|| state.heels_clone(args));
                let said = said.unwrap_or_else(|| state.git(args).map_or_else(fails, |out| Said::text(&out)));
                let answer = (said.status == 0).then(|| said.out.clone());
                state.git.push((args.iter().map(|arg| (*arg).to_owned()).collect(), answer));
                Some(said)
            }
            ("gh", _) => github::run(&mut state.files, args),
            ("claude", _) => claude::run(&mut state.files, args),
            ("herdr", ["agent", "list"]) if state.files.has("herdr-down") => Some(Said::fails(1, NOT_RUNNING)),
            ("herdr", ["session", "list", ..]) if state.files.has("herdr-down") => {
                Some(Said::text("{\"sessions\": [{\"name\": \"default\", \"running\": false}]}\n"))
            }
            ("herdr", _) if state.files.has("herdr-down") && args != ["server"] => Some(Said::fails(1, "")),
            // `herdr-slow`: it's there, but the socket gives no answer, nor the first command that begins with that.
            ("herdr", _) if state.files.text("herdr-slow").is_some_and(|slow| args.join(" ").starts_with(&slow)) => {
                state.files.remove("herdr-slow");
                state.now += limit.as_secs_f64();
                return Some(Err(Why::TooLong(limit)));
            }
            // `herdr-hangs`: it's there, but gives no answer from that call on.
            ("herdr", _) if state.files.text("herdr-hangs").is_some_and(|from| args.join(" ").starts_with(&from)) => {
                state.files.put("herdr-hangs", "");
                state.files.add_line("calls", &format!("herdr {}", args.join(" ")));
                state.now += limit.as_secs_f64();
                return Some(Err(Why::TooLong(limit)));
            }
            ("herdr", ["agent", "get", _]) if state.misses() => Some(Said::fails(1, "")),
            ("herdr", ["agent", "wait", _, .., "--timeout", limit]) => {
                let mut said = herdr::run(&mut state.files, args);
                // `cant-wait`: herdr says so at once. Else that much time goes by, and then it looks once more.
                if said.as_ref().is_some_and(|said| said.status != 0) && !state.files.has("cant-wait") {
                    state.goes_on(limit.parse::<f64>().unwrap() / 1000.0);
                    let calls = state.files.text("calls").unwrap_or_default();
                    said = herdr::run(&mut state.files, args);
                    state.files.put("calls", &calls);
                }
                said
            }
            ("herdr", ["worktree", "create" | "open", ..]) if state.files.git.is_none() => state.worktree(args),
            ("herdr", _) => {
                let said = herdr::run(&mut state.files, args);
                if let (["agent", "prompt", name, text], true) = (args, state.files.has("leads-run")) {
                    if said.as_ref().is_some_and(|said| said.status == 0) {
                        herdr::records(&state.files, &here.folder, name, text, &state.stamp());
                    }
                }
                state.is_called();
                said
            }
            // herdr with another environment: with that file as its config, which is kept in `checked`, or another session of it.
            ("env", [set, "herdr", rest @ ..]) if set.starts_with("HERDR_CONFIG_PATH=") => {
                let config = fs::read(&set["HERDR_CONFIG_PATH=".len()..]).unwrap();
                state.files.put("checked", &String::from_utf8_lossy(&config));
                herdr::run(&mut state.files, rest)
            }
            ("env", ["-u", "HERDR_SOCKET_PATH", "-u", "HERDR_SESSION", "herdr", rest @ ..]) => herdr::run(&mut state.files, rest),
            ("diff", [old, new]) => {
                let (old, new) = (fs::read_to_string(old).unwrap(), fs::read_to_string(new).unwrap());
                let only = |sign: &str, all: &str, other: &str| -> String {
                    all.lines()
                        .filter(|line| !other.lines().any(|one| one == *line))
                        .map(|line| format!("{sign} {line}\n"))
                        .collect()
                };
                Some(Said { out: only("<", &old, &new) + &only(">", &new, &old), words: String::new(), status: 1 })
            }
            // `latest`: the tag of Heel's latest release. GitHub goes on to that, or to the list if there is none.
            ("curl", _) if state.files.has("offline") => Some(Said::fails(6, "")),
            ("curl", [.., address]) if address.ends_with("/releases/latest") => {
                let list = address.strip_suffix("/latest").unwrap_or_default();
                Some(Said::text(&state.files.text("latest").map_or(list.to_owned(), |tag| format!("{list}/tag/{tag}"))))
            }
            ("uname", [what]) => Some(Said::text(if *what == "-s" { "Darwin\n" } else { "arm64\n" })),
            // `commands`: with what each process on this computer was started. Without it, that can't be told.
            ("ps", ["-axww", "-o", "command="]) => Some(Said::text(&state.files.text("commands").unwrap_or_default())),
            // `open-files`: what processes have open, or as their folder, a line for each. `open-later`: the same, from the second look on.
            // `no-lsof`: it isn't there. `lsof-is-blind`: it sees no process.
            ("lsof", _) if state.files.has("no-lsof") => return Some(Err(Why::NotThere)),
            ("lsof", _) if state.files.has("lsof-is-blind") => Some(Said::text("")),
            ("lsof", ["-nP", "-w", "-u", _, "-Fpn"]) => {
                let open = state.files.text("open-files").unwrap_or_default();
                let open: String = open.lines().map(|file| format!("f3\nn{file}\n")).collect();
                if let Some(later) = state.files.text("open-later") {
                    state.files.put("open-files", &later);
                }
                Some(Said::text(&format!("p{}\nfcwd\nn/\n{open}", std::process::id())))
            }
            // Every pane has the shell 100 here. What it has started is in `children`, a line for each. `children-change`: there is another
            // one at each look.
            ("ps", ["-axo", "pid=,ppid="]) if state.files.has("no-ps") => return Some(Err(Why::NotThere)),
            ("ps", ["-axo", "pid=,ppid="]) => {
                let mut all: Vec<String> =
                    state.files.text("children").iter().flat_map(|all| all.lines()).map(str::to_owned).collect();
                if state.files.has("children-change") {
                    let looks =
                        state.files.text("calls").unwrap_or_default().lines().filter(|line| line.starts_with("ps ")).count();
                    all.push((7000 + looks).to_string());
                }
                Some(Said::text(&(" 100 1\n".to_owned() + &all.iter().map(|one| format!("{one} 100\n")).collect::<String>())))
            }
            ("ps", ["x", "-ww", "-o", "pid=,ppid=,args="]) => {
                let all = state.processes.iter().map(|(pid, parent, args)| format!("{pid} {parent} {args}\n"));
                Some(Said::text(&all.collect::<String>()))
            }
            // `no-ps`: it's not on the PATH.
            ("ps", _) if state.files.has("no-ps") => return Some(Err(Why::NotThere)),
            // `new-shell`: the number of one that has only just started. What is in front in a pane, 200, came later, but with
            // `comes-with-shell`.
            ("ps", ["-o", "etime=", "-p", process]) => {
                let is_new = state.files.text("new-shell").is_some_and(|new| new.trim_end() == *process);
                let came_later = *process == "200" && !state.files.has("comes-with-shell");
                Some(Said::text(match (is_new, came_later) {
                    (true, _) => "   00:59\n",
                    (_, true) => "2-00:00:00\n",
                    _ => "2-00:01:00\n",
                }))
            }
            ("ps", ["-ww", "-o", "args=", "-p", which]) => {
                let is_it = |pid: u32| which.split(',').any(|one| one == pid.to_string());
                let its = state.processes.iter().filter(|(pid, ..)| is_it(*pid));
                Some(Said::text(&its.map(|(.., args)| format!("{args}\n")).collect::<String>()))
            }
            ("ps", ["-p", process, "-o", "args="]) => {
                let its = state.processes.iter().find(|(pid, ..)| pid.to_string() == *process);
                Some(its.map_or_else(|| Said::fails(1, ""), |(.., args)| Said::text(&format!("{args}\n"))))
            }
            (script, ["--facts"]) if script.ends_with("skills/heel-watch/waiting.sh") => Some(Said::text(&state.waiting())),
            // Which queued topics could start after a change of the settings.
            ("bash", [script, "--next"]) if script.ends_with("skills/heel-kickoff/queue.sh") => Some(Said::nothing()),
            // `clone-program`: what the program of the version that Heel's clone is at is called.
            ("bash", ["-c", _, names]) if names.ends_with("clone/dashboard/binary.sh") => {
                let its = state.files.text("clone-program").unwrap_or("heel-panes-0123456789ab\n".to_owned());
                Some(Said::text(&names.replace("binary.sh", &format!("bin/{its}"))))
            }
            (script, []) if script.ends_with("skills/heel-review/hook.sh") => Some(Said::text(&state.review_hook)),
            _ => None,
        };
        let said = said.unwrap_or_else(|| panic!("not known here: {command} {args:?}"));
        // `herdr-late`: it does what begins with that, and gives its answer only after 33 seconds.
        if command == "herdr" && state.files.text("herdr-late").is_some_and(|late| args.join(" ").starts_with(&late)) {
            let late = Duration::from_secs(33);
            state.now += late.min(limit).as_secs_f64();
            if limit < late {
                return Some(Err(Why::TooLong(limit)));
            }
        }
        Some(Ok(End { status: Some(said.status), out: said.out.into_bytes(), words: said.words }))
    })?
}

/// The program waits that long. False in a test without a world: then it really does.
pub fn waits(moment: Duration) -> bool {
    here(|here| {
        here.state.borrow_mut().goes_on(moment.as_secs_f64());
    })
    .is_some()
}

/// The status that a command ends with which has the terminal: claude, whose questions get what is in `answers`, gh, and `heel`.
pub fn in_terminal(folder: Option<&str>, command: &str, args: &[&str]) -> Option<i32> {
    here(|here| {
        let mut state = here.state.borrow_mut();
        let answer = state.files.text("answers");
        let said = match (command, args, folder) {
            ("claude", ["auth", "login"], None) if answer.is_none() => Some(Said::fails(1, "")),
            ("claude", ["auth", "login"], None) => claude::run(&mut state.files, args),
            // `init-ends`: with that status.
            (heel, ["init", ..], None) if heel.ends_with("bin/heel") => {
                state.files.add_line("calls", &format!("heel {}", args.join(" ")));
                Some(Said::fails(state.files.text("init-ends").and_then(|status| status.trim().parse().ok()).unwrap_or(0), ""))
            }
            // The table of the settings. `table-ends`: with that status. `table-sets`: the settings of the project, as somebody leaves
            // them there.
            (heel, ["settings", "--start"], Some(folder)) if heel.ends_with("bin/heel") => {
                state.files.add_line("calls", &format!("heel settings --start in {folder}"));
                if let Some(lines) = state.files.text("table-sets") {
                    fs::create_dir_all(here.folder.join("heel/projects")).unwrap();
                    fs::write(here.folder.join("heel/projects/app.md"), lines).unwrap();
                }
                Some(Said::fails(state.files.text("table-ends").and_then(|status| status.trim().parse().ok()).unwrap_or(0), ""))
            }
            ("gh", ["auth", "login", ..], None) => github::run(&mut state.files, args),
            ("claude", ["/exit"], Some(folder)) => Some(claude::meets(&mut state.files, folder, &here.folder, answer.as_deref())),
            _ => None,
        };
        said.unwrap_or_else(|| panic!("not known here, in the terminal: {command} {args:?}")).status
    })
}

/// Whether there is a terminal, which `terminal` says. None without a world.
pub fn is_in_terminal() -> Option<bool> {
    here(|here| here.state.borrow().files.has("terminal"))
}

/// What the user types to a question: the next line of `types`, and None once there is none.
pub fn types(question: &str) -> Option<Option<String>> {
    here(|here| {
        let files = &mut here.state.borrow_mut().files;
        files.add_line("asked", question);
        let all = files.text("types")?;
        let (first, rest) = all.split_once('\n')?;
        files.put("types", rest);
        Some(format!("{first}\n"))
    })
}

/// herdr's socket. Never None: no test may reach the real one.
pub fn herdr_answers(request: &str) -> Option<io::Result<String>> {
    let answer = here(|here| {
        let mut state = here.state.borrow_mut();
        let request: Value = serde_json::from_str(request).unwrap();
        assert!(state.breaks != "herdr" && request["method"] != state.breaks, "it breaks off here");
        let there = state.sets.contains_key("HERDR_SOCKET_PATH");
        if !there || state.files.has("herdr-down") || state.files.has("herdr-slow") {
            return None; // and nobody heard it
        }
        let says = state.files.text("socket-says");
        let mut answer =
            || herdr::answer(&mut state.files, &request).unwrap_or_else(|| panic!("not known here: {request}")).to_string();
        Some(says.unwrap_or_else(&mut answer))
    });
    Some(answer.flatten().ok_or_else(|| io::ErrorKind::NotFound.into()))
}

/// A test may have a command run only in its own home folder.
pub fn is_in(folder: &str) {
    assert!(here(|here| Path::new(folder).starts_with(&here.folder)) == Some(true), "not in its home folder: {folder}");
}

/// Whether a look may break off here: only in a test that wants it. Everywhere else, the test is to fail by it.
pub fn may_break() -> bool {
    here(|here| !here.state.borrow().breaks.is_empty()).unwrap_or(false)
}

/// Takes what a thread would do, to do it when its time comes.
pub fn again<W: FnMut() -> (u64, u64) + Send + 'static>(shown: &Arc<Shown>, work: W) -> Option<W> {
    here(|here| {
        let project = here.state.borrow().here.clone();
        here.jobs.borrow_mut().push(Job { here: project, shown: Arc::clone(shown), last: None, work: Box::new(work) });
    });
    None
}

/// What the program says on the side, where errors go. False in a test without a world: then it's really said.
pub fn hears_on_the_side(text: &str) -> bool {
    here(|here| here.state.borrow_mut().warned.push(text.to_owned())).is_some()
}

impl State {
    /// The folder that the program is in.
    fn at(&self) -> String {
        self.folder.clone().unwrap_or_else(|| if self.on.is_empty() { self.main() } else { self.tree(&self.on) })
    }

    /// The real git, at the world's time.
    fn real_git(&self, sets: &[&str], args: &[&str], input: Option<&str>) -> End {
        let mut git = self.files.git();
        for who in ["AUTHOR", "COMMITTER"] {
            git.env(format!("GIT_{who}_DATE"), format!("{:.0} +0000", self.now));
        }
        git.envs(sets.iter().filter_map(|set| set.split_once('=')));
        git.args(args).current_dir(self.at()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut git = git.spawn().unwrap();
        // One that reads nothing can have ended by now.
        drop(git.stdin.take().map(|mut stdin| stdin.write_all(input.unwrap_or_default().as_bytes())));
        let end = git.wait_with_output().unwrap();
        End { status: end.status.code(), out: end.stdout, words: String::from_utf8_lossy(&end.stderr).into_owned() }
    }

    fn fails(&mut self, call: &str) -> bool {
        self.fails.as_mut().is_some_and(|fails| fails(call))
    }

    /// So many seconds go by.
    fn goes_on(&mut self, seconds: f64) {
        self.now += seconds;
        if let Some(mut happens) = self.meanwhile.take() {
            happens(&mut self.files);
            self.meanwhile = Some(happens);
        }
    }

    /// herdr has done what it was told.
    fn is_called(&mut self) {
        if let Some(mut happens) = self.after_each_call.take() {
            happens(&mut self.files);
            self.after_each_call = Some(happens);
        }
    }

    /// `herdr-misses`: after so many questions about an agent, one gets no answer. Or none does, if it isn't a number.
    fn misses(&mut self) -> bool {
        let Some(after) = self.files.text("herdr-misses") else { return false };
        match after.parse::<u32>() {
            Ok(0) => self.files.remove("herdr-misses"),
            Ok(after) => self.files.put("herdr-misses", &(after - 1).to_string()),
            Err(_) => return true,
        }
        after == "0"
    }

    fn repo(&self) -> &Repo {
        &self.repos[&self.here]
    }

    fn git(&self, args: &[&str]) -> Option<String> {
        let args = self.without_place(args);
        let repo = self.repo();
        let each = |line: &dyn Fn(&Branch) -> String| repo.branches.iter().map(line).collect::<String>();
        // git lists no branch that has no commit yet.
        let made =
            |line: &dyn Fn(&Branch) -> String| each(&|branch| if branch.head.is_empty() { String::new() } else { line(branch) });
        let tree = |branch: &Branch| self.tree(&branch.name);
        let main = format!("{}/code/{}", self.root, self.here);
        let on = |path: &str| repo.branches.iter().find(|branch| tree(branch) == path || self.new_tree(&branch.name) == path);
        let on_remote = |name: &str| repo.branches.iter().find(|one| one.name == name && one.pushed).map(|one| one.head.clone());
        Some(match args {
            ["rev-parse", ..] if self.folder.as_ref().is_some_and(|folder| !self.is_in_a_repo(folder)) => return None,
            ["rev-parse", "--show-toplevel"] if self.on.is_empty() => main + "\n",
            ["rev-parse", "--show-toplevel"] => self.tree(&self.on) + "\n",
            ["-C", path, "rev-parse", "--show-toplevel"] => tree(on(path)?) + "\n",
            ["rev-parse", "--path-format=absolute", "--git-common-dir"] => main + "/.git\n",
            // `no-remote`: the repository was made here, not cloned, and so it doesn't know at which branch new ones begin.
            ["-C", path, "symbolic-ref", "--quiet", "HEAD"] => {
                format!("refs/heads/{}\n", on(path).map_or("main", |branch| branch.name.as_str()))
            }
            ["-C", path, "symbolic-ref", "--quiet", "--short", name] => match *name {
                "HEAD" => on(path).map_or("main", |branch| branch.name.as_str()).to_owned() + "\n",
                _ => (!self.files.has("no-remote")).then(|| "origin/main\n".to_owned())?,
            },
            ["-C", _, "show-ref", "--verify", "--quiet", "refs/heads/main"] => (!self.files.has("no-main")).then(String::new)?,
            ["-C", _, "show-ref", ..] => return self.git(&args[2..]),
            ["-C", path, "rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"] => {
                on(path)?;
                format!("{main}/.git/worktrees/{}\n{main}/.git\n", path.rsplit('/').next()?)
            }
            ["-C", path, "rev-parse", "--absolute-git-dir"] => {
                on(path)?;
                format!("{main}/.git/worktrees/{}\n", path.rsplit('/').next()?)
            }
            ["-C", path, "branch", "--show-current"] if *path == main => "main\n".to_owned(),
            ["-C", path, "branch", "--show-current"] => on(path)?.name.clone() + "\n",
            ["branch", "--show-current"] => if self.on.is_empty() { "main" } else { &self.on }.to_owned() + "\n",
            ["-C", _, "remote"] => "origin\n".to_owned(),
            ["-C", _, "rev-list", "--count", both] => {
                let (from, to) = both.split_once("..")?;
                let nth = |commit: &str| commit.rsplit_once('@').and_then(|(_, n)| n.parse::<i64>().ok()).unwrap_or_default();
                // What two branches have in common is main.
                format!("{}\n", nth(to) - if is_before(from, to) { nth(from) } else { 0 })
            }
            ["-C", path, "reflog", "show", "--format=%gs", "HEAD", "--"] => {
                on(path).map(|branch| branch.log.join("\n")).unwrap_or_default()
            }
            ["config", "--get-regexp", r"^branch\..*\.coord[a-z]+$"] => each(&|branch| {
                let mark =
                    |(name, value): (&String, &String)| format!("branch.{}.{} {value}\n", branch.name, name.to_lowercase());
                branch.marks.iter().map(mark).collect()
            }),
            // `offline`: it can't reach its remote.
            ["fetch", "--quiet" | "-q", "origin", ..] => (!self.files.has("offline")).then(String::new)?,
            ["remote", "get-url", "origin"] | ["-C", _, "remote", "get-url", "origin"] => {
                (!repo.remote.is_empty()).then(|| format!("{}\n", repo.remote))?
            }
            ["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"] => "origin/main\n".to_owned(),
            ["config", "--local", "--get", "coord.queue"] => format!("{}\n", repo.queue.as_ref()?),
            ["ls-remote", ..] if self.files.has("remote-down") => return None,
            ["ls-remote", "origin", name] | ["ls-remote", "--heads", "origin", name] => {
                let of = |name: &str| if name == "main" { Some(MAIN.to_owned()) } else { on_remote(name) };
                of(name.strip_prefix("refs/heads/")?).map_or_else(String::new, |commit| format!("{commit}\t{name}\n"))
            }
            ["config", "--get-regexp", r"^remote\..*\.url$"] => format!("remote.origin.url {}\n", repo.remote),
            ["for-each-ref", "refs/remotes/origin", "--format=%(refname:lstrip=3) %(objectname)"] => {
                let pushed =
                    each(&|branch| if branch.pushed { format!("{} {}\n", branch.name, branch.head) } else { String::new() });
                format!("HEAD {MAIN}\nmain {MAIN}\n{pushed}")
            }
            ["for-each-ref", "--format=%(refname) %(symref)", "refs/remotes/origin", "refs/heads"] => {
                let pushed =
                    each(&|branch| if branch.pushed { format!("refs/remotes/origin/{} \n", branch.name) } else { String::new() });
                let here = made(&|branch| format!("refs/heads/{} \n", branch.name));
                format!("refs/remotes/origin/HEAD refs/remotes/origin/main\nrefs/remotes/origin/main \n{pushed}refs/heads/main \n{here}")
            }
            ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"] => {
                made(&|branch| format!("{}\n", branch.name)) + "main\n"
            }
            ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads", ..] => {
                each(&|branch| if branch.head == MAIN { format!("{}\n", branch.name) } else { String::new() }) + "main\n"
            }
            // `no-commit`: the repository is as `git init` leaves it.
            ["-C", _, "rev-parse", "--verify", "--quiet", "HEAD^{commit}"] => {
                (!self.files.has("no-commit")).then(|| MAIN.to_owned())?
            }
            ["rev-parse", "--verify", "--quiet", name] => {
                let of = |place: &str| {
                    name.strip_prefix(place).and_then(|name| repo.branches.iter().find(|branch| branch.name == name))
                };
                let commit = match (name.strip_suffix("^{commit}"), of("refs/heads/"), of("refs/remotes/origin/")) {
                    (Some(commit), ..) => {
                        (commit == MAIN || repo.branches.iter().any(|branch| is_before(commit, &branch.head))).then_some(commit)
                    }
                    (_, Some(branch), _) => Some(branch.head.as_str()).filter(|head| !head.is_empty()),
                    (.., Some(branch)) => branch.pushed.then_some(branch.head.as_str()),
                    _ => matches!(*name, "refs/heads/main" | "refs/remotes/origin/main").then_some(MAIN),
                };
                format!("{}\n", commit?)
            }
            ["merge-base", "--is-ancestor", earlier, later] => is_before(earlier, later).then(String::new)?,
            ["config", "--get", name] => {
                let (branch, mark) = name.strip_prefix("branch.")?.rsplit_once('.')?;
                let its = repo.branches.iter().find(|one| one.name == branch)?;
                let value = its.marks.iter().find(|(name, _)| name.eq_ignore_ascii_case(mark))?.1;
                format!("{value}\n")
            }
            ["check-ref-format", "--branch", name] => {
                let is_name =
                    !name.starts_with('-') && !name.is_empty() && !name.contains([' ', '~', ':']) && !name.contains("..");
                is_name.then(|| format!("{name}\n"))?
            }
            // What is in a branch is made up in `diff`, `commits` and `uncommitted`.
            ["diff", ..] => self.files.text("diff").unwrap_or_default().to_owned(),
            ["log", "--oneline", "--no-decorate", _] | ["-C", _, "log", "--oneline", _, "--not", _, "--"] => {
                self.files.text("commits").unwrap_or_default().to_owned()
            }
            ["-C", path, "status", "--porcelain"] => {
                on(path).map(|_| self.files.text("uncommitted").unwrap_or_default().to_owned())?
            }
            ["show-ref", "--verify", "--quiet", name] => {
                let is = |branch: &&Branch| name.strip_prefix("refs/heads/") == Some(&branch.name) && !branch.head.is_empty();
                repo.branches.iter().find(is).map(|_| String::new())?
            }
            ["-C", path, "rev-parse", "HEAD", "--symbolic-full-name", "HEAD"] => {
                let branch = on(path).filter(|branch| !branch.head.is_empty())?;
                let name = if branch.detached { "HEAD".to_owned() } else { format!("refs/heads/{}", branch.name) };
                format!("{}\n{name}\n", branch.head)
            }
            ["worktree", "list", ..] if self.files.has("no-trees") => return None,
            ["worktree", "list", "--porcelain"] => {
                let one =
                    |path: &str, head: &str, name: &str| format!("worktree {path}\nHEAD {head}\nbranch refs/heads/{name}\n\n");
                let none = "0".repeat(40);
                let head = |branch: &Branch| if branch.head.is_empty() { none.clone() } else { branch.head.clone() };
                one(&main, MAIN, "main") + &each(&|branch| one(&tree(branch), &head(branch), &branch.name))
            }
            ["grep", "-h", "-I", "", "refs/remotes/origin/main", "--", ..] => repo.workflow.clone(),
            ["show", "-s", "--format=%ct", commit] => self.made.get(*commit)?.to_string(),
            // A worktree where herdr makes them, if the test has made that folder. It's another repository's if a file .git there says so.
            ["-C", path, "rev-parse", "--path-format=absolute", "--git-common-dir"] => {
                let its = fs::read_to_string(Path::new(path).join(".git")).unwrap_or(main + "/.git\n");
                (Path::new(path).is_dir() && self.is_in_a_repo(path)).then_some(its)?
            }
            ["reflog", "show", "--format=%gs", name, "--"] => {
                let its = repo.branches.iter().find(|branch| name.strip_prefix("refs/heads/") == Some(&branch.name))?;
                its.log.iter().map(|line| format!("{line}\n")).collect()
            }
            // Nothing is merged here, nor made on a branch: that's for the real git.
            ["log", ..] | ["reflog", ..] => String::new(),
            _ => panic!("not known here: git {args:?}"),
        })
    }

    /// What git says of Heel's own clone, once a test has made the folder `clone`. It's on the branch in `clone-on`, with the tags in
    /// `clone-tags`, the changes in `clone-changes` and so many commits of its own as in `clone-ahead`. Without `clone-on` it's on none, and
    /// with `clone-is-copy` it's no clone. With `clone-on-nothing`, no branch has its commits. It gets each release, but not with
    /// `offline`.
    fn heels_clone(&mut self, args: &[&str]) -> Option<Said> {
        let clone = format!("{}/clone", self.root);
        let args = args.strip_prefix(&["--no-optional-locks"]).unwrap_or(args);
        let args = args.strip_prefix(&["-C", clone.as_str()])?;
        let says = |name: &str| Some(Said::text(&self.files.text(name).unwrap_or_default()));
        match args {
            _ if self.files.has("clone-is-copy") => Some(Said::fails(128, "fatal: not a git repository")),
            ["rev-parse", "--show-toplevel"] => Some(Said::text(&(clone + "\n"))),
            ["rev-parse", "--short", "HEAD"] => Some(Said::text("abc1234\n")),
            ["symbolic-ref", ..] if !self.files.has("clone-on") => Some(Said::fails(1, "")),
            ["symbolic-ref", ..] => Some(Said::text(&format!("refs/heads/{}", self.files.text("clone-on")?))),
            ["tag", ..] => says("clone-tags"),
            ["describe", ..] => Some(Said::fails(128, "fatal: No names found")),
            ["status", "--porcelain", "--untracked-files=no"] => says("clone-changes"),
            ["for-each-ref", "--count=1", "--contains", "HEAD"] => {
                Some(Said::text(if self.files.has("clone-on-nothing") { "" } else { "abc1234 commit refs/heads/main\n" }))
            }
            ["rev-list", "--count", "origin/main..HEAD"] => {
                Some(Said::text(&self.files.text("clone-ahead").unwrap_or("0\n".to_owned())))
            }
            ["fetch", ..] if self.files.has("offline") => Some(Said::fails(128, "fatal: unable to access GitHub")),
            ["fetch", ..] => Some(Said::nothing()),
            ["-c", "advice.detachedHead=false", "checkout", "--quiet", "--no-overwrite-ignore", "--detach", tag] => {
                self.files.remove("clone-on");
                self.files.put("clone-tags", &format!("{}\n", tag.strip_prefix("refs/tags/")?));
                Some(Said::nothing())
            }
            _ => None,
        }
    }

    /// The settings are the same ones from each worktree and from the git folder.
    fn without_place<'a, 'b>(&self, args: &'a [&'b str]) -> &'a [&'b str] {
        let main = format!("{}/code/{}", self.root, self.here);
        match args {
            ["-C", path, rest @ ..] if *path == "." || path.strip_suffix("/.git") == Some(&main) => rest,
            ["-C", path, "config" | "-c" | "merge-base" | "worktree", ..] if path.starts_with(&self.root) => &args[2..],
            _ => args,
        }
    }

    /// What a script has git keep in its settings. None if that is something else. `config-locked`: git can't write them.
    fn sets_in_git(&mut self, args: &[&str]) -> Option<Said> {
        let args = match self.without_place(args) {
            ["-c", "core.configLockTimeout=0", rest @ ..] => rest,
            args => args,
        };
        let (name, value) = match args {
            ["config", "--local", "--replace-all", "coord.queue", id] => ("coord.queue", Some(*id)),
            ["config", "--replace-all", name, value] => (*name, Some(*value)),
            ["config", "--unset-all", name] => (*name, None),
            _ => return None,
        };
        if self.files.has("config-locked") {
            return Some(Said::fails(255, "error: could not lock config file"));
        }
        let project = self.here.clone();
        let repo = self.repos.get_mut(&project)?;
        if name == "coord.queue" {
            repo.queue = value.map(str::to_owned);
            return Some(Said::nothing());
        }
        let (branch, mark) = name.strip_prefix("branch.")?.rsplit_once('.')?;
        let its = &mut repo.branches.iter_mut().find(|one| one.name == branch).unwrap().marks;
        let had = its.len();
        its.retain(|name, _| !name.eq_ignore_ascii_case(mark));
        match value {
            Some(value) => drop(its.insert(mark.to_owned(), value.to_owned())),
            None if its.len() == had => return Some(Said::fails(5, "")),
            None => {}
        }
        Some(Said::nothing())
    }

    /// Opens a workspace for a worktree of the project, as herdr does, with a new branch or for the one that is there.
    fn worktree(&mut self, args: &[&str]) -> Option<Said> {
        self.files.add_line("calls", &format!("herdr {}", args.join(" ")));
        let named = |name: &str| args.windows(2).find(|words| words[0] == name).map_or("", |words| words[1]);
        let branch = named("--branch");
        let opens = self.tree(branch);
        let path = if args[1] == "open" && Path::new(&opens).is_dir() { opens } else { self.new_tree(branch) };
        let is_there = self.repo().branches.iter().any(|one| one.name == branch);
        // `no-worktree`: herdr doesn't open it, and says why.
        if let Some(why) = self.files.text("no-worktree").filter(|_| args[1] == "open") {
            return Some(Said::fails(1, &why));
        }
        if args[1] == "create" {
            // One of a lead begins at what is at GitHub, and in a folder that its script picks. A coordinator's begins at what is here.
            let base = named("--base");
            let (base, is_remote) = base.strip_prefix("origin/").map_or((base, false), |base| (base, true));
            assert_eq!(named("--path"), if is_remote { path.as_str() } else { "" });
            let is_base = |one: &&Branch| one.name == base && (one.pushed || !is_remote);
            let of = self.repo().branches.iter().find(is_base).map(|one| one.head.clone());
            let Some(head) = of.or((base == "main").then(|| MAIN.to_owned())).filter(|_| !is_there) else {
                return Some(Said::fails(1, "git refuses it"));
            };
            let project = self.here.clone();
            let new = Branch { name: branch.to_owned(), head, ..Branch::default() };
            self.repos.get_mut(&project)?.branches.push(new);
            fs::create_dir_all(&path).unwrap();
        } else if !is_there || !Path::new(&path).is_dir() {
            return Some(Said::fails(1, ""));
        } else {
            self.files.put("lists-new", "");
        }
        let common = format!("{}/code/{}/.git", self.root, self.here);
        Some(herdr::created(&mut self.files, &path, named("--label"), &|_, _| Some(common.clone())))
    }

    /// Where herdr makes the worktree of a branch when a lead is started.
    fn new_tree(&self, branch: &str) -> String {
        format!("{}/.herdr/worktrees/{}/{}", self.root, self.here, branch.replace('/', "-"))
    }

    /// The time, as an agent writes it down.
    fn stamp(&self) -> String {
        let since = (self.now - BEGIN) as i64;
        assert!((0..86400).contains(&since), "a test within one day only");
        format!("2026-03-10T{:02}:{:02}:{:02}Z", since / 3600, since / 60 % 60, since % 60)
    }

    fn waiting(&self) -> String {
        let line = |branch: &Branch| {
            let other = branch.marks.get("coordWaits")?;
            let (now, how) = self.stands.get(other).cloned().unwrap_or((other.clone(), "open".to_owned()));
            (!how.is_empty()).then(|| format!("{}\t{now}\t{how}\n", branch.name))
        };
        self.repo().branches.iter().filter_map(line).collect()
    }

    /// Where a branch of the project has its worktree.
    fn is_in_a_repo(&self, folder: &str) -> bool {
        ["code", "worktrees", ".herdr/worktrees"]
            .iter()
            .any(|place| Path::new(folder).starts_with(format!("{}/{place}", self.root)))
    }

    /// The main checkout of the project that the pane runs in.
    fn main(&self) -> String {
        format!("{}/code/{}", self.root, self.here)
    }

    fn tree(&self, branch: &str) -> String {
        format!("{}/worktrees/{}/{}", self.root, self.here, branch.replace('/', "-"))
    }
}

/// Whether the commit `later` has the other one in it, or is the same: see `World::commit`.
fn is_before(earlier: &str, later: &str) -> bool {
    let number = |commit: &str| commit.rsplit_once('@').and_then(|(branch, n)| Some((branch.to_owned(), n.parse::<i64>().ok()?)));
    let is_older = number(earlier).zip(number(later)).is_some_and(|(older, newer)| older.0 == newer.0 && older.1 < newer.1);
    !later.is_empty() && (earlier == later || is_older || earlier == MAIN && number(later).is_some())
}

// --- What a test does ---

pub struct World {
    here: Here,
    /// Whether anybody sees its panes.
    pub shown: Arc<Shown>,
    /// What a pane or the chat showed last, without colors.
    pub out: String,
}

impl Drop for World {
    fn drop(&mut self) {
        HERE.with(|here| here.borrow_mut().take());
        self.here.jobs.borrow_mut().clear();
        drop(fs::remove_dir_all(&self.here.folder));
    }
}

/// A pull request's checks: one that passed, and one that ended so, or "" if it runs.
pub fn checks(end: &str) -> Value {
    json!({"statusCheckRollup": [{"conclusion": "SUCCESS"}, {"conclusion": end}]})
}

/// All the fields of both.
pub fn and(mut one: Value, other: Value) -> Value {
    one.as_object_mut().unwrap().extend(other.as_object().unwrap().clone());
    one
}

impl World {
    /// A project "app" on GitHub, without topics, in a herdr with a socket.
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("heel-world-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let folder = env::temp_dir().canonicalize().unwrap().join(name);
        let data: &'static str = folder.join("heel").to_string_lossy().into_owned().leak();
        fs::create_dir_all(&folder).unwrap();
        let state = State {
            now: BEGIN,
            root: folder.to_string_lossy().into_owned(),
            here: String::new(),
            on: String::new(),
            folder: None,
            missing: vec![],
            repos: HashMap::new(),
            files: Files::default(),
            sets: HashMap::from([("HERDR_SOCKET_PATH", "herdr.sock".to_owned())]),
            forgot: vec![],
            group: 1,
            breaks: "",
            processes: vec![],
            stands: HashMap::new(),
            review_hook: String::new(),
            git: vec![],
            made: HashMap::new(),
            asked: 0,
            meanwhile: None,
            after_each_call: None,
            fails: None,
            warned: vec![],
        };
        let place = Box::leak(Box::new(Place::new(data, true)));
        let here = Here { folder, data, place, state: Rc::new(RefCell::new(state)), jobs: Rc::default() };
        HERE.with(|there| *there.borrow_mut() = Some(here.clone()));
        let world = World { here, shown: Arc::new(Shown::new()), out: String::new() };
        world.goes_to("app");
        world
    }

    /// The same, where the project is a clone of a bare repository, both in its home folder, and the real git is asked. So its branches
    /// and commits are real too, and `branch` knows none of them.
    pub fn with_git() -> Self {
        let w = World::new();
        let environment = real_git::lay_out(&w.here.folder, Some(BEGIN));
        let main = w.main().into();
        w.files().git = Some((main, environment));
        w
    }

    /// What the real git prints for that, in the main checkout or with `-C` in another folder. It has to do it.
    #[track_caller]
    pub fn git(&self, args: &str) -> String {
        let args: Vec<&str> = args.split(' ').collect();
        let (folder, state) = (self.main(), self.state());
        let end = state.real_git(&[], &[&["-C", &folder], &args[..]].concat(), None);
        assert!(end.status == Some(0), "git {args:?}: {}", end.words);
        String::from_utf8(end.out).unwrap().trim_end().to_owned()
    }

    fn has_git(&self) -> bool {
        self.state().files.git.is_some()
    }

    /// The main checkout of the project.
    pub fn main(&self) -> String {
        self.state().main()
    }

    pub fn state(&self) -> RefMut<'_, State> {
        self.here.state.borrow_mut()
    }

    /// What herdr and GitHub go by.
    pub fn files(&self) -> RefMut<'_, Files> {
        RefMut::map(self.state(), |state| &mut state.files)
    }

    /// herdr's or GitHub's list of that name, such as `agents` or `pulls`: see stand_in/.
    pub fn list(&self, name: &str) -> RefMut<'_, Vec<Value>> {
        RefMut::map(self.state(), |state| state.files.in_memory(name))
    }

    /// From now on that is so with one of them, such as `gh-down`.
    pub fn with(&self, name: &str) {
        self.says(name, "");
    }

    /// The same for one that says more, such as which pane is `closed`.
    pub fn says(&self, name: &str, text: &str) {
        self.state().files.put(name, text);
    }

    pub fn without(&self, name: &str) {
        self.state().files.remove(name);
    }

    /// From now on that happens in each moment that the program waits: someone types, or a program starts.
    pub fn meanwhile(&self, happens: impl FnMut(&mut Files) + 'static) {
        self.state().meanwhile = Some(Box::new(happens));
    }

    /// The same after each command of herdr's, for what comes between two looks that the program doesn't wait between.
    pub fn after_each_call(&self, happens: impl FnMut(&mut Files) + 'static) {
        self.state().after_each_call = Some(Box::new(happens));
    }

    /// From now on each command of git, gh, herdr or lsof, given with its words, gives no answer if that says so.
    pub fn fails_when(&self, fails: impl FnMut(&str) -> bool + 'static) {
        self.state().fails = Some(Box::new(fails));
    }

    /// Its home folder.
    pub fn folder(&self) -> &PathBuf {
        &self.here.folder
    }

    /// From now on, what is said of topics and panes is about that project. A new one is made.
    pub fn goes_to(&self, project: &str) {
        let mut state = self.state();
        project.clone_into(&mut state.here);
        let new = || Repo {
            branches: vec![],
            remote: format!("git@github.com:example/{project}.git"),
            workflow: String::new(),
            queue: None,
        };
        state.repos.entry(project.to_owned()).or_insert_with(new);
    }

    /// Where the project is, for git. "": it was made here, and is nowhere else.
    pub fn is_at(&self, remote: &str) {
        let project = self.state().here.clone();
        remote.clone_into(&mut self.state().repos.get_mut(&project).unwrap().remote);
    }

    pub fn common(&self) -> String {
        let state = self.state();
        format!("{}/code/{}/.git", state.root, state.here)
    }

    /// Writes a file in its home folder: a new one each time, so that it's another one also within the same moment.
    pub fn write(&self, name: &str, text: &str) {
        let file = self.here.folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let new = file.with_extension("new");
        fs::write(&new, text).unwrap();
        fs::rename(new, file).unwrap();
    }

    /// Writes a script that can be run. Another process writes it: on Linux a file can't be run while anyone has it open to write,
    /// and what another test starts in that moment would have it from this one.
    pub fn script(&self, name: &str, text: &str) {
        let file = self.here.folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let writes = r#"printf %s "$2" > "$1.new" && chmod 755 "$1.new" && mv "$1.new" "$1""#;
        assert!(Command::new("sh").args(["-c", writes, "sh"]).arg(file).arg(text).status().unwrap().success());
    }

    /// The settings of the project app, all of them: "- Merge: me".
    pub fn settings(&self, lines: &str) {
        self.write("heel/projects/app.md", &format!("# app\n\n{lines}\n"));
    }

    // --- herdr ---

    /// A branch with a worktree and a workspace, and nobody in it.
    pub fn space(&self, space: &str, branch: &str) {
        self.new_branch(branch);
        let common = self.common();
        let mut state = self.state();
        let path = state.tree(branch);
        state.files.push(
            "workspaces",
            json!({"workspace_id": space, "label": branch.replace('/', "-"),
            "worktree": {"is_linked_worktree": true, "repo_key": common, "checkout_path": path}}),
        );
        state.files.push("tabs", json!({"workspace_id": space, "tab_id": format!("{space}:t1"), "number": 1}));
    }

    /// The same with its lead.
    pub fn topic(&self, space: &str, branch: &str, status: &str) {
        self.space(space, branch);
        self.in_tab(space, 1, &branch.replace('/', "-"), status);
    }

    /// An agent in that tab.
    pub fn in_tab(&self, space: &str, number: i64, name: &str, status: &str) {
        let tab = format!("{space}:t{number}");
        if !self.list("tabs").iter().any(|one| one["tab_id"] == tab.as_str()) {
            self.list("tabs").push(json!({"workspace_id": space, "tab_id": tab, "number": number}));
        }
        self.list("agents")
            .push(json!({"workspace_id": space, "tab_id": tab, "pane_id": format!("{space}:p{number}"), "name": name,
            "agent_status": status, "state_change_seq": 1}));
    }

    /// More about the agent in that pane.
    pub fn agent(&self, pane: &str, more: Value) {
        let mut agents = self.list("agents");
        let agent = agents.iter_mut().find(|agent| agent["pane_id"] == pane).unwrap();
        *agent = and(agent.take(), more);
    }

    /// Its lead's pane has the label of review.sh, for a reviewer of that process.
    pub fn labelled(&self, space: &str, process: u32) {
        self.agent(
            &format!("{space}:p1"),
            json!({"tokens": {"working": "working", "review_7-1": format!("{process} check 3f2a1c9")}}),
        );
    }

    /// That process runs, below another one.
    pub fn runs(&self, process: u32, below: u32, command: &str) {
        self.state().processes.push((process, below, command.to_owned()));
    }

    /// An agent runs a command in that pane: its shell, the agent below it, a shell of the agent's, and the command.
    pub fn below(&self, pane: &str, shell: u32, command: &str) {
        self.list("panes").retain(|one| one["pane_id"] != pane);
        self.list("panes").push(json!({"pane_id": pane, "shell": shell}));
        for (process, below, command) in [(shell, 1, "-zsh"), (shell + 1, shell, "claude"), (shell + 2, shell + 1, "zsh -c x")] {
            self.runs(process, below, command);
        }
        self.runs(shell + 3, shell + 2, command);
    }

    /// What is written down about the turns of an agent in the worktree of that branch, as its hook does it.
    pub fn notes(&self, branch: &str, agent: &str, text: &str) {
        let (state, tree) = (self.state(), branch.replace('/', "-"));
        let git = format!("code/{}/.git/worktrees/{tree}", state.here);
        let tree = state.tree(branch);
        drop(state);
        fs::create_dir_all(&tree).unwrap();
        for (name, text) in [("gitdir", tree + "/.git\n"), ("HEAD", String::new())] {
            // A real one is there where a test has made it with git.
            if !self.here.folder.join(&git).join(name).exists() {
                self.write(&format!("{git}/{name}"), &text);
            }
        }
        self.write(&format!("{git}/turns/{agent}.json"), text);
    }

    // --- git and GitHub ---

    /// A branch with a worktree, and no workspace.
    pub fn new_branch(&self, name: &str) {
        if self.has_git() {
            self.git(&format!("worktree add -q -b {name} {} origin/main", self.tree(name)));
            return;
        }
        let mut state = self.state();
        let project = state.here.clone();
        let new = Branch { name: name.to_owned(), head: MAIN.to_owned(), ..Branch::default() };
        state.repos.get_mut(&project).unwrap().branches.push(new);
    }

    pub fn branch<T>(&self, name: &str, change: impl FnOnce(&mut Branch) -> T) -> T {
        let mut state = self.state();
        let project = state.here.clone();
        change(state.repos.get_mut(&project).unwrap().branches.iter_mut().find(|branch| branch.name == name).unwrap())
    }

    pub fn head(&self, branch: &str) -> String {
        if self.has_git() {
            return self.git(&format!("rev-parse refs/heads/{branch}"));
        }
        self.branch(branch, |branch| branch.head.clone())
    }

    /// A new commit on it, not pushed.
    pub fn commit(&self, branch: &str) {
        if self.has_git() {
            self.git(&format!("-C {} commit -q --allow-empty -m work-on-{branch}", self.tree(branch)));
            return;
        }
        self.branch(branch, |branch| {
            let n = branch.head.rsplit('@').next().and_then(|n| n.parse().ok()).unwrap_or(0) + 1;
            (branch.head, branch.pushed) = (format!("{}@{n}", branch.name), false);
        });
    }

    pub fn push(&self, branch: &str) {
        if self.has_git() {
            self.git(&format!("push -q origin {branch}"));
            return;
        }
        self.branch(branch, |branch| branch.pushed = true);
    }

    /// What a script writes down with that branch.
    pub fn mark(&self, branch: &str, name: &str, value: &str) {
        if self.has_git() {
            self.git(&format!("config branch.{branch}.{name} {value}"));
            return;
        }
        self.branch(branch, |branch| branch.marks.insert(name.to_owned(), value.to_owned()));
    }

    /// What is written down with it under that name.
    pub fn marked(&self, branch: &str, name: &str) -> Option<String> {
        if self.has_git() {
            return crate::ask::git::At(&self.main()).mark(branch, name);
        }
        self.branch(branch, |branch| branch.marks.get(name).filter(|value| !value.is_empty()).cloned())
    }

    /// Where it has its worktree.
    pub fn tree(&self, branch: &str) -> String {
        self.state().tree(branch)
    }

    /// It waits from now on until that other one is merged, as topic.sh writes it down.
    pub fn waits(&self, branch: &str, other: &str) {
        let now = self.state().now.to_string();
        self.mark(branch, "coordWaits", other);
        self.mark(branch, "coordWaitsAt", &now);
    }

    /// That is how the branch stands from now on that another one waits for, and what it's called.
    pub fn stands(&self, other: &str, now: &str, how: &str) {
        self.state().stands.insert(other.to_owned(), (now.to_owned(), how.to_owned()));
    }

    /// The project's queued topics, as queue.sh keeps them.
    pub fn queue(&self, all: &Value) {
        let project = self.state().here.clone();
        self.state().repos.get_mut(&project).unwrap().queue = Some("abc".to_owned());
        self.write("heel/state/queue.abc.json", &all.to_string());
    }

    /// Agents have reviewed its last commit.
    pub fn reviewed(&self, branch: &str) {
        self.mark(branch, "coordReviewed", &self.head(branch));
    }

    /// Its last commit passed the coordinator's final check, and its pull request has that commit.
    pub fn passed(&self, branch: &str) {
        let head = self.head(branch);
        self.mark(branch, "coordChecked", &head);
        for pull in self.list("pulls").iter_mut().filter(|pull| pull["headRefName"] == branch) {
            pull["headRefOid"] = json!(head);
        }
    }

    fn pull(&self, state: &str, branch: &str, number: i64, more: Value) {
        let url = format!("https://github.com/example/app/pull/{number}");
        let pull = json!({"state": state, "headRefName": branch, "number": number, "title": branch, "url": url});
        self.list("pulls").push(and(pull, more));
    }

    pub fn open(&self, branch: &str, number: i64, more: Value) {
        self.pull("open", branch, number, more);
    }

    pub fn merged(&self, branch: &str, number: i64, more: Value) {
        self.pull("merged", branch, number, more);
    }

    // --- The time ---

    /// It goes on for that many seconds, and what is due meanwhile is done.
    pub fn passes(&self, seconds: u64) {
        let end = self.state().now + seconds as f64;
        loop {
            // Work may add work.
            let mut all = std::mem::take(&mut *self.here.jobs.borrow_mut());
            for job in &mut all {
                let now = self.state().now;
                let wait = |(shown, hidden): (u64, u64)| if job.shown.now() { shown } else { hidden } as f64;
                if job.last.is_none_or(|(last, rests)| now >= last + wait(rests)) {
                    let before = std::mem::replace(&mut self.state().here, job.here.clone());
                    let rests = (job.work)();
                    self.state().here = before;
                    job.last = Some((now, rests));
                }
            }
            let new = std::mem::replace(&mut *self.here.jobs.borrow_mut(), all);
            self.here.jobs.borrow_mut().extend(new);
            if self.state().now >= end {
                return;
            }
            self.state().now += 1.0;
        }
    }

    /// The panes of that project are closed. Once no pane is open, no report has the lock for sending any more. One that
    /// ends gives it up with its process, but here it's one process with other tests: a program that one of them starts
    /// has a copy of all open files until it runs. So that is waited for.
    pub fn closes(&self, project: &str) {
        self.here.jobs.borrow_mut().retain(|job| job.here != project);
        if !self.here.jobs.borrow().is_empty() {
            return;
        }
        for file in fs::read_dir(crate::state()).into_iter().flatten() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|end| end != "lock") {
                continue;
            }
            let (lock, end) = (File::open(path).unwrap(), Instant::now() + Duration::from_secs(20));
            while lock.try_lock().is_err() {
                assert!(Instant::now() < end, "a report that was closed still has the lock");
                sleep(Duration::from_millis(5));
            }
            lock.unlock().unwrap(); // for the copies of this one too
        }
    }

    // --- What was shown ---

    fn new_report(&self) -> Arc<Report> {
        let project = self.state().here.clone();
        Arc::new(Report::new(&project, Some(self.common()), Arc::clone(&self.shown)))
    }

    /// The report of the project, open in a pane from now on.
    pub fn opens(&self) -> Arc<Report> {
        let report = self.new_report();
        Arc::clone(&report).start();
        report
    }

    /// `report --once`, in a pane of that size.
    pub fn report(&mut self, cols: i64, rows: i64) {
        let report = self.new_report();
        report.once();
        self.shows(&*report, cols, rows);
    }

    /// `report --chat`.
    pub fn chat(&mut self) {
        let report = self.new_report();
        report.once();
        self.out = report.chat().join("\n");
    }

    /// One frame of a pane, as --once prints it.
    pub fn shows(&mut self, screen: &impl Screen, cols: i64, rows: i64) {
        let lines = screen.frame(cols, rows, &crate::ui::theme::OWN, None);
        self.out = lines.iter().map(|line| crate::ui::draw::paint_plain(line, cols)).collect::<Vec<_>>().join("\n");
    }

    #[track_caller]
    pub fn has(&self, text: &str) {
        assert!(self.out.contains(text), "not there: {text}\n{}", self.out);
    }

    #[track_caller]
    pub fn lacks(&self, text: &str) {
        assert!(!self.out.contains(text), "there: {text}\n{}", self.out);
    }

    /// The first line with that text.
    #[track_caller]
    pub fn row(&self, text: &str) -> &str {
        self.out.lines().find(|line| line.contains(text)).unwrap_or_else(|| panic!("not there: {text}\n{}", self.out))
    }

    /// The first line with that text has the other one too.
    #[track_caller]
    pub fn row_has(&self, name: &str, text: &str) {
        assert!(self.row(name).contains(text), "{name} without: {text}\n{}", self.out);
    }

    #[track_caller]
    pub fn row_ends(&self, name: &str, text: &str) {
        assert!(self.row(name).ends_with(text), "{name} without: {text}\n{}", self.out);
    }

    #[track_caller]
    pub fn in_order(&self, texts: &[&str]) {
        let mut rest = self.out.as_str();
        for text in texts {
            let Some((_, after)) = rest.split_once(text) else { panic!("not there, or out of order: {text}\n{}", self.out) };
            rest = after;
        }
    }

    /// How many commands and requests began with that.
    pub fn called(&self, start: &str) -> usize {
        let told = self.list("told").iter().map(|request| request["method"].as_str().unwrap_or_default().to_owned()).collect();
        [self.lines("calls"), self.lines("looked"), told].iter().flatten().filter(|call| call.starts_with(start)).count()
    }

    /// Every command that was run.
    pub fn calls(&self) -> Vec<String> {
        self.lines("calls")
    }

    /// The questions to the user.
    pub fn asked(&self) -> Vec<String> {
        self.lines("asked")
    }

    fn lines(&self, name: &str) -> Vec<String> {
        self.state().files.text(name).unwrap_or_default().lines().map(str::to_owned).collect()
    }
}
