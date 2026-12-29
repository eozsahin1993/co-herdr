//! The commands of settings.sh: what each does, what there is to say of it, and what it's called with.

use super::catalog::{meant, Key, ROLES};
use super::change::How;
use super::in_force::{Settings, Whose};
use super::lines::To;
use super::rows::Content;
use super::summary::{Facts, Short};
use crate::settings::data::files::{In, Result};
use crate::settings::data::place::{Place, Project};
use std::cell::Cell;

/// What a command has to say, in order.
pub enum Told {
    Said(String),
    Warned(String),
    /// All that is in force.
    All(Reader, Facts),
    /// Only what decides about reviews and merges, with the user's rules or with how many there are.
    Short(Short, bool),
    /// The table, for a script.
    Table(Content),
}

impl Told {
    pub fn is_warning(&self) -> bool {
        matches!(self, Told::Warned(_))
    }
}

/// Who reads what is in force.
#[derive(Clone, Copy, PartialEq)]
pub enum Reader {
    Agent,
    /// The user, in the chat, perhaps on the phone.
    Chat,
    /// The user, in a terminal.
    Terminal,
}

/// Why a command ended without doing what it was asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Wrong {
    /// There is no such command.
    Usage,
    Said(String),
}

impl From<String> for Wrong {
    fn from(why: String) -> Self {
        Wrong::Said(why)
    }
}

/// What settings.sh does with those words: what it says, and why it failed, if it did. The first ones can say which settings
/// it's about.
pub fn called(place: &Place, words: &[&str]) -> (Vec<Told>, Option<Wrong>) {
    let (mut project, mut all, mut here, mut words) = (None, false, false, words);
    loop {
        words = match words {
            ["--project", name, rest @ ..] if !name.is_empty() => {
                project = Some(Project::named(name));
                rest
            }
            ["--shared", rest @ ..] => {
                all = true;
                rest
            }
            ["--here", rest @ ..] => {
                here = true;
                rest
            }
            [other, ..] if other.starts_with("--") => return (Vec::new(), Some(Wrong::Usage)),
            _ => break,
        };
    }
    match project.map_or_else(|| Project::here(here), Ok) {
        Ok(project) => Settings::new(place, &project).for_all(all).run(words),
        Err(why) => (Vec::new(), Some(Wrong::Said(why))),
    }
}

/// A line break in it would start a line of its own, perhaps a setting.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// Whether it's plain to see that it's an idea or an open question, and no rule.
fn is_idea(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    let is_quote =
        |text: &str| text.starts_with(['"', '\'']) && ["?\"", "?'"].iter().any(|end| text.len() > 2 && text.ends_with(end));
    if line.trim_end_matches([' ', ')', '!', '.']).ends_with('?') || is_quote(&line) {
        return true;
    }
    let named = ["idea", "ideas", "question", "open question", "open questions", "todo", "to do", "later", "next up"];
    let begins = ["maybe", "perhaps", "someday", "some day", "should we", "could we", "what if", "what about"];
    named.iter().any(|name| line.strip_prefix(name).is_some_and(|rest| rest.trim_start_matches(' ').starts_with(':')))
        || begins
            .iter()
            .any(|word| line.strip_prefix(word).is_some_and(|rest| !rest.starts_with(|next: char| next.is_ascii_lowercase())))
}

/// Such as in / or in a folder that is gone, of a topic that was cleaned up. What is written for that would be in a file
/// without a name, where nobody looks, and "nothing next up" would be taken for the project's.
const NO_PROJECT: &str = "no project was found, as this folder is gone or has no name that one could have";

impl Settings {
    /// The command in those words.
    pub fn run(mut self, words: &[&str]) -> (Vec<Told>, Option<Wrong>) {
        let wrong = self.command(words).err();
        (self.told, wrong)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.told.push(Told::Said(text.into()));
    }

    /// What there may be to know about a change, "" for nothing.
    fn note(&mut self, text: String) {
        if !text.is_empty() {
            self.say(text);
        }
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.told.push(Told::Warned(text.into()));
    }

