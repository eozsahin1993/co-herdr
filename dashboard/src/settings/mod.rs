//! The settings: which are in force, the table to change them in, and the commands of skills/heel-settings/settings.sh, which
//! hands them on to `heel-panes settings.sh <folder of the settings> …`. The panes use them without starting anything.
//!
//! data/ has their files and the agents they are for, and what the table saves. logic/ has what there is to set, what a file
//! says, which value is in force, what becomes of a change, and what a key does in the table. view/ has the table as it's
//! drawn, and what `show` prints. dashboard/settings-program.sh goes by this folder.

pub mod data;
pub mod logic;
mod view;

use crate::press::{Press, Then};
use crate::ui::draw::Line;
use crate::ui::live::Beat;
use crate::ui::theme::Palette;
use crate::Screen;
use data::agents::Agents;
use data::files::{Files, In};
use data::{Place, Project};
use logic::catalog::{meant, Key, ROLES};
use logic::commands::one_line;
use logic::lines::bytes;
use logic::table::State;
use std::io::{self, IsTerminal, Write};
use std::process::exit;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{env, fs, thread};

/// What a command prints, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Out(String),
    Err(String),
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

/// The settings of a project.
pub struct Settings {
    pub files: Files,
    pub agents: Arc<Agents>,
    queue: String,
    patience: Duration,
    /// Whether it's about those for all projects.
    pub is_shared: bool,
    is_project: bool,
    /// Whether headings are bold, in a terminal.
    pub bold: bool,
    told: Vec<Told>,
}

impl Settings {
    pub fn new(place: &Place, project: &Project) -> Self {
        Settings {
            files: Files::new(&place.data, &project.name),
            agents: Arc::clone(&place.agents),
            queue: place.queue.clone(),
            patience: place.patience,
            is_shared: false,
            is_project: project.is_one,
            bold: false,
            told: Vec::new(),
        }
    }

    pub fn for_all(mut self, all: bool) -> Self {
        self.is_shared = all;
        self
    }

    fn say(&mut self, text: impl Into<String>) {
        self.told.push(Told::Out(text.into()));
    }

    fn warn(&mut self, text: impl Into<String>) {
        self.told.push(Told::Err(text.into()));
    }

    fn show(&mut self, how: Option<&str>) -> Result<(), Wrong> {
        match how {
            None => self.tidy_to_read()?,
            Some("--chat") => {}
            Some("--terminal") => self.for_all_outside(),
            Some(_) => return Err(Wrong::Usage),
        }
        if self.is_shared {
            self.files.take_as(In::Own, Default::default());
            self.files.take_as(In::Notes, Default::default());
        } else if how.is_some() {
            self.files.read_untidied()?;
        }
        let shown = self.shown()?;
        self.say(match how {
            None => view::show::for_agent(&shown),
            Some("--chat") => view::show::for_chat(&shown),
            Some(_) => view::show::for_terminal(&shown, self.bold),
        });
        Ok(())
    }

    fn command(&mut self, args: &[&str]) -> Result<(), Wrong> {
        const FOR_ALL: [&str; 8] = ["get", "set", "add", "remove", "path", "check", "pick", "back"];
        let shows = matches!(args, ["show", "--chat" | "--terminal", ..]);
        if self.is_shared && !shows && !args.first().is_some_and(|command| FOR_ALL.contains(command)) {
            return Err(Wrong::Usage);
        }
        if self.files.project.is_empty() && !self.is_shared {
            self.without_a_project(args)?;
        }
        let key = |name: &str| Key::named(meant(name)).ok_or(Wrong::Usage);
        match args {
            ["path", ..] => self.say(self.files.path(self.target()).to_owned()),
            ["files", ..] if self.files.project.is_empty() => self.say(self.files.shared.clone()),
            ["files", ..] => self.say(format!("{}\n{}", self.files.shared, self.files.own)),
            ["tidy"] => {
                if let Some(did) = self.files.tidy()? {
                    self.say(did);
                }
            }
            ["tidy", "--dry-run"] => {
                if let Some(would) = self.files.would_tidy()? {
                    self.say(would);
                }
            }
            ["carry"] | ["carry", "--dry-run"] => {
                for file in self.files.all() {
                    self.carry(&file, args.len() > 1, false)?;
                }
                self.renew(args.len() > 1)?;
            }
            ["back", parts @ ..] if !parts.is_empty() && parts.len() % 4 == 0 => {
                let parts = parts.chunks(4).map(|part| Some((Key::named(part[0])?, part[1], part[2], part[3])));
                let note = self.back(&parts.collect::<Option<Vec<_>>>().ok_or(Wrong::Usage)?)?;
                if !note.is_empty() {
                    self.say(note);
                }
            }
            ["check", name, value] => {
                let key = key(name)?;
                let note = self.check(key, key.meant(&one_line(value)))?;
                if !note.is_empty() {
                    self.say(note);
                }
            }
            ["pick", name, value, below @ ..] if below.len() <= 2 => {
                let key = key(name)?;
                let note = self.pick(key, key.meant(&one_line(value)), below)?;
                if !note.is_empty() {
                    self.say(note);
                }
            }
            ["line"] | ["line", "--rules"] => {
                self.files.read_untidied()?;
                let line = view::show::in_short(&self.in_short()?, args.len() > 1);
                self.say(line);
            }
            ["now", role] | ["now", role, _] => {
                let role = ROLES.into_iter().find(|one| one.name() == *role).ok_or(Wrong::Usage)?;
                let on = self.runs_on(role)?;
                // Without a file for it, load.sh has said so.
                let now = self.agents.runs_as(&on, args.get(2).copied().unwrap_or_default()).map_err(|_| String::new())?;
                if !now.is_empty() {
                    self.say(now);
                }
            }
            ["table"] => {
                let table = self.table()?.to_string();
                self.say(table);
            }
            ["show"] => self.show(None)?,
            ["show", how] => self.show(Some(how))?,
            ["get", name] => self.get(name)?,
            ["set", name, value] => self.set_named(name, value)?,
            ["add", line] if !line.is_empty() && *line != "--rule" => self.add(line, false)?,
            ["add", "--rule", line] if !line.is_empty() => self.add(line, true)?,
            ["remove", name] => self.remove(name)?,
            ["next", rest @ ..] => self.next(rest)?,
            _ => return Err(Wrong::Usage),
        }
        Ok(())
    }

