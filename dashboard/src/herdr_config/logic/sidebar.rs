//! The lines for herdr's own sidebar and bar: only names, in the agents list what waits on the user, and below it the leads that
//! work, with a second line that says for what or how long, and the plan limits at the right of the tabs. The report sends what the
//! sidebar shows while it runs, and herdr shows it only with these lines.
//!
//! No line has a color: herdr takes only a fixed one there, which wouldn't follow its theme.

use super::{split, Config};

/// How ours are found.
pub const BEGINS: &str = "# Heel: names only";
const ABOUT: &str =
    "# Heel: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.";
/// The project is behind the lead's name, cut by the report to what that leaves, as herdr would cut both. No machine: herdr
/// has its name on every row once a second one is saved, also with all agents on one, and a rule can't see that.
pub const NAMES: &str = r#"  ["state_icon", { token = "workspace", bold = true }, "$project"],"#;
/// With it came a wider sidebar, so that both names fit. What was there before:
const OLD_NAMES: &str = r#"  ["state_icon", { token = "workspace", bold = true }, { token = "machine", dim = true, rules = [{ equals = "Local", hide = true }] }],"#;
const OLD_WIDTH: &str = "sidebar_width = 28";
pub const WIDTH: &str = "sidebar_width = 32";
/// The report writes the words for state_text and $working, and knows by them that these lines are here. herdr
/// writes state_text in the color its theme has for the agent's status. Its own words for that stay hidden.
/// The comment behind it is for a report from before an update that still runs: it looks for that word here.
pub const STATUS: &str = r#"  [{ token = "state_text", rules = [{ equals = "blocked", hide = true }, { equals = "working", hide = true }, { equals = "done", hide = true }, { equals = "idle", hide = true }] }],  # in place of $need"#;
pub const WORKING: &str = r#"  ["$working"],"#;

pub fn lines() -> String {
    format!(
        r#"{ABOUT}
[ui.sidebar.spaces]
rows = [["state_icon", "workspace"]]

[ui.sidebar.agents]
row_gap = 1
rows = [
{NAMES}
{STATUS}
{WORKING}
]

# A narrow sidebar, the panes' names in their frames, and the plan limits at the
# right of the tabs.
[ui]
{WIDTH}
show_agent_labels_on_pane_borders = true
tab_bar_right = [{{ type = "command", command = "~/.local/bin/heel bar", interval_seconds = 5, timeout_seconds = 4 }}]

# No bar behind the tabs.
[theme.custom]
panel_bg = "reset""#
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Show,
    Write,
    Remove,
    /// Only puts the lines of an earlier Heel right, or only shows how.
    Update {
        is_dry: bool,
    },
}

impl Call {
    pub fn writes(self) -> bool {
        matches!(self, Call::Write | Call::Update { is_dry: false })
    }

    pub fn is_update(self) -> bool {
        matches!(self, Call::Update { .. })
    }
}

/// Else it's the word that it doesn't know.
pub fn call<'a>(words: &[&'a str]) -> Result<Call, &'a str> {
    match words {
        [] => Ok(Call::Show),
        ["--write"] => Ok(Call::Write),
        ["--remove"] => Ok(Call::Remove),
        ["--update"] => Ok(Call::Update { is_dry: false }),
        ["--update", "--dry-run"] => Ok(Call::Update { is_dry: true }),
        ["--write" | "--remove" | "--update", wrong, ..] | [wrong, ..] => Err(wrong),
    }
}

/// What the lines of an earlier Heel lack.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Old {
    /// The row with $need is there, which had fixed colors.
    pub status: bool,
    /// And $working isn't, which goes below it.
    pub working: bool,
    /// The row with the names has the machine, and not the project.
    pub project: bool,
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Not even a word.
    Nothing,
    AreThere,
    /// They're there, but the user changed the row with the names.
    OwnNames,
    /// There are settings of the user's own where ours would go, and maybe lines of a Heel from before all of these.
    OwnSettings {
        has_stage: bool,
    },
    Add,
    Update(Old),
}

