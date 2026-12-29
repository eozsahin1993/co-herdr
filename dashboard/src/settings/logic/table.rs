//! The table to change the settings in, as it is: what each is and where from, what is chosen, typed and just changed. And what
//! a key does there: a change shows at once, is saved after that (../data/saving.rs), and can be undone.

use super::rows::{Content, Row};
use crate::press::{Press, Then};
use crate::text::{clean, printable};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    Project,
    All,
    Default,
    /// It's set in each project, and nowhere else.
    Each,
}

impl Row {
    pub fn is(&self, flag: &str) -> bool {
        self.flags.iter().any(|one| one == flag)
    }

    /// What counts without a value of its own there.
    pub fn plain(&self, all: bool) -> &str {
        self.shared.as_deref().filter(|_| !all).unwrap_or(&self.default)
    }

    pub fn set(&self, all: bool) -> &Option<String> {
        if all {
            &self.shared
        } else {
            &self.own
        }
    }

    /// Its line there with that value. None if it needs none, as that is what counts anyway: settings.sh leaves it out then.
    pub fn line(&self, value: &str, all: bool) -> Option<String> {
        let stays = self.is("alone") || self.is(if all { "shared-more" } else { "own-more" });
        (stays || value != self.plain(all)).then(|| value.to_owned())
    }

    pub fn value(&self, all: bool) -> &str {
        self.set(all).as_deref().unwrap_or(self.plain(all))
    }

    pub fn from(&self, all: bool) -> From {
        match (all, &self.own, &self.shared) {
            (true, ..) if self.is("alone") => From::Each,
            (false, Some(_), _) => From::Project,
            (_, _, Some(_)) => From::All,
            _ => From::Default,
        }
    }

    /// Whether there is something to choose.
    pub fn changes(&self, all: bool) -> bool {
        self.from(all) != From::Each && (self.choices.len() > 1 || self.typed.is_some())
    }

    pub fn wrong(&self, all: bool) -> bool {
        match self.from(all) {
            From::Project => self.is("own-wrong"),
            From::All => self.is("shared-wrong"),
            _ => false,
        }
    }

    pub fn shown<'a>(&'a self, value: &'a str) -> &'a str {
        self.choices.iter().find(|choice| choice.value == value).map_or(value, |choice| &choice.shown)
    }

    /// The setting that has what this role's `part` is.
    pub fn beside(&self, part: &str) -> String {
        format!("{} {part}", self.label)
    }
}

impl Content {
    pub fn row(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.key == key)
    }

    /// Show that line, or none, for it.
    pub fn put(&mut self, key: &str, all: bool, line: Option<String>) {
        let Some(row) = self.rows.iter_mut().find(|row| row.key == key) else { return };
        row.flags.retain(|flag| flag != if all { "shared-wrong" } else { "own-wrong" });
        *(if all { &mut row.shared } else { &mut row.own }) = line;
    }
}

/// What the user changed at once, to have it back: a setting, or a model with its effort.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub all: bool,
    pub parts: Vec<Part>,
    /// How it was, as the user saw it.
    pub was: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub key: String,
    /// Its value there before and after, None without a line.
    pub before: Option<String>,
    pub after: Option<String>,
    /// How the item below its line started, to put it back there.
    pub below: String,
}

/// What a thread has to save.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub change: Change,
    /// The value that was picked, None undoes that change.
    pub pick: Option<String>,
    /// What it comes to once it's saved.
    pub done: Done,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// It was flipped on until it was what it had been.
    AsItWas,
    /// The project has no value of its own any more.
    Follows,
    Changed,
    Undone,
}

/// What a change came to.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub what: What,
    /// None for all projects.
    pub project: Option<String>,
    /// How it was before, or is again.
    pub was: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Saving,
    Saved(Done),
    /// Saved, and what to know about it.
    Warned(Done, String),
}

