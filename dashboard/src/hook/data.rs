//! What the hook is given and asks for: Claude Code's event, what agents/claude-starts.rs and herdr have set for the session, git
//! for the branch, and what is written down. It's also what writes that, and what tells herdr.

use super::logic::{after, along, as_one, event, is_sent_back, may_owe, read, words, Event, Then, Who, Word};
use crate::ask::turns::{self, Since};
use crate::ask::{git, herdr, path_of, run_on};
use crate::settings::{in_force, logic::catalog::Key};
use crate::shared::turn::Role;
use crate::time::{now, pause};
use crate::{clone, known_data};
use serde_json::{Deserializer, Value};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

/// One call of it.
pub struct Hook {
    /// What Claude Code gives it on stdin.
    pub input: String,
    /// The file of its turns, or None for a coordinator: $TURN_FILE.
    pub file: Option<PathBuf>,
    /// How herdr is to start it again, with <conversation> where the id goes: $TURN_START.
    pub start: Vec<String>,
    /// Its process: $CLAUDE_PID.
    pub pid: Option<i64>,
    /// $HEEL_WORKER.
    pub role: Role,
    /// When it happened.
    pub since: Since,
    /// How long after its start `begun` looks at it: herdr's own hook has to be through by then.
    pub pause: Duration,
    /// What one that is sent back is told.
    pub note: String,
    /// How it's given what it was told and couldn't read in its pane.
    pub kept: fn(&[Word]) -> String,
}

impl Hook {
    /// As it's called now. `mark` is what the name of the mark ends with that hook.sh has left for it, if it did.
    pub fn called(mark: Option<&str>, note: String, kept: fn(&[Word]) -> String) -> Self {
        let set = |name| env::var(name).ok().filter(|value| !value.is_empty());
        let file = env::var_os("TURN_FILE").filter(|file| !file.is_empty()).map(PathBuf::from);
        let since = file.as_ref().zip(mark).map_or_else(Since::now, |(file, mark)| Since::mark(file, mark));
        let mut input = vec![];
        let _ = io::stdin().read_to_end(&mut input);
        Hook {
            input: String::from_utf8_lossy(&input).into_owned(),
            file,
            start: words(&set("TURN_START").unwrap_or_default()),
            pid: set("CLAUDE_PID").and_then(|pid| pid.parse().ok()),
            role: if set("HEEL_WORKER").is_some() { Role::Worker } else { Role::Lead },
            since,
            pause: pause("TURN_BEGUN_AFTER", 2),
            note,
            kept,
        }
    }

    pub fn then(&self, begun: bool) -> Then {
        let input = read(&self.input);
        if begun {
            return self.begun(&input);
        }
        let mut answers = self.reviewed();
        // If it sends a reviewer back, the turn goes on.
        if !answers.iter().any(|answer| answer["decision"] == "block") {
            match &self.file {
                Some(file) => answers.extend(self.writes_down(file, &input)),
                None if input["hook_event_name"] == "Stop" => self.tells_how_to_start(&input),
                None => {}
            }
        }
        as_one(&answers).map_or(Then::Nothing, Then::Say)
    }

    /// What the heel-review skill's hook.sh answers. It has nothing to do where no review was begun, so it isn't run then.
    fn reviewed(&self) -> Vec<Value> {
        let its = format!("{}-", self.pid.map_or("none".to_owned(), |pid| pid.to_string()));
        let is_its = |name: &str| name.starts_with(&its) && name.ends_with(".json");
        let reviews = |data| fs::read_dir(Path::new(data).join("state/reviews"));
        let there =
            |data| reviews(data).is_ok_and(|files| files.flatten().any(|file| is_its(&file.file_name().to_string_lossy())));
        if !known_data().is_some_and(there) {
            return vec![];
        }
        let script = clone().join("skills/heel-review/hook.sh");
        let said = run_on(&self.input, &script.to_string_lossy(), &[]).unwrap_or_default();
        Deserializer::from_str(&said).into_iter().map_while(Result::ok).collect()
    }

    /// Writes down what has happened, and has a lead that hasn't handed over go on, if the coordinator waits for that.
    fn writes_down(&self, file: &Path, input: &Value) -> Option<Value> {
        if !input.is_object() {
            turns::unknown(file);
            return None;
        }
        let event = event(input)?;
        let who = Who {
            agent: file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            role: self.role.clone(),
            pid: self.pid,
            began: self.pid.and_then(turns::started).unwrap_or_default(),
        };
        let over = if let Event::Over(over) = &event { Some(over) } else { None };
        self.since.comes_next(file);
        // git is asked only if the rest of it is so, and before the file is locked.
        let may = |over| {
            self.role == Role::Lead && turns::notes_at(file, &self.since).record().is_some_and(|record| may_owe(record, over))
        };
        let head = over.filter(|over| may(over)).and_then(|_| unheld(file));
        let (mut goes_on, mut given) = (false, vec![]);
        let written = turns::change_at(file, &self.since, |record| {
            goes_on = over.zip(head.as_deref()).is_some_and(|(over, head)| is_sent_back(record, over, head));
            if goes_on {
                record.asked = Some(record.turn.as_ref().and_then(|turn| turn.n).unwrap_or(1));
            } else {
                // Never from a time to come, if the clock was set back: what the user writes next is later.
                given = after(record, &who, input["session_id"].as_str(), &event, self.since.at.min(now()));
            }
        });
        match written {
            // Only once that is written down, so that it can't go round in circles.
            Ok(()) if goes_on => return Some(along("Stop", &self.note)),
            Ok(()) if !given.is_empty() => {
                let name = input["hook_event_name"].as_str().unwrap_or_default();
                return Some(along(name, &(self.kept)(&given)));
            }
            Ok(()) => {}
            // Any other end of a session changes nothing that somebody goes by.
            Err(_) if matches!(event, Event::Ended { by_the_user: false }) => {}
            // Nobody is to go by what is there: it isn't so any more. It isn't tried again: the first time may have taken long.
            Err(_) => turns::unknown(file),
        }
        if input["hook_event_name"] == "Stop" {
            self.tells_how_to_start(input);
        }
        None
    }

