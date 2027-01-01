//! Heel's program: the live panes beside a coordinator, drawn from local data only, without Claude or tokens, and what else Heel's
//! scripts call it for. Not the command `heel`: that's bin/heel, a script.
//!
//!     heel report [--no-repo] [--once|--chat]   this repo's topics, from herdr and gh
//!     heel usage [--no-repo] [--once|--chat]    the plan limits, and tokens today per topic
//!     heel settings [--here|--start|--chat]     the settings, as a table to change: see bin/heel for the flags
//!     heel show <one of these> <flag>...        the same, for dashboard/show.sh
//!     heel bar                                  one line for herdr's own bar: the plan limits
//!     heel theme                                the colors, each by its name, for a script that shows some
//!     heel theme claude                         writes the Claude Code theme that fits herdr's
//!     heel layout <words>...                    the panes beside a coordinator, for dashboard/open.sh
//!     heel order <workspace>                    general and the coordinator first in herdr's sidebar, for
//!                                               skills/heel-kickoff/order.sh
//!     heel queue <words>...                     the topics that wait for a place, for skills/heel-kickoff/queue.sh
//!     heel hook [begun|waited <mark>]           writes down the turns of a lead or a worker, for skills/heel-watch/hook.sh
//!     heel handover <state>                     a lead hands over, for skills/heel-watch/handover.sh
//!     heel tell-agent <agent> <text>            tells it that, for skills/heel-watch/tell-agent.sh
//!     heel wait-agent <agent> <words>...        waits until its turn is over, for skills/heel-watch/wait-agent.sh
//!     heel listen [<branch>...]                 waits for whatever comes first of all leads, for skills/heel-watch/listen.sh
//!     heel answer <agent> <answer>              the user's answer to its question, for skills/heel-watch/answer.sh
//!     heel watch-ci <branch>...                 waits until CI has finished on one, for skills/heel-watch/watch-ci.sh
//!     heel quiet                                each lead, to read or to wait for, for skills/heel-watch/quiet.sh
//!     heel help [<command>]                     what bin/heel says of a command and its flags, for bin/help.sh
//!     heel resume <words>...                    brings sessions back after a restart of herdr, for bin/heel
//!     heel open [<folder>]                      goes to a project's coordinator, or starts one, for bin/heel
//!     heel start-coordinator [<word>]           what /heel does, for skills/heel/start.sh
//!     heel init <words>...                      starts a project's coordinator, and what it needs for that, for bin/heel
//!     heel coordinator <name> <words>...        starts one of that name: `heel <name>`, for bin/heel
//!     heel sidebar [<flag>]                     the lines in herdr's config for Heel's look, for dashboard/sidebar.sh
//!     heel key [<flag>]                         the key in herdr's config that opens the coordinator, for bin/heel
//!     heel guard                                Claude Code's hook for coordinators, for bin/guard.sh
//!     heel topic <branch> <words>...            what the user said about a topic, for skills/heel-watch/topic.sh
//!     heel waiting <words>...                   what waits for another topic or a place, for skills/heel-watch/waiting.sh
//!     heel may-merge <branch> <commit>          whether it may be merged now, for skills/heel-watch/may-merge.sh
//!     heel start-lead <words>...                the lead of a topic, for skills/heel-kickoff/start-lead.sh
//!     heel start-worker <words>...              a lead's worker, for skills/heel-kickoff/start-worker.sh
//!     heel review <words>...                    what a reviewer reads, and its verdict, for skills/heel-review/review.sh
//!     heel review-hook                          ends a review in Claude Code, for skills/heel-review/hook.sh
//!     heel reviewing [<word>]                   says that nobody has to call that any more, for reviewing.sh there
//!     heel sweep <words>...                     which topics are finished, and their removal, for
//!                                               skills/heel-cleanup/sweep.sh
//!     heel sweep-loop.sh <words>...             the same every hour, for skills/heel-cleanup/sweep-loop.sh
//!     heel cleanup <words>...                   what /heel cleanup says and does, for skills/heel/cleanup.sh
//!     heel status-line                          Claude Code's status line, for dashboard/status-line.sh
//!     heel install <clone> <words>...           links that clone of Heel into place, for install.sh
//!     heel version <clone>                      what `heel --version` says of that clone of Heel
//!     heel update <clone> <words>...            gets the latest version into it: `heel update`
//!     heel uninstall <clone> <words>...         takes away what an install put in place: `heel uninstall`
//!     heel get <folder> <clone> <words>...      gets Heel and what it needs, for get.sh: with a folder for temporary files, and the
//!                                               clone that get.sh is in, if any
//!     heel settings.sh <folder> <words>...      what skills/heel-settings/settings.sh does with those words, for the
//!                                               settings in that folder
//!
//! The first four are about the folder that they run in, or the coordinator whose workspace this is. --no-repo is for a coordinator
//! without a code repository. --once prints one frame and ends. --chat prints the same as a short Markdown list, to post in a chat and
//! read on a phone, and opens its pane beside the coordinator.

// What is special about one kind of agent is in there.
#[path = "../../agents/mod.rs"]
mod agents;
mod answer;
mod ask;
mod bell;
mod cleanup;
mod colors;
mod coordinator;
mod get;
mod go;
mod guard;
mod handover;
mod help;
mod herdr_config;
mod hook;
mod hourly;
mod init;
mod install;
mod installed;
mod layout;
mod lead;
mod listen;
mod may_merge;
mod open;
mod order;
mod pane;
mod press;
mod queue;
mod quiet;
mod repo;
mod report;
mod resume;
mod review;
mod settings;
mod shared;
mod show;
mod shown;
mod start;
mod status_line;
mod sweep;
mod system;
mod tell_agent;
mod text;
mod time;
mod topic;
mod ui;
mod uninstall;
mod update;
mod usage;
mod version;
mod wait_agent;
mod waiting;
mod watch_ci;

