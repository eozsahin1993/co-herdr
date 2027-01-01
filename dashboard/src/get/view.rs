//! What get.sh says.

use super::logic::{How, Tool};
use std::fmt::Display;

pub const USAGE: &str = "usage: get.sh [--yes] [--dry-run] [--main | --here] [--plugin]";
pub const HELLO: &str = "\nHeel: herdr manages your agents. Heel manages your tasks.\n";
pub const LOOKING: &str = "looking at what you have";
pub const NEWER: &str = "looking for a newer version";
pub const ONLY_A_LOOK: &str = "Only a look: nothing was changed.";
pub const UNCHANGED: &str = "Nothing was changed.";
pub const GO_AHEAD: &str = "Go ahead? [Y/n] ";
pub const Y_OR_N: &str = "Please type y or n.";
pub const STOPPED: &str = "\nStopped. Nothing was changed.";
pub const STOPPED_HALFWAY: &str = "\nStopped. Run the same command again, and it goes on from there.";
pub const LINKED: &str = "linked in";
pub const LINKS: &str = "linking it in";
pub const PLUGIN: &str = "the plugin in herdr";
pub const HOOK: &str = "herdr's hook";
pub const WELCOME: &str = "herdr's welcome screen";
pub const WELCOME_IS_OFF: &str = "herdr's welcome screen is off";
pub const ON_PATH: &str = "PATH, from your next terminal window on";
pub const APPLE_ASKS: &str = "Apple asks in a window of its own: click Install there.";
pub const WAITS_FOR_APPLE: &str = "waiting for Apple's installer (to stop: Ctrl-C)";

// --- What stops it. A line each: why, and what to do ---

pub const NO_HOME: &str = "Heel: HOME isn't set to a folder";
pub const NOT_IN_HEEL: &str = "--here is for the get.sh in a folder with Heel in it. Nothing was changed.";
pub const OFFLINE: &str = "Can't reach GitHub, so nothing was changed. Are you online?\nThen run the same command again.";
pub const NO_TERMINAL: &str = "There is no terminal to ask you in, so nothing was changed.\n\
                               To go ahead without being asked, add --yes: curl ... | bash -s -- --yes";

pub fn is_elsewhere(clone: &str, mine: &str) -> String {
    format!("Heel is in {clone} already. Nothing was changed.\nTo use the one in {mine} instead: {mine}/install.sh --main")
}

pub fn is_in_the_way(place: &str) -> String {
    format!("{place} is where Heel goes, but something else is there. Nothing was changed.\nMove it away, then run this again.")
}

pub fn other_claude_folder(folder: &str) -> String {
    format!(
        "Your Claude Code keeps its files in {folder} (CLAUDE_CONFIG_DIR), and Heel only works with ~/.claude. Nothing was changed."
    )
}

/// `how`: the command for it, None if that isn't known.
pub fn no_git(is_mac: bool, how: Option<&str>) -> String {
    let how = match how {
        _ if is_mac => "xcode-select --install   # at the Mac's own screen: it asks in a window",
        Some(how) => how,
        None => "with your system's package manager",
    };
    format!(
        "git is missing, and only your system can install it. Nothing was changed. Install it:\n\n    {how}\n\nThen run the same command again."
    )
}

/// What went wrong in a step, with the end of what it said.
pub fn failed(what: &str, said: &str) -> String {
    let lines: Vec<&str> = said.trim_end().lines().collect();
    let last: String = lines[lines.len().saturating_sub(12)..].iter().map(|line| format!("    {line}\n")).collect();
    format!(
        "\n✗ {what} didn't work. The last it said:\n\n{last}\nWhat was done before this stays. Once it's sorted out, run the same \
         command again: it goes on from there.\nBy hand instead: https://github.com/eozsahin1993/herdr-heel/blob/main/docs/install.md"
    )
}

// --- The plan ---

/// a, b and c
pub fn list<T: Display>(all: &[T]) -> String {
    match all {
        [] => String::new(),
        [one] => one.to_string(),
        [first @ .., last] => {
            format!("{} and {last}", first.iter().map(T::to_string).collect::<Vec<_>>().join(", "))
        }
    }
}

pub fn name(tool: Tool) -> &'static str {
    if tool == Tool::Claude {
        "Claude Code"
    } else {
        tool.command()
    }
}

pub fn gets(how: &How, bin: &str) -> String {
    let names = |tools: &[Tool]| list(&tools.iter().map(|tool| name(*tool)).collect::<Vec<_>>());
    match how {
        How::Claude => "get Claude Code, with its own installer from claude.ai".to_owned(),
        How::Git => "get git, with Apple's own installer: it asks you once more, in its window".to_owned(),
        How::Herdr => format!("get herdr, with its own installer from herdr.dev, in {bin}"),
        How::Brew(tools) => format!("get {}, with Homebrew", names(tools)),
        How::Released(tools) => format!("get {}, as released on GitHub, in {bin}", names(tools)),
    }
}