/// All that the table shows.
#[derive(Default)]
pub struct Facts {
    pub content: Content,
    /// Whether what is changed is for all projects.
    pub all: bool,
    /// The chosen row.
    pub at: usize,
    /// What is typed so far, while something is.
    pub typing: Option<String>,
    pub note: Option<Note>,
    /// The setting that the note is about, and whether it's the one for all projects.
    pub noted: (String, bool),
    /// What wasn't saved or undone, and since when that is said.
    pub failed: Option<(String, Instant)>,
    /// What can be undone, one after the other from the end.
    pub changes: Vec<Change>,
    /// Whether it's the first look at them, before a coordinator starts.
    pub start: bool,
    /// Whether no project was found, so that there are only those for all of them.
    pub lost: bool,
    /// What a tool runs as with a model, or with none of its own: that model, and the effort.
    pub runs_as: HashMap<(String, String), (String, String)>,
}

impl Facts {
    pub fn row(&self) -> &Row {
        &self.content.rows[self.at]
    }

    /// The project, unless it's about all of them.
    pub fn project(&self, all: bool) -> Option<String> {
        self.content.project.clone().filter(|_| !all)
    }

    /// The tool and the model of that row's role, if it's a model that can be asked about. "" is none of its own.
    pub fn question(&self, row: &Row, all: bool) -> Option<(String, String)> {
        let tool = self.content.row(&row.beside("tool"))?.value(all).to_owned();
        let model = if row.part == "model" { "default" } else { self.content.row(&row.beside("model"))?.value(all) };
        match model {
            "auto" => None, // it differs from topic to topic
            "default" => Some((tool, String::new())),
            model => Some((tool, model.to_owned())),
        }
    }

    /// A value as the table has it: `default` with what that is now.
    pub fn words(&self, row: &Row, value: &str, all: bool) -> String {
        let now = || {
            let (model, effort) = self.runs_as.get(&self.question(row, all)?)?;
            Some(if row.part == "model" { model } else { effort }).filter(|now| !now.is_empty())
        };
        match now().filter(|_| value == "default" && ["model", "effort"].contains(&row.part.as_str())) {
            Some(now) => format!("default ({now})"),
            None => row.shown(value).to_owned(),
        }
    }

    /// The first thing to ask a tool that the table shows and doesn't know: the role, the tool and the model.
    pub fn unknown(&self) -> Option<(String, (String, String))> {
        let parts = self.content.rows.iter().filter(|row| ["model", "effort"].contains(&row.part.as_str()));
        let asks = parts.flat_map(|row| [false, true].map(|all| Some((row.label.clone(), self.question(row, all)?))));
        asks.flatten().find(|(_, question)| !self.runs_as.contains_key(question))
    }

    /// Whether the note is about what is chosen now.
    pub fn is_noted(&self) -> bool {
        self.noted == (self.row().key.clone(), self.all)
    }
}

// --- What a key does ---

/// The table, with what is still to be saved and how it ends.
#[derive(Default)]
pub struct State {
    pub facts: Facts,
    /// Whether the last change goes on: flipping past some values to another is one change.
    pub goes_on: bool,
    pub jobs: VecDeque<Job>,
    /// Whether one is being saved.
    pub busy: bool,
    /// Whether the pane ends once all is saved, and then with `went_on`.
    pub ending: Option<bool>,
    /// Whether the user went on to the coordinator that starts after this.
    pub went_on: bool,
}

/// The exit status that says that no coordinator is to start.
pub const NOTHING: i32 = 3;
/// How long it's said at least that something wasn't saved.
pub const SEEN: Duration = Duration::from_secs(1);

impl Change {
    /// Whether it's about the same settings as that one.
    fn is_like(&self, other: &Change) -> bool {
        self.all == other.all && self.parts.iter().map(|part| &part.key).eq(other.parts.iter().map(|part| &part.key))
    }

    fn has(&self, key: &str) -> bool {
        self.parts.iter().any(|part| part.key == key)
    }
}

