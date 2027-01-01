//! Which panes there should be, where a missing one goes, and whether what is in one is ours or nothing.

use crate::shared::pane::{Layout, Pane};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Screen {
    Report,
    Usage,
    /// Only there until the user is done with them.
    Settings,
}

impl Screen {
    pub fn of(name: &str) -> Option<Self> {
        [Screen::Report, Screen::Usage, Screen::Settings].into_iter().find(|screen| screen.name() == name)
    }

    /// Its pane's name, and its word after `heel`.
    pub fn name(self) -> &'static str {
        match self {
            Screen::Report => "report",
            Screen::Usage => "usage",
            Screen::Settings => "settings",
        }
    }
}

/// What herdr didn't do for that one, and why.
pub enum Cant {
    Open(Screen, String),
    Name(Screen, String),
    Start(Screen, String),
    /// It's open, but not above the other one.
    Raise(Screen, String),
}

#[derive(Debug, PartialEq)]
pub struct Call<'a> {
    pub only: Option<Screen>,
    pub place: Where<'a>,
}

/// Beside which coordinator.
#[derive(Debug, PartialEq)]
pub enum Where<'a> {
    /// That of this workspace.
    Here,
    /// The one in whose folder this is run, or else that of this workspace.
    Folder,
    /// A new one, in that pane and that folder.
    Beside { pane: &'a str, folder: &'a str, no_repo: bool },
}

pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    let (place, rest) = match words {
        ["--folder", rest @ ..] => (Where::Folder, rest),
        rest => (Where::Here, rest),
    };
    Some(match (place, rest) {
        (place, []) => Call { only: None, place },
        (place, ["--only", name]) => Call { only: Some(Screen::of(name)?), place },
        (_, ["--only", ..]) => return None,
        (Where::Here, [pane, folder]) => Call { only: None, place: Where::Beside { pane, folder, no_repo: false } },
        (Where::Here, [pane, folder, "--no-repo"]) => Call { only: None, place: Where::Beside { pane, folder, no_repo: true } },
        _ => return None,
    })
}

/// The names of ours that more than one pane has. With them it's not clear which one is meant.
pub fn twice(panes: &[Pane]) -> Vec<&str> {
    let mut count = BTreeMap::new();
    for name in panes.iter().filter_map(|pane| pane.label.as_deref()) {
        *count.entry(name).or_insert(0) += 1;
    }
    count
        .into_iter()
        .filter(|(name, count)| *count > 1 && (*name == "terminal" || Screen::of(name).is_some()))
        .map(|(name, _)| name)
        .collect()
}

/// Whether that command is this screen: heel, its program, or a script that ran it. It was dashboard.py until December 2026, and
/// then heel-panes-<checksum>: one that still runs counts.
pub fn is_screen(command: &str, screen: Screen) -> bool {
    let called = format!(" {}", screen.name());
    command.match_indices(&called).any(|(at, _)| {
        let program = command[..at].strip_suffix(" show").unwrap_or(&command[..at]);
        let build = program.trim_end_matches(|c: char| c.is_ascii_digit() || ('a'..='f').contains(&c));
        let build = build.strip_suffix('-').filter(|_| build.len() < program.len());
        ["dashboard.py", "pane.sh", "show.sh", "/heel"].iter().any(|name| program.ends_with(name))
            || build.is_some_and(|name| name.ends_with("/heel") || name.ends_with("/heel-panes"))
    })
}