    /// It broke off before it was through.
    pub fn is_lost(&self, begun: bool) {
        if let Some(file) = self.file.as_ref().filter(|_| !begun) {
            turns::unknown(file);
        }
    }

    /// What it couldn't write down has a mark of its own by now.
    pub fn is_through(&self) {
        self.since.is_through();
    }

    /// Beside a session that has just begun: herdr is told how to start it again, and one that a restart has cut off goes on.
    fn begun(&self, input: &Value) -> Then {
        thread::sleep(self.pause);
        self.tells_how_to_start(input);
        let Some(file) = &self.file else {
            let pid = self.pid.unwrap_or_default().to_string();
            return self.start.get(2).map_or(Then::Nothing, |name| Then::Resume { name: name.clone(), pid });
        };
        if input["source"] != "resume" || turns::notes(file).record().is_none_or(|record| record.cut.is_none()) {
            return Then::Nothing;
        }
        // On hold it waits for a prompt, and wait-agent.sh says so. So it does without the setting Resume, as the coordinator does.
        if unheld(file).is_some() && in_force(Key::Resume).as_deref() == Some("on") {
            return Then::Wake;
        }
        let _ = turns::change(file, |record| record.cut = None);
        Then::Nothing
    }

    /// Tells herdr, under a name of its own, as herdr's own hook says it without the settings. It counts until that one says it
    /// again, at each beginning: so this comes after it, and again after each turn.
    fn tells_how_to_start(&self, input: &Value) {
        let id = input["session_id"].as_str().filter(|id| !id.is_empty());
        let (Some(id), Some(pane), Some(first)) = (id, herdr::pane(), self.start.first()) else { return };
        let settings = |file: &PathBuf| fs::File::open(file.with_extension("settings.json")).is_ok();
        let can = if first == "heel" {
            // Before its first turn it has no conversation to go on with. And only for the Heel that this belongs to.
            input["source"] != "startup" && is_ours("heel")
        } else {
            self.file.as_ref().is_some_and(settings)
        };
        if can {
            ends_again(); // herdr may not answer
            let command: Vec<&str> = self.start.iter().map(|word| if word == "<conversation>" { id } else { word }).collect();
            let _ = herdr::starts_again_with(&pane, id, &command);
        }
    }
}

const ENDS: [libc::c_int; 3] = [libc::SIGHUP, libc::SIGINT, libc::SIGTERM];

extern "C" fn goes_on(_: libc::c_int) {}

/// From now on nothing ends this program halfway, as when the session ends: it's over in a moment, and what has happened is to be written
/// down. What it starts can still be ended: a handler isn't passed on, as it would be that a signal is ignored.
pub fn stays() {
    // SAFETY: plain system calls, on what is filled before it's read. The handler does nothing.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = goes_on as extern "C" fn(libc::c_int) as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut action.sa_mask);
        for signal in ENDS {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// Only what is allowed in a signal handler.
extern "C" fn is_over(_: libc::c_int) {
    // SAFETY: it ends this program, whatever that does.
    unsafe { libc::_exit(0) }
}

/// Undoes that, and nothing where it wasn't so. All is written down by then, so whoever ends it is told that nothing failed: hook.sh would
/// leave a mark else.
fn ends_again() {
    // SAFETY: as there.
    unsafe {
        for signal in ENDS {
            let mut now: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut now);
            if now.sa_sigaction == goes_on as extern "C" fn(libc::c_int) as libc::sighandler_t {
                libc::signal(signal, is_over as extern "C" fn(libc::c_int) as libc::sighandler_t);
            }
        }
    }
}

/// The commit that the branch of that agent is at, or "" if git can't tell. None if the topic is on hold, as when the user talks with
/// its lead.
fn unheld(file: &Path) -> Option<String> {
    let Some(tree) = turns::tree_of(file) else { return Some(String::new()) };
    let tree = tree.to_string_lossy();
    let (branch, head) = git::at(&tree);
    let held = !branch.is_empty() && git::At(&tree).mark(&branch, "coordHold").as_deref() == Some("true");
    (!held).then_some(head)
}

/// Whether a command of that name is the one in this clone.
fn is_ours(name: &str) -> bool {
    let real = |file: PathBuf| file.canonicalize().ok();
    path_of(name).and_then(real).is_some_and(|found| real(clone().join("bin").join(name)) == Some(found))
}
