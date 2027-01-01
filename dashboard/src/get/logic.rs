//! What is missing on a machine, and what gets it there.

use std::path::Path;

#[derive(Debug, Default, PartialEq)]
pub struct Call {
    pub yes: bool,
    pub dry: bool,
    /// Heel's main instead of its latest release.
    pub main: bool,
    /// The Heel that get.sh is in, as it is.
    pub here: bool,
    /// herdr runs it, for its plugin.
    pub plugin: bool,
}

/// None for words that it doesn't know.
pub fn call(words: &[&str]) -> Option<Call> {
    let mut call = Call::default();
    for word in words {
        match *word {
            "--yes" | "-y" => call.yes = true,
            "--dry-run" => call.dry = true,
            "--main" => call.main = true,
            "--here" => call.here = true,
            "--plugin" => call.plugin = true,
            _ => return None,
        }
    }
    Some(call)
}

/// What Heel needs beside itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Claude,
    Herdr,
    Gh,
    Git,
    Jq,
}

impl Tool {
    pub const ALL: [Tool; 5] = [Tool::Claude, Tool::Herdr, Tool::Gh, Tool::Git, Tool::Jq];

    pub fn command(self) -> &'static str {
        match self {
            Tool::Claude => "claude",
            Tool::Herdr => "herdr",
            Tool::Gh => "gh",
            Tool::Git => "git",
            Tool::Jq => "jq",
        }
    }
}

/// How a tool gets there that is missing.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// With the installer of whoever makes it.
    Claude,
    Herdr,
    /// With Apple's.
    Git,
    /// With Homebrew, those.
    Brew(Vec<Tool>),
    /// As released on GitHub, those.
    Released(Vec<Tool>),
}

/// What decides that.
pub struct Machine {
    pub is_mac: bool,
    /// Homebrew is there, and this user may install with it.
    pub has_brew: bool,
    /// There is somebody to ask.
    pub has_terminal: bool,
    /// They sit somewhere else.
    pub is_remote: bool,
}

/// None if git is missing and only the system can install it: that needs the user's password, or on a Mac someone at its screen.
/// git comes before the rest, which can do without Apple's window.
pub fn how(missing: &[Tool], on: &Machine) -> Option<Vec<How>> {
    let is_missing = |tool| missing.contains(&tool);
    let but_claude: Vec<Tool> = missing.iter().copied().filter(|tool| *tool != Tool::Claude).collect();
    let mut all = vec![];
    if is_missing(Tool::Claude) {
        all.push(How::Claude);
    }
    if but_claude.is_empty() {
        return Some(all);
    }
    if on.has_brew {
        all.push(How::Brew(but_claude));
        return Some(all);
    }
    if is_missing(Tool::Git) {
        if !on.is_mac || on.is_remote || !on.has_terminal {
            return None;
        }
        all.push(How::Git);
    }
    if is_missing(Tool::Herdr) {
        all.push(How::Herdr);
    }
    let released: Vec<Tool> = but_claude.into_iter().filter(|tool| matches!(tool, Tool::Gh | Tool::Jq)).collect();
    if !released.is_empty() {
        all.push(How::Released(released));
    }
    Some(all)
}

/// The command that installs git on a Linux, by the package manager that it has.
pub fn installs_git(has: impl Fn(&str) -> bool, is_root: bool) -> Option<String> {
    let all: [(&str, &[&str]); 5] = [
        ("apt-get", &["apt-get update", "apt-get install -y git"]),
        ("dnf", &["dnf install -y git"]),
        ("pacman", &["pacman -S git"]),
        ("zypper", &["zypper install git"]),
        ("apk", &["apk add git"]),
    ];
    let (_, commands) = all.iter().find(|(manager, _)| has(manager))?;
    let sudo = if is_root { "" } else { "sudo " };
    Some(commands.iter().map(|command| format!("{sudo}{command}")).collect::<Vec<_>>().join(" && "))
}

/// The tag at the end of the address that a project's latest release goes on to, such as v2.108.0 or jq-1.8.2.
pub fn tag_of(address: &str) -> Option<&str> {
    let (_, tag) = address.rsplit_once("/tag/")?;
    let number = tag.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let number = number.strip_prefix('-').unwrap_or(number);
    let number = number.strip_prefix('v').unwrap_or(number);
    let parts: Vec<&str> = number.split('.').collect();
    let is_number = |part: &&str| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit());
    ((2..=3).contains(&parts.len()) && parts.iter().all(is_number)).then_some(tag)
}

/// The checksum of that file in such a list: a line for each, with the checksum in front.
pub fn sum_of<'a>(name: &str, list: &'a str) -> Option<&'a str> {
    let its = list.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let (sum, file) = (words.next()?, words.next()?);
        (file.strip_prefix('*').unwrap_or(file) == name).then_some(sum)
    });
    its.filter(|sum| sum.len() == 64)
}

