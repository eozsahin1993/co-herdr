//! With which options one is started, as its project has them set now.

use crate::agents::{self, claude_starts, claude_talks::Talk, Runs, COORDINATORS};
use crate::ask::{git, Group, Result};
use crate::data;
use crate::resume::logic::{is_mode, tokens, No, Note, Session};
use crate::settings::data::editor::Editor;
use crate::settings::data::files;
use crate::settings::data::place::Place;
use crate::settings::logic::catalog::{is_word, Key, Role};
use crate::settings::logic::commands::Told;
use crate::settings::logic::in_force::Project;
use std::path::Path;

/// The settings of a project.
pub struct Settings {
    pub project: String,
    editor: Editor,
}

impl Settings {
    /// Of the one in that folder. Fails if git can't say which one that is.
    pub fn of(folder: &str, in_repo: bool) -> Result<Self> {
        let project = super::project_of(folder, in_repo)?;
        Ok(Settings { editor: Editor::new(Place::here(), &Project::named(&project)), project })
    }

    /// Whether this project has a file of its own.
    pub fn has_own(&self) -> bool {
        let its = format!("/projects/{}.md", self.project);
        self.editor.settings().names_of_files().lines().any(|name| name.ends_with(&its) && Path::new(name).exists())
    }

    /// The first of its files that is there and can't be read: nothing may start as if nothing was set.
    pub fn unread(&self) -> Option<String> {
        let names = self.editor.settings().names_of_files();
        let is_unread = |name: &&str| Path::new(name).exists() && !files::readable(name);
        let unread = names.lines().find(is_unread).map(str::to_owned);
        unread
    }

    /// What is set there, "" if nothing is, and what there is to know about that.
    pub fn get(&self, key: Key) -> std::result::Result<(String, Vec<Note>), String> {
        let (mut value, mut notes) = (String::new(), vec![]);
        for told in self.editor.settings().get(key.name())? {
            match told {
                Told::Said(its) => value = its,
                Told::Warned(what) => notes.push(Note::Said(what)),
                _ => {}
            }
        }
        Ok((value, notes))
    }
}

/// How a new start of it would be.
pub struct Options {
    /// Its name on the phone.
    pub name: String,
    pub model: String,
    pub effort: String,
    pub args: Vec<String>,
}

/// Where the role of a coordinator is.
pub fn role() -> String {
    Path::new(data()).join("coordinator.md").to_string_lossy().into_owned()
}

/// Whether that can be read.
pub fn has_role() -> bool {
    files::readable(&role())
}

/// Reads the settings in the order in which one would miss them, and keeps what there is to know.
struct Reader<'a> {
    settings: &'a Settings,
    notes: &'a mut Vec<Note>,
}

impl Reader<'_> {
    fn get(&mut self, key: Key) -> std::result::Result<String, No> {
        match self.settings.get(key) {
            Ok((value, notes)) => {
                self.notes.extend(notes);
                Ok(value)
            }
            Err(why) => {
                self.notes.push(Note::Unread(key.name(), why));
                Err(No::Setting)
            }
        }
    }

    /// A model or an effort. "" if it can't be one, and then the user's own default decides.
    fn word(&mut self, key: Key) -> std::result::Result<String, No> {
        let word = self.get(key)?;
        // Nobody is there to pick its own.
        let is_auto = matches!(key, Key::Model(_)) && word == "auto";
        if word.is_empty() || is_word(&word) && !is_auto {
            return Ok(word);
        }
        self.notes.push(Note::NoWord(key, word));
        Ok(String::new())
    }
}

/// With its conversation, if there is one. What there is to know is added to the notes, also if it fails.
pub fn options(
    session: &Session,
    folder: &str,
    talk: Option<&Talk>,
    settings: &Settings,
    notes: &mut Vec<Note>,
) -> std::result::Result<Options, No> {
    if let Some(file) = settings.unread() {
        return Err(No::File(file));
    }
    // It keeps the name that the user gave it.
    let renamed = talk.filter(|talk| talk.is_of(&session.who)).and_then(|talk| talk.names().pop());
    let name = renamed.unwrap_or_else(|| session.short().to_owned());
    let mut read = Reader { settings, notes };
    let mode = Some(read.get(Key::Permissions)?).filter(|mode| !mode.is_empty()).unwrap_or("auto".to_owned());
    if !is_mode(&mode) {
        return Err(No::Mode(mode));
    }
    let color = read.get(Key::MessageColor)?;
    let (mut model, mut effort) = (String::new(), String::new());
    let start = if session.is_general() {
        let base = if session.place.is_some() { git::At(folder).default_branch() } else { String::new() };
        claude_starts::general(&name, session.coordinator(), &mode, &base, &color)
    } else {
        (model, effort) = (read.word(Key::Model(Role::Coordinator))?, read.word(Key::Effort(Role::Coordinator))?);
        let agent = agents::seen(Some(COORDINATORS));
        match agent.check(Group::Ours, &model, &effort) {
            Ok(Runs::Yes(note)) if note.is_empty() => {}
            Ok(Runs::Yes(note)) => read.notes.push(Note::Said(format!("heel: {note}"))),
            Ok(Runs::No(why)) => {
                read.notes.push(Note::NoEffort(why));
                effort.clear();
            }
            Err(failed) => read.notes.push(Note::Said(format!("heel: {failed}"))),
        }
        let (size, least) = (read.get(Key::CompactAt)?, agent.least_compact().unwrap_or(0));
        let compact = tokens(&size, least);
        if compact.is_none() && !size.is_empty() {
            read.notes.push(Note::NoSize(least, size));
        }
        claude_starts::coordinator(&claude_starts::Coordinator {
            name: &name,
            agent: &session.who,
            folder,
            mode: &mode,
            role: &role(),
            compact,
            color: &color,
            model: &model,
            effort: &effort,
        })
    };
    notes.extend(start.notes.into_iter().map(Note::Said));
    let mut args = start.args;
    args.extend(talk.into_iter().flat_map(|talk| claude_starts::resumes(&talk.id())));
    Ok(Options { name, model, effort, args })
}
