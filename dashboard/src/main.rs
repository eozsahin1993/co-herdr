//! Heel's program: the live panes beside a coordinator, drawn from local data only, without Claude or tokens, and what else Heel's
//! scripts call it for. Not the command `heel`: that's bin/heel, a script.
//!
//!     heel report [--no-repo] [--once|--chat]   this repo's topics, from herdr and gh
//!     heel usage [--no-repo] [--once|--chat]    the plan limits, and tokens today per topic
//!     heel settings [--here|--start]            the settings, as a table to change: see bin/heel for the flags
//!     heel bar                                  one line for herdr's own bar: the plan limits
//!     heel theme                                the colors, each by its name, for a script that shows some
//!     heel theme claude                         writes the Claude Code theme that fits herdr's, for agents/claude.sh
//!     heel tell <request>                       sends herdr's socket that JSON, for open.sh and order.sh
//!     heel quiet                                each lead, to read or to wait for, for skills/heel-watch/quiet.sh
//!     heel status-line                          Claude Code's status line, for dashboard/status-line.sh
//!     heel settings.sh <folder> <words>...      what skills/heel-settings/settings.sh does with those words, for the
//!                                               settings in that folder
//!
//! pane.sh runs the first three, from inside the project's folder. --no-repo is for a
//! coordinator without a code repository. --once prints one frame and ends.
//! --chat prints the same as a short Markdown list, to post in a chat and read on a phone.

// What is special about one kind of agent is in agents/.
mod ask;
mod bell;
#[path = "../../agents/claude.rs"]
mod claude;
#[path = "../../agents/claude-theme.rs"]
mod claude_theme;
mod colors;
mod go;
mod installed;
mod pane;
mod press;
mod quiet;
mod report;
mod settings;
mod shared;
mod shown;
mod status_line;
mod system;
mod text;
mod time;
mod ui;
mod usage;

use ask::herdr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::OnceLock;
use std::{env, io};
use ui::theme;

pub fn home() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = world::home() {
        return home;
    }
    env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

/// The clone this program is in: at dashboard/bin/, or in a folder there while fetch.sh tries it out. It's looked up as the program
/// starts, and kept: an update removes the program of the version before, and then its place can't be told for sure any more. For
/// one that is in no clone, as when a release tries it out, it's the folder with the program: never the one it's run in, which can
/// have scripts of the same names.
pub fn clone() -> &'static Path {
    static CLONE: OnceLock<PathBuf> = OnceLock::new();
    CLONE.get_or_init(|| {
        let program = env::current_exe().unwrap_or_default();
        let program = program.canonicalize().unwrap_or(program);
        let clone = program.ancestors().find(|folder| folder.is_absolute() && folder.join("bin/installed.sh").is_file());
        clone.or(program.parent()).unwrap_or(Path::new("/")).to_owned()
    })
}

/// The folder of Heel's own files. It's looked up once.
pub fn data() -> &'static str {
    #[cfg(test)]
    if let Some(data) = world::data() {
        return data; // never the real one, and the tests' program is in no clone's dashboard/bin/
    }
    static DATA: OnceLock<String> = OnceLock::new();
    DATA.get_or_init(|| match installed::folder() {
        Ok(folder) => folder.to_string_lossy().into_owned(),
        Err(why) => fail(&why),
    })
}

/// Where the scripts and the panes remember things.
pub fn state() -> PathBuf {
    Path::new(data()).join("state")
}

pub fn print(text: &str) {
    let _ = writeln!(io::stdout(), "{text}"); // to a pipe that is gone: nobody reads it
}

/// Ends it, with what went wrong.
pub fn fail(text: &str) -> ! {
    eprintln!("{text}");
    exit(1)
}

/// All that it's called for. What moves in from a script gets a file or a folder of its own, and one line here.
fn main() {
    clone();
    let args: Vec<String> = env::args_os().skip(1).map(|word| settings::logic::lines::text(word.as_bytes())).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        // This call stays as it is: after a change of the panes alone, settings.sh still makes it to the program from before.
        // See dashboard/settings-program.sh.
        ["settings.sh", data, ref words @ ..] => settings::script(data, words),
        ["settings"] | ["settings", "--here" | "--start"] => pane::settings(words.get(1).copied()),
        ["bar"] => print(&usage::bar()),
        ["theme"] => print(&theme::list(&colors::now())),
        ["theme", "claude"] => {
            if let Err(error) = claude_theme::write(&colors::now()) {
                fail(&format!("heel: couldn't write Claude's theme: {error}"))
            }
        }
        ["quiet", ref words @ ..] => quiet::run(words),
        ["status-line", ref words @ ..] => status_line::run(words),
        ["tell", request] => {
            if !herdr::tell(request).is_ok_and(|answer| !answer.is_empty()) {
                exit(1)
            }
        }
        _ => pane::beside_a_coordinator(&words),
    }
}

#[cfg(test)]
#[path = "tests/world.rs"]
mod world;
