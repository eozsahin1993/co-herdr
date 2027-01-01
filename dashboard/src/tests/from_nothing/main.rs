//! From nothing to a coordinator that says hello, with the real downloads, the real herdr and the real Claude Code, in a throwaway home
//! with a herdr of its own. Only Claude's API is a stand-in, and the Heel that is installed is this checkout. CI runs it in a clean Linux
//! when something changes that it goes by (.github/workflows/install.yml), and on a Mac before each release (release.yml). Then the same
//! install once more as a plugin of herdr. It takes about two minutes, and leaves nothing behind.
//!
//!     tools/run.sh from-nothing             here, with Homebrew out of sight
//!     tools/run.sh from-nothing --no-git    where git is missing on a Linux: it only has to say so
//!
//! It needs no cargo once it's built, so that it also runs where there is none, with the checkout at the same place.

mod machine;
mod steps;

#[path = "../stand_in/api.rs"]
mod api;
#[path = "../stand_in/terminal.rs"]
#[allow(dead_code)] // the panes' measuring needs more of it
mod terminal;

use machine::Machine;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;
use std::{env, thread};

/// Why it ends here.
pub type Done<T = ()> = Result<T, String>;

fn main() -> ExitCode {
    let words: Vec<String> = env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // For the last three it calls itself.
    match words[..] {
        [] | ["--no-git"] => in_a_new_home(&words),
        ["terminal", ref words @ ..] => ExitCode::from(terminal::run(words) as u8),
        ["api", port, text] => ended(api::serves(port, text).map_err(|error| format!("no API: {error}"))),
        ["steps", home, work, ref words @ ..] => {
            let mut machine = Machine { home: home.into(), work: work.into(), out: String::new() };
            let done = if words.is_empty() { steps::all(&mut machine) } else { steps::without_git(&mut machine) };
            if done.is_err() {
                let lines: Vec<&str> = machine.out.trim_end().lines().collect();
                let last = lines[lines.len().saturating_sub(60)..].join("\n");
                return ended(done.map_err(|why| format!("{why}\n{last}")));
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: tools/run.sh from-nothing [--no-git]");
            ExitCode::from(2)
        }
    }
}

fn ended(done: Done) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            println!("FAIL  {why}");
            ExitCode::FAILURE
        }
    }
}

/// The signal that it got, or 0.
static STOPPED_BY: AtomicI32 = AtomicI32::new(0);

/// Makes the home, and takes it away again however the steps end, also by Ctrl-C. So they are a process of their own.
fn in_a_new_home(words: &[&str]) -> ExitCode {
    extern "C" fn stops(signal: libc::c_int) {
        STOPPED_BY.store(signal, Ordering::Relaxed);
    }
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: all that it does is to keep a number.
        unsafe { libc::signal(signal, stops as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    let home = match machine::Throwaway::new() {
        Ok(home) => home,
        Err(why) => return ended(Err(why)),
    };
    let mut steps = Command::new(env::current_exe().expect("it runs"));
    // A group of its own, so that what it has started goes with it.
    home.sets(steps.arg("steps").args([&home.home, &home.work]).args(words)).process_group(0);
    let mut steps = match steps.spawn() {
        Ok(steps) => steps,
        Err(error) => return ended(Err(format!("it can't call itself: {error}"))),
    };
    let group = -(steps.id() as libc::pid_t);
    let status = loop {
        match steps.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => return ended(Err(format!("the steps are lost: {error}"))),
        }
        if STOPPED_BY.load(Ordering::Relaxed) != 0 {
            // SAFETY: the group of the one above, which is there until it's waited for.
            unsafe { libc::kill(group, libc::SIGTERM) };
        }
        thread::sleep(Duration::from_millis(50));
    };
    // What they left running there, as Claude's API.
    // SAFETY: nothing else can have that number as long as one of the group is there, and if none is, this does nothing.
    unsafe { libc::kill(group, libc::SIGTERM) };
    drop(home);
    match (STOPPED_BY.load(Ordering::Relaxed), status.code()) {
        (0, Some(code)) => ExitCode::from(code as u8),
        (0, None) => ended(Err(format!("the steps were ended by signal {}", status.signal().unwrap_or(0)))),
        (signal, _) => ExitCode::from((128 + signal) as u8),
    }
}
