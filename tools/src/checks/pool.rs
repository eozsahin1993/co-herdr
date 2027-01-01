//! What runs side by side: as many at once as there are places. What each says is kept in a file, as something that goes on in the
//! background would hold a pipe open.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub struct Step {
    /// As it's shown, and as whoever asks for it by name has it.
    pub name: String,
    pub id: String,
    pub command: Command,
    /// One of those that are counted.
    pub is_a_check: bool,
    /// What of its output is worth to be shown.
    pub tidies: fn(String) -> String,
}

impl Step {
    pub fn new(name: impl Into<String>, command: Command) -> Self {
        let name = name.into();
        Step { id: name.clone(), name, command, is_a_check: false, tidies: |said| said }
    }

    fn runs(mut self, file: &Path, begins: impl FnOnce(u32)) -> Outcome {
        let began = Instant::now();
        let run = || -> std::io::Result<_> {
            let said = File::create(file)?;
            let mut child = self.command.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(said).spawn()?;
            begins(child.id());
            child.wait()
        };
        let status = run();
        let said = fs::read(file).map(|said| String::from_utf8_lossy(&said).into_owned()).unwrap_or_default();
        let mut said = (self.tidies)(said);
        let why = match &status {
            Err(error) => format!("      it can't be run: {error}\n"),
            Ok(status) if status.signal().is_some() => "      it was killed\n".to_owned(), // as when memory runs out
            Ok(_) => String::new(),
        };
        said += &why;
        let _ = fs::remove_file(file);
        let is_ok = status.is_ok_and(|status| status.success());
        Outcome { name: self.name, is_a_check: self.is_a_check, said, is_ok, time: began.elapsed() }
    }
}

pub struct Outcome {
    pub name: String,
    pub is_a_check: bool,
    pub said: String,
    pub is_ok: bool,
    pub time: Duration,
}

/// One after the other, in the same place.
struct Job {
    number: usize,
    steps: Vec<Step>,
    /// After this it doesn't begin any more.
    until: Option<Instant>,
}

#[derive(Default)]
struct State {
    added: usize,
    waiting: VecDeque<Job>,
    /// Each with what it's at, and its process.
    running: BTreeMap<usize, (String, Option<u32>)>,
    done: BTreeMap<usize, Vec<Outcome>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Pool {
    shared: Arc<Shared>,
}

impl Pool {
    pub fn new(places: usize, folder: &Path) -> Self {
        let shared = Arc::<Shared>::default();
        for place in 0..places {
            let (shared, file) = (Arc::clone(&shared), folder.join(format!("said.{place}")));
            thread::spawn(move || works(&shared, &file));
        }
        Pool { shared }
    }

    /// The number of this one, from 0.
    pub fn starts(&self, steps: Vec<Step>, until: Option<Instant>) -> usize {
        let mut state = self.shared.state();
        let number = state.added;
        state.added += 1;
        state.waiting.push_back(Job { number, steps, until });
        self.shared.changed.notify_all();
        number
    }

    pub fn added(&self) -> usize {
        self.shared.state().added
    }

    /// What came of that one, if it's done. Of one that didn't begin any more, nothing.
    pub fn takes(&self, number: usize) -> Option<Vec<Outcome>> {
        self.shared.state().done.remove(&number)
    }

    /// Whether that one is done, and went well.
    pub fn is_ok(&self, number: usize) -> Option<bool> {
        self.shared.state().done.get(&number).map(|all| all.iter().all(|one| one.is_ok))
    }

    /// What that one said, once it's done.
    pub fn said_by(&self, number: usize) -> String {
        self.shared.state().done.get(&number).map(|all| all.iter().map(|one| one.said.as_str()).collect()).unwrap_or_default()
    }

    /// What is running, and what still waits for its place.
    pub fn unfinished(&self) -> (Vec<String>, Vec<String>) {
        let state = self.shared.state();
        let waiting = state.waiting.iter().flat_map(|job| job.steps.iter().map(|step| step.id.clone())).collect();
        (state.running.values().map(|(id, _)| id.clone()).collect(), waiting)
    }

    /// None begins any more. These are the processes that run.
    pub fn stops(&self) -> Vec<u32> {
        let mut state = self.shared.state();
        state.waiting.clear();
        state.running.values().filter_map(|(_, process)| *process).collect()
    }
}

/// One place: it takes the next one again and again.
fn works(shared: &Shared, file: &Path) {
    let mut state = shared.state();
    loop {
        let Some(job) = state.waiting.pop_front() else {
            state = shared.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        let steps = if job.until.is_some_and(|until| Instant::now() >= until) { Vec::new() } else { job.steps };
        let mut outcomes = Vec::new();
        for step in steps {
            state.running.insert(job.number, (step.id.clone(), None));
            drop(state);
            let begins = |process| {
                if let Some(running) = shared.state().running.get_mut(&job.number) {
                    running.1 = Some(process);
                }
            };
            outcomes.push(step.runs(file, begins));
            state = shared.state();
        }
        state.running.remove(&job.number);
        state.done.insert(job.number, outcomes);
    }
}
