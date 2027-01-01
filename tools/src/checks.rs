//! Every check of this repo: ShellCheck, the lints and tests of the Rust in dashboard/ and tools/, then the checks of it all, which
//! are in tests/checks/ and, those that are still in shell, in tests/test-*.sh. CI runs this too.
//!
//!     tests/run.sh                      everything
//!     tests/run.sh <name>...            only tests/checks/<name>.rs or tests/test-<name>.sh, without the rest
//!     tests/run.sh <name>:<check>...    only those checks, as the functions are called
//!     tests/run.sh --lints              only ShellCheck and the Rust
//!     tests/run.sh --part <n>/<parts>   without those, every <parts>th check of all, from the <n>th on, counted from 0. CI runs all
//!                                       parts, on a machine each
//!     tests/run.sh --touched <since> <main>   what goes with the change since those two commits, the nearest first, without
//!                                       ShellCheck (touched.rs). After HEEL_SECONDS, or 35 of them, it begins no more: before_push.rs
//!                                       runs this
//!
//! With HEEL_LIMIT it waits no longer than that many seconds, says what hadn't finished by then, and takes that for no failure. Who
//! calls it ends what still runs.
//!
//! Needs bash, git, jq, python3, curl for ShellCheck (tests/shellcheck.sh) and cargo, with its clippy and rustfmt. The tests use a
//! made-up herdr and gh (tests/stand-in.sh), a temp HOME and temp git repos, so they touch nothing real and need no network. Each
//! check is a process of its own. They run side by side, and the lints beside them: as many at once as half the cores, or as
//! HEEL_AT_ONCE says.

mod lints;
mod list;
mod pool;
#[cfg(test)]
mod tests;
mod touched;

use crate::run::{as_called, asked, command, ends_by_itself, quietly, waits, Done, Folder, Stop};
use list::Check;
use pool::{Outcome, Pool, Step};
use std::cmp::Reverse;
use std::env;
use std::path::Path;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

const SAID_IN_JSON: &str = "--message-format=json-render-diagnostics";

pub fn run(words: &[&str]) -> Done {
    let part = match words {
        ["--part", part] => part_of(part),
        ["--touched", _, _] => None,
        ["--touched", ..] => return Err(Stop::new("run.sh: --touched takes two commits", 2)),
        _ => None,
    };
    if words.first() == Some(&"--part") && part.is_none() {
        return Err(Stop::new("run.sh: --part takes one like 0/4, up to 3/4", 2));
    }
    ends_by_itself();
    let limit = seconds("HEEL_LIMIT").map(|limit| Instant::now() + limit);
    let last = seconds("HEEL_SECONDS").unwrap_or(Duration::from_secs(35));
    let half_the_cores = || available_parallelism().map_or(1, |cores| cores.get() / 2);
    let at_once = env::var("HEEL_AT_ONCE").ok().and_then(|n| n.parse().ok()).unwrap_or_else(half_the_cores).max(1);
    // None of these is for what the checks run.
    ["HEEL_LIMIT", "HEEL_SECONDS", "HEEL_AT_ONCE"].iter().for_each(|name| env::remove_var(name));
    list::has_the_real_tools();
    let folder = Folder::new()?;
    let mut run =
        Run { pool: Pool::new(at_once, folder.path()), folder, at_once, limit, next: 0, failed: Vec::new(), times: Vec::new() };

    let mut picked = None;
    match *words {
        [] => {
            lints::all(&run.pool);
            let all = list::all(&mut run)?;
            run.starts(all, None)?;
        }
        ["--lints"] => lints::all(&run.pool),
        ["--part", _] => {
            let (part, parts) = part.unwrap_or((0, 1));
            let all = list::all(&mut run)?.into_iter().enumerate();
            run.starts(all.filter(|(n, _)| n % parts == part).map(|(_, check)| check).collect(), None)?;
        }
        ["--touched", since, main] => {
            let change = touched::Change::since(since, main)?;
            lints::those_of(&change, &run.pool);
            let nearest = touched::nearest(list::all(&mut run)?, &change);
            picked = Some(nearest.len());
            run.starts(nearest, Some(Instant::now() + last))?;
        }
        ref names => {
            let those = list::of(names, &mut run)?;
            run.starts(those, None)?;
        }
    }
    run.ends(picked)
}

/// Which checks `--touched` would run, in their order.
pub fn prints_touched(since: &str, main: &str) -> Done {
    let folder = Folder::new()?;
    let mut run = Run {
        pool: Pool::new(1, folder.path()),
        folder,
        at_once: 4,
        limit: None,
        next: 0,
        failed: Vec::new(),
        times: Vec::new(),
    };
    let change = touched::Change::since(since, main)?;
    let rust = [(change.is_in_the_program, "rust"), (change.is_in_the_tools, "tools")];
    rust.iter().filter(|(is_so, _)| *is_so).for_each(|(_, name)| println!("{name}"));
    touched::nearest(list::all(&mut run)?, &change).iter().for_each(|check| println!("{}", check.id()));
    Ok(())
}

/// "<n>/<parts>", as numbers.
fn part_of(part: &str) -> Option<(usize, usize)> {
    let (part, parts) = part.split_once('/')?;
    let number = |text: &str| text.bytes().all(|one| one.is_ascii_digit()).then(|| text.parse().ok())?;
    let (part, parts): (usize, usize) = (number(part)?, number(parts)?);
    (part < parts).then_some((part, parts))
}

