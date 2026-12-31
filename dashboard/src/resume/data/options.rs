//! With which options one is started, as its project has them set now.

use crate::agents::{self, claude_starts, claude_talks::Talk, Runs, COORDINATORS};
use crate::ask::{git, Group, Result};
use crate::data;
use crate::open::logic::Project;
use crate::resume::logic::{is_mode, tokens, No, Note, Session};
use crate::settings::data::editor::Editor;
use crate::settings::data::files;
use crate::settings::data::place::Place;
use crate::settings::logic::catalog::{is_word, Key, Role};
use crate::settings::logic::commands::Told;
use crate::settings::logic::in_force;
use std::path::Path;

/// The settings of a project.
pub struct Settings {
    pub project: String,
    editor: Editor,
}

impl Settings {
    /// Of the one in that folder. Fails if git can't say which one that is.
    pub fn of(folder: &str, in_repo: bool) -> Result<Self> {
        Ok(Self::named(&super::project_of(folder, in_repo)?))
    }

    /// Of the one of that name.
    pub fn named(project: &str) -> Self {
        Settings { editor: Editor::new(Place::here(), &in_force::Project::named(project)), project: project.to_owned() }
    }

    /// Their files, whether they are there or not.
    pub fn files(&self) -> Vec<String> {
        self.editor.settings().names_of_files().lines().map(str::to_owned).collect()
    }

    /// Whether this project has a file of its own.
    pub fn has_own(&self) -> bool {
        let its = format!("/projects/{}.md", self.project);
        self.files().iter().any(|name| name.ends_with(&its) && Path::new(name).exists())
    }

    /// The first of its files that is there and can't be read: nothing may start as if nothing was set.
    pub fn unread(&self) -> Option<String> {
        self.files().into_iter().find(|name| Path::new(name).exists() && !files::readable(name))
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

/// What both sessions of a project have of its settings.
pub struct Both {
    pub mode: String,
    color: String,
}

/// How a new start of it would be.
#[derive(Default)]
pub struct Options {
    /// Its name on the phone.
    pub name: String,
    pub mode: String,
    pub model: String,
    pub effort: String,
    /// The size to compact at, if the project says one.
    pub compact: Option<u64>,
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
    let both = both(settings, notes)?;
    let mut its = if session.is_general() {
        let base = if session.place.is_some() { default_branch(folder) } else { String::new() };
        general(&name, session.coordinator(), &base, &both, notes)
    } else {
        coordinator(&name, &session.who, folder, &both, settings, notes)?
    };
    its.args.extend(talk.into_iter().flat_map(|talk| claude_starts::resumes(&talk.id())));
    Ok(its)
}

/// Where git doesn't know it, it's the branch of the main checkout, not that of this worktree.
fn default_branch(folder: &str) -> String {
    let common = git::At(folder).common().unwrap_or_default();
    git::At(if common.is_empty() { folder } else { Project::folder_of(&common) }).default_branch()
}

pub fn both(settings: &Settings, notes: &mut Vec<Note>) -> std::result::Result<Both, No> {
    let mode = mode(settings, notes)?;
    Ok(Both { mode, color: Reader { settings, notes }.get(Key::MessageColor)? })
}

/// What it may do without asking. Fails if Claude Code wouldn't start with that.
pub fn mode(settings: &Settings, notes: &mut Vec<Note>) -> std::result::Result<String, No> {
    let set = Some(Reader { settings, notes }.get(Key::Permissions)?);
    let mode = set.filter(|mode| !mode.is_empty()).unwrap_or("auto".to_owned());
    if is_mode(&mode) {
        Ok(mode)
    } else {
        Err(No::Mode(mode))
    }
}

/// A new general session, beside that coordinator. `base` is the project's default branch, or "" without a repository.
pub fn general(name: &str, coordinator: &str, base: &str, both: &Both, notes: &mut Vec<Note>) -> Options {
    let start = claude_starts::general(name, coordinator, &both.mode, base, &both.color);
    notes.extend(start.notes.into_iter().map(Note::Said));
    Options { name: name.to_owned(), mode: both.mode.clone(), args: start.args, ..Options::default() }
}

/// A new coordinator, which herdr calls `who`, in that folder.
pub fn coordinator(
    name: &str,
    who: &str,
    folder: &str,
    both: &Both,
    settings: &Settings,
    notes: &mut Vec<Note>,
) -> std::result::Result<Options, No> {
    let mut read = Reader { settings, notes };
    let (model, mut effort) = (read.word(Key::Model(Role::Coordinator))?, read.word(Key::Effort(Role::Coordinator))?);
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
    let start = claude_starts::coordinator(&claude_starts::Coordinator {
        name,
        agent: who,
        folder,
        mode: &both.mode,
        role: &role(),
        compact,
        color: &both.color,
        model: &model,
        effort: &effort,
    });
    notes.extend(start.notes.into_iter().map(Note::Said));
    Ok(Options { name: name.to_owned(), mode: both.mode.clone(), model, effort, compact, args: start.args })
}
