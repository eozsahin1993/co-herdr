//! All that there is to show in the table of `heel settings`: a row for each setting, what it can be, and the user's rules.

use super::catalog::{Key, KEYS};
use super::in_force::{Result, Settings};
use super::lines::{as_items, In};
use std::collections::HashMap;

/// What an agent has to choose from.
#[derive(Clone, Default)]
pub struct Offers {
    pub models: &'static [&'static str],
    pub efforts: &'static [&'static str],
}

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

impl Settings {
    /// What the table goes by: outside a project only what is for all of them, and nothing is written for it.
    pub fn for_the_table(&mut self) -> Result<()> {
        self.for_all_outside();
        if self.is_shared {
            self.take_as(In::Notes, Default::default());
            return Ok(());
        }
        self.read_untidied()
    }
}

impl Content {
    /// Given what each agent offers that a role runs on.
    pub fn of(settings: &Settings, offers: &HashMap<String, Offers>) -> Result<Self> {
        let mut content = Content {
            files: settings.files.iter().map(|file| file.path.clone()).collect(),
            project: (!settings.is_shared).then(|| settings.project.name.clone()),
            ..Content::default()
        };
        for key in KEYS {
            if key == Key::Agent {
                continue; // the roles have it
            }
            content.rows.extend(tool(settings, key)?);
            content.rows.push(row(settings, key, offers)?);
        }
        let rules = [(true, settings.said(In::Shared)?.rules(true)), (false, settings.said(In::Notes)?.rules(false))];
        for (all, rules) in rules {
            content.rules.extend(as_items(&rules).into_iter().map(|rule| (all, rule[2..].to_owned())));
        }
        Ok(content)
    }
}

/// The line above a role's model: the program that it runs in. Only one works so far, so there is nothing to choose.
fn tool(settings: &Settings, key: Key) -> Result<Option<Row>> {
    use super::catalog::Role::{Coordinator, Lead, Worker};
    let Key::Model(role) = key else { return Ok(None) };
    let on = settings.runs_on(role)?;
    let tool = super::catalog::tool(&on);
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

fn row(settings: &Settings, key: Key, offers: &HashMap<String, Offers>) -> Result<Row> {
    let mut flags = Vec::new();
    let mut set = |file: In, name: &str| -> Result<(Option<String>, String, bool)> {
        let value = settings.counts(file, key)?;
        let wrong = !value.is_empty() && !key.allows(&value);
        if wrong {
            flags.push(format!("{name}-wrong"));
        }
        let place = settings.said(file)?.place(key);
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
        tool = super::catalog::tool(&on).to_owned();
        if let Some(offers) = offers.get(&on) {
            let its = if let Key::Model(_) = key { offers.models } else { offers.efforts };
            choices.extend(its.iter().map(|&name| name.to_owned()));
        }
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