fn seconds(name: &str) -> Option<Duration> {
    env::var(name).ok()?.parse().ok().map(Duration::from_secs)
}

/// All of one call.
struct Run {
    pool: Pool,
    /// Where they have what is made once for all of them.
    folder: Folder,
    at_once: usize,
    limit: Option<Instant>,
    /// The first in the pool of which nothing was said yet.
    next: usize,
    failed: Vec<String>,
    /// How long each check took.
    times: Vec<(Duration, String)>,
}

impl Run {
    fn ready(&self) -> &Path {
        self.folder.path()
    }

    fn at_once(&self) -> usize {
        self.at_once
    }

    fn is_time_up(&self) -> bool {
        self.limit.is_some_and(|limit| Instant::now() >= limit)
    }

    fn fails(&mut self, what: String) {
        println!("FAIL  {what}");
        self.failed.push(what);
    }

    /// Whether that test file has failed as a whole.
    fn has_failed(&self, suite: &str) -> bool {
        self.failed.iter().any(|what| what.starts_with(&format!("tests/test-{suite}.sh: ")))
    }

    /// For a moment, unless this is stopped: then all that runs is, too.
    fn waits(&self) -> Done {
        waits(Duration::from_millis(20)).inspect_err(|_| {
            let running = self.pool.stops();
            if !running.is_empty() {
                quietly(command("kill", ["-TERM"]).args(running.iter().map(u32::to_string)));
            }
        })
    }

    /// What that says, once it's done. Nothing if it fails or if there is no time for it: `ends` tells that with the others.
    fn waits_for(&mut self, step: Step) -> Done<Option<String>> {
        let number = self.pool.starts(vec![step], None);
        loop {
            match self.pool.is_ok(number) {
                Some(is_ok) => return Ok(is_ok.then(|| self.pool.said_by(number))),
                None if self.is_time_up() => return Ok(None),
                None => self.waits()?,
            }
        }
    }

    /// These checks, one after the other in as many places as there are. After `until` none begins any more.
    fn starts(&mut self, checks: Vec<Check>, until: Option<Instant>) -> Done {
        if checks.is_empty() || !self.has_what_they_run()? {
            return Ok(());
        }
        for check in &checks {
            self.pool.starts(vec![check.step(self.ready())], until);
        }
        Ok(())
    }

    /// The panes' program and the made-up commands: built once here, and not by each check.
    fn has_what_they_run(&mut self) -> Done<bool> {
        let has_program = r#"source dashboard/binary.sh && [[ -x $program ]]"#;
        if quietly(&mut command("bash", ["-c", has_program])).is_none() {
            let mut build = command("dashboard/build.sh", [""; 0]);
            as_called(&mut build);
            if self.waits_for(Step::new("the build of the panes' program", build))?.is_none() {
                return Ok(false);
            }
        }
        let Some(said) = asked(&mut command("tests/stand-in.sh", [""; 0])) else {
            self.fails("run.sh: couldn't build the made-up herdr and gh".to_owned());
            return Ok(false);
        };
        env::set_var("HEEL_STAND_IN", said);
        Ok(true)
    }

    fn tells(&mut self, outcomes: Vec<Outcome>) {
        for Outcome { name, is_a_check, said, is_ok, time } in outcomes {
            // What cargo says for programs isn't for people.
            said.lines().filter(|line| is_a_check || !line.starts_with('{')).for_each(|line| println!("{line}"));
            println!("{}  {name}", if is_ok { "ok  " } else { "FAIL" });
            if !is_ok {
                self.failed.push(name.clone());
            }
            if is_a_check {
                self.times.push((time, name));
            }
        }
    }

    /// All that is left, in the order that it was started in.
    fn ends(mut self, picked: Option<usize>) -> Done {
        let mut late = Vec::new();
        while self.next < self.pool.added() {
            if let Some(outcomes) = self.pool.takes(self.next) {
                self.tells(outcomes);
                self.next += 1;
            } else if self.is_time_up() {
                // What has finished counts, whatever is before it.
                for number in self.next..self.pool.added() {
                    let outcomes = self.pool.takes(number).unwrap_or_default();
                    self.tells(outcomes);
                }
                let (running, waiting) = self.pool.unfinished();
                late = running;
                if picked.is_none() {
                    late.extend(waiting); // each of them was asked for by its name
                }
                break;
            } else {
                self.waits()?;
            }
        }
        println!();
        self.times.sort_by_key(|(time, _)| Reverse(*time));
        if !self.times.is_empty() {
            println!("{} checks of the test files. The slowest:", self.times.len());
            self.times.iter().take(5).for_each(|(time, name)| println!("  {:.1} s  {name}", time.as_secs_f64()));
        }
        if let Some(picked) = picked {
            println!("{} of the {picked} checks that go with this change ran", self.times.len());
        }
        late.iter().for_each(|id| println!("not finished: {id}"));
        if self.failed.is_empty() {
            println!("all checks passed");
            return Ok(());
        }
        println!("{} failed:", self.failed.len());
        self.failed.iter().for_each(|name| println!("  {name}"));
        Err(Stop::said())
    }
}
