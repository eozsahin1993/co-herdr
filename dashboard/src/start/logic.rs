//! What is asked for, and what becomes of it.

use crate::settings::logic::catalog::is_word;

/// What somebody said for this one alone. Else the project's settings count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Given<'a> {
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
}

/// A worker to start.
#[derive(Debug, PartialEq)]
pub struct Worker<'a> {
    /// What its tab is called.
    pub tab: &'a str,
    pub given: Given<'a>,
}

/// None if nobody could know what these words are to say.
pub fn worker<'a>(words: &[&'a str]) -> Option<Worker<'a>> {
    let (tab, mut rest) = words.split_first()?;
    let mut given = Given::default();
    while let [option, value, more @ ..] = rest {
        match *option {
            _ if value.is_empty() => return None,
            "--model" => given.model = Some(value),
            "--effort" => given.effort = Some(value),
            _ => return None,
        }
        rest = more;
    }
    rest.is_empty().then_some(Worker { tab, given })
}

/// One short word, as what its tab is called is also the end of its name.
pub fn is_tab_name(name: &str) -> bool {
    let fits = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.len() <= 15 && name.bytes().all(fits)
}

/// Whether an agent of that name would be taken for a coordinator.
pub fn is_coordinators(name: &str) -> bool {
    name == "coord" || name.ends_with("-coord")
}

/// A lead is called like the folder of its worktree, and its workers like it. herdr's names end at 32 characters, so a long one is cut
/// to fit.
pub fn worker_name(folder: &str, tab: &str) -> String {
    let lead: String = lead_name(folder).chars().take(31 - tab.len()).collect();
    format!("{lead}-{tab}")
}

pub fn lead_name(folder: &str) -> &str {
    folder.trim_end_matches('/').rsplit('/').next().unwrap_or_default()
}

/// What one runs on, in the agent's own words. "" is the agent's own default.
#[derive(Debug, PartialEq)]
pub struct Model {
    pub model: String,
    pub effort: String,
    /// The setting leaves the model to who starts it, and nobody has said one.
    pub is_open: bool,
}

impl Model {
    /// Of what was given or is set. If one of them can't be a name, it's that one.
    pub fn of(model: &str, effort: &str) -> Result<Self, String> {
        if let Some(wrong) = [model, effort].into_iter().find(|word| !word.is_empty() && !is_word(word)) {
            return Err(wrong.to_owned());
        }
        // Said for one topic, `default` is the agent's own where the project has another.
        let own = |word: &str| if word == "default" { String::new() } else { word.to_owned() };
        let is_open = model == "auto";
        Ok(Model { model: if is_open { String::new() } else { own(model) }, effort: own(effort), is_open })
    }
}