use agents::claude_theme;
use init::By;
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
        // That of the tests can be anywhere, as where several clones are built into one folder.
        #[cfg(test)]
        let program = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap_or(program);
        let clone = program.ancestors().find(|folder| folder.is_absolute() && folder.join("bin/installed.sh").is_file());
        clone.or(program.parent()).unwrap_or(Path::new("/")).to_owned()
    })
}

/// The folder of Heel's own files.
pub fn data() -> &'static str {
    looked_up().unwrap_or_else(|why| fail(why))
}

/// The same, for what goes on without it.
pub fn known_data() -> Option<&'static str> {
    looked_up().ok()
}

/// That's done once, and else it's why there is none.
fn looked_up() -> Result<&'static str, &'static str> {
    #[cfg(test)]
    if let Some(data) = world::data() {
        return Ok(data); // never the real one, and the tests' program is in no clone's dashboard/bin/
    }
    static DATA: OnceLock<Result<String, String>> = OnceLock::new();
    let folder = DATA.get_or_init(|| installed::folder().map(|folder| folder.to_string_lossy().into_owned()));
    folder.as_deref().map_err(String::as_str)
}

/// Where the scripts and the panes remember things.
pub fn state() -> PathBuf {
    Path::new(data()).join("state")
}

pub fn print(text: &str) {
    let _ = writeln!(io::stdout(), "{text}"); // to a pipe that is gone: nobody reads it
}

/// The same where errors go. That can be gone too, as with a window that is closed: then `eprintln!` would break this off halfway.
pub fn warn(text: &str) {
    #[cfg(test)]
    if world::hears_on_the_side(text) {
        return;
    }
    let _ = writeln!(io::stderr(), "{text}");
}

/// Ends it, with what went wrong.
pub fn fail(text: &str) -> ! {
    warn(text);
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
        ["report" | "usage" | "settings", ..] => show::run(&words),
        ["show", ref words @ ..] => show::run(words),
        ["bar"] => print(&usage::bar()),
        ["theme"] => print(&theme::list(&colors::now())),
        ["theme", "claude"] => {
            if let Err(error) = claude_theme::write(&colors::now()) {
                fail(&format!("heel: couldn't write Claude's theme: {error}"))
            }
        }
        ["guard"] => guard::run(),
        ["help", ref words @ ..] => help::run(words),
        ["resume", ref words @ ..] => resume::run(words),
        ["open", ref words @ ..] => open::run(words),
        ["start-coordinator", ref words @ ..] => open::skill(words),
        ["init", ref words @ ..] => init::run(By::Init, words),
        ["install", here, ref words @ ..] => install::run(here, words),
        ["version" | "update" | "uninstall"] => exit(0), // bin/heel asks whether this knows the word
        ["version", clone, ref words @ ..] => version::run(clone, words),
        ["update", clone, ref words @ ..] => update::run(clone, words),
        ["uninstall", clone, ref words @ ..] => uninstall::run(clone, words),
        ["get"] => exit(0), // get.sh asks whether this knows the word
        ["get", temp, mine, ref words @ ..] => get::run(temp, mine, words),
        ["coordinator", ref words @ ..] => init::run(By::Name, words),
        ["sidebar", ref words @ ..] => herdr_config::run_sidebar(words),
        ["key", ref words @ ..] => herdr_config::run_key(words),
        ["order", ref words @ ..] => order::run(words),
        ["queue", ref words @ ..] => queue::run(words),
        ["hook", ref words @ ..] => hook::run(words),
        ["quiet", ref words @ ..] => quiet::run(words),
        ["status-line", ref words @ ..] => status_line::run(words),
        ["handover", ref words @ ..] => handover::run(words),
        ["tell-agent", ref words @ ..] => tell_agent::run(words),
        ["listen", ref branches @ ..] => listen::run(branches),
        ["wait-agent", ref words @ ..] => wait_agent::run(words),
        ["answer", ref words @ ..] => answer::run(words),
        ["watch-ci", ref branches @ ..] => watch_ci::run(branches),
        ["topic", ref words @ ..] => topic::run(words),
        ["waiting", ref words @ ..] => waiting::run(words),
        ["may-merge", ref words @ ..] => may_merge::run(words),
        ["review", ref words @ ..] => review::run(words),
        ["review-hook"] => review::hook(),
        ["reviewing", ref words @ ..] => review::around(words),
        ["start-lead", ref words @ ..] => lead::run(words),
        ["start-worker", ref words @ ..] => start::worker(words),
        ["sweep", ref words @ ..] => sweep::run(words),
        ["cleanup", ref words @ ..] => cleanup::run(words),
        ["sweep-loop.sh", ref words @ ..] => hourly::run(words),
        ["layout", ref words @ ..] => layout::run(words),
        _ => fail("usage: heel report|usage [--no-repo] [--once|--chat]"),
    }
}

#[cfg(test)]
#[path = "tests/starter.rs"]
mod starter;
#[cfg(test)]
#[path = "tests/world.rs"]
mod world;