/// The number of the version that a tool prints in its first line.
pub fn number_in(said: &str) -> Option<&str> {
    let line = said.lines().next()?;
    let from = &line[line.find(|c: char| c.is_ascii_digit())?..];
    Some(&from[..from.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(from.len())])
}

/// The release that `heel --version` says it is, without a v. None if it's anything else, such as a commit after one.
pub fn release(said: &str) -> Option<&str> {
    let number = said.trim_end().strip_prefix("Heel ")?;
    (!number.is_empty() && number.bytes().all(|c| c.is_ascii_digit() || c == b'.')).then_some(number)
}

/// Whether a folder has the name of one for a clone that isn't whole yet: the number of the run, and another one.
pub fn is_half(name: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    let numbers = name.strip_prefix("heel.new.").and_then(|rest| rest.split_once('-'));
    numbers.is_some_and(|(run, n)| is_number(run) && is_number(n))
}

/// Whether a version is after that one.
pub fn is_newer(version: &str, than: &str) -> bool {
    let parts = |version: &str| version.split('.').map(|part| part.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(version) > parts(than)
}

/// What git has warned of, in all that an update said.
pub fn warnings(said: &str) -> Vec<&str> {
    said.lines().filter(|line| line.starts_with("warning: ") || line.starts_with("error: ")).collect()
}

/// The value of `id` in the plugin's manifest.
pub fn plugins_id(manifest: &str) -> Option<&str> {
    manifest.lines().find_map(|line| line.strip_prefix("id = \"")?.strip_suffix('"'))
}

/// The file that a shell reads in each new window of the terminal.
#[derive(Debug, PartialEq)]
pub enum ShellFile {
    /// In that folder: ZDOTDIR, or home.
    Zsh,
    /// In the folder for settings.
    Fish,
    /// At home, by that name.
    Bash(&'static str),
}

/// None for a shell that isn't known here. `is_there`: whether that file is at home. A Mac's windows are login shells, which read the
/// first of three files, so a new one would hide the next.
pub fn shell_file(shell: &str, is_mac: bool, is_there: impl Fn(&str) -> bool) -> Option<ShellFile> {
    match shell.rsplit('/').next()? {
        "zsh" => Some(ShellFile::Zsh),
        "fish" => Some(ShellFile::Fish),
        "bash" if !is_mac => Some(ShellFile::Bash(".bashrc")),
        "bash" => {
            let first = [".bash_profile", ".bash_login", ".profile"].into_iter().find(|name| is_there(name));
            Some(ShellFile::Bash(first.unwrap_or(".bash_profile")))
        }
        _ => None,
    }
}

/// Whether such a file puts ~/.local/bin on the PATH already.
pub fn puts_on_path(text: &str) -> bool {
    // A `#` within a word begins no comment.
    let comment = |line: &str| {
        let begins = |at: usize| line[..at].chars().next_back().is_none_or(char::is_whitespace);
        line.match_indices('#').map(|(at, _)| at).find(|at| begins(*at))
    };
    let does = |line: &str| {
        let line = &line[..comment(line).unwrap_or(line.len())];
        line.contains(".local/bin") && (line.contains("PATH") || line.contains("fish_add_path"))
    };
    text.lines().any(does)
}

/// The line that does.
pub fn path_line(file: &Path) -> &'static str {
    if file.extension().is_some_and(|ending| ending == "fish") {
        "fish_add_path \"$HOME/.local/bin\""
    } else {
        "export PATH=\"$HOME/.local/bin:$PATH\""
    }
}

/// What someone answers who is asked for a yes: only Enter is one too. None if it's neither yes nor no.
pub fn is_yes(answer: &str) -> Option<bool> {
    match answer.trim().to_ascii_lowercase().as_str() {
        "" | "y" | "yes" => Some(true),
        "n" | "no" => Some(false),
        _ => None,
    }
}

/// The lines of an install that whoever ran this should see: what it moved out of the way, and what it couldn't do. The rest of its
/// notes are steps of this one, or of `heel init`.
pub fn worth_saying(log: &str) -> impl Iterator<Item = &str> {
    const BEGINS: [&str; 7] = ["version ", "kept ", "missing ", "note ", "removed ", "moved ", "         "];
    const OF_OTHERS: [&str; 3] = ["gh isn't logged in", "integration for Claude Code", "isn't on your PATH"];
    let begins = |line: &&str| BEGINS.iter().any(|begin| line.starts_with(begin));
    log.lines().filter(begins).filter(|line| !OF_OTHERS.iter().any(|of| line.contains(of)))
}