impl Job {
    /// Its settings, for Settings::back: each with the value there now, the one before, and how the item below its line
    /// started. From below, so that the one above finds the other again.
    pub fn parts(&self) -> Vec<(&str, &str, &str, &str)> {
        let parts = &self.change.parts;
        let mut back: Vec<_> = parts
            .iter()
            .map(|part| {
                let [after, before] = [&part.after, &part.before].map(|value| value.as_deref().unwrap_or_default());
                (part.key.as_str(), after, before, part.below.as_str())
            })
            .collect();
        if !(parts.len() > 1 && parts[1].below == format!("- {}:", parts[0].key)) {
            back.reverse();
        }
        back
    }
}

impl State {
    fn go(&mut self, at: usize) {
        if at < self.facts.content.rows.len() && at != self.facts.at {
            self.facts.at = at;
            self.still();
        }
    }

    /// The last change is over, and what was said of it too.
    fn still(&mut self) {
        self.goes_on = false;
        if self.facts.note != Some(Note::Saving) {
            self.facts.note = None;
        }
    }

    fn step(&mut self, by: i64) {
        let row = self.facts.row();
        let (count, value) = (row.choices.len() as i64, row.value(self.facts.all));
        if !row.changes(self.facts.all) || count == 0 {
            return;
        }
        let to = match row.choices.iter().position(|choice| choice.value == value) {
            Some(place) => (place as i64 + by).rem_euclid(count),
            None if by < 0 => count - 1, // a typed one is behind them
            None => 0,
        };
        self.choose(row.choices[to as usize].value.clone());
    }

    /// Give the chosen row that value. A model can have an effort behind it, as in settings.sh: "opus xhigh" is both.
    fn choose(&mut self, value: String) {
        let (all, row) = (self.facts.all, self.facts.row());
        if !row.changes(all) {
            return;
        }
        let effort = self.facts.content.row(&row.beside("effort")).filter(|_| row.part == "model");
        let picks = match (value.split_once(' '), effort) {
            (Some((model, level)), Some(effort)) if !level.contains([' ', '(']) => vec![(row, model), (effort, level)],
            _ => vec![(row, value.as_str())],
        };
        if picks.iter().all(|(row, value)| row.value(all) == *value) {
            return;
        }
        let part = |(row, value): &(&Row, &str)| Part {
            key: row.key.clone(),
            before: row.set(all).clone(),
            after: row.line(value, all),
            below: if all { &row.below.1 } else { &row.below.0 }.clone(),
        };
        let was = picks.iter().map(|(row, _)| self.facts.words(row, row.value(all), all)).collect::<Vec<_>>().join(" and ");
        let mut change = Change { all, parts: picks.iter().map(part).collect(), was };
        // It goes on from the last one if nobody else changed it in between.
        let goes_on = |last: &Change| {
            last.is_like(&change) && last.parts.iter().zip(&change.parts).all(|(last, now)| last.after == now.before)
        };
        if self.goes_on && self.facts.changes.last().is_some_and(goes_on) {
            if let Some(last) = self.facts.changes.pop() {
                let parts = last.parts.into_iter().zip(change.parts);
                let parts = parts.map(|(last, now)| Part { after: now.after, ..last }).collect();
                change = Change { parts, ..last };
            }
        }
        let as_it_was = change.parts.iter().all(|part| part.before == part.after);
        let what = if as_it_was {
            What::AsItWas
        } else if !all && change.parts.iter().all(|part| part.after.is_none()) {
            What::Follows
        } else {
            What::Changed
        };
        let done = Done { what, project: self.facts.project(all), was: change.was.clone() };
        self.goes_on = !as_it_was;
        if !as_it_was {
            self.facts.changes.push(change.clone());
        }
        self.save(Job { change, pick: Some(value), done });
    }

    fn undo(&mut self) {
        let Some(change) = self.facts.changes.pop() else { return };
        let Some(at) = self.facts.content.rows.iter().position(|row| row.key == change.parts[0].key) else { return };
        (self.facts.at, self.facts.all, self.goes_on) = (at, change.all, false);
        let done = Done { what: What::Undone, project: self.facts.project(change.all), was: change.was.clone() };
        self.save(Job { change, pick: None, done });
    }

