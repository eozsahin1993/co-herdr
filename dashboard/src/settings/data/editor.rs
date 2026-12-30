//! Who reads the settings, has ../logic/ decide what becomes of them, and writes that. All that is asked of an agent or of herdr
//! on the way is asked here too.

use super::agents::Agents;
use super::files::{Files, TRIES};
use super::place::Place;
use crate::settings::logic::catalog::{Key, Role, ROLES};
use crate::settings::logic::change::{is_enough, Ask, How, Undo};
use crate::settings::logic::commands::{can_start, can_start_in_short, not_renewed, renewed, Call, Command, Reader, Told, Wrong};
use crate::settings::logic::in_force::{Project, Result, Settings};
use crate::settings::logic::lines::In;
use crate::settings::logic::rows::Content;
use std::collections::HashMap;

/// What settings.sh does with those words: what it says, and why it failed, if it did. The first ones can say which settings
/// it's about.
pub fn called(place: &Place, words: &[&str]) -> (Vec<Told>, Option<Wrong>) {
    let call = match Call::of(words) {
        Ok(call) => call,
        Err(wrong) => return (Vec::new(), Some(wrong)),
    };
    match call.project.map_or_else(|| Project::here(call.here), |name| Ok(Project::named(name))) {
        Ok(project) => Editor::new(place, &project).for_all(call.all).run(call.words),
        Err(why) => (Vec::new(), Some(Wrong::Said(why))),
    }
}

pub struct Editor {
    pub files: Files,
    place: Place,
    /// The settings as they were read last.
    now: Settings,
    /// What there is to say so far.
    told: Vec<Told>,
}

impl Editor {
    pub fn new(place: &Place, project: &Project) -> Self {
        let files = Files::new(&place.data, &project.name);
        let now = Settings::new(project, files.read(), Agents::all());
        Editor { files, place: place.clone(), now, told: Vec::new() }
    }

    pub fn for_all(mut self, all: bool) -> Self {
        self.now.is_shared = all;
        self
    }

    /// As they were read last.
    pub fn settings(&self) -> &Settings {
        &self.now
    }

    fn read(&mut self) {
        let is_shared = self.now.is_shared;
        self.now = Settings::new(&self.now.project, self.files.read(), Agents::all());
        self.now.is_shared = is_shared;
    }

    /// Until this is done, or until unlock(), nobody else changes them, and they are what they were just now.
    fn lock(&mut self) -> Result<()> {
        self.files.lock()?;
        self.read();
        Ok(())
    }

    /// Change them, whatever others do with them meanwhile: what `decide` makes of them is written at once, and only over what
    /// it was made of. Else it's asked again, with what is there then.
    fn change<T>(&mut self, decide: impl Fn(&mut Settings) -> Result<T>) -> Result<T> {
        self.files.lock()?;
        let mut name = String::new();
        for _ in 0..TRIES {
            self.read();
            let before = [In::Shared, In::Own, In::Notes].map(|file| self.now.files[file as usize].text.clone());
            let decided = decide(&mut self.now)?;
            let Some(file) = self.now.changed else { return Ok(decided) };
            name = self.now.path(file).to_owned();
            if self.files.put(&name, &self.now.said(file)?.text(), before[file as usize].as_deref())? {
                return Ok(decided);
            }
        }
        Err(format!("{name} keeps changing, so it wasn't written"))
    }

    fn say(&mut self, lines: impl IntoIterator<Item = String>) {
        self.told.extend(Told::said(lines));
    }

    /// The command in those words.
    pub fn run(mut self, words: &[&str]) -> (Vec<Told>, Option<Wrong>) {
        let wrong = self.command(words).err();
        (self.told, wrong)
    }

