//! What becomes of a setting that is changed: whether it can be that, what is written for it, and where. All of it on the
//! files as they were read: ../data/editor.rs writes what comes of it.

use super::catalog::{split_words, Key, Role, COORDINATOR};
use super::in_force::{Result, Settings};
use super::lines::{In, Lines};

/// How a value is written.
#[derive(Clone, Copy, Default)]
pub struct How<'a> {
    /// It's what was there before: it gets a line of its own even if it's the same as for all projects.
    pub exact: bool,
    /// How the item starts that a new line goes above.
    pub below: &'a str,
}

/// What an agent has to be asked before a setting can be that.
pub enum Ask {
    Nothing,
    /// Whether Heel works with that kind of agent at all.
    Kind(String),
    /// The least that this one can compact at.
    Least(&'static str),
    /// Whether it can run with that model and that effort, each "" for none.
    Runs {
        on: String,
        model: String,
        effort: String,
    },
}

/// A setting to undo: its key, the value that the pick left there, the one to write back, each "" if there is no line, and how
/// the item below that line started.
pub type Undo<'a> = (Key, &'a str, &'a str, &'a str);

/// Fails if that is fewer tokens than the agent can compact at.
pub fn is_enough(key: Key, value: &str, least: u64) -> Result<()> {
    let number = value.strip_suffix(['k', 'K']);
    let tokens = number.unwrap_or(value).parse().unwrap_or(0) * if number.is_some() { 1000 } else { 1 };
    if tokens < least {
        return Err(format!("{} can be {}k tokens or more, not: {value}", key.name(), least / 1000));
    }
    Ok(())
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

    /// Fails if it can't be set to that, whatever the agent says that it's for.
    pub fn check(&self, key: Key, value: &str) -> Result<Ask> {
        if !self.reads_as(key, value) {
            return Err(format!("{} can be {}, not: {value}", key.label(), key.values()));
        }
        if key == Key::CompactAt && value != "default" {
            return Ok(Ask::Least(COORDINATOR));
        }
        if key == Key::Agent {
            return Ok(Ask::Kind(value.to_owned()));
        }
        let Some(role) = key.role() else { return Ok(Ask::Nothing) };
        // Both files are looked at while it's set: not half of it, then.
        for file in [In::Own, In::Shared] {
            if self.is_there(file) && self.said(file).is_err() {
                return Err(format!("can't read {}, so nothing was changed", self.path(file)));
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
        Ok(Ask::Runs { on, model, effort })
    }

    /// Who merges is never set for all projects at once.
    pub fn can_be_set(&self, key: Key) -> Result<()> {
        if self.is_shared && key == Key::Merge {
            return Err("who merges is set in each project, never for all at once: leave out --shared".to_owned());
        }
        Ok(())
    }

    /// Whether all can be read that is looked at after a change, to say what counts now. Else it has to fail before that.
    pub fn can_tell(&self, key: Key) -> Result<()> {
        // Who merges is only in the project's own.
        for file in [In::Own, In::Shared] {
            if (file == In::Own || key != Key::Merge) && self.said(file).is_err() {
                return Err(format!("can't read {}, so nothing was changed", self.path(file)));
            }
        }
        Ok(())
    }

    // --- What a file says after it ---

    /// Change what a file says. One that isn't there begins with its title.
    pub fn rewrite(&mut self, file: In, change: impl FnOnce(&Lines) -> String) -> Result<()> {
        let lines = self.said(file).map_err(|error| format!("{error}, so it stays as it is"))?;
        let text = change(&lines.started(file, &self.project.name));
        self.take_as(file, Lines::of(&text));
        self.changed = Some(file);
        Ok(())
    }

    /// Write a value in place of what the file says for it, or in a new line.
    fn write(&mut self, key: Key, value: &str, below: &str) -> Result<()> {
        self.rewrite(self.target(), |lines| lines.with_value(key.name(), value, below))
    }

    /// Two lines instead of one that has the model and the effort of a role.
    fn part_lines(&mut self, role: Role, below: &str) -> Result<()> {
        let lines = self.said(self.target())?;
        let (said, kind) = self.split_mark(lines.value(Key::Model(role)));
        let Some((model, effort)) = split_words(said).filter(|(_, effort)| !effort.is_empty()) else { return Ok(()) };
        let mark = if kind == "claude" { String::new() } else { format!(" ({kind})") };
        let (model, effort) = (format!("{model}{mark}"), format!("{effort}{mark}"));
        if lines.value(Key::Effort(role)).is_empty() {
            self.write(Key::Effort(role), &effort, below)?;
        }
        self.write(Key::Model(role), &model, below)
    }

    /// A value for each line that it takes: a model can have its effort behind it.
    fn apart(&self, key: Key, value: &str) -> Vec<(Key, String)> {
        let (said, _) = self.split_mark(value);
        match (key, split_words(said)) {
            (Key::Model(role), Some((model, effort))) if !effort.is_empty() => {
                let mark = &value[said.len()..];
                vec![(key, format!("{model}{mark}")), (Key::Effort(role), format!("{effort}{mark}"))]
            }
            _ => vec![(key, value.to_owned())],
        }
    }

    /// Set one, or a model and its effort. Gives what there is to say of it.
    pub fn set(&mut self, key: Key, value: &str, how: How) -> Result<Vec<String>> {
        self.can_be_set(key)?;
        let mut told = Vec::new();
        for (key, value) in self.apart(key, value) {
            told.extend(self.set_one(key, &value, how)?);
        }
        Ok(told)
    }

    fn set_one(&mut self, key: Key, value: &str, how: How) -> Result<Vec<String>> {
        let mut new = value.to_owned();
        if let Some(role) = key.role() {
            let (said, named) = self.split_mark(value);
            // Claude Code's have no name, whatever else there is some day.
            let kind = if said == value { self.runs_on(role)? } else { named.to_owned() };
            new = if kind == "claude" { said.to_owned() } else { format!("{said} ({kind})") };
            self.part_lines(role, how.below)?;
        }
        let (name, project) = (key.name(), self.project.name.clone());
        if self.is_shared {
            self.can_tell(key)?;
            // An older Worker model there is for leads too.
            let (mut differs, kind) = self.part(In::Own, key)?;
            self.write(key, &new, how.below)?;
            let mut told = vec![format!("set for all projects: - {name}: {new}")];
            if !differs.is_empty() && kind != "claude" {
                differs = format!("{differs} ({kind})");
            }
            if !differs.is_empty() && differs != new {
                told.push(format!(
                    "but {project} has its own, which counts there: - {name}: {differs}. To follow the shared one: settings.sh remove '{name}'"
                ));
            }
            return Ok(told);
        }
        // More about it than a value, such as an exception, keeps its line.
        let more = self.said(In::Own)?.has_more(key);
        if !how.exact && key != Key::Merge && !more && self.said(In::Shared)?.value(key) == new {
            self.drop_from(In::Own, name)?;
            return Ok(vec![format!(
                "set: - {name}: {new}, as for all projects. So {project} has no line of its own, and follows the shared one from now on"
            )]);
        }
        self.write(key, &new, how.below)?;
        Ok(vec![format!("set for {project}: - {name}: {new}")])
    }

    /// Take the lines for a setting or for a rule out of a file. Gives them, with what was below them.
    pub fn drop_from(&mut self, file: In, name: &str) -> Result<Vec<String>> {
        if self.said(file)?.is_empty() {
            return Ok(Vec::new());
        }
        let mut gone = Vec::new();
        self.rewrite(file, |lines| {
            let (kept, without) = lines.without(name);
            gone = without;
            kept
        })?;
        Ok(gone)
    }

    /// Take a setting out. What was there with it is given too.
    pub fn unset(&mut self, key: Key, below: &str) -> Result<Vec<String>> {
        if let Some(role) = key.role() {
            self.part_lines(role, below)?;
        }
        self.drop_from(self.target(), key.name())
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

    // --- For the table ---

    /// Whether a flip to that leaves no line for it, so that it follows what it's the same as, also when that changes. But who
    /// merges is written down: it's decided then. Of a model with its effort, each is looked at by itself.
    pub fn follows(&self, key: Key, value: &str) -> Result<bool> {
        if self.apart(key, value).len() > 1 {
            return Ok(false);
        }
        let shared = if self.is_shared || key == Key::Merge { String::new() } else { self.counts(In::Shared, key)? };
        let default = if key.default().is_empty() { "default" } else { key.default() };
        let plain = if shared.is_empty() { default } else { &shared };
        Ok(value == plain && key != Key::Merge && !self.said(self.target())?.has_more(key))
    }

    /// A flip there, of one that can be that. A new line goes above the item that starts with the first `below`, and one for the
    /// effort behind a model above the second.
    pub fn pick(&mut self, key: Key, value: &str, below: &[&str]) -> Result<()> {
        for (i, (key, value)) in self.apart(key, value).into_iter().enumerate() {
            let below = below.get(i).copied().unwrap_or_default();
            if self.follows(key, &value)? {
                self.unset(key, below)?;
            } else {
                self.set(key, &value, How { below, ..How::default() })?;
            }
        }
        Ok(())
    }

    /// The first of them that anyone has changed since the pick.
    fn changed_since(&self, parts: &[Undo]) -> Result<Option<Key>> {
        let file = self.target();
        for &(key, now, before, _) in parts {
            let value = self.counts(file, key)?;
            if value != before && (value != now || (before.is_empty() && self.said(file)?.has_more(key))) {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }

    /// Whether back() changes the model or the effort of a role.
    pub fn puts_a_role_back(&self, parts: &[Undo]) -> Result<bool> {
        if self.changed_since(parts)?.is_some() {
            return Ok(false);
        }
        for &(key, _, before, _) in parts {
            if key.role().is_some() && self.counts(self.target(), key)? != before {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Undo a pick. If anyone has changed one of them since, all stay as they are, and it says so.
    pub fn back(&mut self, parts: &[Undo]) -> Result<String> {
        if let Some(key) = self.changed_since(parts)? {
            return Ok(format!("{} was changed elsewhere meanwhile, so it stays as it is now", key.label()));
        }
        for &(key, _, before, below) in parts {
            if self.counts(self.target(), key)? == before {
            } else if before.is_empty() {
                self.unset(key, below)?;
            } else {
                self.set(key, before, How { exact: true, below })?;
            }
        }
        Ok(String::new())
    }
}