pub fn puts_heel(version: &str, place: &str) -> String {
    format!("put Heel {version} in {place}")
}

pub fn links_new(bin: &str) -> String {
    format!("link it in: the command heel in {bin}, its skills in ~/.claude, and a folder for your settings")
}

pub fn links(version: &str, clone: &str, bin: &str) -> String {
    format!("link {version} in, from {clone}: the command heel in {bin}, its skills in ~/.claude, and a folder for your settings")
}

pub const ADDS_HOOK: &str = "add herdr's hook to Claude Code's settings, ~/.claude/settings.json";
pub const ADDS_PLUGIN: &str = "add it to herdr as a plugin, so that coordinators come back by themselves after a restart";
pub const OLD_HERDR: &str =
    "Your herdr can't say whether its hook for Claude Code is there. It may be older than Heel needs, which is \
                             tested with 0.9.5: update herdr then, and run this again.";

pub fn skips_welcome(config: &str) -> String {
    format!("turn off herdr's welcome screen, in {config}")
}

pub fn adds_to_path(bin: &str, file: &str) -> String {
    format!("put {bin} on your PATH, with a line in {file}")
}

pub fn unknown_shell(bin: &str, shell: &str) -> String {
    let shell = if shell.is_empty() { String::new() } else { format!(", {shell}") };
    format!("For heel alone to work, put {bin} on the PATH of your shell{shell}.")
}

pub fn cant_write_shell_file(file: &str, line: &str) -> String {
    format!("For heel alone to work, add this to your shell's settings, as {file} can't be written: {line}")
}

/// All of it, as the user is asked for a yes to.
pub fn plan(have: &[String], will: &[String], with_brew: bool, notes: &[String]) -> String {
    let mut all = String::new();
    if !have.is_empty() {
        all += &format!("You have:  {}\n", list(have));
    }
    all += "This will:\n";
    for (at, one) in will.iter().enumerate() {
        all += &format!("  {}. {one}\n", at + 1);
    }
    all += "No sudo, and nothing you have is upgraded";
    all += if with_brew { ", except by Homebrew: itself, and what these need.\n" } else { ".\n" };
    for note in notes {
        all += &format!("\n{note}\n");
    }
    all
}

// --- How it goes ---

pub fn done(what: &str) -> String {
    format!("✓ {what}")
}

/// Such as "herdr 0.9.5", or only its name if it doesn't say its version.
pub fn versioned(what: &str, number: Option<&str>) -> String {
    number.map_or_else(|| what.to_owned(), |number| format!("{what} {number}"))
}

pub fn by_brew(tool: Tool) -> String {
    format!("{}, with Homebrew", name(tool))
}

pub fn wrong_sum(name: &str) -> String {
    format!("the checksum of {name} is wrong, so it wasn't installed")
}

pub const APPLE_TOOK_TOO_LONG: &str = "Apple's command line tools, which git comes with, aren't there after an hour";

pub fn elsewhere_for_apple(folder: &str) -> String {
    format!("Apple's tools are there, but this Mac looks for them in {folder}. To correct that: sudo xcode-select --reset")
}

pub fn no_plugin(said: &str) -> String {
    format!("  herdr didn't take the plugin, so coordinators don't come back by themselves. It said: {said}")
}

pub fn all_there(have: &[String]) -> String {
    format!("Everything is there: {}.", list(have))
}

// --- A newer version ---

pub fn asks_to_update(now: &str, clone: &str, newest: &str) -> String {
    format!("Heel {now} is here already, in {clone}, and {newest} is out. Update it? [Y/n] ")
}

pub fn is_out(now: &str, clone: &str, newest: &str) -> String {
    format!("Heel {now} is here, in {clone}, and {newest} is out. To update it: heel update")
}

pub const STAYS: &str = "It stays at its version. To update it later: heel update";

pub fn cant_update(why: &str) -> String {
    let why = why.strip_prefix("heel: ").unwrap_or(why);
    format!("  The update didn't work: {}", why.replacen(": see above", "", 1))
}

// --- What to do next ---

/// The one thing to do now, in a form that works in this window.
pub fn next(run: &str, project: Option<&str>) -> String {
    match project {
        Some(project) => format!("Next, for the project in this folder:\n\n    {run} init {project}"),
        None => format!("Next, with the path of your project:\n\n    {run} init ~/code/website"),
    }
}

pub fn logged_out(gh: &str) -> String {
    format!("gh isn't logged in yet, and pull requests and CI go through it. To log in: {gh} auth login")
}

/// The same for whoever got it as a plugin. `key`: what to press, if there is one.
pub fn next_in_herdr(run: &str, key: Option<&str>) -> String {
    let how = key.map_or_else(|| format!("type {run} open"), |key| format!("press {key}"));
    format!("Ready. In herdr, go to a pane in your project, and:\n\n    {how}")
}