    fn command(&mut self, words: &[&str]) -> Result<(), Wrong> {
        self.told.extend(self.now.begin(words)?);
        match Command::of(words)? {
            Command::Show(to) => {
                if to == Reader::Agent {
                    self.tidy_to_read()?; // it goes by the rules. For the user nothing is written
                }
                self.told.push(self.now.shown(to)?);
            }
            Command::Line(with_rules) => self.told.push(self.now.in_short(with_rules)?),
            Command::Table => {
                let content = self.content()?;
                self.told.push(Told::Table(content));
            }
            Command::Get(name) => {
                if self.now.is_in_the_notes(name) {
                    self.tidy_to_read()?;
                }
                self.told.extend(self.now.get(name)?);
            }
            Command::Set(key, value) => self.set(key, &value)?,
            Command::SetRule(name, value) => self.change_rules(|settings| Ok(vec![settings.set_rule(name, &value)?]))?,
            Command::Add(line, is_rule) => match self.now.setting_in(&line, is_rule)? {
                Some((key, value)) => self.set(key, &value)?,
                None => self.change_rules(|settings| Ok(vec![settings.add_rule(&line)?]))?,
            },
            Command::Remove(name) => match self.now.setting_to_remove(name)? {
                Some(key) => {
                    self.now.can_tell(key)?;
                    self.carry_for(key, false)?;
                    let told = self.change(|settings| settings.remove(key, name))?;
                    self.say(told);
                    self.say_what_can_start(key);
                }
                None => self.change_rules(|settings| settings.remove_rule(name))?,
            },
            Command::Next => {
                let items = self.next_up()?;
                self.say([if items.is_empty() { "nothing next up".to_owned() } else { items.join("\n") }]);
            }
            Command::AddNext(item) => self.change_rules(|settings| Ok(vec![settings.add_next(&item)?]))?,
            Command::RemoveNext(number) => {
                self.files.tidy()?;
                // As it is now that nobody else writes, or another one could be taken off.
                self.lock()?;
                let item = self.now.item(number)?;
                let told = self.change(|settings| settings.remove_next(&item))?;
                self.say([told]);
            }
            Command::Check(key, value) => {
                let note = self.check(key, &value)?;
                self.say([note]);
            }
            Command::Pick(key, value, below) => {
                let note = self.pick(key, &value, below)?;
                self.say([note]);
            }
            Command::Back(parts) => {
                let note = self.back(&parts)?;
                self.say([note]);
            }
            Command::Now(role, model) => {
                let now = self.runs_as(role, model)?;
                self.say([now]);
            }
            Command::Path => self.say([self.now.path(self.now.target()).to_owned()]),
            Command::Files => self.say([self.now.names_of_files()]),
            Command::Tidy(dry) => {
                let did = if dry { self.files.would_tidy()? } else { self.files.tidy()? };
                self.say(did);
            }
            Command::Carry(dry) => {
                for file in self.files.all() {
                    self.carry(&file, dry, false)?;
                }
                self.renew(dry)?;
            }
        }
        Ok(())
    }

    // --- What reads ---

    /// Tidy up before the rules or the list are read. It says so if the project's file can't be: then all of it counts all the same.
    fn tidy_to_read(&mut self) -> Result<()> {
        let tidied = self.files.tidy();
        self.files.unlock();
        self.read();
        if let Err(why) = tidied {
            self.now.read_untidied()?;
            let still = format!("{} couldn't be tidied up. All of it still counts", self.files.own);
            self.told.extend([why, still].map(Told::warned));
        }
        Ok(())
    }

    /// The items of the list "Next up", with their numbers.
    pub fn next_up(&mut self) -> Result<Vec<String>> {
        self.tidy_to_read()?;
        Ok(self.now.said(In::Notes)?.next())
    }

    /// What there is to show in the table.
    pub fn content(&mut self) -> Result<Content> {
        self.now.for_the_table()?;
        let mut offers = HashMap::new();
        for role in ROLES {
            let on = self.now.runs_on(role)?;
            let offered = Agents::offers(&on);
            offers.insert(on, offered);
        }
        Content::of(&self.now, &offers)
    }

    /// What a role would run as now with that model, or with "" for none. If its agent isn't known here, that has been said.
    pub fn runs_as(&self, role: Role, model: &str) -> Result<String> {
        self.place.agents.runs_as(&self.now.runs_on(role)?, model).map_err(|_| String::new())
    }

