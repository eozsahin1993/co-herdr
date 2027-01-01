//! What the dashboard's panes cost to run, with 20 made-up topics. CI runs this on every pull request, beside the checks, which don't: it
//! takes two minutes. It's only for that, and never a part of the program.
//!
//!     tools/run.sh perf [--main <checkout of main>] [<checkout>]
//!
//! It runs `heel report` and `heel usage` of that checkout, by default this one, each in a terminal of its own, once with its tab shown and
//! once hidden, both without and with animations, and fails if one goes over a limit in limits.rs. With --main it also runs main's beside
//! them, without animations, to compare. Needs bash, git and jq.
//!
//! It only sees the panes, from outside. What herdr spends on drawing what they write isn't in it.

mod herdr;
mod home;
mod limits;
mod measured;
mod pane;
#[path = "../stand_in/terminal.rs"]
#[allow(dead_code)] // only what opens one is needed here
mod terminal;

use limits::Mode;
use measured::Measured;
use std::collections::HashMap;
use std::error::Error;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io, thread};

pub type Done<T> = Result<T, Box<dyn Error + Send + Sync>>;
/// Both panes of one home.
type Both = Done<Vec<(Mode, Measured)>>;

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (main, judged) = match words[..] {
        [] => (None, None),
        ["--main", main] => (Some(main), None),
        ["--main", main, judged] => (Some(main), Some(judged)),
        [judged] if !judged.starts_with('-') => (None, Some(judged)),
        _ => {
            eprintln!("usage: tools/run.sh perf [--main <checkout of main>] [<checkout>]");
            return ExitCode::from(2);
        }
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let folder = |name: &Path| fs::canonicalize(name).map_err(|error| eprintln!("{}: {error}", name.display()));
    let Ok(judged) = folder(judged.map_or(&root, Path::new)) else { return ExitCode::from(2) };
    let Ok(main) = main.map(|main| folder(Path::new(main))).transpose() else { return ExitCode::from(2) };
    let Ok(root) = folder(&root) else { return ExitCode::from(2) };
    measures_all(&root, &judged, main.as_deref())
}

fn measures_all(root: &Path, judged: &Path, main: Option<&Path>) -> ExitCode {
    let beside = main.map(|main| format!(", and {} to compare", main.display())).unwrap_or_default();
    eprintln!("measuring for two minutes: {}{beside}", judged.display());
    let (this, other) = thread::scope(|scope| {
        let all = |checkout: &Path, animations: &[bool]| {
            let runs = [false, true].into_iter().flat_map(|hidden| animations.iter().map(move |moves| (hidden, *moves)));
            let of = |(hidden, moves)| {
                let (root, checkout) = (root.to_owned(), checkout.to_owned());
                scope.spawn(move || home::measures(&root, &checkout, hidden, moves))
            };
            runs.map(of).collect::<Vec<_>>()
        };
        let other = main.map(|main| all(main, &[false])).unwrap_or_default();
        let this = all(judged, &[false, true]);
        let ends = |runs: Vec<thread::ScopedJoinHandle<Both>>| {
            let mut found = HashMap::new();
            let mut is_all = true;
            for run in runs {
                match run.join().unwrap_or_else(|_| Err("it broke off".into())) {
                    Ok(both) => found.extend(both),
                    Err(why) => {
                        eprintln!("FAIL  perf: {why}");
                        is_all = false;
                    }
                }
            }
            (found, is_all)
        };
        (ends(this), ends(other))
    });
    if !other.1 {
        eprintln!("main couldn't be measured in full");
    }
    if !this.1 {
        eprintln!("FAIL  perf: couldn't measure {}", judged.display());
        return ExitCode::FAILURE;
    }
    let (table, over) = limits::judges(&this.0, &other.0);
    println!("{table}");
    over.iter().for_each(|line| println!("FAIL  perf: {line}"));
    if over.is_empty() {
        println!("perf: all within the limits");
    }
    if let Some(page) = env::var_os("GITHUB_STEP_SUMMARY").filter(|page| !page.is_empty()).map(PathBuf::from) {
        if let Err(error) = adds_to(&page, &table, &over) {
            eprintln!("the run's page can't be written: {error}");
        }
    }
    ExitCode::from(u8::from(!over.is_empty()))
}

/// To the page of the run at GitHub.
fn adds_to(page: &Path, table: &str, over: &[String]) -> io::Result<()> {
    let over: String = over.iter().map(|line| format!("- ❌ {line}\n")).collect();
    let mut page = fs::File::options().append(true).create(true).open(page)?;
    writeln!(page, "## What the panes cost\n\n{over}\n{table}")
}
