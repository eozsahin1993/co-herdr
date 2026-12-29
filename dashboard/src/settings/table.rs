//! The settings as a table to change: `heel settings` in a terminal.
//!
//! What there is to show, the rows, what each can be and the words for it, is from rows.rs, and a change is made by
//! mod.rs, as for settings.sh. It shows at once and is saved by a thread of its own, as Claude Code is asked whether it
//! knows a model. What the user's own is set to is asked too.

use crate::draw::{clean, fit, length, plain, s, Line, Piece, Rgb};
use crate::keys::{Press, Then};
use crate::live::{self, Beat};
use crate::settings::catalog::{Key, ROLES};
use crate::settings::files::path;
use crate::settings::rows::{Content, Row};
use crate::settings::{Place, Project, Settings};
use crate::system::{stamp, Stamp};
use crate::theme::Palette;
use crate::Screen;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    Project,
    All,
    Default,
    /// It's set in each project, and nowhere else.
    Each,
}

impl Row {
    fn is(&self, flag: &str) -> bool {
        self.flags.iter().any(|one| one == flag)
    }

    /// What counts without a value of its own there.
    fn plain(&self, all: bool) -> &str {
        self.shared.as_deref().filter(|_| !all).unwrap_or(&self.default)
    }

    fn set(&self, all: bool) -> &Option<String> {
        if all {
            &self.shared
        } else {
            &self.own
        }
    }

    /// Its line there with that value. None if it needs none, as that is what counts anyway: settings.sh leaves it out then.
    fn line(&self, value: &str, all: bool) -> Option<String> {
        let stays = self.is("alone") || self.is(if all { "shared-more" } else { "own-more" });
        (stays || value != self.plain(all)).then(|| value.to_owned())
    }

    fn value(&self, all: bool) -> &str {
        self.set(all).as_deref().unwrap_or(self.plain(all))
    }

    fn from(&self, all: bool) -> From {
        match (all, &self.own, &self.shared) {
            (true, ..) if self.is("alone") => From::Each,
            (false, Some(_), _) => From::Project,
            (_, _, Some(_)) => From::All,
            _ => From::Default,
        }
    }

    /// Whether there is something to choose.
    fn changes(&self, all: bool) -> bool {
        self.from(all) != From::Each && (self.choices.len() > 1 || self.typed.is_some())
    }

    fn wrong(&self, all: bool) -> bool {
        match self.from(all) {
            From::Project => self.is("own-wrong"),
            From::All => self.is("shared-wrong"),
            _ => false,
        }
    }

    fn shown<'a>(&'a self, value: &'a str) -> &'a str {
        self.choices.iter().find(|choice| choice.value == value).map_or(value, |choice| &choice.shown)
    }

    /// The setting that has what this role's `part` is.
    fn beside(&self, part: &str) -> String {
        format!("{} {part}", self.label)
    }
}

/// Text of the user's can have anything in it, and is drawn.
fn cleaned(content: Content) -> Content {
    let rows = content.rows.into_iter().map(|row| Row {
        own: row.own.as_deref().map(clean),
        shared: row.shared.as_deref().map(clean),
        ..row
    });
    Content {
        project: content.project.as_deref().map(clean),
        rows: rows.collect(),
        rules: content.rules.iter().map(|(all, rule)| (*all, clean(rule))).collect(),
        ..content
    }
}

impl Content {
    fn row(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.key == key)
    }

    /// Show that line, or none, for it.
    fn put(&mut self, key: &str, all: bool, line: Option<String>) {
        let Some(row) = self.rows.iter_mut().find(|row| row.key == key) else { return };
        row.flags.retain(|flag| flag != if all { "shared-wrong" } else { "own-wrong" });
        *(if all { &mut row.shared } else { &mut row.own }) = line;
    }
}

/// What the user changed at once, to have it back: a setting, or a model with its effort.
#[derive(Clone, Debug, PartialEq)]
struct Change {
    all: bool,
    parts: Vec<Part>,
    /// How it was, as the user saw it.
    was: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Part {
    key: String,
    /// Its value there before and after, None without a line.
    before: Option<String>,
    after: Option<String>,
    /// How the item below its line started, to put it back there.
    below: String,
}

impl Change {
    /// Whether it's about the same settings as that one.
    fn is_like(&self, other: &Change) -> bool {
        self.all == other.all && self.parts.iter().map(|part| &part.key).eq(other.parts.iter().map(|part| &part.key))
    }

