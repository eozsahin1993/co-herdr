//! The key that opens the coordinator of the project you're in.

use super::{in_quotes, value_of, Config};

/// The one that Heel would add.
pub const KEY: &str = "prefix+shift+c";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Show,
    Write,
    Remove,
    /// For the installer, in a terminal.
    Ask,
    /// Which one it is, for a sentence.
    Words,
}

pub enum Wrong<'a> {
    TooMany(&'a str),
    Unknown(&'a str),
}

/// Why it can't have the key.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    Cant(super::Cant),
    /// It's another one's already.
    Taken,
    /// herdr doesn't accept the config with it, and says that.
    Refused(String),
    /// Why herdr couldn't even be asked.
    Untried(String),
}

pub fn call<'a>(words: &[&'a str]) -> Result<Call, Wrong<'a>> {
    match words {
        [_, more, ..] => Err(Wrong::TooMany(more)),
        [] | [""] => Ok(Call::Show),
        ["--write"] => Ok(Call::Write),
        ["--remove"] => Ok(Call::Remove),
        ["--ask"] => Ok(Call::Ask),
        ["--words"] => Ok(Call::Words),
        [other] => Err(Wrong::Unknown(other)),
    }
}

/// The plugin's name, as its manifest says.
pub fn plugin(manifest: &str) -> &str {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("id = \"")?.strip_suffix('"').filter(|id| !id.contains('"')))
        .unwrap_or_default()
}

pub fn lines(plugin: &str) -> String {
    format!(
        "# The coordinator of the project you're in: added by Heel.
[[keys.command]]
key = \"{KEY}\"
type = \"plugin_action\"
command = \"{plugin}.open\"
description = \"open the coordinator\""
    )
}

/// Whether some key opens it already, ours or one that the user picked.
pub fn is_there(config: &Config, plugin: &str) -> bool {
    // All keys can also be in one line: command = [{ key = "f5", command = "heel.open" }]
    let named = ['"', '\''].map(|quote| format!("{quote}{plugin}.open{quote}"));
    let set = |line: &str| line.trim_start().split(" #").next().filter(|line| !line.starts_with('#')).map(str::to_owned);
    config.lines().filter_map(set).any(|line| named.iter().any(|one| line.contains(one)))
}

fn opens(line: &str, plugin: &str) -> bool {
    value_of(line, "command").and_then(in_quotes).is_some_and(|command| command.strip_suffix(".open") == Some(plugin))
}

/// That one, as it's written in the config. None if it's written in some other way.
pub fn its(config: &Config, plugin: &str) -> Option<String> {
    let (mut key, mut is_ours) = (None, false);
    for line in config.lines() {
        if line.trim_start().starts_with('[') {
            if is_ours && key.is_some() {
                break;
            }
            (key, is_ours) = (None, false);
        } else if let Some(value) = value_of(line, "key") {
            key = in_quotes(value).filter(|key| !key.is_empty());
        } else if value_of(line, "command").is_some() {
            is_ours = opens(line, plugin);
        }
    }
    key.filter(|_| is_ours).map(str::to_owned)
}

/// As the user presses it, with the prefix of their config.
pub fn as_pressed(key: &str, config: &Config) -> String {
    let Some(rest) = key.strip_prefix("prefix+") else { return key.to_owned() };
    let prefix = config.lines().find_map(|line| in_quotes(value_of(line, "prefix")?).filter(|prefix| !prefix.is_empty()));
    format!("{}, then {rest}", prefix.unwrap_or("ctrl+b"))
}

/// What herdr says of a config with the key.
pub fn refused(why: String) -> No {
    if why.contains(&format!("{KEY}: ")) {
        No::Taken
    } else {
        No::Refused(why)
    }
}

pub fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes")
}
