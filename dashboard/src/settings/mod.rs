//! The settings: which value is in force, and the commands of skills/heel-settings/settings.sh, which hands them on to
//! `heel-panes settings.sh <folder of the settings> …`. The panes use them without starting anything.
//!
//! This is the only place that decides which value is in force: the project's own, else the one for all projects, else the
//! default. Only Merge is never taken from the file for all projects: a new project, perhaps with real users, would then be
//! merged into without anyone having said so.
//!
//! Each role has a model and an effort, apart, in the words of the agent they are for, or `default` for its own:
//! "- Lead model: opus" and "- Lead effort: xhigh". Set together, as in `set 'Lead model' 'opus xhigh'`, they become two
//! lines, and one line with both, written by hand, is read as two. A line that names no agent is always for Claude Code. One
//! for another agent ends with its name, as in "- Worker model: big (other)", and only counts where the role runs on that.
//!
//! The rest is in catalog.rs (what there is to set, and the words for it), lines.rs (what a file says), files.rs (where
//! they are, and writing them), agents.rs (what an agent can do), words.rs (what `show` prints), rows.rs (what the table to
//! change them in shows) and table.rs (that table). dashboard/settings-program.sh goes by this folder.

mod agents;
pub mod catalog;
mod files;
pub mod lines;
mod rows;
pub mod table;
mod words;

use crate::settings::agents::{Agents, COORDINATOR, DEFAULT};
use crate::settings::catalog::{meant, split_words, Key, Role, ROLES};
use crate::settings::files::{path, readable, Files, In, Result};
use crate::settings::lines::{bytes, text, To};
use crate::system::{run_within, stamp, Stamp, TooLong};
use std::cell::{Cell, RefCell};
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::MetadataExt;
use std::process::{exit, Command, Stdio};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{env, fs};

/// Where a value is from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    Project,
    All,
    Default,
}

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

/// How a value is written.
#[derive(Clone, Copy, Default)]
struct How<'a> {
    /// It was checked already.
    checked: bool,
    /// It's what was there before: unchecked, and with a line of its own even if it's the same as for all projects.
    exact: bool,
    /// Without a word about it.
    quiet: bool,
    /// How the item starts that a new line goes above.
    below: &'a str,
}

/// Such as in / or in a folder that is gone, of a topic that was cleaned up. What is written for that would be in a file
/// without a name, where nobody looks, and "nothing next up" would be taken for the project's.
const NO_PROJECT: &str = "no project was found, as this folder is gone or has no name that one could have";

/// Where all of the settings are, the agents they are for, and the script that knows the queued topics.
#[derive(Clone)]
pub struct Place {
    pub data: String,
    pub agents: Arc<Agents>,
    pub queue: String,
    /// How long that script may take: it asks herdr, which can hang.
    pub patience: Duration,
}

impl Place {
    /// Of the clone that this program is in.
    pub fn new(data: &str, apart: bool) -> Self {
        let [agents, queue] =
            ["agents", "skills/heel-kickoff/queue.sh"].map(|name| crate::clone().join(name).to_string_lossy().into_owned());
        Place {
            data: data.to_owned(),
            agents: Arc::new(Agents::new(&agents, data, apart)),
            queue,
            patience: Duration::from_secs(5),
        }
    }

    /// For the panes.
    pub fn here() -> &'static Self {
        #[cfg(test)]
        if let Some(place) = crate::world::place() {
            return place;
        }
        static HERE: OnceLock<Place> = OnceLock::new();
        HERE.get_or_init(|| Place::new(crate::data(), true))
    }
}

/// Which project a folder is: the repo that it's in, by its main checkout's folder name, or the folder itself outside a repo.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    /// Whether it's one without any settings yet.
    pub is_one: bool,
}

impl Project {
    pub fn named(name: &str) -> Self {
        Project { name: name.to_owned(), is_one: true }
    }

