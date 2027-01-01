//! A home folder with 20 topics in every state that the panes know, each with a session, a log and tokens today.

use crate::limits::{Kind, Mode};
use crate::pane::{self, Step};
use crate::{Both, Done};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write as _;
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, process, thread};

const TOPICS: u64 = 20;

/// The name of one of them.
pub fn topic(number: u64) -> String {
    format!("topic-{number:02}")
}

pub fn topics() -> impl Iterator<Item = String> {
    (1..=TOPICS).map(topic)
}

/// All in a folder of its own, which is gone afterwards.
struct Home {
    t: PathBuf,
    root: PathBuf,
    /// The checkout whose panes run.
    code: PathBuf,
    set: BTreeMap<String, String>,
    /// The number at the end of the time that the data goes by.
    now: u64,
    /// When that was.
    begun: Instant,
}

/// Both its panes at the same time.
pub fn measures(root: &Path, code: &Path, hidden: bool, moves: bool) -> Both {
    let mut home = Home::new(root, code)?;
    let logs = home.topics(moves)?;
    home.adds("workspaces", &workspace("wMain", &home.at("code/app"), "coordinator", "working", &home.repo_key()))?;
    home.adds("tabs", &json!({"workspace_id": "wMain", "tab_id": "wMain:t1", "number": 1}))?;
    home.comes_in_front(if hidden { "w1" } else { "wMain" })?;
    let home = &home;
    let modes = [Kind::Report, Kind::Usage].map(|kind| Mode { kind, hidden, moves });
    let results = thread::scope(|scope| {
        modes
            .map(|mode| {
                // What changes once, on the way: topic-19 is done, and topic-01 has used some more tokens.
                let changes: Step = match mode.kind {
                    Kind::Report => Box::new(|| home.ends_topic_19()),
                    Kind::Usage => Box::new(|| home.replies(&logs[0], 1, seconds() + 45 - home.now, 2000)),
                };
                let mut steps = vec![(mode.changes(), changes)];
                if mode.kind == Kind::Usage && hidden {
                    steps.push((crate::limits::SHOW, Box::new(|| home.comes_in_front("wMain")) as Step));
                }
                let mut command = home.command(home.code.join("bin/heel"));
                command.arg(mode.command()).env("HERDR_PANE_ID", if mode.kind == Kind::Report { "wMain:p2" } else { "wMain:p3" });
                let files = (home.t.join("fake"), home.t.join(mode.command()));
                scope.spawn(move || pane::runs(mode, command, files, home.begun, steps))
            })
            .map(|run| run.join().unwrap_or_else(|_| Err("the run broke off".into())))
    });
    let unknown = fs::read_to_string(home.t.join("fake/unknown")).unwrap_or_default();
    if !unknown.is_empty() {
        return Err(format!("a made-up command got a call that it doesn't know: {unknown}").into());
    }
    modes.into_iter().zip(results).map(|(mode, result)| Ok((mode, result?))).collect()
}