    /// Show it, and have it saved.
    fn save(&mut self, job: Job) {
        let Change { all, parts, .. } = &job.change;
        for part in parts {
            let line = if job.pick.is_some() { &part.after } else { &part.before };
            self.facts.content.put(&part.key, *all, line.clone());
        }
        // One that still waits for its turn is outdated, if this one is about all that it is about.
        if job.pick.is_some() {
            let outdated = |old: &Job| {
                old.pick.is_some() && old.change.all == *all && old.change.parts.iter().all(|part| job.change.has(&part.key))
            };
            self.jobs.retain(|waits| !outdated(waits));
        }
        self.facts.noted = (parts[0].key.clone(), *all);
        self.jobs.push_back(job);
        self.facts.note = Some(Note::Saving);
    }

    /// End the pane, once all is saved.
    fn end(&mut self, went_on: bool) -> Then {
        if went_on && self.facts.failed.is_some() {
            return Then::Draw; // that enter was on its way before the user could read what went wrong
        }
        if self.jobs.is_empty() && !self.busy {
            self.went_on = went_on;
            return Then::End;
        }
        self.ending = Some(went_on);
        Then::Draw
    }

    pub fn press(&mut self, press: Press, now: Instant) -> Then {
        // It was there for long enough to be read, and isn't gone with a key that was already on its way.
        self.facts.failed.take_if(|(_, since)| now.saturating_duration_since(*since) > SEEN);
        if let Some(text) = &mut self.facts.typing {
            match press {
                Press::Char(' ') if text.is_empty() || text.ends_with(' ') => {}
                Press::Char(c) if printable(c) => text.push(c),
                Press::Back => drop(text.pop()),
                Press::Enter => {
                    let text = self.facts.typing.take().unwrap_or_default();
                    // Claude Code's models are saved without its name, also if it's typed.
                    let text = text.trim_end().trim_end_matches(" (claude)");
                    if !text.is_empty() {
                        self.goes_on = false;
                        // It may be one of them, as it's shown: "no limit".
                        let choice = self.facts.row().choices.iter().find(|choice| choice.shown == text);
                        self.choose(choice.map_or(text, |choice| &choice.value).to_owned());
                    }
                }
                Press::Esc => self.facts.typing = None,
                Press::Row(_) | Press::Flip(..) | Press::Pick(_) | Press::All(_) => {
                    self.facts.typing = None;
                    return self.press(press, now);
                }
                _ => {}
            }
            return Then::Draw;
        }
        match press {
            Press::Up => self.go(self.facts.at.wrapping_sub(1)),
            Press::Down => self.go(self.facts.at + 1),
            Press::Left => self.step(-1),
            Press::Right => self.step(1),
            Press::Tab => return self.press(Press::All(!self.facts.all), now),
            Press::All(all) => {
                if self.facts.content.project.is_some() && all != self.facts.all {
                    self.facts.all = all;
                    self.still();
                }
            }
            Press::Enter if self.facts.start => return self.end(true),
            Press::Enter | Press::Type | Press::Char('t') => {
                let row = self.facts.row();
                if row.typed.is_none() {
                    self.step(1);
                } else if row.changes(self.facts.all) {
                    self.still();
                    self.facts.typing = Some(String::new());
                }
            }
            Press::Row(at) => self.go(at),
            Press::Flip(at, by) => {
                self.go(at);
                self.step(by);
            }
            Press::Pick(place) => {
                if let Some(choice) = self.facts.row().choices.get(place) {
                    self.choose(choice.value.clone());
                }
            }
            Press::Char('u') => self.undo(),
            Press::Char('q') => return self.end(false),
            Press::Char(_) | Press::Back | Press::Esc => return Then::Nothing,
        }
        Then::Draw
    }