    /// This folder. With `here`, it's a project even outside a repo. It fails if git can't say whether it's in one: by the
    /// folder's name, a worktree would be another project, without the settings of its own.
    pub fn here(here: bool) -> Result<Self> {
        let name = |path: &str| path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_owned();
        let git =
            Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).stdin(Stdio::null()).output();
        match git {
            Ok(said) if said.status.success() => {
                let common = text(&said.stdout);
                let common = common.trim_end_matches('\n');
                return Ok(Project::named(&name(common.rsplit_once('/').map_or("", |(folder, _)| folder))));
            }
            Ok(said) if said.status.code().is_some() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("git was stopped before it said which project this is, so nothing was done".to_owned()),
        }
        // By the name that the user reached it with, which can be a link's.
        let real = env::current_dir().unwrap_or_default();
        let same = |path: &String| {
            let (one, other) = (fs::metadata(path), fs::metadata(&real));
            path.starts_with('/')
                && one.is_ok_and(|one| other.is_ok_and(|other| (one.dev(), one.ino()) == (other.dev(), other.ino())))
        };
        let folder = env::var("PWD").ok().filter(same).unwrap_or_else(|| real.to_string_lossy().into_owned());
        Ok(Project { name: name(&folder), is_one: here })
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

    // --- What counts ---