    fn command(&mut self, words: &[&str]) -> Result<(), Wrong> {
        const FOR_ALL: [&str; 8] = ["get", "set", "add", "remove", "path", "check", "pick", "back"];
        let shows = matches!(words, ["show", "--chat" | "--terminal", ..]);
        if self.is_shared && !shows && !words.first().is_some_and(|command| FOR_ALL.contains(command)) {
            return Err(Wrong::Usage);
        }
        if self.files.project.is_empty() && !self.is_shared {
            self.without_a_project(words)?;
        }
        let key = |name: &str| Key::named(meant(name)).ok_or(Wrong::Usage);
        match words {
            ["show"] => self.show(Reader::Agent)?,
            ["show", "--chat"] => self.show(Reader::Chat)?,
            ["show", "--terminal"] => self.show(Reader::Terminal)?,
            ["line"] | ["line", "--rules"] => {
                self.files.read_untidied()?;
                self.told.push(Told::Short(Short::of(self)?, words.len() > 1));
            }
            ["table"] => {
                let content = Content::of(self)?;
                self.told.push(Told::Table(content));
            }
            ["get", name] => self.get(name)?,
            ["set", name, value] => self.set_named(name, value)?,
            ["add", line] if !line.is_empty() && *line != "--rule" => self.add(line, false)?,
            ["add", "--rule", line] if !line.is_empty() => self.add(line, true)?,
            ["remove", name] => self.remove(name)?,
            ["next", rest @ ..] => self.next(rest)?,
            ["check", name, value] => {
                let key = key(name)?;
                let note = self.check(key, key.meant(&one_line(value)))?;
                self.note(note);
            }
            ["pick", name, value, below @ ..] if below.len() <= 2 => {
                let key = key(name)?;
                let note = self.pick(key, key.meant(&one_line(value)), below)?;
                self.note(note);
            }
            ["back", parts @ ..] if !parts.is_empty() && parts.len() % 4 == 0 => {
                let parts = parts.chunks(4).map(|part| Some((Key::named(part[0])?, part[1], part[2], part[3])));
                let note = self.back(&parts.collect::<Option<Vec<_>>>().ok_or(Wrong::Usage)?)?;
                self.note(note);
            }
            ["now", role] | ["now", role, _] => {
                let role = ROLES.into_iter().find(|one| one.name() == *role).ok_or(Wrong::Usage)?;
                let (on, model) = (self.runs_on(role)?, words.get(2).copied().unwrap_or_default());
                // Without a file for it, load.sh has said so.
                let now = self.place.agents.runs_as(&on, model).map_err(|_| String::new())?;
                self.note(now);
            }
            ["path", ..] => self.say(self.files.path(self.target()).to_owned()),
            ["files", ..] if self.files.project.is_empty() => self.say(self.files.shared.clone()),
            ["files", ..] => self.say(format!("{}\n{}", self.files.shared, self.files.own)),
            ["tidy"] => {
                let did = self.files.tidy()?;
                self.note(did.unwrap_or_default());
            }
            ["tidy", "--dry-run"] => {
                let would = self.files.would_tidy()?;
                self.note(would.unwrap_or_default());
            }
            ["carry"] | ["carry", "--dry-run"] => {
                for file in self.files.all() {
                    self.carry(&file, words.len() > 1, false)?;
                }
                self.renew(words.len() > 1)?;
            }
            _ => return Err(Wrong::Usage),
        }
        Ok(())
    }

    /// No project was found: what is only a project's fails, and the rest goes by what counts for all of them, and says so.
    fn without_a_project(&mut self, words: &[&str]) -> Result<(), Wrong> {
        let mut help = "Run it in the project's folder, or say which one it is: settings.sh --project <name> ...".to_owned();
        for file in [In::Own, In::Notes].into_iter().filter(|&file| self.files.is_there(file)) {
            let name = self.files.path(file);
            help += &format!("\nsettings.sh: What was once written without a project is still in {name}");
        }
        match words {
            ["tidy" | "back" | "pick" | "set" | "add" | "remove" | "path", ..] | ["next", _, ..] => {
                return Err(Wrong::Said(format!("{NO_PROJECT}. So nothing was changed. {help}")));
            }
            ["next"] => return Err(Wrong::Said(format!("{NO_PROJECT}. So its \"Next up\" isn't known. {help}"))),
            ["get", name] if Key::named(meant(name)).is_none() => {
                return Err(Wrong::Said(format!("{NO_PROJECT}. So its rules aren't known. {help}")));
            }
            ["get" | "show" | "table" | "line" | "now" | "files", ..] => {
                self.warn(format!("settings.sh: {NO_PROJECT}. So this is what counts for all projects. {help}"));
            }
            _ => {}
        }
        self.is_shared = matches!(words, ["show", ..]);
        self.files.take_as(In::Own, Default::default());
        self.files.take_as(In::Notes, Default::default());
        Ok(())
    }