    // --- What changes them ---

    /// Fails if it can't be set to that. Gives what to know about it, "" for nothing.
    fn check(&self, key: Key, value: &str) -> Result<String> {
        match self.now.check(key, value)? {
            Ask::Nothing => Ok(String::new()),
            Ask::Kind(kind) => self.place.agents.works_with(&kind).map(|()| String::new()),
            Ask::Least(on) => is_enough(key, value, self.place.agents.least_compact(on)?).map(|()| String::new()),
            Ask::Runs { on, model, effort } => self.place.agents.check(&on, &model, &effort),
        }
    }

    fn set(&mut self, key: Key, value: &str) -> Result<()> {
        self.now.can_tell(key)?;
        self.now.can_be_set(key)?;
        let note = self.check(key, value)?;
        self.carry_for(key, false)?;
        let told = self.change(|settings| settings.set(key, value, How::default()))?;
        self.say(told);
        self.say([note]);
        self.say(self.now.counts_from(key)?);
        self.say_what_can_start(key);
        Ok(())
    }

    /// Change the user's rules or the list, once they are where they belong.
    fn change_rules(&mut self, decide: impl Fn(&mut Settings) -> Result<Vec<String>>) -> Result<()> {
        if !self.now.is_shared {
            self.files.tidy()?;
        }
        let told = self.change(decide)?;
        self.say(told);
        Ok(())
    }

    /// A flip in the table: see Settings::pick. Gives what to know about it.
    pub fn pick(&mut self, key: Key, value: &str, below: &[&str]) -> Result<String> {
        let mut note = String::new();
        if !self.now.follows(key, value)? {
            self.now.can_be_set(key)?;
            note = self.check(key, value)?;
        }
        self.carry_for(key, true)?;
        self.change(|settings| settings.pick(key, value, below))?;
        Ok(can_start_in_short(self.can_start(key)).unwrap_or(note))
    }

    /// Undo a pick: see Settings::back. Gives why it's left alone, "" if it isn't.
    pub fn back(&mut self, parts: &[Undo]) -> Result<String> {
        self.lock()?;
        if self.now.puts_a_role_back(parts)? {
            let file = self.now.path(self.now.target()).to_owned();
            self.carry(&file, false, true)?;
        }
        self.change(|settings| settings.back(parts))
    }

    /// The queued topics that have a place now, after a change of the limit on busy agents: no lead's turn ends then, which
    /// would tell the coordinator. None if herdr doesn't answer.
    fn can_start(&mut self, key: Key) -> Option<Vec<String>> {
        if key != Key::Workers {
            return Some(Vec::new());
        }
        self.files.unlock(); // all is written, and nobody has to wait for this
        self.place.can_start(&self.now.project.name)
    }

    fn say_what_can_start(&mut self, key: Key) {
        let topics = self.can_start(key);
        self.told.extend(can_start(topics, &self.place.queue));
    }

    // --- From older versions ---

    /// Before a role's model or effort changes: a Worker model from before is for leads too, and that is written down first.
    fn carry_for(&mut self, key: Key, quiet: bool) -> Result<()> {
        if key.role().is_none() {
            return Ok(());
        }
        let file = self.now.path(self.now.target()).to_owned();
        self.carry(&file, false, quiet)
    }

    fn carry(&mut self, file: &str, dry: bool, quiet: bool) -> Result<()> {
        match self.files.carry(file, dry)? {
            Some(Ok(did)) if !quiet => self.say([did]),
            Some(Err(why)) => self.told.push(Told::warned(why)),
            _ => {}
        }
        Ok(())
    }

    fn renew(&mut self, dry: bool) -> Result<()> {
        let (old, kept) = self.files.renew(dry)?;
        if !old.is_empty() {
            self.say([renewed(&old, &self.place.data, dry)]);
        }
        let kept = kept.join(", ");
        if !kept.is_empty() && self.files.is_news("said-color", &kept, dry) {
            self.told.push(not_renewed(&kept));
        }
        Ok(())
    }
}