    /// A value without the agent that it names, and that agent. Other words in brackets are no agent's name: they stay, as a
    /// wrong value, and not one that quietly doesn't count.
    fn split_mark<'a>(&self, value: &'a str) -> (&'a str, &'a str) {
        let named = value.strip_suffix(')').and_then(|rest| rest.rsplit_once('('));
        match named.and_then(|(before, kind)| Some((before.strip_suffix(' ')?, kind))) {
            Some((value, kind)) if self.agents.has(kind) => (value, kind),
            _ => (value, "claude"),
        }
    }

    /// What a role runs on: here, or for all projects where one doesn't say. Leads and workers share one setting so far.
    pub fn runs_on(&self, role: Role) -> Result<String> {
        if role == Role::Coordinator {
            return Ok(COORDINATOR.to_owned());
        }
        for file in [In::Own, In::Shared] {
            let kind = if file == In::Own && self.is_shared { "" } else { self.files.said(file)?.value(Key::Agent) };
            if !kind.is_empty() {
                return Ok(kind.to_owned());
            }
        }
        Ok(DEFAULT.to_owned())
    }

    /// What a file says for the model or the effort of a role, and the agent that it's for.
    fn part(&self, file: In, key: Key) -> Result<(String, String)> {
        let lines = self.files.said(file)?;
        let own = |(said, kind): (&str, &str)| (said.to_owned(), kind.to_owned());
        let Some(role) = key.role() else { return Ok(own((lines.value(key), "claude"))) };
        if let Key::Effort(_) = key {
            let (said, kind) = self.split_mark(lines.value(key));
            if !said.is_empty() {
                return Ok(own((said, kind)));
            }
        }
        let (said, kind) = self.split_mark(lines.model(role));
        Ok(own(match (key, split_words(said)) {
            (Key::Model(_), Some((model, _))) => (model, kind),
            (Key::Model(_), None) => (said, kind),
            (_, Some((_, effort))) => (effort, kind),
            (_, None) => ("", kind),
        }))
    }

    /// The value that counts from a file, "" if none does. The model or the effort of a role only if it's for the agent that the
    /// role runs on, and without its name.
    pub fn counts(&self, file: In, key: Key) -> Result<String> {
        let (said, kind) = self.part(file, key)?;
        let Some(role) = key.role() else { return Ok(said) };
        Ok(if kind == self.runs_on(role)? { said } else { String::new() })
    }

    /// What is said for a role here but doesn't count, as it's for another agent than the one it runs on.
    pub fn passed_over(&self, key: Key) -> Result<Vec<String>> {
        let mut passed = Vec::new();
        let Some(role) = key.role() else { return Ok(passed) };
        let on = self.runs_on(role)?;
        for file in [In::Own, In::Shared] {
            let (said, kind) = self.part(file, key)?;
            if !said.is_empty() {
                if kind == on {
                    break;
                }
                passed.push(format!("{said} is for {kind}"));
            }
        }
        Ok(passed)
    }

    /// The value in force, and whose it is.
    pub fn in_force(&self, key: Key) -> Result<(String, Whose)> {
        for (file, whose) in [(In::Own, Whose::Project), (In::Shared, Whose::All)] {
            if file == In::Own || key != Key::Merge {
                let value = self.counts(file, key)?;
                if !value.is_empty() {
                    return Ok((value, whose));
                }
            }
        }
        Ok((key.default().to_owned(), Whose::Default))
    }

    /// The same, but for all projects what counts where one has none of its own.
    fn now(&self, key: Key) -> Result<String> {
        if self.is_shared {
            self.counts(In::Shared, key)
        } else {
            Ok(self.in_force(key)?.0)
        }
    }

    // --- Changing one ---

    /// The file that is changed.
    fn target(&self) -> In {
        if self.is_shared {
            In::Shared
        } else {
            In::Own
        }
    }

    /// Whether a setting can be read from that, as it's written: a model can have its effort after it, and both an agent's name.
    fn reads_as(&self, key: Key, value: &str) -> bool {
        let Some(role) = key.role() else { return key.allows(value) };
        let (said, _) = self.split_mark(value);
        match (key, split_words(said)) {
            (Key::Model(_), Some((model, effort))) => {
                key.allows(model) && (effort.is_empty() || Key::Effort(role).allows(effort))
            }
            (Key::Model(_), None) => false,
            _ => key.allows(said),
        }
    }

    /// Fails if it can't be set to that. Gives what to know about it, "" for nothing.
    fn check(&self, key: Key, value: &str) -> Result<String> {
        if !self.reads_as(key, value) {
            return Err(format!("{} can be {}, not: {value}", key.label(), key.values()));
        }
        if key == Key::CompactAt && value != "default" {
            let least = self.agents.least_compact(COORDINATOR)?;
            let number = value.strip_suffix(['k', 'K']);
            let tokens = number.unwrap_or(value).parse().unwrap_or(0) * if number.is_some() { 1000 } else { 1 };
            if tokens < least {
                return Err(format!("{} can be {}k tokens or more, not: {value}", key.name(), least / 1000));
            }
        }
        let Some(role) = key.role() else { return Ok(String::new()) };
        // Both files are looked at while it's set: not half of it, then.
        for file in [In::Own, In::Shared] {
            let name = self.files.path(file);
            if path(name).exists() && !readable(name) {
                return Err(format!("can't read {name}, so nothing was changed"));
            }
        }
        let on = self.runs_on(role)?;
        let (said, kind) = self.split_mark(value);
        if said != value && kind != on {
            return Err(format!("{} can't be for {kind}, as that role runs on {on}: set Agent first", key.name()));
        }
        // The other of the two counts too, as not every model has every effort.
        let (mut model, mut effort) = match key {
            Key::Model(_) => split_words(said).map(|(model, effort)| (model.to_owned(), effort.to_owned())).unwrap_or_default(),
            _ => (String::new(), said.to_owned()),
        };
        if model.is_empty() {
            model = self.now(Key::Model(role))?;
        }
        if effort.is_empty() {
            effort = self.now(Key::Effort(role))?;
        }
        if model == "auto" || model == "default" {
            model.clear();
        }
        if effort == "default" {
            effort.clear();
        }
        self.agents.check(&on, &model, &effort)
    }

    /// Write a value in place of what the file says for it, or in a new line.
    fn write(&mut self, key: Key, value: &str, below: &str) -> Result<()> {
        self.files.change(self.target(), |lines| lines.with_value(key.name(), value, below))
    }

    /// Two lines instead of one that has the model and the effort of a role.
    fn part_lines(&mut self, role: Role, below: &str) -> Result<()> {
        let lines = self.files.said(self.target())?;
        let (said, kind) = self.split_mark(lines.value(Key::Model(role)));
        let Some((model, effort)) = split_words(said).filter(|(_, effort)| !effort.is_empty()) else { return Ok(()) };
        let mark = if kind == "claude" { String::new() } else { format!(" ({kind})") };
        let (model, effort) = (format!("{model}{mark}"), format!("{effort}{mark}"));
        if lines.value(Key::Effort(role)).is_empty() {
            self.write(Key::Effort(role), &effort, below)?;
        }
        self.write(Key::Model(role), &model, below)
    }

    /// Set one, already checked.
    fn set_one(&mut self, key: Key, value: &str, how: How) -> Result<()> {
        let mut new = value.to_owned();
        if let Some(role) = key.role() {
            let (said, named) = self.split_mark(value);
            // Claude Code's have no name, whatever else there is some day.
            let kind = if said == value { self.runs_on(role)? } else { named.to_owned() };
            new = if kind == "claude" { said.to_owned() } else { format!("{said} ({kind})") };
            self.part_lines(role, how.below)?;
        }
        let (name, project) = (key.name(), self.files.project.clone());
        let mut told = Vec::new();
        if self.is_shared {
            self.can_tell(key)?;
            // An older Worker model there is for leads too.
            let (mut differs, kind) = self.part(In::Own, key)?;
            self.write(key, &new, how.below)?;
            told.push(format!("set for all projects: - {name}: {new}"));
            if !differs.is_empty() && kind != "claude" {
                differs = format!("{differs} ({kind})");
            }
            if !differs.is_empty() && differs != new {
                told.push(format!(
                    "but {project} has its own, which counts there: - {name}: {differs}. To follow the shared one: settings.sh remove '{name}'"
                ));
            }
        } else {
            // More about it than a value, such as an exception, keeps its line.
            let more = self.files.said(In::Own)?.has_more(key);
            if !how.exact && key != Key::Merge && !more && self.files.said(In::Shared)?.value(key) == new {
                self.drop(name)?;
                told.push(format!(
                    "set: - {name}: {new}, as for all projects. So {project} has no line of its own, and follows the shared one from now on"
                ));
            } else {
                self.write(key, &new, how.below)?;
                told.push(format!("set for {project}: - {name}: {new}"));
            }
        }
        if !how.quiet {
            told.into_iter().for_each(|text| self.say(text));
        }
        Ok(())
    }

    /// Set one, or a model and its effort. Gives what else to know about it.
    fn set(&mut self, key: Key, value: &str, how: How) -> Result<String> {
        if self.is_shared && key == Key::Merge {
            return Err("who merges is set in each project, never for all at once: leave out --shared".to_owned());
        }
        let note = if how.exact || how.checked { String::new() } else { self.check(key, value)? };
        if key.role().is_some() {
            let file = self.files.path(self.target()).to_owned();
            self.carry(&file, false, how.quiet)?;
        }
        self.files.lock()?;
        let (said, _) = self.split_mark(value);
        match (key, split_words(said)) {
            (Key::Model(role), Some((model, effort))) if !effort.is_empty() => {
                let mark = &value[said.len()..];
                self.set_one(key, &format!("{model}{mark}"), how)?;
                self.set_one(Key::Effort(role), &format!("{effort}{mark}"), how)?;
            }
            _ => self.set_one(key, value, how)?,
        }
        Ok(note)
    }

    fn carry(&mut self, file: &str, dry: bool, quiet: bool) -> Result<()> {
        match self.files.carry(file, dry)? {
            Some(Ok(did)) if !quiet => self.say(did),
            Some(Err(why)) => self.warn(format!("settings.sh: {why}")),
            _ => {}
        }
        Ok(())
    }

    fn renew(&mut self, dry: bool) -> Result<()> {
        let (old, kept) = self.files.renew(dry)?;
        let is = "Message color is theme or off now, without fixed colors, so";
        if !old.is_empty() {
            let files = old.join(", ");
            let backup = format!("{}/backup", self.files.data);
            self.say(if dry {
                format!("{is} it would be theme in {files}")
            } else {
                format!("{is} it's theme in {files}. As it was: {backup}")
            });
        }
        let kept = kept.join(", ");
        if !kept.is_empty() && self.files.is_news("said-color", &kept, dry) {
            self.warn(format!("settings.sh: {is} the one in {kept} counts as theme, as that can't be written"));
        }
        Ok(())
    }

    /// Take the lines for a setting or for a rule out of the file that is changed. Gives them, with what was below them.
    fn drop(&mut self, name: &str) -> Result<Vec<String>> {
        self.drop_from(self.target(), name)
    }

    fn drop_from(&mut self, file: In, name: &str) -> Result<Vec<String>> {
        self.files.lock()?;
        if self.files.said(file)?.is_empty() {
            return Ok(Vec::new());
        }
        let gone = RefCell::default();
        self.files.change(file, |lines| {
            let (kept, without) = lines.without(name);
            gone.replace(without);
            kept
        })?;
        Ok(gone.into_inner())
    }

    /// Take a setting out. What was there with it is given too.
    fn unset(&mut self, key: Key, quiet: bool, below: &str) -> Result<Vec<String>> {
        if let Some(role) = key.role() {
            let file = self.files.path(self.target()).to_owned();
            self.carry(&file, false, quiet)?;
            self.files.lock()?;
            self.part_lines(role, below)?;
        }
        self.drop(key.name())
    }

    /// Whether all can be read that is looked at after a change, to say what counts now. Else it has to fail before that.
    fn can_tell(&self, key: Key) -> Result<()> {
        // Who merges is only in the project's own.
        for file in [In::Own, In::Shared] {
            if (file == In::Own || key != Key::Merge) && self.files.said(file).is_err() {
                return Err(format!("can't read {}, so nothing was changed", self.files.path(file)));
            }
        }
        Ok(())
    }

    /// From when a change counts, for those that don't count at once.
    fn counts_from(&self, key: Key) -> Result<Vec<String>> {
        let part = if matches!(key, Key::Model(_)) { "model" } else { "effort" };
        Ok(match key.role() {
            None => Vec::new(),
            Some(Role::Lead) => vec!["it counts for leads started from now on".to_owned()],
            Some(Role::Worker) => {
                vec![format!("it counts for workers started from now on, not for leads: those have Lead {part}")]
            }
            Some(Role::Coordinator) => {
                let restart = "close its Claude, and run heel resume in a terminal";
                let mut when = vec![format!("it counts once the coordinator is restarted: {restart}")];
                if part == "model" && ["", "default"].contains(&self.now(key)?.as_str()) {
                    when.push(
                        "but without a model of its own, a coordinator that is resumed keeps the one its conversation had"
                            .to_owned(),
                    );
                }
                when
            }
        })
    }

    /// The queued topics that have a place now, after a change of the limit on busy agents: no lead's turn ends then, which
    /// would tell the coordinator. Only of the repo that this runs in, as another one's can't be found by its name.
    fn can_start(&mut self, key: Key) -> Result<Vec<String>, TooLong> {
        if key != Key::Workers || !Project::here(false).is_ok_and(|here| here.name == self.files.project) {
            return Ok(Vec::new());
        }
        self.files.unlock(); // all is written, and nobody has to wait for this
        let ready = run_within(self.patience, "bash", &[&self.queue, "--next"])?;
        Ok(ready.unwrap_or_default().lines().map(str::to_owned).collect())
    }

    fn say_what_can_start(&mut self, key: Key) {
        match self.can_start(key) {
            Ok(topics) => topics.into_iter().for_each(|topic| self.say(topic)),
            Err(TooLong) => self.warn(format!(
                "settings.sh: herdr doesn't answer, so it isn't known which queued topics can start now. Ask again later: {} --next",
                self.queue
            )),
        }
    }

    // --- For the table ---

    /// A flip there. What counts without a line of its own gets none, so that it follows what it's the same as, also when that
    /// changes. But who merges is written down: it's decided then. A model can have its effort behind it. A new line goes
    /// above the item that starts with the first `below`, and one for that effort above the second. Gives what to know about it.
    pub fn pick(&mut self, key: Key, value: &str, below: &[&str]) -> Result<String> {
        let above = |i: usize| below.get(i).copied().unwrap_or_default();
        let (said, _) = self.split_mark(value);
        if let (Key::Model(role), Some((model, effort))) = (key, split_words(said).filter(|(_, effort)| !effort.is_empty())) {
            let mark = &value[said.len()..];
            let note = self.check(key, value)?;
            self.flip(key, &format!("{model}{mark}"), How { checked: true, below: above(0), ..How::default() })?;
            self.flip(Key::Effort(role), &format!("{effort}{mark}"), How { checked: true, below: above(1), ..How::default() })?;
            return Ok(note);
        }
        let note = self.flip(key, value, How { below: above(0), ..How::default() })?;
        // The user changed it, so the coordinator doesn't know.
        let Ok(ready) = self.can_start(key) else {
            return Ok("herdr doesn't answer: ask the coordinator later if a queued topic can start".to_owned());
        };
        let Some(first) = ready.first().and_then(|line| line.split_whitespace().nth(1)) else { return Ok(note) };
        let more = if ready.len() > 1 { format!(" and {} more", ready.len() - 1) } else { String::new() };
        Ok(format!("{first}{more} can start now: tell the coordinator"))
    }

    fn flip(&mut self, key: Key, value: &str, how: How) -> Result<String> {
        let shared = if self.is_shared || key == Key::Merge { String::new() } else { self.counts(In::Shared, key)? };
        let default = if key.default().is_empty() { "default" } else { key.default() };
        let plain = if shared.is_empty() { default } else { &shared };
        if value != plain || key == Key::Merge || self.files.said(self.target())?.has_more(key) {
            return self.set(key, value, How { quiet: true, ..how });
        }
        self.unset(key, true, how.below)?;
        Ok(String::new())
    }

    /// Undo a pick. For each setting its key, the value that the pick left there, the one to write back, each "" if there is no
    /// line, and how the item below that line started. If anyone has changed one of them since, all stay as they are, and
    /// it says so.
    pub fn back(&mut self, parts: &[(Key, &str, &str, &str)]) -> Result<String> {
        self.files.lock()?;
        let file = self.target();
        for &(key, now, before, _) in parts {
            let value = self.counts(file, key)?;
            if value != before && (value != now || (before.is_empty() && self.files.said(file)?.has_more(key))) {
                return Ok(format!("{} was changed elsewhere meanwhile, so it stays as it is now", key.label()));
            }
        }
        for &(key, _, before, below) in parts {
            if self.counts(file, key)? == before {
            } else if before.is_empty() {
                self.unset(key, true, below)?;
            } else {
                self.set(key, before, How { exact: true, quiet: true, below, ..How::default() })?;
            }
        }
        Ok(String::new())
    }

    // --- The commands ---

    /// The rules and the list are read. It says so if the project's file couldn't be tidied up.
    fn tidy_to_read(&mut self) -> Result<()> {
        if let Some(why) = self.files.tidy_to_read()? {
            self.warn(format!("settings.sh: {why}"));
            self.warn(format!("settings.sh: {} couldn't be tidied up. All of it still counts", self.files.own));
        }
        Ok(())
    }

    /// Outside a repo and without any settings yet, it's about those for all projects.
    fn for_all_outside(&mut self) {
        let there = [&self.files.own, &self.files.notes].iter().any(|name| path(name).exists());
        self.is_shared = self.is_shared || self.files.project.is_empty() || !(self.is_project || there);
    }

    /// The table of `heel settings`.
    pub fn table(&mut self) -> Result<crate::settings::rows::Content> {
        self.for_all_outside();
        if self.is_shared {
            self.files.take_as(In::Notes, Default::default());
        } else {
            self.files.read_untidied()?;
        }
        crate::settings::rows::Content::of(self)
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
        let shown = match how {
            None => self.shown()?,
            Some("--chat") => self.for_chat()?,
            Some(_) => self.for_terminal()?,
        };
        self.say(shown);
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
            if !note.is_empty() {
                self.say(note);
            }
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

    fn next(&mut self, args: &[&str]) -> Result<(), Wrong> {
        match args {
            [] => {
                self.tidy_to_read()?;
                let items = self.files.said(In::Notes)?.next();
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

    /// No project was found: what is only a project's fails, and the rest goes by what counts for all of them, and says so.
    fn without_a_project(&mut self, args: &[&str]) -> Result<(), Wrong> {
        let mut help = "Run it in the project's folder, or say which one it is: settings.sh --project <name> ...".to_owned();
        for name in [&self.files.own, &self.files.notes] {
            if path(name).exists() {
                help += &format!("\nsettings.sh: What was once written without a project is still in {name}");
            }
        }
        match args {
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
        self.is_shared = matches!(args, ["show", ..]);
        self.files.take_as(In::Own, Default::default());
        self.files.take_as(In::Notes, Default::default());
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
                let line = self.in_short(args.len() > 1)?;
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

/// A setting in force in a project, for a pane that follows it.
pub struct Watch {
    project: Project,
    /// The settings files, the one for all projects and this project's, as they were when last read.
    read: Option<[Stamp; 2]>,
}

impl Watch {
    pub fn new(project: &str) -> Self {
        Watch { project: Project::named(project), read: None }
    }

    fn settings(&self) -> Settings {
        Settings::new(Place::here(), &self.project)
    }

    /// The list "Next up" as text, a line for each.
    pub fn next(&self) -> Option<String> {
        let (told, wrong) = self.settings().run(&["next"]);
        let out = told.into_iter().filter_map(|told| if let Told::Out(text) = told { Some(text) } else { None });
        wrong.is_none().then(|| out.collect())
    }

    /// The value in force, or "" if it has none. None if the files are the same as the last time, or if it can't be read:
    /// then the next call tries again.
    pub fn news(&mut self, key: Key) -> Option<String> {
        let settings = self.settings();
        // From before they are read, so that a change meanwhile isn't missed.
        let now = [&settings.files.shared, &settings.files.own].map(|name| stamp(path(name)));
        if self.read == Some(now) {
            return None;
        }
        let value = settings.in_force(key).ok();
        self.read = value.is_some().then_some(now);
        value.map(|(value, _)| value.trim().to_owned())
    }
}

/// Whether the panes move, as `Animations` says: they do unless it's off.
pub fn animated(value: &str) -> bool {
    !value.eq_ignore_ascii_case("off")
}

#[cfg(test)]
mod tests;