    /// Only for an agent, which goes by the rules, the project's file is tidied up first. For the user nothing is written.
    fn show(&mut self, to: Reader) -> Result<()> {
        match to {
            Reader::Agent => self.tidy_to_read()?,
            Reader::Chat => {}
            Reader::Terminal => self.for_all_outside(),
        }
        if self.is_shared {
            self.files.take_as(In::Own, Default::default());
            self.files.take_as(In::Notes, Default::default());
        } else if to != Reader::Agent {
            self.files.read_untidied()?;
        }
        self.told.push(Told::All(to, Facts::of(self)?));
        Ok(())
    }

    /// The rules and the list are read. It says so if the project's file couldn't be tidied up.
    fn tidy_to_read(&mut self) -> Result<()> {
        if let Some(why) = self.files.tidy_to_read()? {
            self.warn(format!("settings.sh: {why}"));
            self.warn(format!("settings.sh: {} couldn't be tidied up. All of it still counts", self.files.own));
        }
        Ok(())
    }

    fn get(&mut self, name: &str) -> Result<()> {
        let key = Key::named(meant(name));
        let found = match key {
            _ if self.is_shared => self.files.said(In::Shared)?.line_for(meant(name)).map(str::to_owned),
            Some(key) => {
                for passed in self.passed_over(key)? {
                    let project = &self.files.project;
                    let whose = if project.is_empty() { "all projects" } else { project };
                    let text = format!("{} in the settings of {whose}: {passed}, so it doesn't count here", key.name());
                    self.warn(format!("settings.sh: {text}"));
                }
                // For scripts, that is the same as not set.
                Some(self.in_force(key)?.0).map(|value| if value == "default" { String::new() } else { value })
            }
            None => {
                self.tidy_to_read()?;
                self.files.said(In::Notes)?.line_for(name).map(str::to_owned)
            }
        };
        if let Some(value) = found {
            self.say(value);
        }
        Ok(())
    }

    /// The file for the user's own rules.
    fn rules_file(&mut self) -> Result<In> {
        if self.is_shared {
            return Ok(In::Shared);
        }
        self.files.tidy()?;
        Ok(In::Notes)
    }