fn workspace(id: &str, path: &str, label: &str, status: &str, key: &str) -> Value {
    json!({"workspace_id": id, "label": label, "agent_status": status,
           "worktree": {"is_linked_worktree": true, "repo_key": key, "checkout_path": path}})
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// As 2026-03-10T00:00:00Z.
fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The years begin in March here, so that the day that only some have is the last one.
    let day = days + 719_468;
    let (era, day) = (day / 146_097, day % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

impl Home {
    fn new(root: &Path, code: &Path) -> Done<Self> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let of = fs::canonicalize(env::temp_dir())?;
        let t = of.join(format!("heel-perf.{}.{}", process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&t)?; // it fails if it's there, so it's never another one's
        let (root, code) = (root.to_owned(), code.to_owned());
        let mut home = Home { t, root, code, set: BTreeMap::new(), now: 0, begun: Instant::now() };
        for folder in ["home/.claude/skills", "home/.config/heel", "home/.config/herdr", "fake", "code", "bin"] {
            fs::create_dir_all(home.t.join(folder))?;
        }
        home.sets()?;
        symlink(home.code.join("dashboard"), home.t.join("home/.config/heel/dashboard"))?;
        home.has_repos()?;
        Ok(home)
    }

    fn at(&self, name: &str) -> String {
        self.t.join(name).to_string_lossy().into_owned()
    }

    fn repo_key(&self) -> String {
        self.at("code/app/.git")
    }

    /// The environment of all that runs in it, which has nothing of the caller's but what the system and cargo need.
    fn sets(&mut self) -> Done<()> {
        for name in ["PATH", "TMPDIR", "LANG", "CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "HEEL_STAND_IN"] {
            self.set.extend(env::var(name).map(|value| (name.to_owned(), value)));
        }
        let real = env::var("HOME").unwrap_or_default();
        for (name, folder) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
            self.set.entry(name.to_owned()).or_insert_with(|| format!("{real}/{folder}"));
        }
        let fakes = self.root.join("tests/fakes");
        let path = self.set.get("PATH").cloned().unwrap_or_default();
        let git = env::split_paths(&path).map(|folder| folder.join("git")).find(|git| git.is_file()).ok_or("there is no git")?;
        for (name, runs) in [("git", git), ("herdr", fakes.join("herdr")), ("gh", fakes.join("gh"))] {
            self.counts(name, &runs)?;
        }
        // Noon there, whatever the hour is here: tokens are counted by day.
        let zone = format!("XXX{}", (seconds() / 3600 % 24) as i64 - 12);
        for (name, value) in [
            ("PATH", format!("{}:{}:{path}", self.at("bin"), fakes.display())),
            ("HOME", self.at("home")),
            ("XDG_CONFIG_HOME", self.at("home/.config")),
            ("FAKE", self.at("fake")),
            ("HEEL_ONLY_IN", self.at("")),
            ("HEEL_PROC", self.at("proc")),
            ("TZ", zone),
            ("HERDR_ENV", "1".to_owned()),
            ("HERDR_WORKSPACE_ID", "wMain".to_owned()),
            ("HERDR_TAB_ID", "wMain:t1".to_owned()),
            ("HERDR_BIN_PATH", self.at("bin/herdr")),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            // Git's own maintenance would go on in the background.
            ("GIT_CONFIG_COUNT", "1".to_owned()),
            ("GIT_CONFIG_KEY_0", "maintenance.auto".to_owned()),
            ("GIT_CONFIG_VALUE_0", "false".to_owned()),
        ] {
            self.set.insert(name.to_owned(), value);
        }
        for who in ["AUTHOR", "COMMITTER"] {
            self.set.insert(format!("GIT_{who}_NAME"), "Test".to_owned());
            self.set.insert(format!("GIT_{who}_EMAIL"), "test@example.com".to_owned());
        }
        Ok(())
    }

    /// That command, but each call is said in $PERF_CALLS first.
    fn counts(&self, name: &str, runs: &Path) -> Done<()> {
        let text = format!(
            "#!/bin/sh\n[ -z \"${{PERF_CALLS:-}}\" ] || printf '%s\\0' \"{name} $*\" >\"$PERF_CALLS\"\nexec \"{}\" \"$@\"\n",
            runs.display()
        );
        let file = self.t.join("bin").join(name);
        fs::write(&file, text)?;
        Ok(fs::set_permissions(file, fs::Permissions::from_mode(0o755))?)
    }

    fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = Command::new(program.as_ref());
        command.env_clear().envs(&self.set).current_dir(self.t.join("code"));
        command
    }

    /// What it prints. It may read that.
    fn does(&self, program: impl AsRef<Path>, words: &[&str], input: &str) -> Done<String> {
        let mut command = self.command(program.as_ref());
        command.args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn()?;
        child.stdin.take().ok_or("it reads nothing")?.write_all(input.as_bytes())?;
        let out = child.wait_with_output()?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).into_owned();
            return Err(format!("{} {}: {why}", program.as_ref().display(), words.join(" ")).into());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// A clone called "app", with a bare one as its origin.
    fn has_repos(&self) -> Done<()> {
        let (app, origin) = (self.at("code/app"), self.at("origin.git"));
        for words in [
            &["init", "-q", "--bare", &origin][..],
            &["-C", &origin, "symbolic-ref", "HEAD", "refs/heads/main"],
            &["init", "-q", &app],
            &["-C", &app, "symbolic-ref", "HEAD", "refs/heads/main"],
            &["-C", &app, "commit", "-q", "--allow-empty", "-m", "first"],
            &["-C", &app, "remote", "add", "origin", &origin],
            &["-C", &app, "push", "-q", "-u", "origin", "main"],
            &["-C", &app, "remote", "set-head", "origin", "main"],
        ] {
            self.does("git", words, "")?;
        }
        Ok(())
    }

    /// One more line in one of the lists that the made-up herdr and gh go by.
    fn adds(&self, list: &str, line: &Value) -> Done<()> {
        adds_line(&self.t.join("fake").join(list), line)
    }

    /// Those lists, each line changed by that. At once, as the panes read them.
    fn changes(&self, list: &str, change: impl Fn(&mut Value)) -> Done<()> {
        let file = self.t.join("fake").join(list);
        let mut text = String::new();
        for line in fs::read_to_string(&file)?.lines() {
            let mut one: Value = serde_json::from_str(line)?;
            change(&mut one);
            text += &format!("{one}\n");
        }
        let new = self.t.join(format!("new-{list}"));
        fs::write(&new, text)?;
        Ok(fs::rename(new, file)?)
    }

    /// What herdr answers when that workspace is on the screen. The panes are in wMain, in its active tab, which is on the screen only if
    /// its workspace is.
    fn comes_in_front(&self, workspace: &str) -> Done<()> {
        self.changes("workspaces", |one| {
            one["focused"] = json!(one["workspace_id"] == workspace);
            one["active_tab_id"] = json!(format!("{}:t1", one["workspace_id"].as_str().unwrap_or_default()));
        })?;
        self.changes("tabs", |one| one["focused"] = json!(one["tab_id"] == format!("{workspace}:t1")))
    }

    fn ends_topic_19(&self) -> Done<()> {
        self.changes("agents", |one| {
            if one["workspace_id"] == "w19" {
                one["agent_status"] = json!("done");
                one["state_change_seq"] = json!(2);
            }
        })
    }

    /// A line in the log of that topic's session, so many seconds after `now`.
    fn replies(&self, log: &Path, number: u64, later: u64, tokens: u64) -> Done<()> {
        self.replied(log, number, self.now + later, tokens)
    }

    fn replied(&self, log: &Path, number: u64, at: u64, tokens: u64) -> Done<()> {
        let usage = json!({"input_tokens": 0, "output_tokens": tokens, "cache_creation_input_tokens": 0, "cache_read_input_tokens": tokens * 4});
        let id = format!("{}-{at}-{tokens}", topic(number));
        adds_line(log, &json!({"type": "assistant", "timestamp": stamp(at), "message": {"id": id, "usage": usage}}))
    }

    /// The logs of their sessions.
    fn topics(&mut self, moves: bool) -> Done<Vec<PathBuf>> {
        let settings = self.code.join("skills/heel-settings/settings.sh");
        self.does(&settings, &["--project", "app", "set", "Merge", "me"], "")?;
        self.does(&settings, &["--project", "app", "set", "Animations", if moves { "on" } else { "off" }], "")?;
        // With the agents list of `heel sidebar` in herdr's config, as the report sends what that shows. Not with its bar, which would take
        // the limits out of the usage pane.
        let sidebar = self.does(self.code.join("dashboard/sidebar.sh"), &[], "")?;
        let mut is_list = false;
        let of_list = |line: &&str| {
            is_list = if line.starts_with('[') { line.starts_with("[ui.sidebar.agents]") } else { is_list };
            is_list
        };
        let list: String = sidebar.lines().filter(of_list).map(|line| format!("{line}\n")).collect();
        if !list.lines().any(|line| line.starts_with("rows")) {
            return Err("no agents list from heel sidebar".into());
        }
        fs::write(self.t.join("home/.config/herdr/config.toml"), list)?;
        let logs: Vec<PathBuf> = (1..=TOPICS).map(|number| self.topic(number)).collect::<Done<_>>()?;
        // What goes by the time comes last, as all the above can take a while on a busy machine. The first three topics are active: until 60
        // seconds from now, when the minutes change too. The run counts from now, too.
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
        self.now = now.as_secs();
        self.begun = Instant::now() - Duration::from_nanos(now.subsec_nanos().into());
        for (log, number) in logs.iter().zip(1..) {
            self.replied(log, number, self.now - if number <= 3 { 30 } else { 3600 }, number * 10_000)?;
        }
        let repo = self.at("code/app");
        let limits = json!({
            "five_hour": {"used_percentage": 42, "resets_at": self.now + 130 * 60 + 60},
            "seven_day": {"used_percentage": 91, "resets_at": self.now + 3000 * 60 + 60},
        });
        let status = json!({"cwd": repo, "workspace": {"project_dir": repo}, "rate_limits": limits});
        self.does(self.code.join("dashboard/status-line.sh"), &[], &status.to_string())?;
        Ok(logs)
    }

    fn topic(&self, number: u64) -> Done<PathBuf> {
        let (name, id) = (topic(number), format!("w{number}"));
        let path = self.at(&format!("home/.herdr/worktrees/app/feat-{name}"));
        let status = match number {
            1..=8 => "working",
            9 | 10 => "blocked",
            11..=15 => "done",
            _ => "idle",
        };
        let branch = format!("feat/{name}");
        self.does("git", &["-C", &self.at("code/app"), "worktree", "add", "-q", "-b", &branch, &path, "origin/main"], "")?;
        self.adds("workspaces", &workspace(&id, &path, &format!("feat-{name}"), status, &self.repo_key()))?;
        self.adds("tabs", &json!({"workspace_id": id, "tab_id": format!("{id}:t1"), "number": 1}))?;
        let agent = json!({"workspace_id": id, "tab_id": format!("{id}:t1"), "pane_id": format!("{id}:p1"), "name": format!("feat-{name}"),
            "agent_status": status, "state_change_seq": 1, "cwd": path, "agent_session": {"value": "s1"},
            "terminal_title_stripped": format!("What {name} is about")});
        self.adds("agents", &agent)?;
        if number % 5 == 0 {
            let worker = json!({"workspace_id": id, "tab_id": format!("{id}:t2"), "pane_id": format!("{id}:p2"),
                "name": format!("feat-{name}-tests"), "agent_status": "working", "state_change_seq": 1, "cwd": path});
            self.adds("agents", &worker)?;
        }
        let pull = |state: &str, branch: &str, number: u64, title: &str| json!({"state": state, "branch": branch, "headRefName": branch, "number": number, "title": title});
        // Every other one has a pull request, its checks passed, failed or running.
        if number % 2 == 0 {
            let mut open = pull("open", &branch, number, &format!("feat: {name}"));
            let checks = ["SUCCESS", "FAILURE", ""][number as usize % 3];
            open["statusCheckRollup"] = json!([{"conclusion": "SUCCESS"}, {"conclusion": checks}]);
            self.adds("pulls", &open)?;
        }
        self.adds("pulls", &pull("merged", &format!("feat/old-{number}"), 100 + number, &format!("feat: old {number}")))?;
        let folder: String = path.chars().map(|one| if one.is_ascii_alphanumeric() { one } else { '-' }).collect();
        let log = self.t.join("home/.claude/projects").join(folder).join("s1.jsonl");
        fs::create_dir_all(log.parent().ok_or("it's in a folder")?)?;
        adds_line(&log, &json!({"type": "user", "cwd": path, "message": {"content": "go"}}))?;
        if status == "blocked" {
            let asks = json!({"questions": [{"question": "Which of the two?"}]});
            let uses = json!({"type": "tool_use", "id": "t1", "name": "AskUserQuestion", "input": asks});
            adds_line(&log, &json!({"type": "assistant", "message": {"content": [uses]}}))?;
        }
        Ok(log)
    }
}

fn adds_line(file: &Path, line: &Value) -> Done<()> {
    Ok(File::options().append(true).create(true).open(file)?.write_all(format!("{line}\n").as_bytes())?)
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.t);
    }
}