    /// A job is done: what it said, and all as it is now, if that could be read. Whether the pane may end.
    pub fn saved(&mut self, job: Job, said: Result<String, String>, content: Option<Content>, now: Instant) -> bool {
        self.busy = false;
        let said = match said {
            Err(errors) => {
                self.failed(&job, &clean(&errors), content.as_ref(), now);
                None
            }
            // Someone else changed it since, so it was left alone.
            Ok(why) if job.pick.is_none() && !why.is_empty() => {
                self.wrong(format!("Not undone: {}", clean(&why)), now);
                None
            }
            Ok(said) => Some(said),
        };
        // What waits to be saved shows already: until that's done, the files say something else.
        if self.jobs.is_empty() {
            if let Some(content) = content {
                self.renew(content);
            }
            // That it's saved is said only where it was changed.
            let here = self.facts.is_noted();
            self.facts.note = said.filter(|_| here).map(|said| match said.as_str() {
                "" => Note::Saved(job.done),
                said => Note::Warned(job.done, clean(&said.replace('\n', ". "))),
            });
        }
        match self.ending.filter(|_| self.jobs.is_empty()) {
            Some(went_on) => self.went_on = went_on,
            None => return false,
        }
        true
    }

    /// It's said wherever the user is by now, and before the pane ends.
    fn wrong(&mut self, what: String, now: Instant) {
        self.facts.failed = Some((what, now));
        self.ending = None;
        self.goes_on = false;
    }

    /// It wasn't saved, and what wasn't done can't be undone.
    fn failed(&mut self, job: &Job, why: &str, content: Option<&Content>, now: Instant) {
        let content = content.unwrap_or(&self.facts.content);
        let (all, key) = (job.change.all, &job.change.parts[0].key);
        let name = content.row(key).map_or(key, |row| if row.part.is_empty() { &row.label } else { &row.key });
        let what = if job.pick.is_some() { "Not saved" } else { "Not undone" };
        let what = if why.contains(name.as_str()) { format!("{what}: {why}") } else { format!("{what}: {name}: {why}") };
        let is = |part: &Part| content.row(&part.key).and_then(|row| row.set(all).clone());
        let is: Vec<Option<String>> = job.change.parts.iter().map(is).collect();
        self.wrong(what, now);
        if job.pick.is_none() {
            self.facts.changes.push(job.change.clone());
            return;
        }
        if self.jobs.iter().any(|waits| waits.change.is_like(&job.change)) {
            return; // it was changed again since
        }
        // The changes from where it still is on didn't happen. Or else the last one got this far.
        let was = |change: &Change| change.parts.iter().map(|part| &part.before).eq(&is);
        let from = self.facts.changes.iter().rposition(|change| change.is_like(&job.change) && was(change));
        if let Some(from) = from {
            let mut at = 0;
            self.facts.changes.retain(|change| {
                at += 1;
                at <= from || !change.is_like(&job.change)
            });
        } else if let Some(change) = self.facts.changes.iter_mut().rev().find(|change| change.is_like(&job.change)) {
            for (part, is) in change.parts.iter_mut().zip(is) {
                part.after = is;
            }
        }
    }

    /// What to say in the end, if something went wrong, and the exit status. Whether the user went on when they left, and whether
    /// it took too long to save the rest.
    pub fn end_with(&self, went_on: bool, is_late: bool) -> (Option<String>, i32) {
        let wrong = match &self.facts.failed {
            _ if is_late => Some("The last change may not be saved: see heel settings"),
            failed => failed.as_ref().map(|(why, _)| why.as_str()),
        };
        let status = match (self.facts.start, went_on) {
            (true, true) => 0,
            (true, false) => NOTHING,
            _ => i32::from(wrong.is_some()),
        };
        (wrong.map(|wrong| format!("heel: {wrong}")), status)
    }

    /// Take what the files say now, also if someone else changed them.
    pub fn renew(&mut self, content: Content) {
        let key = self.facts.row().key.clone();
        self.facts.at = content.rows.iter().position(|row| row.key == key).unwrap_or(0);
        self.facts.all |= content.project.is_none();
        self.facts.content = content;
    }
}