    /// `set`, of a setting or of a rule with a name, such as Setup.
    fn set_named(&mut self, name: &str, value: &str) -> Result<(), Wrong> {
        let is_name = name.starts_with(|first: char| first.is_ascii_alphabetic())
            && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == ' ' || letter == '-');
        if !is_name {
            return Err(Wrong::Usage);
        }
        let new = one_line(value);
        if let Some(key) = Key::named(meant(name)) {
            self.can_tell(key)?;
            let note = self.set(key, key.meant(&new), How::default())?;
            self.note(note);
            self.counts_from(key)?.into_iter().for_each(|when| self.say(when));
            self.say_what_can_start(key);
        } else {
            let file = self.rules_file()?;
            self.files.change(file, |lines| lines.with_value(name, &new, ""))?;
            self.say(format!("set: - {name}: {new}"));
        }
        Ok(())
    }

    fn add(&mut self, line: &str, is_rule: bool) -> Result<(), Wrong> {
        let line = one_line(line);
        if !is_rule && is_idea(&line) {
            let shared = if self.is_shared { "--shared " } else { "" };
            return Err(Wrong::Said(format!(
                "that reads like an idea or an open question, and a rule is only what holds from now on. So nothing was added. \
                 For the list: settings.sh next add '...'. If it is a rule: settings.sh {shared}add --rule '...'"
            )));
        }
        // A setting, said as a rule.
        let named =
            line.split_once(':').and_then(|(name, value)| Some((Key::named(meant(name))?, value.trim_start_matches(' '))));
        if let Some((key, value)) = named {
            let value = key.meant(value);
            // The models and efforts always: a rule that reads like one of them would never count, and nobody would know.
            if key.role().is_some() || self.reads_as(key, value) {
                return self.set_named(key.name(), value);
            }
            if self.is_shared {
                let name = key.name();
                return Err(Wrong::Said(format!(
                    "that reads like the setting {name}: use set, or start the rule with another word"
                )));
            }
        }
        let file = self.rules_file()?;
        self.files.change(file, |lines| lines.with(&[format!("- {line}")], To::Rules, false))?;
        let whose = if self.is_shared { "all projects" } else { &self.files.project };
        self.say(format!("added for {whose}: - {line}"));
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), Wrong> {
        let name = meant(name);
        let key = Key::named(name);
        let gone = if self.is_shared && key.is_none() {
            if let Some(key) = name.split_once(':').and_then(|(name, _)| Key::named(meant(name))) {
                return Err(Wrong::Said(format!("that is a setting: settings.sh --shared remove '{}'", key.name())));
            }
            self.drop_from(In::Shared, name)?
        } else if let Some(key) = key {
            self.can_tell(key)?;
            self.unset(key, false, "")?
        } else {
            let file = self.rules_file()?;
            self.drop_from(file, name)?
        };
        match key {
            Some(key) => {
                let (value, whose) = self.in_force(key)?;
                let value = if value.is_empty() { "not set" } else { &value };
                let whose = match whose {
                    Whose::Project => "project",
                    Whose::All => "shared",
                    Whose::Default => "default",
                };
                self.say(format!("removed: {name}. In force in {} now: {value} ({whose})", self.files.project));
                self.counts_from(key)?.into_iter().for_each(|when| self.say(when));
            }
            None if !gone.is_empty() => self.say(format!("removed: {name}")),
            None => {
                return Err(Wrong::Said(format!(
                    "no rule there is: {name}. Give the whole line as it is there, without the dash"
                )))
            }
        }
        if gone.len() > 1 {
            self.say(format!("with all of this:\n{}", gone.join("\n")));
        }
        if let Some(key) = key {
            self.say_what_can_start(key);
        }
        Ok(())
    }

    /// The items of the list "Next up", with their numbers.
    pub fn next_up(&mut self) -> Result<Vec<String>> {
        self.tidy_to_read()?;
        Ok(self.files.said(In::Notes)?.next())
    }

    fn next(&mut self, args: &[&str]) -> Result<(), Wrong> {
        match args {
            [] => {
                let items = self.next_up()?;
                self.say(if items.is_empty() { "nothing next up".to_owned() } else { items.join("\n") });
            }
            ["add", item] if !item.is_empty() => {
                self.files.tidy()?;
                let item = one_line(item);
                self.files.change(In::Notes, |lines| lines.with(&[format!("- {item}")], To::List, false))?;
                self.say(format!("next up: {item}"));
            }
            ["remove", number]
                if number.bytes().all(|digit| digit.is_ascii_digit()) && !number.starts_with('0') && !number.is_empty() =>
            {
                self.files.tidy()?;
                let none = || Wrong::Said(format!("no item {number} next up"));
                // As it is now that nobody else writes, or another one could be taken off.
                self.files.lock()?;
                let at: usize = number.parse().map_err(|_| none())?;
                let items = self.files.said(In::Notes)?.next();
                let gone = items.get(at - 1).ok_or_else(none)?;
                // Someone who knows no lock can still change the list.
                let is_it = Cell::new(false);
                self.files.change(In::Notes, |lines| {
                    is_it.set(lines.next().get(at - 1) == Some(gone));
                    lines.without_item(at).filter(|_| is_it.get()).unwrap_or_else(|| lines.text())
                })?;
                if !is_it.get() {
                    return Err(Wrong::Said("the list has just changed, so nothing was taken off it".to_owned()));
                }
                self.say(format!("removed: {gone}"));
            }
            _ => return Err(Wrong::Usage),
        }
        Ok(())
    }
}
