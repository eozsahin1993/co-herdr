//! The commands of settings.sh: which there are, what each does to the settings, and what there is to say of it.
//! ../data/editor.rs carries them out.

use super::catalog::{meant, Key, Role, ROLES};
use super::change::Undo;
use super::in_force::{Result, Settings, Whose};
use super::lines::{In, To};
use super::rows::Content;
use super::summary::{Short, Summary};

/// What a command has to say, in order.
pub enum Told {
    Said(String),
    Warned(String),
    /// All that is in force.
    All(Reader, Summary),
    /// Only what decides about reviews and merges, with the user's rules or with how many there are.
    Short(Short, bool),
    /// The table, for a script.
    Table(Content),
}

impl Told {
    pub fn is_warning(&self) -> bool {
        matches!(self, Told::Warned(_))
    }

    /// Those lines, but no empty one: there is nothing to know then.
    pub fn said(lines: impl IntoIterator<Item = String>) -> impl Iterator<Item = Told> {
        lines.into_iter().filter(|line| !line.is_empty()).map(Told::Said)
    }

    pub fn warned(text: impl AsRef<str>) -> Told {
        Told::Warned(format!("settings.sh: {}", text.as_ref()))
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

/// What settings.sh is called with: which settings it's about, and the command.
#[derive(Default)]
pub struct Call<'a> {
    pub project: Option<&'a str>,
    pub all: bool,
    /// Whether this folder is a project even outside a repo.
    pub here: bool,
    pub words: &'a [&'a str],
}

impl<'a> Call<'a> {
    pub fn of(words: &'a [&'a str]) -> Result<Self, Wrong> {
        let mut call = Call { words, ..Call::default() };
        loop {
            call.words = match call.words {
                ["--project", name, rest @ ..] if !name.is_empty() => {
                    call.project = Some(name);
                    rest
                }
                ["--shared", rest @ ..] => {
                    call.all = true;
                    rest
                }
                ["--here", rest @ ..] => {
                    call.here = true;
                    rest
                }
                [other, ..] if other.starts_with("--") => return Err(Wrong::Usage),
                _ => return Ok(call),
            };
        }
    }
}

