//! The lines for herdr's own sidebar and bar: only names, in the agents list what waits on the user, below it the leads that
//! have handed over, and then those that work, each with a second line that says more, and the plan limits at the right of the tabs.
//! The report sends what the sidebar shows while it runs, and herdr shows it only with these lines.
//!
//! No line but the one for a stuck lead has a color: herdr takes only a fixed one there, which doesn't follow its theme.

use super::{ends_a_table, split, Config};

/// How ours are found.
pub const BEGINS: &str = "# Heel: names only";
/// And where they end.
pub const ENDS: &str = "panel_bg";
const ABOUT: &str =
    "# Heel: names only, and under a lead what it waits on you for, that it's ready or stuck, or how long it has worked, while the report runs.";
/// Those of earlier Heels, which had no row for a stuck lead.
const OLD_ABOUTS: [&str; 2] = [
    "# Heel: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.",
    "# Heel: names only, and under a lead what it waits on you for, while the report runs.",
];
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
/// Not in state_text, as the status of a stuck lead is never red. herdr takes no color of its theme here, only a fixed one: this red
/// has a contrast of at least 3 on the background of each of its themes, light and dark, as their own reds have.
pub const STUCK: &str = r##"  [{ token = "$stuck", fg = "#e64553" }],"##;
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
{STUCK}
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
    /// The row with $stuck isn't, which goes right below the one for the status.
    pub stuck: bool,
    /// The row with the names has the machine, and not the project.
    pub project: bool,
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Not even a word.
    Nothing,
    AreThere,
    /// They're there, but the user changed the row with the names, or has none for a stuck lead.
    OwnRows(Old),
    /// There are settings of the user's own where ours would go, and maybe lines of a Heel from before all of these.
    OwnSettings {
        has_stage: bool,
    },
    Add,
    Update(Old),
}

/// What the report sends, for the rows of this Heel and of earlier ones.
const TOKENS: [&str; 5] = [r#""$project""#, r#""$stuck""#, r#""$working""#, r#""$need""#, r#""$stage""#];

/// Whether herdr's bar runs `heel bar`, which only ours does.
pub fn is_in_use(config: &Config) -> bool {
    config.lines().any(runs_our_bar)
}

fn runs_our_bar(line: &str) -> bool {
    line.split('#').next().is_some_and(|line| line.contains("heel bar\"") || line.contains("heel bar'"))
}

/// Whether some of our look is in it, maybe changed: a line that only Heel has.
pub fn is_there(config: &Config) -> bool {
    config.lines().any(is_only_ours)
}

fn is_only_ours(line: &str) -> bool {
    line.starts_with(BEGINS) || runs_our_bar(line) || !is_comment(line) && TOKENS.iter().any(|token| line.contains(token))
}

/// What is left of our look.
pub struct Left<'a> {
    /// All lines that are as in it, or that only Heel has. Some of them anyone may have, such as the width. Without the names of the
    /// tables and the brackets, which do nothing by themselves.
    pub lines: Vec<&'a str>,
    /// Whether it can go as one piece, from the first line of our look to its last: each line in there is as Heel wrote it, no setting
    /// of the user's goes on below in the last table, and nothing of ours is anywhere else.
    pub is_one_piece: bool,
}

/// What was in it `before`, when Heel first changed it, is the user's.
pub fn left<'a>(config: &'a Config, before: &Config) -> Left<'a> {
    let lines = lines();
    let ours: Vec<&str> = lines.lines().chain([OLD_NAMES, OLD_WIDTH]).map(str::trim).collect();
    let theirs: Vec<&str> = if is_there(before) { vec![] } else { before.lines().map(str::trim).collect() };
    let does_nothing = |line: &str| matches!(line, "" | "rows = [" | "]") || is_table(line);
    let is_ours = |line: &&&str| !does_nothing(line) && (is_only_ours(line) || ours.contains(line) && !theirs.contains(line));
    let all: Vec<&str> = config.lines().map(str::trim).collect();
    let left: Vec<&str> = all.iter().filter(is_ours).copied().collect();

    let begin = all.iter().position(|line| line.starts_with(BEGINS));
    let end = all.iter().rposition(|line| line.starts_with(ENDS));
    let piece = begin.zip(end).filter(|(begin, end)| begin < end);
    let is_one_piece = piece.is_some_and(|(begin, end)| {
        let inside = &all[begin..=end];
        // The user may also have put something into a line of ours, such as one more item in the bar.
        let is_as_written = |line: &&str| ours.contains(line) || OLD_ABOUTS.contains(line) || is_old_status(line);
        inside.iter().all(is_as_written)
            && inside.iter().filter(|line| !does_nothing(line)).eq(&left)
            && ends_a_table(&all[end + 1..])
    });
    Left { lines: left, is_one_piece }
}

pub fn plan(config: &Config, only_ours: bool) -> Plan {
    let has = |text: &str| config.lines().any(|line| !is_comment(line) && line.contains(text));
    let is_there = |ours: &str| config.lines().any(|line| line == ours);
    let (status, working) = (has(r#""$need""#), !has("$working"));
    let lacks = Old { project: !has(r#""$project""#), stuck: !has(r#""$stuck""#), ..Old::default() };
    // By the comment, so that one who takes that row out doesn't get it again with the next update.
    let is_before_stuck = config.lines().any(|line| OLD_ABOUTS.contains(&line));
    let stuck = lacks.stuck && (status || is_before_stuck && is_there(STATUS));
    let old = Old { project: lacks.project && is_there(OLD_NAMES), stuck, ..lacks };
    let is_whole = !working && has("state_text");
    if status || (old.project || old.stuck) && is_whole {
        return Plan::Update(Old { status, working: status && working, ..old });
    }
    match () {
        () if only_ours => Plan::Nothing,
        () if is_whole && lacks == Old::default() => Plan::AreThere,
        () if is_whole => Plan::OwnRows(lacks),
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
        if OLD_ABOUTS.contains(&line) {
            say(ABOUT);
        } else if old.project && line == OLD_NAMES {
            say(NAMES);
        } else if old.project && line == OLD_WIDTH {
            say(WIDTH);
        } else if is_old_status(line) {
            found += 1;
            say(STATUS);
            if old.stuck {
                say(STUCK);
            }
            if old.working {
                say(WORKING);
            }
        } else if old.stuck && !old.status && line == STATUS {
            say(STATUS);
            say(STUCK);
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