    /// What settings.sh does with those words: what it prints, and why it failed, if it did.
    pub fn run(mut self, args: &[&str]) -> (Vec<Told>, Option<Wrong>) {
        let wrong = self.command(args).err();
        (self.told, wrong)
    }
}

/// What settings.sh was called with, but for the first words that say which settings it's about.
pub fn called(place: &Place, args: &[&str], bold: bool) -> (Vec<Told>, Option<Wrong>) {
    let (mut project, mut all, mut here, mut args) = (None, false, false, args);
    loop {
        args = match args {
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
    let project = match project.map_or_else(|| Project::here(here), Ok) {
        Ok(project) => project,
        Err(why) => return (Vec::new(), Some(Wrong::Said(why))),
    };
    let mut settings = Settings::new(place, &project).for_all(all);
    settings.bold = bold;
    settings.run(args)
}

/// settings.sh itself. Its own first lines say what there is, when it's called with something else.
pub fn script(data: &str, words: &[&str]) -> ! {
    let set = |name| env::var_os(name).unwrap_or_default();
    let bold = io::stdout().is_terminal() && set("NO_COLOR").is_empty() && !["", "dumb"].iter().any(|dumb| set("TERM") == *dumb);
    let (told, wrong) = called(&Place::new(data, false), words, bold);
    let write = |to: &mut dyn Write, line: &str| to.write_all(&bytes(&format!("{line}\n"))).and_then(|()| to.flush());
    let say = |to: &mut dyn Write, line: &str| drop(write(to, line));
    let mut unsaid = None;
    for told in told {
        match told {
            Told::Out(line) if unsaid.is_none() => unsaid = write(&mut io::stdout().lock(), &line).err(),
            Told::Out(_) => {}
            Told::Err(line) => say(&mut io::stderr(), &line),
        }
    }
    // Who reads a value from a file on a full disk must not take nothing for "not set". One that stops reading has enough.
    if let Some(error) = unsaid.filter(|error| error.kind() != io::ErrorKind::BrokenPipe) {
        say(&mut io::stderr(), &format!("settings.sh: not all that it has to say could be written: {error}"));
        if wrong.is_none() {
            exit(1);
        }
    }
    match wrong {
        None => exit(0),
        Some(Wrong::Said(why)) => {
            if !why.is_empty() {
                say(&mut io::stderr(), &format!("settings.sh: {why}"));
            }
            exit(1)
        }
        Some(Wrong::Usage) => {
            let script = fs::read_to_string(crate::clone().join("skills/heel-settings/settings.sh")).unwrap_or_default();
            let usage = script.lines().skip_while(|line| !line.starts_with("#   settings.sh "));
            usage.map_while(|line| line.strip_prefix("# ")).for_each(|line| say(&mut io::stderr(), line));
            exit(2)
        }
    }
}

/// The table to change them in: `heel settings` in a terminal.
pub struct Table {
    state: Mutex<State>,
    /// Something was pressed, or done.
    news: Condvar,
    project: Project,
}

impl Table {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Screen for Table {
    const RESTS: bool = false;
    const CLICKS: bool = true;
    const MOVES: bool = false;

    fn once(&self) {}

    fn start(self: Arc<Self>) {
        let table = Arc::clone(&self);
        thread::spawn(move || table.keep());
        thread::spawn(move || self.ask());
    }

    fn chat(&self) -> Vec<String> {
        Vec::new() // settings.sh does that
    }

    fn frame(&self, cols: i64, rows: i64, palette: &Palette, _: Option<Beat>) -> Vec<Line> {
        view::table::frame(&self.lock(), (cols, rows), palette)
    }

    fn press(&self, press: Press) -> Then {
        let then = self.lock().press(press);
        self.news.notify_all();
        then
    }

    fn leave(&self) -> (Option<String>, i32) {
        self.ended()
    }
}

#[cfg(test)]
mod tests;