pub fn plan(config: &Config, only_ours: bool) -> Plan {
    let has = |text: &str| config.lines().any(|line| !is_comment(line) && line.contains(text));
    let has_project = has(r#""$project""#);
    let old = Old {
        status: has(r#""$need""#),
        working: !has("$working"),
        project: !has_project && config.lines().any(|line| line.trim_end_matches('\r') == OLD_NAMES),
    };
    let is_whole = !old.working && has("state_text");
    if old.status || old.project && is_whole {
        return Plan::Update(Old { working: old.status && old.working, ..old });
    }
    match () {
        () if only_ours => Plan::Nothing,
        () if is_whole && has_project => Plan::AreThere,
        () if is_whole => Plan::OwnNames,
        () if config.lines().any(is_in_the_way) => {
            Plan::OwnSettings { has_stage: config.lines().any(|line| line.contains("$stage")) }
        }
        () => Plan::Add,
    }
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Whether it's a setting in one of the tables that ours would make.
fn is_in_the_way(line: &str) -> bool {
    let line: String = line.chars().filter(|c| !c.is_ascii_whitespace() && !matches!(c, '"' | '\'')).collect();
    let tables = ["[ui]", "[ui.sidebar]", "[ui.sidebar.spaces]", "[ui.sidebar.agents]", "[theme.custom]"];
    let names = ["ui.", "ui=", "theme.", "theme=", "custom.", "custom="];
    tables.iter().chain(&names).any(|one| line.starts_with(one))
}

/// The config with the lines of an earlier Heel put right, and all else as it is. None if they aren't as they were any more.
/// Each line keeps the ending it has.
pub fn updated(config: &Config, old: Old) -> Option<String> {
    let all = split(config.text.as_deref()?);
    let adds_gap = old.working && !has_gap(&all);
    let (mut text, mut found) = (String::new(), 0);
    for line in all {
        let (line, end) = line.strip_suffix('\r').map_or((line, "\n"), |line| (line, "\r\n"));
        let mut say = |line: &str| text.extend([line, end]);
        if line.starts_with(BEGINS) {
            say(ABOUT);
        } else if old.project && line == OLD_NAMES {
            say(NAMES);
        } else if old.project && line == OLD_WIDTH {
            say(WIDTH);
        } else if is_old_status(line) {
            found += 1;
            say(STATUS);
            if old.working {
                say(WORKING);
            }
        } else if line.contains(r#""$need""#) && !is_comment(line) {
            return None; // a line that is not ours any more
        } else {
            say(line);
            if adds_gap && line.starts_with("[ui.sidebar.agents]") {
                say("row_gap = 1");
            }
        }
    }
    (found == usize::from(old.status)).then_some(text)
}

/// `[{ token = "$need", fg = "#f7768e", rules = [{ contains = "review", fg = "#e0af68" }] }],` with any two colors.
fn is_old_status(line: &str) -> bool {
    let color = |text: &'_ str| -> Option<usize> {
        let digits = text.strip_prefix('#')?.find('"')?;
        (digits > 0 && text[1..=digits].bytes().all(|c| c.is_ascii_hexdigit())).then_some(digits + 1)
    };
    let mut rest = line.trim_start();
    for (at, part) in
        [r#"[{ token = "$need", fg = ""#, r#"", rules = [{ contains = "review", fg = ""#, r#"" }] }],"#].into_iter().enumerate()
    {
        let Some(after) = rest.strip_prefix(part) else { return false };
        rest = after;
        if at < 2 {
            let Some(length) = color(rest) else { return false };
            rest = &rest[length..];
        }
    }
    rest.is_empty()
}

/// Whether the agents have a space of the user's own between them.
fn has_gap(lines: &[&str]) -> bool {
    let mut is_agents = false;
    for line in lines {
        if is_table(line) {
            is_agents = line.trim_start().starts_with("[ui.sidebar.agents]");
        }
        if is_agents && super::value_of(line, "row_gap").is_some() {
            return true;
        }
    }
    false
}

/// Its name has no quotes, braces or commas here, as a row of tokens has.
fn is_table(line: &str) -> bool {
    let Some((name, after)) = line.trim_start().strip_prefix('[').and_then(|line| line.split_once(']')) else { return false };
    let after = after.trim_start();
    !name.is_empty() && !name.contains(['"', '{', '}', ',']) && (after.is_empty() || after.starts_with('#'))
}
