//! What there is to tell of the settings in words: what is in force and whose it is, what all other projects have, and the
//! user's rules.

use super::catalog::{Key, Role, KEYS};
use super::in_force::{Settings, Whose};
use super::lines::as_items;
use crate::settings::data::agents::Agents;
use crate::settings::data::files::{In, Result};

/// A setting in force.
pub struct Setting {
    pub key: Key,
    /// "" if it isn't set.
    pub value: String,
    pub whose: Whose,
    /// What is set for all projects, if this one has something else.
    pub others: Option<String>,
    /// Whether it can't be that.
    pub wrong: bool,
    /// What is said for it but is for another agent, so it doesn't count.
    pub passed: Vec<String>,
}

/// What a role runs with: its model and its effort, which the user sees as one.
pub struct Runs {
    pub tool: String,
    pub model: Setting,
    pub effort: Setting,
    pub whose: Whose,
    /// The model and the effort for all projects, if this one has others.
    pub others: Option<(String, String)>,
}

/// All of it.
#[derive(Default)]
pub struct Facts {
    pub project: String,
    /// Whether it's only about those for all projects.
    pub for_all: bool,
    /// In the order they are shown in.
    pub settings: Vec<Setting>,
    pub runs: Vec<Runs>,
    /// The file for all projects, if it says who merges: that does nothing there.
    pub merge_for_all: Option<String>,
    /// What the files say besides the values, the user's rules, and the list "Next up", in lines.
    pub more: Vec<String>,
    pub more_for_all: Vec<String>,
    pub rules: Vec<String>,
    pub rules_for_all: Vec<String>,
    pub next: Vec<String>,
    /// Those that are there.
    pub files: Vec<String>,
}

/// What decides about reviews and merges.
pub struct Short {
    pub review: String,
    pub merge: String,
    pub prs: String,
    /// The user's, where one can make an exception.
    pub rules: Vec<String>,
}

/// What the two come to together: beside an effort, `default` is no model of its own, and `default` is no effort at all.
fn meant<'a>(model: &'a str, effort: &'a str) -> (&'a str, &'a str) {
    let none = |text: &str| ["", "default"].contains(&text);
    match (none(model), none(effort)) {
        (_, true) => (model, ""),
        (true, false) => ("", effort),
        _ => (model, effort),
    }
}

impl Setting {
    fn of(settings: &Settings, key: Key) -> Result<Self> {
        let (value, whose) = settings.in_force(key)?;
        let others = if key == Key::Merge { "" } else { settings.files.said(In::Shared)?.value(key) };
        let differs = whose == Whose::Project && !others.is_empty() && others != value;
        Ok(Setting {
            others: differs.then(|| others.to_owned()),
            wrong: !value.is_empty() && !key.allows(&value),
            passed: settings.passed_over(key)?,
            key,
            value,
            whose,
        })
    }
}

impl Runs {
    fn of(settings: &Settings, role: Role) -> Result<Self> {
        let tool = Agents::tool(&settings.runs_on(role)?).to_owned();
        let (model, effort) = (Setting::of(settings, Key::Model(role))?, Setting::of(settings, Key::Effort(role))?);
        // The project's own if one of them is, and the default only if both are.
        let whose = if effort.whose == Whose::Project || model.whose == Whose::Default { effort.whose } else { model.whose };
        let mut others = None;
        if whose == Whose::Project {
            let shared = (settings.counts(In::Shared, model.key)?, settings.counts(In::Shared, effort.key)?);
            let theirs = meant(&shared.0, &shared.1);
            let differs = model.wrong || effort.wrong || theirs != meant(&model.value, &effort.value);
            others = (theirs != ("", "") && differs).then_some(shared);
        }
        Ok(Runs { tool, model, effort, whose, others })
    }
}

impl Facts {
    pub fn of(settings: &Settings) -> Result<Self> {
        let files = &settings.files;
        let shared = files.said(In::Shared)?;
        let mut facts = Facts { project: files.project.clone(), for_all: settings.is_shared, ..Facts::default() };
        for key in KEYS {
            let setting = Setting::of(settings, key)?;
            if key == Key::Agent && setting.whose == Whose::Default {
                continue; // there is only one so far
            }
            if let Key::Model(role) = key {
                facts.runs.push(Runs::of(settings, role)?);
            }
            facts.settings.push(setting);
        }
        let (own, notes) = (files.said(In::Own)?, files.said(In::Notes)?);
        let there = [In::Shared, In::Own, In::Notes].into_iter().filter(|&file| files.is_there(file));
        Ok(Facts {
            merge_for_all: (!shared.value(Key::Merge).is_empty()).then(|| files.shared.clone()),
            more: own.more(),
            more_for_all: shared.more(),
            rules: notes.rules(false),
            rules_for_all: shared.rules(true),
            next: notes.next(),
            files: there.map(|file| files.path(file).to_owned()).collect(),
            ..facts
        })
    }
}

impl Short {
    /// For a coordinator at the moment it decides.
    pub fn of(settings: &Settings) -> Result<Self> {
        let files = &settings.files;
        let value = |key| Ok::<_, String>(settings.in_force(key)?.0);
        let (review, merge, prs) = (value(Key::Review)?, value(Key::Merge)?, value(Key::PRs)?);
        let (shared, own, notes) = (files.said(In::Shared)?, files.said(In::Own)?, files.said(In::Notes)?);
        let rules = as_items(&[own.more(), shared.more(), notes.rules(false), shared.rules(true)].concat());
        Ok(Short { review, merge, prs, rules })
    }
}