/// Whether that line is, from its start to its end, a usual prompt for that folder: the defaults of zsh, bash and Oh My Zsh. With any
/// other, the user has to start the pane.
pub fn is_usual_prompt(line: &str, folder: &str, home: &str) -> bool {
    let below = folder.strip_prefix(home).filter(|_| !home.is_empty());
    let (name, path) = match below {
        Some("") => ("~", "~".to_owned()),
        Some(below) if below.starts_with('/') => (last(folder), format!("~{below}")),
        _ => (last(folder), folder.to_owned()),
    };
    // Whoever, and at which computer: what is after that, or None if there is no such name.
    fn who(line: &str) -> Option<&str> {
        let rest = line.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || "._-".contains(c));
        (rest.len() < line.len()).then_some(rest)
    }
    let who_at = |line| who(who(line)?.strip_prefix('@')?);
    let zsh = || who_at(line)?.strip_prefix(' ')?.strip_prefix(name); // me@mac web %
    let bash_on_mac = || who(who(line)?.strip_prefix(':')?.strip_prefix(name)?.strip_prefix(' ')?); // mac:web me$
    let debian = || who_at(line)?.strip_prefix(':')?.strip_prefix(&path); // me@box:~/web$
    let fedora = || who_at(line.strip_prefix('[')?)?.strip_prefix(' ')?.strip_prefix(name); // [me@box web]$
    let oh_my_zsh = || line.strip_prefix("➜  ")?.strip_prefix(name); // ➜  web git:(main) ✗
    let is_git = |rest: &str| {
        let branch = rest.strip_prefix(" git:(").and_then(|rest| rest.strip_suffix(" ✗").unwrap_or(rest).strip_suffix(')'));
        branch.is_some_and(|branch| !branch.is_empty() && !branch.contains(|c: char| c.is_whitespace() || "()".contains(c)))
    };
    zsh() == Some(" %")
        || bash_on_mac() == Some("$")
        || debian() == Some("$")
        || fedora() == Some("]$")
        || oh_my_zsh().is_some_and(|rest| rest.is_empty() || is_git(rest))
}

fn last(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or_default()
}

/// What a missing pane has no clear place for.
#[derive(Debug, PartialEq)]
pub enum Unclear {
    Zoomed,
    Others,
    Apart,
    Moved,
}

/// The panes still there are in the coordinator's tab, to the right of Claude, in their order from top to bottom. With none left,
/// Claude has the tab to itself.
pub fn is_clear(layout: &Layout, claude: Option<&str>, ours: &[Option<&str>]) -> Result<(), Unclear> {
    let left = claude.and_then(|claude| layout.of(claude));
    let ours: Vec<&str> = ours.iter().copied().flatten().collect();
    let its: Vec<_> = ours.iter().filter_map(|id| layout.of(id)).collect();
    let is_moved = || {
        let is_left = left.is_some_and(|left| its.iter().any(|rect| rect.x < left.x + left.width));
        is_left || !its.windows(2).all(|two| two[0].y < two[1].y)
    };
    match () {
        () if layout.zoomed => Err(Unclear::Zoomed),
        () if ours.is_empty() && (left.is_none() || layout.panes.len() != 1) => Err(Unclear::Others),
        () if its.len() != ours.len() => Err(Unclear::Apart),
        () if is_moved() => Err(Unclear::Moved),
        () => Ok(()),
    }
}

/// The panes in the coordinator's tab, by now.
pub struct Place<'a> {
    pub claude: Option<&'a str>,
    pub terminal: Option<&'a str>,
    pub report: Option<String>,
    pub usage: Option<String>,
}

/// Where a new one opens.
pub struct To<'a> {
    pub beside: &'a str,
    pub direction: &'static str,
    /// What the pane there keeps of its room.
    pub share: f64,
    /// It should be above that one. herdr only opens one below, so the two change places then.
    pub above: bool,
}

impl Place<'_> {
    /// The report gets 70% of the height, or of what a terminal leaves them. Only the pane that makes room changes its size.
    pub fn of(&self, screen: Screen) -> To<'_> {
        let to = |beside, direction, share, above| To { beside, direction, share, above };
        let other = if screen == Screen::Report { &self.usage } else { &self.report };
        match (other, self.terminal) {
            (Some(other), _) => to(other, "down", 0.7, screen == Screen::Report),
            (None, Some(terminal)) => to(terminal, "down", 0.27, false),
            (None, None) => to(self.claude.unwrap_or_default(), "right", 0.55, false),
        }
    }

    pub fn has(&mut self, screen: Screen, pane: String) {
        *(if screen == Screen::Report { &mut self.report } else { &mut self.usage }) = Some(pane);
    }
}

/// What Claude keeps of its height above the settings. 34 rows show all of them and some rules, but Claude keeps at least a third.
pub fn share_above_settings(height: f64) -> f64 {
    let share = if height < 1.0 { 0.5 } else { (1.0 - 36.0 / height).clamp(0.34, 0.7) };
    (share * 100.0).round() / 100.0
}