    fn has(&self, key: &str) -> bool {
        self.parts.iter().any(|part| part.key == key)
    }
}

/// What a thread has to save.
#[derive(Clone, Debug, PartialEq)]
struct Job {
    change: Change,
    /// The value that was picked, None undoes that change.
    pick: Option<String>,
    /// What to say once it's done.
    done: String,
}

impl Job {
    /// Its settings, for Settings::back: each with the value there now, the one before, and how the item below its line
    /// started. From below, so that the one above finds the other again.
    fn parts(&self) -> Vec<(&str, &str, &str, &str)> {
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

    /// Save it. Gives what to know about it, or why it wasn't saved.
    fn save(&self, settings: Settings) -> Result<String, String> {
        let mut settings = settings.for_all(self.change.all);
        let key = |name: &str| Key::named(name).ok_or_else(|| format!("there is no setting {name}"));
        let parts = &self.change.parts;
        if let Some(value) = &self.pick {
            let below: Vec<&str> = parts.iter().map(|part| part.below.as_str()).collect();
            let key = key(&parts[0].key)?;
            return settings.pick(key, key.meant(value), &below);
        }
        let back = self.parts().into_iter().map(|(name, now, before, below)| Ok((key(name)?, now, before, below)));
        settings.back(&back.collect::<Result<Vec<_>, String>>()?)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Note {
    Saving,
    Saved(String),
    /// Saved, and what to know about it.
    Warned(String, String),
}

#[derive(Default)]
struct State {
    content: Content,
    /// Whether what is changed is for all projects.
    all: bool,
    /// The chosen row.
    at: usize,
    /// What is typed so far, while something is.
    typing: Option<String>,
    note: Option<Note>,
    /// The setting that the note is about, and whether it's the one for all projects.
    noted: (String, bool),
    /// What wasn't saved or undone, and since when that is said.
    failed: Option<(String, Instant)>,
    changes: Vec<Change>,
    /// Whether the last change goes on: flipping past some values to another is one change.
    goes_on: bool,
    jobs: VecDeque<Job>,
    /// Whether one is being saved.
    busy: bool,
    /// Whether the pane ends once all is saved, and then with `went_on`.
    ending: Option<bool>,
    /// Whether it's the first look at them, before a coordinator starts, and whether the user went on to that.
    start: bool,
    went_on: bool,
    /// Whether no project was found, so that there are only those for all of them.
    lost: bool,
    /// What a tool runs as with a model, or with none of its own: that model, and the effort.
    runs_as: HashMap<(String, String), (String, String)>,
}

impl State {
    fn row(&self) -> &Row {
        &self.content.rows[self.at]
    }

    fn place(&self, all: bool) -> String {
        self.content.project.clone().filter(|_| !all).unwrap_or_else(|| "all projects".to_owned())
    }

    /// The tool and the model of that row's role, if it's a model that can be asked about. "" is none of its own.
    fn question(&self, row: &Row, all: bool) -> Option<(String, String)> {
        let tool = self.content.row(&row.beside("tool"))?.value(all).to_owned();
        let model = if row.part == "model" { "default" } else { self.content.row(&row.beside("model"))?.value(all) };
        match model {
            "auto" => None, // it differs from topic to topic
            "default" => Some((tool, String::new())),
            model => Some((tool, model.to_owned())),
        }
    }

    /// A value as the table has it: `default` with what that is now.
    fn words(&self, row: &Row, value: &str, all: bool) -> String {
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
    fn unknown(&self) -> Option<(String, (String, String))> {
        let parts = self.content.rows.iter().filter(|row| ["model", "effort"].contains(&row.part.as_str()));
        let asks = parts.flat_map(|row| [false, true].map(|all| Some((row.label.clone(), self.question(row, all)?))));
        asks.flatten().find(|(_, question)| !self.runs_as.contains_key(question))
    }

    fn go(&mut self, at: usize) {
        if at < self.content.rows.len() && at != self.at {
            self.at = at;
            self.still();
        }
    }

    /// The last change is over, and what was said of it too.
    fn still(&mut self) {
        self.goes_on = false;
        if self.note != Some(Note::Saving) {
            self.note = None;
        }
    }

    fn step(&mut self, by: i64) {
        let row = self.row();
        let (count, value) = (row.choices.len() as i64, row.value(self.all));
        if !row.changes(self.all) || count == 0 {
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
        let (all, row) = (self.all, self.row());
        if !row.changes(all) {
            return;
        }
        let effort = self.content.row(&row.beside("effort")).filter(|_| row.part == "model");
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
        let was = picks.iter().map(|(row, _)| self.words(row, row.value(all), all)).collect::<Vec<_>>().join(" and ");
        let mut change = Change { all, parts: picks.iter().map(part).collect(), was };
        // It goes on from the last one if nobody else changed it in between.
        let goes_on = |last: &Change| {
            last.is_like(&change) && last.parts.iter().zip(&change.parts).all(|(last, now)| last.after == now.before)
        };
        if self.goes_on && self.changes.last().is_some_and(goes_on) {
            if let Some(last) = self.changes.pop() {
                let parts = last.parts.into_iter().zip(change.parts);
                let parts = parts.map(|(last, now)| Part { after: now.after, ..last }).collect();
                change = Change { parts, ..last };
            }
        }
        let (place, was) = (self.place(all), &change.was);
        let as_it_was = change.parts.iter().all(|part| part.before == part.after);
        let done = match () {
            () if as_it_was => format!("Saved for {place}, as it was."),
            () if !all && change.parts.iter().all(|part| part.after.is_none()) => {
                format!("Saved: {place} follows all projects again. It was {was}.")
            }
            () => format!("Saved for {place}. It was {was}."),
        };
        self.goes_on = !as_it_was;
        if !as_it_was {
            self.changes.push(change.clone());
        }
        self.save(Job { change, pick: Some(value), done });
    }

    fn undo(&mut self) {
        let Some(change) = self.changes.pop() else { return };
        let Some(at) = self.content.rows.iter().position(|row| row.key == change.parts[0].key) else { return };
        (self.at, self.all, self.goes_on) = (at, change.all, false);
        let done = format!("Undone for {}: it's {} again.", self.place(change.all), change.was);
        self.save(Job { change, pick: None, done });
    }

    /// Show it, and have it saved.
    fn save(&mut self, job: Job) {
        let Change { all, parts, .. } = &job.change;
        for part in parts {
            let line = if job.pick.is_some() { &part.after } else { &part.before };
            self.content.put(&part.key, *all, line.clone());
        }
        // One that still waits for its turn is outdated, if this one is about all that it is about.
        if job.pick.is_some() {
            let outdated = |old: &Job| {
                old.pick.is_some() && old.change.all == *all && old.change.parts.iter().all(|part| job.change.has(&part.key))
            };
            self.jobs.retain(|waits| !outdated(waits));
        }
        self.noted = (parts[0].key.clone(), *all);
        self.jobs.push_back(job);
        self.note = Some(Note::Saving);
    }

    /// End the pane, once all is saved.
    fn end(&mut self, went_on: bool) -> Then {
        if went_on && self.failed.is_some() {
            return Then::Draw; // that enter was on its way before the user could read what went wrong
        }
        if self.jobs.is_empty() && !self.busy {
            self.went_on = went_on;
            return Then::End;
        }
        self.ending = Some(went_on);
        Then::Draw
    }

    fn press(&mut self, press: Press) -> Then {
        // It was there for long enough to be read, and isn't gone with a key that was already on its way.
        self.failed.take_if(|(_, since)| since.elapsed() > SEEN);
        if let Some(text) = &mut self.typing {
            match press {
                Press::Char(' ') if text.is_empty() || text.ends_with(' ') => {}
                Press::Char(c) if crate::unicode::printable(c) => text.push(c),
                Press::Back => drop(text.pop()),
                Press::Enter => {
                    let text = self.typing.take().unwrap_or_default();
                    // Claude Code's models are saved without its name, also if it's typed.
                    let text = text.trim_end().trim_end_matches(" (claude)");
                    if !text.is_empty() {
                        self.goes_on = false;
                        // It may be one of them, as it's shown: "no limit".
                        let choice = self.row().choices.iter().find(|choice| choice.shown == text);
                        self.choose(choice.map_or(text, |choice| &choice.value).to_owned());
                    }
                }
                Press::Esc => self.typing = None,
                Press::Row(_) | Press::Flip(..) | Press::Pick(_) | Press::All(_) => {
                    self.typing = None;
                    return self.press(press);
                }
                _ => {}
            }
            return Then::Draw;
        }
        match press {
            Press::Up => self.go(self.at.wrapping_sub(1)),
            Press::Down => self.go(self.at + 1),
            Press::Left => self.step(-1),
            Press::Right => self.step(1),
            Press::Tab => return self.press(Press::All(!self.all)),
            Press::All(all) => {
                if self.content.project.is_some() && all != self.all {
                    self.all = all;
                    self.still();
                }
            }
            Press::Enter if self.start => return self.end(true),
            Press::Enter | Press::Type | Press::Char('t') => {
                let row = self.row();
                if row.typed.is_none() {
                    self.step(1);
                } else if row.changes(self.all) {
                    self.still();
                    self.typing = Some(String::new());
                }
            }
            Press::Row(at) => self.go(at),
            Press::Flip(at, by) => {
                self.go(at);
                self.step(by);
            }
            Press::Pick(place) => {
                if let Some(choice) = self.row().choices.get(place) {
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
    fn saved(&mut self, job: Job, said: Result<String, String>, content: Option<Content>) -> bool {
        self.busy = false;
        let said = match said {
            Err(errors) => {
                self.failed(&job, &clean(&errors), content.as_ref());
                None
            }
            // Someone else changed it since, so it was left alone.
            Ok(why) if job.pick.is_none() && !why.is_empty() => {
                self.wrong(format!("Not undone: {}", clean(&why)));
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
            let here = self.is_noted();
            self.note = said.filter(|_| here).map(|said| match said.as_str() {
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
    fn wrong(&mut self, what: String) {
        self.failed = Some((what, Instant::now()));
        self.ending = None;
        self.goes_on = false;
    }

    /// It wasn't saved, and what wasn't done can't be undone.
    fn failed(&mut self, job: &Job, why: &str, content: Option<&Content>) {
        let content = content.unwrap_or(&self.content);
        let (all, key) = (job.change.all, &job.change.parts[0].key);
        let name = content.row(key).map_or(key, |row| if row.part.is_empty() { &row.label } else { &row.key });
        let what = if job.pick.is_some() { "Not saved" } else { "Not undone" };
        let what = if why.contains(name.as_str()) { format!("{what}: {why}") } else { format!("{what}: {name}: {why}") };
        let now = |part: &Part| content.row(&part.key).and_then(|row| row.set(all).clone());
        let now: Vec<Option<String>> = job.change.parts.iter().map(now).collect();
        self.wrong(what);
        if job.pick.is_none() {
            self.changes.push(job.change.clone());
            return;
        }
        if self.jobs.iter().any(|waits| waits.change.is_like(&job.change)) {
            return; // it was changed again since
        }
        // The changes from where it still is on didn't happen. Or else the last one got this far.
        let was = |change: &Change| change.parts.iter().map(|part| &part.before).eq(&now);
        let from = self.changes.iter().rposition(|change| change.is_like(&job.change) && was(change));
        if let Some(from) = from {
            let mut at = 0;
            self.changes.retain(|change| {
                at += 1;
                at <= from || !change.is_like(&job.change)
            });
        } else if let Some(change) = self.changes.iter_mut().rev().find(|change| change.is_like(&job.change)) {
            for (part, now) in change.parts.iter_mut().zip(now) {
                part.after = now;
            }
        }
    }

    /// Whether the note is about what is chosen now.
    fn is_noted(&self) -> bool {
        self.noted == (self.row().key.clone(), self.all)
    }

    /// Take what the files say now, also if someone else changed them.
    fn renew(&mut self, content: Content) {
        let key = self.row().key.clone();
        self.at = content.rows.iter().position(|row| row.key == key).unwrap_or(0);
        self.all |= content.project.is_none();
        self.content = content;
    }
}

/// Where the parts of a row start, in a pane of that width.
struct Columns {
    narrow: bool,
    part: i64,
    value: i64,
    from: i64,
}

fn columns(cols: i64) -> Columns {
    if cols < 80 {
        Columns { narrow: true, part: 14, value: 22, from: 43 }
    } else {
        Columns { narrow: false, part: 15, value: 23, from: 48 }
    }
}

fn width(line: &[Piece]) -> i64 {
    line.iter().map(Piece::width).sum()
}

fn pad(line: &mut Line, to: i64) {
    line.push(plain(" ".repeat((to - width(line)).max(0) as usize)));
}

/// Cut to that width, and marked if it was.
fn cut(text: &str, room: i64) -> String {
    if fit(text, i64::MAX).1 <= room {
        text.to_owned()
    } else {
        format!("{}…", fit(text, room - 1).0)
    }
}

/// In lines of at most that width, broken between words, or in one that is longer.
fn wrap(text: &str, room: i64) -> Vec<String> {
    let (mut lines, mut line, room) = (Vec::new(), String::new(), room.max(8));
    for word in text.split_whitespace() {
        if !line.is_empty() && fit(&line, i64::MAX).1 + 1 + fit(word, i64::MAX).1 > room {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        let mut rest = word;
        while fit(rest, i64::MAX).1 > room {
            let start = fit(rest, room).0;
            lines.push(start.to_owned());
            rest = &rest[start.len()..];
        }
        line.push_str(rest);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

impl State {
    /// What is changed, and with it what comes from there: this project is blue, and all of them are purple.
    fn color(&self, all: bool, p: &Palette) -> Rgb {
        if all {
            p.pink
        } else {
            p.blue
        }
    }

    fn title(&self, cols: i64, p: &Palette) -> Line {
        let tab = |text: &str, all: bool| {
            let text = format!(" {text} ");
            let piece = if all == self.all { s(text, p.ink).bold().on(self.color(all, p)) } else { s(text, p.dim).on(p.track) };
            piece.key(Press::All(all))
        };
        let mut title = vec![plain("Settings for ").bold()];
        if let Some(project) = &self.content.project {
            title.extend([tab(&cut(project, (cols - 30).max(6)), false), plain(" ")]);
        }
        title.push(tab("all projects", true));
        title
    }

    /// `named` is whether it says whose it is: only the first row in sight of a role does.
    fn line(&self, at: usize, named: bool, cols: i64, p: &Palette) -> Line {
        let (row, all, on) = (&self.content.rows[at], self.all, at == self.at);
        let (columns, mine, from) = (columns(cols), self.color(all, p), row.from(all));
        let bold = |piece: Piece, bold: bool| if bold { piece.bold() } else { piece };
        let mut line = vec![s(if on { "▌" } else { " " }, mine).key(Press::Row(at)), plain(" ")];
        if named || row.part.is_empty() {
            line.push(bold(plain(&row.label), on));
        }
        if !row.part.is_empty() {
            pad(&mut line, columns.part);
            line.push(if on { plain(&row.part).bold() } else { s(&row.part, p.dim) });
        }
        pad(&mut line, columns.value);

        let typing = self.typing.as_ref().filter(|_| on);
        let changes = row.changes(all);
        let arrow = |text: &str, by| if on { s(text, mine).bold() } else { s(text, p.off) }.key(Press::Flip(at, by));
        let words = match from {
            From::Each => "set in each project".to_owned(),
            _ => self.words(row, row.value(all), all),
        };
        let says_default = words.starts_with("default");
        // Where it's from fits behind most values. A longer one is cut, as far as something is there.
        let blank = typing.is_some() || !changes || from == From::Default && says_default && row.own.is_none();
        let room = if blank { cols } else { cols.min(columns.from - 1) } - columns.value - 4;
        if let Some(text) = typing {
            let mut tail = text.as_str();
            while fit(tail, i64::MAX).1 > room - 1 {
                tail = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
            }
            line.extend([arrow("‹ ", 0), plain(tail).bold(), s("█", p.text), arrow(" ›", 0)]);
        } else {
            let own = matches!((from, all), (From::Project, false) | (From::All, true));
            let quiet = !on && (matches!(from, From::Default | From::Each) || !changes);
            let value = cut(&words, room);
            let value = match () {
                () if row.wrong(all) => s(value, p.red),
                () if quiet => s(value, p.dim),
                () => plain(value),
            };
            if changes {
                line.extend([arrow("‹ ", -1), bold(value, own), arrow(" ›", 1)]);
            } else {
                line.extend([plain("  "), value]);
            }
        }

        if typing.is_none() {
            let words = |from| match (from, columns.narrow) {
                (From::Project, false) => "this project",
                (From::Project, true) => "here",
                (From::All, false) => "all projects",
                (From::All, true) => "all",
                (From::Default, _) if !says_default && changes => "default",
                _ => "",
            };
            let color = match from {
                From::Project => self.color(false, p),
                From::All if all => self.color(true, p),
                _ => p.dim,
            };
            let mut behind = vec![s(words(from), color)];
            // What else there is to know, as far as there's room for it.
            let more = match (from, &row.own, &self.content.project) {
                (From::Project, ..) if !row.is("alone") && !row.is("own-wrong") => {
                    Some((format!("others: {}", row.shown(row.plain(false))), p.dim))
                }
                (From::All | From::Default, Some(own), Some(project)) if all => {
                    Some((format!("{project} has its own: {}", row.shown(own)), self.color(false, p)))
                }
                _ => None,
            };
            if let Some((more, color)) = more.filter(|_| !columns.narrow) {
                if width(&behind) > 0 {
                    behind.push(s(" · ", p.dim));
                }
                behind.push(s(more, color));
                if columns.from + width(&behind) > cols {
                    behind.truncate(1);
                }
            }
            if width(&behind) > 0 && columns.from + width(&behind) <= cols {
                pad(&mut line, columns.from);
                line.extend(behind);
            }
        }
        if on {
            pad(&mut line, cols);
            line = line.into_iter().map(|piece| piece.on(p.track)).collect();
        }
        line
    }

    /// Below the table: what the chosen row can be, what it does, from when a change counts, and what was just saved.
    fn block(&self, cols: i64, p: &Palette) -> Vec<Line> {
        let (row, all) = (self.row(), self.all);
        let value = row.value(all);
        let mut block = Vec::new();
        let mut strip = vec![plain(" ")];
        let mut offer = |text: &str, on: bool, to: Press| {
            let text = format!(" {text} ");
            if width(&strip) + fit(&text, i64::MAX).1 > cols {
                block.push(std::mem::replace(&mut strip, vec![plain(" ")]));
            }
            strip.push(if on { plain(text).bold().on(p.off) } else { s(text, p.dim).key(to) });
        };
        if row.from(all) != From::Each {
            for (place, choice) in row.choices.iter().enumerate() {
                offer(&choice.shown, self.typing.is_none() && choice.value == value, Press::Pick(place));
            }
            if row.typed.is_some() {
                if !row.choices.iter().any(|choice| choice.value == value) && self.typing.is_none() {
                    offer(&cut(value, cols - 12), true, Press::Type);
                }
                offer("other…", self.typing.is_some(), Press::Type);
            }
        }
        block.push(strip);

        let mut say = |text: &str, mark: &str, color: Option<Rgb>| {
            for (i, part) in wrap(text, cols - 3 - length(mark)).into_iter().enumerate() {
                let part = format!("  {}{part}", if i == 0 { mark.to_owned() } else { " ".repeat(mark.chars().count()) });
                block.push(vec![color.map_or_else(|| plain(&part), |color| s(&part, color))]);
            }
        };
        let help = row.choices.iter().find(|choice| choice.value == value).map_or(&row.help, |choice| &choice.help);
        match (&self.typing, &row.typed) {
            (Some(_), Some((_, help))) => say(help, "", None),
            _ if row.wrong(all) => {
                say(help, "", None);
                say(&format!("{value} is wrong here. It can be {}.", row.values), "", Some(p.red));
            }
            _ if row.from(all) == From::Each => {
                say(&format!("{} It's set in each project, never for all at once.", row.help), "", None)
            }
            _ => say(help, "", None),
        }
        let changed = self.note.is_some() && self.is_noted();
        let when = if self.start { "Counts from the start." } else { &row.when };
        let when = match (&self.note, &row.own, &self.content.project) {
            _ if row.from(all) == From::Each => String::new(),
            (Some(Note::Warned(_, warning)), ..) => warning.clone(),
            (_, Some(_), Some(project)) if all => {
                let but = format!("{}, but not in {project}, which has its own.", when.trim_end_matches('.'));
                if fit(&but, i64::MAX).1 <= cols - 3 {
                    but
                } else {
                    when.to_owned()
                }
            }
            _ => when.to_owned(),
        };
        let stands_out = matches!(self.note, Some(Note::Warned(..))) || changed && row.is("restart") && !self.start;
        say(&when, "", Some(if stands_out { p.yellow } else { p.dim }));
        match (&self.failed, &self.note) {
            (Some((why, _)), _) => say(why, "✗ ", Some(p.red)),
            (_, Some(Note::Saving)) => say("Saving…", "", Some(p.dim)),
            (_, Some(Note::Saved(done) | Note::Warned(done, _))) => say(done, "✓ ", Some(p.green)),
            _ => {}
        }
        if !columns(cols).narrow {
            block.resize(block.len().max(4), Vec::new()); // so that nothing below it moves
        }
        block
    }

    fn keys(&self, cols: i64, p: &Palette) -> Vec<Line> {
        let row = self.row();
        let mut keys: Vec<(&str, String, Option<Press>)> = Vec::new();
        if self.typing.is_some() {
            keys.push(("enter", "save".to_owned(), Some(Press::Enter)));
            keys.push(("esc", "leave it as it was".to_owned(), Some(Press::Esc)));
        } else {
            if self.start {
                keys.push(("enter", "start".to_owned(), Some(Press::Enter)));
            }
            keys.push(("↑↓", "choose".to_owned(), None));
            if row.changes(self.all) {
                keys.push(("←→", "change".to_owned(), None));
                if let Some((what, _)) = &row.typed {
                    keys.push((if self.start { "t" } else { "enter" }, format!("type {what}"), Some(Press::Type)));
                }
            }
            if !self.changes.is_empty() {
                keys.push(("u", "undo".to_owned(), Some(Press::Char('u'))));
            }
            if let Some(project) = &self.content.project {
                let other = if self.all { format!("only {}", cut(project, 24)) } else { "all projects".to_owned() };
                keys.push(("tab", other, Some(Press::Tab)));
            }
            keys.push(("q", if self.start { "start nothing" } else { "done" }.to_owned(), Some(Press::Char('q'))));
        }
        let gap = if columns(cols).narrow { 2 } else { 3 };
        let (mut lines, mut line) = (Vec::new(), vec![plain("  ")]);
        for (key, does, to) in keys {
            if width(&line) + length(key) + 1 + length(&does) > cols && line.len() > 1 {
                lines.push(std::mem::replace(&mut line, vec![plain("  ")]));
            }
            line.extend([plain(key).bold().key(to), s(format!(" {does}"), p.dim).key(to), plain(" ".repeat(gap))]);
        }
        lines.push(line);
        lines
    }

    /// The user's own rules, which are only shown. For all projects, without those of this one.
    fn rules(&self, cols: i64, p: &Palette) -> Vec<Line> {
        let columns = columns(cols);
        let mut lines = Vec::new();
        for (all, text) in self.content.rules.iter().filter(|(all, _)| *all || !self.all) {
            for (i, part) in wrap(text, columns.from.min(cols) - 4).into_iter().enumerate() {
                let mut line = vec![plain("  "), plain(part)];
                if i == 0 && columns.from + 4 <= cols {
                    pad(&mut line, columns.from);
                    let words = match (all, columns.narrow) {
                        (true, false) => "all projects",
                        (true, true) => "all",
                        (false, false) => "this project",
                        (false, true) => "here",
                    };
                    line.push(s(words, if *all && !self.all { p.dim } else { self.color(*all, p) }));
                }
                lines.push(line);
            }
        }
        if !lines.is_empty() {
            lines.insert(0, vec![plain("rules").bold()]);
            lines.push(vec![s(cut("  To change a rule, tell the coordinator.", cols), p.dim)]);
        }
        lines
    }

    fn frame(&self, cols: i64, rows: i64, p: &Palette) -> Vec<Line> {
        let (block, keys, rows) = (self.block(cols, p), self.keys(cols, p), rows.max(1));
        let count = self.content.rows.len();
        // An empty line between the groups: before the roles, and after them.
        let starts = |at: usize| at > 0 && self.content.rows[at].part.is_empty() != self.content.rows[at - 1].part.is_empty();
        let groups = (0..count).filter(|&at| starts(at)).count();
        let intro = match (self.lost, self.start) {
            (true, _) => Some("No project was found here, so this is only what counts for all projects."),
            (_, true) => Some("This is how it will work here. Change what you like now, or later with heel settings."),
            _ => None,
        };
        let intro = intro.map_or_else(Vec::new, |intro| wrap(intro, cols - 3));
        // In a short pane the empty lines go first, and then the table scrolls. Who sees this for the first time has to
        // know what it is, though.
        let rest = 1 + block.len() + keys.len();
        let says_intro = rows as usize >= rest + intro.len() + 5;
        let rest = rest + if says_intro { intro.len() } else { 0 };
        let mut spare = (rows as usize).saturating_sub(rest + count);
        let mut fits = |lines: usize| {
            let there = spare >= lines;
            spare -= if there { lines } else { 0 };
            there
        };
        let (above_block, below_title, above_keys) = (fits(1), fits(1), fits(1));
        let between = fits(groups);
        let seen = (rows as usize).saturating_sub(rest).clamp(1, count);
        let first = (self.at + 1 + seen / 2).min(count).saturating_sub(seen).min(self.at);

        let mut out = vec![self.title(cols, p)];
        out.extend(intro.iter().filter(|_| says_intro).map(|line| vec![s(line, p.dim)]));
        let air = |out: &mut Vec<Line>, there: bool| out.extend(there.then(Vec::new));
        air(&mut out, below_title);
        for at in first..first + seen {
            air(&mut out, between && starts(at));
            let named = at == first || starts(at) || self.content.rows[at].label != self.content.rows[at - 1].label;
            out.push(self.line(at, named, cols, p));
        }
        air(&mut out, above_block);
        out.extend(block);
        air(&mut out, above_keys);
        out.extend(keys);
        // The rules have what is left, if that is enough for one.
        let (rules, left) = (self.rules(cols, p), (rows - out.len() as i64 - 1).max(0) as usize);
        if !rules.is_empty() && between && left >= 3 {
            out.push(Vec::new());
            let (all, last) = (rules.len() <= left, left - 1);
            out.extend(rules.into_iter().take(if all { left } else { last }));
            if !all {
                out.push(vec![s(cut("  … all of them: heel settings --once", cols), p.dim)]);
            }
        }
        out.truncate(rows as usize);
        out
    }
}

/// The table, with the threads that save it and ask what the defaults are.
pub struct Table {
    state: Mutex<State>,
    /// Something was pressed, or done.
    news: Condvar,
    project: Project,
}

/// How long it's said at least that something wasn't saved.
const SEEN: Duration = Duration::from_secs(1);
/// How often it looks whether someone else changed the settings.
const LOOK: Duration = Duration::from_secs(2);
/// The exit status that says that no coordinator is to start.
const NOTHING: i32 = 3;
/// How long the end waits for what is still being saved.
const PATIENCE: Duration = Duration::from_secs(15);

fn read(project: &Project) -> Result<Content, String> {
    Settings::new(Place::here(), project).table().map(cleaned)
}

impl Table {
    /// With the flag of `heel settings`, if there is one.
    pub fn open(flag: Option<&str>) -> Result<Self, String> {
        let project = Project::here(flag.is_some())?;
        let content = read(&project)?;
        let (all, start, lost) = (content.project.is_none(), flag == Some("--start"), project.name.is_empty());
        let state = State { all, content, start, lost, ..State::default() };
        Ok(Table { state: Mutex::new(state), news: Condvar::new(), project })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Save what was changed, one after the other, and in between see what others changed.
    fn keep(&self) {
        let mut before: Option<Vec<Stamp>> = None;
        loop {
            let mut state = self.lock();
            if state.jobs.is_empty() {
                state = self.news.wait_timeout(state, LOOK).unwrap_or_else(PoisonError::into_inner).0;
            }
            let files = state.content.files.clone();
            let stamps = || files.iter().map(|name| stamp(path(name))).collect::<Vec<_>>();
            if let Some(job) = state.jobs.pop_front() {
                state.busy = true;
                drop(state);
                let said = job.save(Settings::new(Place::here(), &self.project));
                before = Some(stamps());
                let content = read(&self.project).ok();
                let ends = self.lock().saved(job, said, content);
                self.news.notify_all();
                if ends {
                    live::end();
                }
                live::ring();
                continue;
            }
            drop(state);
            let now = stamps();
            if before.as_ref() != Some(&now) {
                before = Some(now); // from before it's read, so that a change meanwhile isn't missed
                if let Ok(content) = read(&self.project) {
                    let mut state = self.lock();
                    if state.jobs.is_empty() && state.content != content {
                        state.renew(content);
                        live::ring();
                    }
                }
            }
        }
    }

    /// Find out what the defaults are now, one after the other, as that takes a moment.
    fn ask(&self) {
        loop {
            let state = self.lock();
            let Some((role, question)) = state.unknown() else {
                drop(self.news.wait(state).unwrap_or_else(PoisonError::into_inner));
                continue;
            };
            drop(state);
            let on = ROLES
                .into_iter()
                .find(|one| one.name() == role)
                .map(|role| Settings::new(Place::here(), &self.project).runs_on(role));
            let place = Place::here();
            let said = on.and_then(|on| place.agents.runs_as(&on.ok()?, &question.1).ok()).unwrap_or_default();
            let (model, effort) = said.split_once('\t').unwrap_or_default();
            self.lock().runs_as.insert(question, (clean(model), clean(effort)));
            live::ring();
        }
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
        self.lock().frame(cols, rows, palette)
    }

    fn press(&self, press: Press) -> Then {
        let then = self.lock().press(press);
        self.news.notify_all();
        then
    }

    fn leave(&self) -> (Option<String>, i32) {
        let (mut state, end) = (self.lock(), Instant::now() + PATIENCE);
        // With a signal, such as Ctrl-C, the user left, even if they pressed enter before: what's still being saved is
        // waited for, but nothing starts.
        let went_on = state.went_on;
        let mut left = PATIENCE;
        while (state.busy || !state.jobs.is_empty()) && !left.is_zero() {
            state = self.news.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
            left = end.saturating_duration_since(Instant::now());
        }
        let wrong = match &state.failed {
            _ if left.is_zero() => Some("The last change may not be saved: see heel settings".to_owned()),
            Some((why, _)) => Some(why.clone()),
            None => None,
        };
        let status = match (state.start, went_on) {
            (true, true) => 0,
            (true, false) => NOTHING,
            _ => i32::from(wrong.is_some()),
        };
        (wrong.map(|wrong| format!("heel: {wrong}")), status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{paint_plain, pressed};
    use crate::settings::rows::Choice;
    use crate::theme::OWN;

    /// As settings.sh prints it, but shorter.
    const TABLE: &str = "\
file\t/settings.md
project\twebsite
setting\tReview\tReview\t\tthorough\tskim\tskim\t\tCounts from the next review.\tnone, skim, thorough
place\t- Merge:\t- PRs:
choice\tnone\tnone\tHow agents check. none: they don't.
choice\tskim\tskim\tHow agents check. skim: a quick look.
choice\tthorough\tthorough\tHow agents check. thorough: a full one.
choice\t\t\tHow agents check.
setting\tMerge\tMerge\t\tme\t\tyou\talone\tCounts from the next pull request.\tyou or the coordinator
choice\tyou\tyou\tWho merges. you: on GitHub.
choice\tme\tthe coordinator\tWho merges. the coordinator: it does.
choice\t\t\tWho merges.
setting\tPRs\tPRs\t\t\t\tsingle\t\tCounts for new topics.\tsingle, stacked
choice\tsingle\tsingle\tOne.
choice\tstacked\tstacked\tMany.
choice\t\t\tSome.
setting\tLead tool\tLead\ttool\t\t\tClaude Code\t\t\t
choice\tClaude Code\tClaude Code\tThe only one that works so far.
setting\tLead model\tLead\tmodel\t\tfable\tdefault\trestart\tCounts for new leads.\ta model
type\ta model\tType a model.
choice\tdefault\tdefault\tThe model of leads.
choice\tfable\tfable\tThe model of leads.
choice\tsonnet\tsonnet\tThe model of leads.
choice\t\t\tThe model of leads.
setting\tLead effort\tLead\teffort\t\t\tdefault\t\tCounts for new leads.\tan effort
choice\tdefault\tdefault\tHow long leads think.
choice\thigh\thigh\tHow long leads think.
choice\t\t\tHow long leads think.
setting\tAnimations\tAnimations\t\t\t\ton\t\tCounts within seconds.\ton, off
choice\ton\ton\tWhether they move.
choice\toff\toff\tWhether they move.
choice\t\t\tWhether they move.
rule\tall\tWrite pull requests in English
rule\tproject\tRun npm ci first
end";

    /// As it's read, from such lines.
    fn content(text: &str) -> Content {
        let mut content = Content::default();
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let own = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match (parts[0], &own(&parts[1..])[..], content.rows.last_mut()) {
                ("file", [path], _) => content.files.push(path.clone()),
                ("project", [name], _) => content.project = Some(name.clone()),
                ("setting", [key, label, part, own, shared, default, flags, when, values], _) => content.rows.push(Row {
                    key: key.clone(),
                    label: label.clone(),
                    part: part.clone(),
                    own: some(own),
                    shared: some(shared),
                    default: default.clone(),
                    flags: flags.split_whitespace().map(str::to_owned).collect(),
                    when: when.clone(),
                    values: values.clone(),
                    ..Row::default()
                }),
                ("place", [own, shared], Some(row)) => row.below = (own.clone(), shared.clone()),
                ("type", [what, help], Some(row)) => row.typed = Some((what.clone(), help.clone())),
                ("choice", [value, _, help], Some(row)) if value.is_empty() => row.help = help.clone(),
                ("choice", [value, shown, help], Some(row)) => {
                    row.choices.push(Choice { value: value.clone(), shown: shown.clone(), help: help.clone() });
                }
                ("rule", [whose, rule], _) => content.rules.push((whose == "all", rule.clone())),
                ("end", ..) => {}
                _ => panic!("{line}"),
            }
        }
        content
    }

    /// What settings.sh would be called with to save it.
    fn args(job: &Job) -> Vec<String> {
        let mut args = if job.change.all { vec!["--shared"] } else { vec![] };
        if let Some(value) = &job.pick {
            args.extend(["pick", &job.change.parts[0].key, value]);
            args.extend(job.change.parts.iter().map(|part| part.below.as_str()));
        } else {
            args.push("back");
            args.extend(job.parts().into_iter().flat_map(|(key, now, before, below)| [key, now, before, below]));
        }
        args.into_iter().map(str::to_owned).collect()
    }

    fn state(text: &str) -> State {
        let content = content(text);
        State { all: content.project.is_none(), content, ..State::default() }
    }

    fn shown(state: &State, cols: i64, rows: i64) -> Vec<String> {
        state.frame(cols, rows, &OWN).iter().map(|line| paint_plain(line, 500).trim_end().to_owned()).collect()
    }

    fn keys(state: &mut State, keys: &[Press]) {
        for &key in keys {
            state.press(key);
        }
    }

    /// Its value for this project and for all of them, as it would be written.
    fn of<'a>(state: &'a State, key: &str) -> (Option<&'a str>, Option<&'a str>) {
        let row = state.content.row(key).unwrap();
        (row.own.as_deref(), row.shared.as_deref())
    }

    /// The jobs are done, and nobody else changed anything.
    fn done(state: &mut State) {
        while let Some(job) = state.jobs.pop_front() {
            state.busy = true;
            let content = state.content.clone();
            state.saved(job, Ok(String::new()), Some(content));
        }
    }

    #[test]
    fn it_says_what_counts_and_where_from() {
        let mut state = state(TABLE);
        state.runs_as.insert(("Claude Code".to_owned(), "fable".to_owned()), ("fable".to_owned(), "medium".to_owned()));
        let table = "\
Settings for  website   all projects

▌ Review               ‹ thorough ›             this project · others: skim
  Merge                ‹ the coordinator ›      this project
  PRs                  ‹ single ›               default

  Lead         tool      Claude Code
               model   ‹ fable ›                all projects
               effort  ‹ default (medium) ›

  Animations           ‹ on ›                   default

  none  skim  thorough
  How agents check. thorough: a full one.
  Counts from the next review.


  ↑↓ choose   ←→ change   tab all projects   q done

rules
  Write pull requests in English                all projects
  Run npm ci first                              this project
  To change a rule, tell the coordinator.";
        assert_eq!(shown(&state, 110, 40).join("\n"), table);
        keys(&mut state, &[Press::Tab, Press::Down]);
        let all = shown(&state, 110, 40);
        assert_eq!(all[2], "  Review               ‹ skim ›                 all projects · website has its own: thorough");
        assert_eq!(all[3], "▌ Merge                  set in each project");
        assert_eq!(all[13], "  Who merges. It's set in each project, never for all at once.");
        assert!(!all.iter().any(|line| line.contains("npm ci") || line.contains("change   ")), "{all:#?}");
    }

    #[test]
    fn it_fits_any_pane_and_the_chosen_row_is_there() {
        let long = "a-model-with-quite-a-name-that-no-column-has-room-for";
        for text in
            [TABLE.to_owned(), TABLE.replace("\t\tfable", &format!("\t{long}\tfable")).replace("website", &long.repeat(2))]
        {
            for (cols, rows) in (36..125).step_by(11).flat_map(|cols| (14..45).step_by(10).map(move |rows| (cols, rows))) {
                let mut state = state(&text);
                for at in 0..state.content.rows.len() * 2 {
                    keys(&mut state, &[Press::All(at % 2 == 1), Press::Row(at / 2)]);
                    for typing in [None, Some(long.to_owned())] {
                        state.typing = typing;
                        let lines = shown(&state, cols, rows);
                        let wide = lines.iter().find(|line| fit(line, i64::MAX).1 > cols);
                        assert_eq!(wide, None, "in {cols} columns");
                        assert!(lines.len() as i64 <= rows, "{} lines in {rows}", lines.len());
                        assert!(lines.iter().any(|line| line.starts_with('▌')), "{lines:#?}");
                    }
                }
            }
        }
        // However small.
        for (cols, rows) in (1..40).flat_map(|cols| (1..14).map(move |rows| (cols, rows))) {
            assert!(state(TABLE).frame(cols, rows, &OWN).len() as i64 <= rows);
        }
    }

    #[test]
    fn flips_go_round_and_are_one_change() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Right, Press::Right, Press::Left]);
        assert_eq!(of(&state, "Review"), (Some("none"), Some("skim")));
        assert_eq!(state.jobs.len(), 1, "only the last one is still to be saved: {:?}", state.jobs);
        done(&mut state);
        assert_eq!(state.note, Some(Note::Saved("Saved for website. It was thorough.".to_owned())));
        // The same as for all projects: it follows them again.
        keys(&mut state, &[Press::Right]);
        assert_eq!(of(&state, "Review"), (None, Some("skim")));
        done(&mut state);
        assert_eq!(state.note, Some(Note::Saved("Saved: website follows all projects again. It was thorough.".to_owned())));
        keys(&mut state, &[Press::Char('u')]);
        assert_eq!(of(&state, "Review"), (Some("thorough"), Some("skim")));
        assert!(state.changes.is_empty());
    }

    #[test]
    fn undo_goes_back_one_change_after_another_wherever_it_was() {
        let mut state = state(TABLE);
        let before = state.content.clone();
        keys(&mut state, &[Press::Flip(2, 1), Press::Tab, Press::Flip(0, 1), Press::Tab, Press::Down, Press::Flip(6, 1)]);
        assert_eq!(
            (of(&state, "PRs").0, of(&state, "Review").1, of(&state, "Animations").0),
            (Some("stacked"), Some("thorough"), Some("off"))
        );
        assert_eq!(state.changes.len(), 3);
        keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
        assert_eq!((state.at, state.all), (0, true), "it goes to where that was");
        assert_eq!(args(state.jobs.back().unwrap()), ["--shared", "back", "Review", "thorough", "skim", "- PRs:"]);
        keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
        assert_eq!(state.content, before);
        assert_eq!(args(state.jobs.back().unwrap()), ["back", "PRs", "stacked", "", ""], "there was no line, so it's taken out");
    }

    #[test]
    fn a_change_that_comes_back_is_none() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Down, Press::Right, Press::Right]);
        assert_eq!(of(&state, "Merge").0, Some("me"));
        assert!(state.changes.is_empty());
        assert!(!shown(&state, 110, 40).join("\n").contains("undo"));
    }

    #[test]
    fn a_model_can_be_typed_and_left() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Row(4), Press::Enter, Press::Char('q'), Press::Char('u'), Press::Back, Press::Char('x')]);
        assert_eq!(state.typing.as_deref(), Some("qx"));
        keys(&mut state, &[Press::Esc]);
        assert_eq!(of(&state, "Lead model"), (None, Some("fable")));
        keys(&mut state, &[Press::Type, Press::Char('x'), Press::Enter]);
        assert_eq!(of(&state, "Lead model"), (Some("x"), Some("fable")));
        assert!(shown(&state, 110, 40).contains(&"  default  fable  sonnet  x  other…".to_owned()));
        // Nothing typed changes nothing, and what is behind the typed one is the first.
        keys(&mut state, &[Press::Enter, Press::Enter, Press::Right]);
        assert_eq!(of(&state, "Lead model").0, Some("default"));
        // There is nothing to type elsewhere.
        keys(&mut state, &[Press::Row(2), Press::Enter]);
        assert_eq!((state.typing.clone(), of(&state, "PRs").0), (None, Some("stacked")));
    }

    fn typed(state: &mut State, text: &str) {
        keys(state, &[Press::Type]);
        text.chars().for_each(|c| keys(state, &[Press::Char(c)]));
        keys(state, &[Press::Enter]);
    }

    #[test]
    fn a_model_typed_with_an_effort_is_both_and_one_change() {
        let mut state = state(TABLE);
        let before = state.content.clone();
        keys(&mut state, &[Press::Row(4)]);
        typed(&mut state, "  opus   xhigh ");
        assert_eq!((of(&state, "Lead model").0, of(&state, "Lead effort").0), (Some("opus"), Some("xhigh")));
        assert_eq!(args(&state.jobs[0]), ["pick", "Lead model", "opus xhigh", "", ""]);
        assert_eq!(state.changes.len(), 1);
        // A flip before that is saved doesn't take the effort's place.
        keys(&mut state, &[Press::Right]);
        assert_eq!(state.jobs.len(), 2);
        keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
        assert_eq!(state.content, before);
        assert_eq!(args(state.jobs.back().unwrap()), ["back", "Lead effort", "xhigh", "", "", "Lead model", "opus", "", ""]);
        done(&mut state);
        assert_eq!(state.note, Some(Note::Saved("Undone for website: it's fable and default again.".to_owned())));
        // The effort alone, and what is no pair: settings.sh says what's wrong with that.
        typed(&mut state, "fable high");
        assert_eq!((of(&state, "Lead model").0, of(&state, "Lead effort").0), (None, Some("high")));
        typed(&mut state, "opus max (claude)");
        assert_eq!(args(state.jobs.back().unwrap()), ["pick", "Lead model", "opus max", "", ""]);
        typed(&mut state, "sonnet for now");
        assert_eq!(args(state.jobs.back().unwrap()), ["pick", "Lead model", "sonnet for now", ""]);
    }

    #[test]
    fn a_choice_can_be_typed_as_it_is_shown() {
        let text = TABLE
            .replace("choice\ton\ton\t", "type\ta word\tType it.\nchoice\ton\tvery much\t")
            .replace("\ton\t\tCounts", "\toff\t\tCounts");
        let mut state = state(&text);
        keys(&mut state, &[Press::Row(6)]);
        typed(&mut state, "very much");
        assert_eq!(of(&state, "Animations").0, Some("on"));
    }

    #[test]
    fn a_line_that_says_more_stays() {
        let mut state = state(&TABLE.replace("thorough\tskim\tskim\t", "thorough\tskim\tskim\town-more"));
        keys(&mut state, &[Press::Left]);
        assert_eq!(of(&state, "Review"), (Some("skim"), Some("skim")));
        done(&mut state);
        assert_eq!(state.note, Some(Note::Saved("Saved for website. It was thorough.".to_owned())));
    }

    #[test]
    fn what_someone_else_changed_since_is_not_undone() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Right]);
        done(&mut state);
        let mut theirs = state.content.clone();
        theirs.put("Review", false, Some("skim".to_owned()));
        state.renew(theirs.clone());
        // Another flip is a change of its own then: what it takes back is theirs.
        keys(&mut state, &[Press::Right]);
        assert_eq!(
            state.changes.iter().map(|change| change.parts[0].before.as_deref()).collect::<Vec<_>>(),
            [Some("thorough"), Some("skim")]
        );
        done(&mut state);
        keys(&mut state, &[Press::Char('u'), Press::Char('u'), Press::Char('q')]);
        state.jobs.pop_front();
        let job = state.jobs.pop_front().unwrap();
        assert_eq!(args(&job), ["back", "Review", "none", "thorough", "- Merge:"]);
        assert!(!state.saved(job, Ok("Review was changed".to_owned()), Some(theirs)));
        assert_eq!((of(&state, "Review").0, state.changes.len()), (Some("skim"), 0));
        assert!(shown(&state, 110, 40).contains(&"  ✗ Not undone: Review was changed".to_owned()));
    }

    #[test]
    fn undo_goes_back_to_what_was_saved_if_a_later_flip_was_not() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Right]);
        let (job, one) = (state.jobs.pop_front().unwrap(), state.content.clone());
        state.busy = true;
        keys(&mut state, &[Press::Right]);
        state.saved(job, Ok(String::new()), Some(one.clone()));
        let job = state.jobs.pop_front().unwrap();
        state.saved(job, Err("no".to_owned()), Some(one));
        keys(&mut state, &[Press::Char('u')]);
        assert_eq!(args(&state.jobs[0]), ["back", "Review", "none", "thorough", "- Merge:"]);
    }

    #[test]
    fn what_was_not_saved_is_said_and_shown_as_it_is() {
        let mut state = state(TABLE);
        let before = state.content.clone();
        keys(&mut state, &[Press::Right, Press::Char('q')]);
        assert_eq!(state.ending, Some(false));
        let job = state.jobs.pop_front().unwrap();
        let ends = state.saved(job, Err("can't write it".to_owned()), Some(before.clone()));
        assert!(!ends, "the user has to see it");
        assert_eq!((&state.content, state.changes.len()), (&before, 0));
        assert!(shown(&state, 110, 40).contains(&"  ✗ Not saved: Review: can't write it".to_owned()));
    }

    #[test]
    fn what_was_not_saved_is_said_although_more_is_on_its_way() {
        let mut state = state(TABLE);
        let before = state.content.clone();
        keys(&mut state, &[Press::Right, Press::Row(2), Press::Right, Press::Char('q')]);
        assert_eq!((state.jobs.len(), state.changes.len()), (2, 2));
        let job = state.jobs.pop_front().unwrap();
        assert!(!state.saved(job, Err("can't write it".to_owned()), Some(before.clone())));
        assert_eq!(state.changes.iter().map(|change| change.parts[0].key.as_str()).collect::<Vec<_>>(), ["PRs"]);
        done(&mut state);
        assert!(shown(&state, 110, 40).contains(&"  ✗ Not saved: Review: can't write it".to_owned()));
        // An undo that failed can be tried again.
        keys(&mut state, &[Press::Char('u')]);
        let job = state.jobs.pop_front().unwrap();
        state.saved(job, Err("PRs: no".to_owned()), None);
        assert_eq!(state.changes.len(), 1);
        assert!(shown(&state, 110, 40).contains(&"  ✗ Not undone: PRs: no".to_owned()));
    }

    #[test]
    fn at_the_first_start_enter_goes_on_and_q_does_not() {
        let start = || State { start: true, ..state(TABLE) };
        let mut state = start();
        assert_eq!((state.press(Press::Char('q')), state.went_on), (Then::End, false));
        assert_eq!((state.press(Press::Enter), state.went_on), (Then::End, true));
        // With a change on its way, once that is saved, and not if it couldn't be.
        for (said, goes) in [(Ok(String::new()), true), (Err("no".to_owned()), false)] {
            let mut state = start();
            keys(&mut state, &[Press::Right]);
            assert_eq!((state.press(Press::Enter), state.went_on), (Then::Draw, false));
            let (job, content) = (state.jobs.pop_front().unwrap(), state.content.clone());
            assert_eq!((state.saved(job, said, Some(content)), state.went_on), (goes, goes));
        }
        // An enter that was on its way when it failed doesn't go on. Once that could be read, it does.
        let mut state = start();
        state.failed = Some(("no".to_owned(), Instant::now()));
        assert_eq!((state.press(Press::Enter), state.went_on), (Then::Draw, false));
        state.failed = Some(("no".to_owned(), Instant::now().checked_sub(SEEN * 2).unwrap()));
        assert_eq!((state.press(Press::Enter), state.went_on), (Then::End, true));
        // A typed model has its own enter.
        let mut state = start();
        keys(&mut state, &[Press::Row(4), Press::Char('t'), Press::Char('x'), Press::Enter]);
        assert_eq!((of(&state, "Lead model").0, state.ending), (Some("x"), None));
        let lines = shown(&state, 110, 40);
        assert_eq!(lines[1], "This is how it will work here. Change what you like now, or later with heel settings.");
        assert!(lines.contains(&"  Counts from the start.".to_owned()), "{lines:#?}");
        let last = "  enter start   ↑↓ choose   ←→ change   t type a model   u undo   tab all projects   q start nothing";
        assert!(lines.contains(&last.to_owned()), "{lines:#?}");
    }

    #[test]
    fn it_says_when_no_project_was_found() {
        let lines = shown(&State { lost: true, ..state(TABLE) }, 110, 40);
        assert_eq!(lines[1], "No project was found here, so this is only what counts for all projects.");
    }

    #[test]
    fn ctrl_c_starts_nothing_even_after_enter() {
        let mut state = State { start: true, ..state(TABLE) };
        keys(&mut state, &[Press::Right, Press::Enter]);
        let (job, content) = (state.jobs.pop_front().unwrap(), state.content.clone());
        state.busy = true;
        let table = Arc::new(Table { state: Mutex::new(state), news: Condvar::new(), project: Project::named("website") });
        let saves = Arc::clone(&table);
        let saving = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            assert!(saves.lock().saved(job, Ok(String::new()), Some(content)));
            saves.news.notify_all();
        });
        assert_eq!(table.leave(), (None, NOTHING));
        saving.join().unwrap();
        table.lock().went_on = true;
        assert_eq!(table.leave(), (None, 0));
    }

    #[test]
    fn it_ends_once_all_is_saved() {
        let mut state = state(TABLE);
        assert_eq!(state.press(Press::Char('q')), Then::End);
        keys(&mut state, &[Press::Right]);
        assert_eq!(state.press(Press::Char('q')), Then::Draw);
        let (job, content) = (state.jobs.pop_front().unwrap(), state.content.clone());
        assert!(state.saved(job, Ok(String::new()), Some(content)));
    }

    #[test]
    fn saved_is_said_only_where_it_was_changed() {
        let mut state = state(TABLE);
        keys(&mut state, &[Press::Right, Press::Down]);
        done(&mut state);
        let lines = shown(&state, 110, 40);
        assert!(!lines.iter().any(|line| line.contains('✓')), "{lines:#?}");
    }

    #[test]
    fn a_wrong_value_is_red_and_says_what_it_can_be() {
        let state = state(&TABLE.replace("thorough\tskim\tskim\t", "deep\tskim\tskim\town-wrong"));
        let frame = state.frame(110, 40, &OWN);
        assert!(frame[2].contains(&s("deep", OWN.red).bold().on(OWN.track)), "{:?}", frame[2]);
        assert!(shown(&state, 110, 40).contains(&"  deep is wrong here. It can be none, skim, thorough.".to_owned()));
    }

    #[test]
    fn what_looks_clickable_is() {
        let state = state(TABLE);
        let frame = state.frame(110, 40, &OWN);
        let at = |row: usize, text: &str| {
            let line = paint_plain(&frame[row], 200);
            let start = line.find(text).unwrap_or_else(|| panic!("{text} isn't in {line}"));
            pressed(&frame[row], line[..start].chars().count() as i64)
        };
        assert_eq!(at(0, "all projects"), Some(Press::All(true)));
        assert_eq!((at(3, "‹"), at(3, "›")), (Some(Press::Flip(1, -1)), Some(Press::Flip(1, 1))));
        assert_eq!((at(3, "Merge"), at(3, "this project")), (Some(Press::Row(1)), Some(Press::Row(1))));
        assert_eq!(at(12, "skim"), Some(Press::Pick(1)));
        assert_eq!((at(17, "tab"), at(17, "done")), (Some(Press::Tab), Some(Press::Char('q'))));
    }

    #[test]
    fn it_prints_all_that_it_shows() {
        assert_eq!(content(TABLE).to_string(), TABLE);
    }
}
