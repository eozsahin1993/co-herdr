//! What becomes of a setting that is changed: whether it can be that, and what is written for it, and where.

use super::catalog::{split_words, Key, Role};
use super::in_force::Settings;
use crate::settings::data::agents::COORDINATOR;
use crate::settings::data::files::{In, Result};
use std::cell::RefCell;

/// How a value is written.
#[derive(Clone, Copy, Default)]
pub struct How<'a> {
    /// It was checked already.
    pub checked: bool,
    /// It's what was there before: unchecked, and with a line of its own even if it's the same as for all projects.
    pub exact: bool,
    /// Without a word about it.
    pub quiet: bool,
    /// How the item starts that a new line goes above.
    pub below: &'a str,
}

impl Settings {
    /// The file that is changed.
    pub fn target(&self) -> In {
        if self.is_shared {
            In::Shared
        } else {
            In::Own
        }
    }

    /// Whether a setting can be read from that, as it's written: a model can have its effort after it, and both an agent's name.
    pub fn reads_as(&self, key: Key, value: &str) -> bool {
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
    pub fn check(&self, key: Key, value: &str) -> Result<String> {
        if !self.reads_as(key, value) {
            return Err(format!("{} can be {}, not: {value}", key.label(), key.values()));
        }
        if key == Key::CompactAt && value != "default" {
            let least = self.place.agents.least_compact(COORDINATOR)?;
            let number = value.strip_suffix(['k', 'K']);
            let tokens = number.unwrap_or(value).parse().unwrap_or(0) * if number.is_some() { 1000 } else { 1 };
            if tokens < least {
                return Err(format!("{} can be {}k tokens or more, not: {value}", key.name(), least / 1000));
            }
        }
        let Some(role) = key.role() else { return Ok(String::new()) };
        // Both files are looked at while it's set: not half of it, then.
        for file in [In::Own, In::Shared] {
            if self.files.is_shut(file) {
                return Err(format!("can't read {}, so nothing was changed", self.files.path(file)));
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
        self.place.agents.check(&on, &model, &effort)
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
    pub fn set(&mut self, key: Key, value: &str, how: How) -> Result<String> {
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

    pub fn carry(&mut self, file: &str, dry: bool, quiet: bool) -> Result<()> {
        match self.files.carry(file, dry)? {
            Some(Ok(did)) if !quiet => self.say(did),
            Some(Err(why)) => self.warn(format!("settings.sh: {why}")),
            _ => {}
        }
        Ok(())
    }

    pub fn renew(&mut self, dry: bool) -> Result<()> {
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

    pub fn drop_from(&mut self, file: In, name: &str) -> Result<Vec<String>> {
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
    pub fn unset(&mut self, key: Key, quiet: bool, below: &str) -> Result<Vec<String>> {
        if let Some(role) = key.role() {
            let file = self.files.path(self.target()).to_owned();
            self.carry(&file, false, quiet)?;
            self.files.lock()?;
            self.part_lines(role, below)?;
        }
        self.drop(key.name())
    }

    /// Whether all can be read that is looked at after a change, to say what counts now. Else it has to fail before that.
    pub fn can_tell(&self, key: Key) -> Result<()> {
        // Who merges is only in the project's own.
        for file in [In::Own, In::Shared] {
            if (file == In::Own || key != Key::Merge) && self.files.said(file).is_err() {
                return Err(format!("can't read {}, so nothing was changed", self.files.path(file)));
            }
        }
        Ok(())
    }

    /// From when a change counts, for those that don't count at once.
    pub fn counts_from(&self, key: Key) -> Result<Vec<String>> {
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
    /// would tell the coordinator. None if herdr doesn't answer.
    fn can_start(&mut self, key: Key) -> Option<Vec<String>> {
        if key != Key::Workers {
            return Some(Vec::new());
        }
        self.files.unlock(); // all is written, and nobody has to wait for this
        self.place.can_start(&self.files.project)
    }

    pub fn say_what_can_start(&mut self, key: Key) {
        match self.can_start(key) {
            Some(topics) => topics.into_iter().for_each(|topic| self.say(topic)),
            None => self.warn(format!(
                "settings.sh: herdr doesn't answer, so it isn't known which queued topics can start now. Ask again later: {} --next",
                self.place.queue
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
        let Some(ready) = self.can_start(key) else {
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
}
