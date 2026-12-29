//! All that the table of `heel settings` shows (table.rs), and as `settings.sh table` prints it.

use crate::settings::agents::Agents;
use crate::settings::catalog::{Key, KEYS};
use crate::settings::files::{In, Result};
use crate::settings::lines::as_items;
use crate::settings::Settings;
use std::fmt::{self, Display, Formatter};

/// One value that a setting can have.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    /// As the user knows it.
    pub shown: String,
    pub help: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// The setting, or for the tool of a role, which there is no setting for, "Lead tool".
    pub key: String,
    /// What it's called, and for a role its tool, model or effort.
    pub label: String,
    pub part: String,
    /// The project's own value, and the one for all projects.
    pub own: Option<String>,
    pub shared: Option<String>,
    /// How the item below its line starts, in each of the two files.
    pub below: (String, String),
    pub default: String,
    /// `own-wrong` and `shared-wrong` for a value that it can't have, `restart` if a change counts only after one, `alone` for
    /// what is set in each project, and `own-more` and `shared-more` for a line that says more than a value, which stays
    /// whatever the value.
    pub flags: Vec<String>,
    pub when: String,
    /// What it can be, in words.
    pub values: String,
    /// With one, it's only shown.
    pub choices: Vec<Choice>,
    /// What else can be typed, and the help for that.
    pub typed: Option<(String, String)>,
    /// The help for a value that has none of its own.
    pub help: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    /// Those that it depends on.
    pub files: Vec<String>,
    /// None outside a project: there are only the settings for all of them then.
    pub project: Option<String>,
    pub rows: Vec<Row>,
    /// The user's own, and whether each is for all projects.
    pub rules: Vec<(bool, String)>,
}

impl Content {
    pub fn of(settings: &Settings) -> Result<Self> {
        let files = &settings.files;
        let all = settings.is_shared;
        let mut content = Content {
            files: [&files.shared, &files.own, &files.notes].map(String::clone).to_vec(),
            project: (!all).then(|| files.project.clone()),
            ..Content::default()
        };
        for key in KEYS {
            if key == Key::Agent {
                continue; // the roles have it
            }
            content.rows.extend(tool(settings, key)?);
            content.rows.push(row(settings, key)?);
        }
        let rules = [(true, files.said(In::Shared)?.rules(true)), (false, files.said(In::Notes)?.rules(false))];
        for (all, rules) in rules {
            content.rules.extend(as_items(&rules).into_iter().map(|rule| (all, rule[2..].to_owned())));
        }
        Ok(content)
    }
}

/// The line above a role's model: the program that it runs in. Only one works so far, so there is nothing to choose.
fn tool(settings: &Settings, key: Key) -> Result<Option<Row>> {
    use crate::settings::catalog::Role::{Coordinator, Lead, Worker};
    let Key::Model(role) = key else { return Ok(None) };
    let on = settings.runs_on(role)?;
    let tool = Agents::tool(&on);
    let runs = match role {
        Coordinator => "the coordinator runs",
        Lead => "leads run",
        Worker => "workers run",
    };
    let help = format!("The program that {runs} in. {tool} is the only one that works so far.");
    Ok(Some(Row {
        key: format!("{} tool", role.name()),
        label: role.name().to_owned(),
        part: "tool".to_owned(),
        default: tool.to_owned(),
        choices: vec![Choice { value: tool.to_owned(), shown: tool.to_owned(), help }],
        ..Row::default()
    }))
}