/// What it's asked to do.
pub enum Command<'a> {
    Show(Reader),
    /// What decides about reviews and merges, perhaps with the rules.
    Line(bool),
    Table,
    Get(&'a str),
    Set(Key, String),
    SetRule(&'a str, String),
    /// A line, which can be a setting said as a rule. Whether it's said to be a rule.
    Add(String, bool),
    Remove(&'a str),
    Next,
    AddNext(String),
    /// By its number there.
    RemoveNext(&'a str),
    Check(Key, String),
    Pick(Key, String, &'a [&'a str]),
    Back(Vec<Undo<'a>>),
    /// What a role runs as now with that model, or with "" for none.
    Now(Role, &'a str),
    Path,
    Files,
    /// These two perhaps only say what they would do.
    Tidy(bool),
    Carry(bool),
}

/// A line break in it would start a line of its own, perhaps a setting.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

impl<'a> Command<'a> {
    pub fn of(words: &'a [&'a str]) -> Result<Self, Wrong> {
        let key = |name: &str| Key::named(meant(name)).ok_or(Wrong::Usage);
        let value = |key: Key, value: &str| key.meant(&one_line(value)).to_owned();
        Ok(match words {
            ["show"] => Command::Show(Reader::Agent),
            ["show", "--chat"] => Command::Show(Reader::Chat),
            ["show", "--terminal"] => Command::Show(Reader::Terminal),
            ["line"] | ["line", "--rules"] => Command::Line(words.len() > 1),
            ["table"] => Command::Table,
            ["get", name] => Command::Get(name),
            ["set", name, new] => {
                let is_name = name.starts_with(|first: char| first.is_ascii_alphabetic())
                    && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == ' ' || letter == '-');
                match Key::named(meant(name)) {
                    _ if !is_name => return Err(Wrong::Usage),
                    Some(key) => Command::Set(key, value(key, new)),
                    None => Command::SetRule(name, one_line(new)),
                }
            }
            ["add", line] if !line.is_empty() && *line != "--rule" => Command::Add(one_line(line), false),
            ["add", "--rule", line] if !line.is_empty() => Command::Add(one_line(line), true),
            ["remove", name] => Command::Remove(meant(name)),
            ["next"] => Command::Next,
            ["next", "add", item] if !item.is_empty() => Command::AddNext(one_line(item)),
            ["next", "remove", number]
                if number.bytes().all(|digit| digit.is_ascii_digit()) && !number.starts_with('0') && !number.is_empty() =>
            {
                Command::RemoveNext(number)
            }
            ["check", name, new] => key(name).map(|key| Command::Check(key, value(key, new)))?,
            ["pick", name, new, below @ ..] if below.len() <= 2 => {
                key(name).map(|key| Command::Pick(key, value(key, new), below))?
            }
            ["back", parts @ ..] if !parts.is_empty() && parts.len() % 4 == 0 => {
                let parts = parts.chunks(4).map(|part| Some((Key::named(part[0])?, part[1], part[2], part[3])));
                Command::Back(parts.collect::<Option<Vec<_>>>().ok_or(Wrong::Usage)?)
            }
            ["now", role, model @ ..] if model.len() <= 1 => {
                let role = ROLES.into_iter().find(|one| one.name() == *role).ok_or(Wrong::Usage)?;
                Command::Now(role, model.first().copied().unwrap_or_default())
            }
            ["path", ..] => Command::Path,
            ["files", ..] => Command::Files,
            ["tidy"] | ["tidy", "--dry-run"] => Command::Tidy(words.len() > 1),
            ["carry"] | ["carry", "--dry-run"] => Command::Carry(words.len() > 1),
            _ => return Err(Wrong::Usage),
        })
    }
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
    /// Whether that can be asked of these settings. Gives what there is to know first.
    pub fn begin(&mut self, words: &[&str]) -> Result<Option<Told>, Wrong> {
        const FOR_ALL: [&str; 8] = ["get", "set", "add", "remove", "path", "check", "pick", "back"];
        let shows = matches!(words, ["show", "--chat" | "--terminal", ..]);
        if self.is_shared && !shows && !words.first().is_some_and(|command| FOR_ALL.contains(command)) {
            return Err(Wrong::Usage);
        }
        if self.project.name.is_empty() && !self.is_shared {
            return self.without_a_project(words);
        }
        Ok(None)
    }

    /// No project was found: what is only a project's fails, and the rest goes by what counts for all of them, and says so.
    fn without_a_project(&mut self, words: &[&str]) -> Result<Option<Told>, Wrong> {
        let mut help = "Run it in the project's folder, or say which one it is: settings.sh --project <name> ...".to_owned();
        for file in [In::Own, In::Notes].into_iter().filter(|&file| self.is_there(file)) {
            let name = self.path(file);
            help += &format!("\nsettings.sh: What was once written without a project is still in {name}");
        }
        let told = match words {
            ["tidy" | "back" | "pick" | "set" | "add" | "remove" | "path", ..] | ["next", _, ..] => {
                return Err(Wrong::Said(format!("{NO_PROJECT}. So nothing was changed. {help}")));
            }
            ["next"] => return Err(Wrong::Said(format!("{NO_PROJECT}. So its \"Next up\" isn't known. {help}"))),
            ["get", name] if Key::named(meant(name)).is_none() => {
                return Err(Wrong::Said(format!("{NO_PROJECT}. So its rules aren't known. {help}")));
            }
            ["get" | "show" | "table" | "line" | "now" | "files", ..] => {
                Some(Told::warned(format!("{NO_PROJECT}. So this is what counts for all projects. {help}")))
            }
            _ => None,
        };
        self.is_shared = matches!(words, ["show", ..]);
        self.leave_out_the_project();
        Ok(told)
    }

    // --- What reads ---

    /// All that is in force. For the user nothing is written, so the project's file may not be tidied up.
    pub fn shown(&mut self, to: Reader) -> Result<Told> {
        if to == Reader::Terminal {
            self.for_all_outside();
        }
        if self.is_shared {
            self.leave_out_the_project();
        } else if to != Reader::Agent {
            self.read_untidied()?;
        }
        Ok(Told::All(to, Summary::of(self)?))
    }

    pub fn in_short(&mut self, with_rules: bool) -> Result<Told> {
        self.read_untidied()?;
        Ok(Told::Short(Short::of(self)?, with_rules))
    }

    pub fn get(&self, name: &str) -> Result<Vec<Told>> {
        let mut told = Vec::new();
        let found = match Key::named(meant(name)) {
            Some(key) if self.is_shared => Some(self.said(In::Shared)?.value(key).to_owned()).filter(|value| !value.is_empty()),
            None if self.is_shared => self.said(In::Shared)?.line_for(name).map(str::to_owned),
            Some(key) => {
                for passed in self.passed_over(key)? {
                    let project = &self.project.name;
                    let whose = if project.is_empty() { "all projects" } else { project };
                    let text = format!("{} in the settings of {whose}: {passed}, so it doesn't count here", key.name());
                    told.push(Told::warned(text));
                }
                // For scripts, that is the same as not set.
                Some(self.in_force(key)?.0).map(|value| if value == "default" { String::new() } else { value })
            }
            None => self.said(In::Notes)?.line_for(name).map(str::to_owned),
        };
        told.extend(found.map(Told::Said));
        Ok(told)
    }

    /// Whether that is only known once the project's file is tidied up, as it's the name of a rule.
    pub fn is_in_the_notes(&self, name: &str) -> bool {
        !self.is_shared && Key::named(meant(name)).is_none()
    }

    pub fn names_of_files(&self) -> String {
        let [shared, own] = [In::Shared, In::Own].map(|file| self.path(file));
        if self.project.name.is_empty() {
            shared.to_owned()
        } else {
            format!("{shared}\n{own}")
        }
    }

    // --- The user's rules ---

    /// The file that they are in.
    fn rules(&self) -> In {
        if self.is_shared {
            In::Shared
        } else {
            In::Notes
        }
    }

    /// One with a name, such as Setup.
    pub fn set_rule(&mut self, name: &str, value: &str) -> Result<String> {
        self.rewrite(self.rules(), |lines| lines.with_value(name, value, ""))?;
        Ok(format!("set: - {name}: {value}"))
    }

    /// The setting that a line is, if it was said as a rule. It fails if it's no rule either.
    pub fn setting_in(&self, line: &str, is_rule: bool) -> Result<Option<(Key, String)>> {
        if !is_rule && is_idea(line) {
            let shared = if self.is_shared { "--shared " } else { "" };
            return Err(format!(
                "that reads like an idea or an open question, and a rule is only what holds from now on. So nothing was added. \
                 For the list: settings.sh next add '...'. If it is a rule: settings.sh {shared}add --rule '...'"
            ));
        }
        let named =
            line.split_once(':').and_then(|(name, value)| Some((Key::named(meant(name))?, value.trim_start_matches(' '))));
        let Some((key, value)) = named else { return Ok(None) };
        let value = key.meant(value);
        // The models and efforts always: a rule that reads like one of them would never count, and nobody would know.
        if key.role().is_some() || self.reads_as(key, value) {
            return Ok(Some((key, value.to_owned())));
        }
        if self.is_shared {
            let name = key.name();
            return Err(format!("that reads like the setting {name}: use set, or start the rule with another word"));
        }
        Ok(None)
    }

    pub fn add_rule(&mut self, line: &str) -> Result<String> {
        self.rewrite(self.rules(), |lines| lines.with(&[format!("- {line}")], To::Rules, false))?;
        let whose = if self.is_shared { "all projects" } else { &self.project.name };
        Ok(format!("added for {whose}: - {line}"))
    }

    /// The setting of that name, if it's none of a rule. It fails for a line that is one where the rules are among them.
    pub fn setting_to_remove(&self, name: &str) -> Result<Option<Key>> {
        let key = Key::named(name);
        if let Some(key) = name.split_once(':').filter(|_| self.is_shared).and_then(|(name, _)| Key::named(meant(name))) {
            return Err(format!("that is a setting: settings.sh --shared remove '{}'", key.name()));
        }
        Ok(key)
    }

    pub fn remove_rule(&mut self, name: &str) -> Result<Vec<String>> {
        let gone = self.drop_from(self.rules(), name)?;
        if gone.is_empty() {
            return Err(format!("no rule there is: {name}. Give the whole line as it is there, without the dash"));
        }
        Ok(with_what_was_below(vec![format!("removed: {name}")], &gone))
    }

    pub fn remove(&mut self, key: Key, name: &str) -> Result<Vec<String>> {
        let gone = self.unset(key, "")?;
        let (value, whose) = self.in_force(key)?;
        let value = if value.is_empty() { "not set" } else { &value };
        let whose = match whose {
            Whose::Project => "project",
            Whose::All => "shared",
            Whose::Default => "default",
        };
        let mut told = vec![format!("removed: {name}. In force in {} now: {value} ({whose})", self.project.name)];
        told.extend(self.counts_from(key)?);
        Ok(with_what_was_below(told, &gone))
    }

    // --- The list "Next up" ---

    pub fn add_next(&mut self, item: &str) -> Result<String> {
        self.rewrite(In::Notes, |lines| lines.with(&[format!("- {item}")], To::List, false))?;
        Ok(format!("next up: {item}"))
    }

    /// The item of that number.
    pub fn item(&self, number: &str) -> Result<(usize, String)> {
        let items = self.said(In::Notes)?.next();
        let at = number.parse().ok().filter(|&at: &usize| at > 0 && at <= items.len());
        let at = at.ok_or_else(|| format!("no item {number} next up"))?;
        Ok((at, items[at - 1].clone()))
    }

    /// Take that one off. Someone who knows no lock can still have changed the list.
    pub fn remove_next(&mut self, (at, item): &(usize, String)) -> Result<String> {
        let lines = self.said(In::Notes)?;
        let is_it = lines.next().get(at - 1) == Some(item);
        let Some(text) = lines.without_item(*at).filter(|_| is_it) else {
            return Err("the list has just changed, so nothing was taken off it".to_owned());
        };
        self.rewrite(In::Notes, |_| text)?;
        Ok(format!("removed: {item}"))
    }
}

fn with_what_was_below(mut told: Vec<String>, gone: &[String]) -> Vec<String> {
    if gone.len() > 1 {
        told.push(format!("with all of this:\n{}", gone.join("\n")));
    }
    told
}

/// The queued topics that have a place now, after a change of the limit on busy agents, None if herdr doesn't answer.
pub fn can_start(topics: Option<Vec<String>>, queue: &str) -> Vec<Told> {
    match topics {
        Some(topics) => topics.into_iter().map(Told::Said).collect(),
        None => vec![Told::warned(format!(
            "herdr doesn't answer, so it isn't known which queued topics can start now. Ask again later: {queue} --next"
        ))],
    }
}

/// The same after a flip in the table. The user changed it there, so the coordinator doesn't know.
pub fn can_start_in_short(topics: Option<Vec<String>>) -> Option<String> {
    let Some(ready) = topics else {
        return Some("herdr doesn't answer: ask the coordinator later if a queued topic can start".to_owned());
    };
    let first = ready.first()?.split_whitespace().nth(1)?;
    let more = if ready.len() > 1 { format!(" and {} more", ready.len() - 1) } else { String::new() };
    Some(format!("{first}{more} can start now: tell the coordinator"))
}

const RENEWED: &str = "Message color is theme or off now, without fixed colors, so";

/// What became of a fixed color from before in these files, of the settings in that folder.
pub fn renewed(files: &[String], data: &str, dry: bool) -> String {
    let files = files.join(", ");
    if dry {
        format!("{RENEWED} it would be theme in {files}")
    } else {
        format!("{RENEWED} it's theme in {files}. As it was: {data}/backup")
    }
}

/// The same for those that can't be written.
pub fn not_renewed(files: &str) -> Told {
    Told::warned(format!("{RENEWED} the one in {files} counts as theme, as that can't be written"))
}