fn row(settings: &Settings, key: Key) -> Result<Row> {
    let mut flags = Vec::new();
    let mut set = |file: In, name: &str| -> Result<(Option<String>, String, bool)> {
        let value = settings.counts(file, key)?;
        let wrong = !value.is_empty() && !key.allows(&value);
        if wrong {
            flags.push(format!("{name}-wrong"));
        }
        let place = settings.files.said(file)?.place(key);
        Ok(((!value.is_empty()).then_some(value), place.below, place.more))
    };
    let nothing = (None, String::new(), false);
    let (own, below_own, more_own) = if settings.is_shared { nothing.clone() } else { set(In::Own, "own")? };
    let (shared, below_shared, more_shared) = set(In::Shared, "shared")?;
    // Who merges isn't taken from the file for all projects, whatever it says there.
    let shared = shared.filter(|_| key != Key::Merge);
    flags.retain(|flag| key != Key::Merge || flag != "shared-wrong");
    let (when, restarts) = key.when();
    for (is, flag) in [(restarts, "restart"), (key == Key::Merge, "alone"), (more_own, "own-more"), (more_shared, "shared-more")]
    {
        if is {
            flags.push(flag.to_owned());
        }
    }
    let mut choices: Vec<String> = key.choices().into_iter().map(str::to_owned).collect();
    let mut tool = String::new();
    if let Some(role) = key.role() {
        let on = settings.runs_on(role)?;
        tool = Agents::tool(&on).to_owned();
        let offers = settings.agents.offers(&on);
        choices.extend_from_slice(if let Key::Model(_) = key { &offers.models } else { &offers.efforts });
    }
    let choice = |value: String| Choice { shown: key.said(&value).to_owned(), help: key.help(&value, &tool), value };
    Ok(Row {
        key: key.name().to_owned(),
        label: key.role().map_or(key.label(), |role| role.name()).to_owned(),
        part: match key {
            Key::Model(_) => "model".to_owned(),
            Key::Effort(_) => "effort".to_owned(),
            _ => String::new(),
        },
        own,
        shared,
        below: (below_own, below_shared),
        default: if key.default().is_empty() { "default" } else { key.default() }.to_owned(),
        flags,
        when: when.to_owned(),
        values: key.values(),
        choices: choices.into_iter().map(choice).collect(),
        typed: key.typed(&tool).map(|(what, help)| (what.to_owned(), help)),
        help: key.help("", &tool),
    })
}

/// In lines with tabs between:
///
///     file <path>                 one that it depends on
///     project <name>              not outside a project
///     setting <Key> <name> <part> <this project's own value> <the shared one> <default> <flags> <when it counts> <its values>
///     place <below> <below>       how the item below its line starts, in this project's file and in the shared one
///     type <what> <help>          the last setting takes a value that is typed, too
///     choice <value> <as the user knows it> <help>      one for each that it offers, and one without a value for any other
///     rule <all or project> <the user's own rule>
///     end                         without it, something went wrong
impl Display for Content {
    fn fmt(&self, to: &mut Formatter<'_>) -> fmt::Result {
        let one = |text: &str| text.replace('\t', " ");
        for file in &self.files {
            writeln!(to, "file\t{file}")?;
        }
        if let Some(project) = &self.project {
            writeln!(to, "project\t{project}")?;
        }
        for row in &self.rows {
            let [own, shared] = [&row.own, &row.shared].map(|value| one(value.as_deref().unwrap_or_default()));
            let Row { key, label, part, default, when, values, .. } = row;
            let flags = row.flags.join(" ");
            writeln!(to, "setting\t{key}\t{label}\t{part}\t{own}\t{shared}\t{default}\t{flags}\t{when}\t{values}")?;
            if row.below != Default::default() {
                writeln!(to, "place\t{}\t{}", row.below.0, row.below.1)?;
            }
            if let Some((what, help)) = &row.typed {
                writeln!(to, "type\t{what}\t{help}")?;
            }
            for Choice { value, shown, help } in &row.choices {
                writeln!(to, "choice\t{value}\t{shown}\t{help}")?;
            }
            if part != "tool" {
                writeln!(to, "choice\t\t\t{}", row.help)?;
            }
        }
        for (all, rule) in &self.rules {
            writeln!(to, "rule\t{}\t{}", if *all { "all" } else { "project" }, one(rule))?;
        }
        write!(to, "end")
    }
}
