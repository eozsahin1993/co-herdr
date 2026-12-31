//! Starts the coordinator of a project, with all that it needs. bin/heel runs it.
//!
//!     heel init [<folder>] [<flag>...]         sets the project up in one go, from any terminal: the logins, herdr itself, the settings,
//!                                              the coordinator, named after the project, and a general session beside it, for questions
//!                                              that aren't tasks. What is there already stays, so after a Ctrl-C it can be run again
//!     heel coordinator <name> [<folder>] [<flag>...]  `heel <name>`: only a coordinator of that name, from inside herdr
//!
//! In a repository each of the two gets a worktree of its own. With --no-repo, for a folder with no repository, or one whose git is
//! something else, such as a backup of notes, they work in the folder itself, each in a workspace of its own.
//!
//! What only the user may do, such as a login or trusting a folder, is asked by the program that it belongs to. In what isn't a terminal,
//! as when Claude runs this for /heel, nothing is asked: then what is missing stops the start, or is said.
//!
//! Leads and workers are started elsewhere, and get no Remote Control: see ../lead/ and ../start/.

mod data;
mod logic;
mod view;

pub use logic::By;

use crate::agents::claude_meets;
use crate::agents::claude_talks::Talk;
use crate::agents::{self, Agent, COORDINATORS};
use crate::ask::{self, git, github, herdr, Failed};
use crate::help::{self, logic::Claudes};
use crate::open::{self, logic::Project};
use crate::resume::data::names_tab;
use crate::resume::data::options::{self, has_role, role, Both, Options, Settings};
use crate::resume::{self, Said};
use crate::settings::logic::catalog::{Key, Role};
use crate::start::Stop;
use crate::system::{Busy, Stops};
use crate::{layout, order};
use logic::{Call, Look, New, Start};
use std::path::Path;
use std::process::exit;
use std::time::Duration;
use view::{Up, With};

/// What this program does last. A test stops before that.
#[derive(Debug, PartialEq)]
enum Last {
    Ends,
    /// The help on that.
    Help(String),
    /// Becomes herdr, for whoever typed this outside it.
    Herdr,
}

pub fn run(by: By, words: &[&str]) -> ! {
    let ended = init(by, words, &mut Said::new(true)).and_then(|last| match last {
        Last::Ends => Ok(()),
        Last::Help(on) => help::run(&[&on]),
        Last::Herdr => Err(herdr::takes_over().into()),
    });
    let Err(Stop(why, status)) = ended else { exit(0) };
    if !why.is_empty() {
        eprintln!("heel: {why}");
    }
    exit(status)
}

fn init(by: By, words: &[&str], said: &mut Said) -> Result<Last, Stop> {
    let wrong = |what| Stop::wrong(by, &what);
    if by == By::Name {
        if let Some(what) = words.first().and_then(|word| Claudes::of(word)) {
            return Err(help::view::in_claude(what).to_owned().into());
        }
    }
    // This may run in another coordinator, whose size to compact at isn't meant for whom it starts.
    open::forgets_its_own();
    let start = match logic::call(by, words).map_err(wrong)? {
        Call::Help(on) => return Ok(Last::Help(on.to_owned())),
        Call::Start(start) => start,
    };
    let project = (by == By::Init).then(|| Place::of_project(&start)).transpose()?;
    let agent = agents::seen(Some(COORDINATORS));
    let name = project.as_ref().map_or(start.name.to_owned(), |place| logic::name_of(&place.folder));
    let wrong_too = start.wrong(agent.least_compact().unwrap_or(0)).or_else(|| start.no_name(&name, herdr::is_there()));
    if let Some(what) = wrong_too {
        return Err(wrong(what));
    }
    let no_repo = project.as_ref().map_or(start.no_repo, |place| place.common.is_none());
    let (coordinator, general) = logic::names(by, &name, !no_repo).map_err(|who| view::too_long(&who))?;
    if !has_role() {
        return Err(view::no_role(&role()).into());
    }
    let place = match project {
        Some(place) => place,
        None => Place::named(&start)?,
    };
    let starts = Starts {
        project: data::name_of(&place.folder, !no_repo, &name),
        base: None,
        in_terminal: ask::is_in_terminal(),
        herdr: None,
        busy: None,
        agent,
        start,
        place,
        coordinator,
        general,
        said,
    };
    starts.all()
}

impl Stop {
    fn wrong(by: By, what: &logic::Wrong) -> Self {
        let (why, status) = view::wrong(by, what);
        Stop(why, status)
    }
}

/// Where it starts.
struct Place {
    /// As the user knows it. In a repository, the one of its main checkout.
    folder: String,
    /// The git folder of its worktrees. None without a repository, or if the user wants it left alone.
    common: Option<String>,
}

impl Place {
    /// The project of the folder that init is given.
    fn of_project(start: &Start) -> Result<Self, Stop> {
        let folder = data::folder(start.folder).ok_or_else(|| view::cant_open(start.folder.unwrap_or(".")))?;
        // Who wants none doesn't need to know.
        let common = if start.no_repo { data::common(&folder).unwrap_or(None) } else { Place::common(&folder)? };
        let Some(common) = common else { return Ok(Place { folder, common: None }) };
        let folder = Project::folder_of(&common).to_owned();
        Ok(Place { folder, common: (!start.no_repo).then_some(common) })
    }

    fn common(folder: &str) -> Result<Option<String>, Stop> {
        Ok(data::common(folder).map_err(|failed| open::view::cant_tell(folder, &failed.why.to_string()))?)
    }

    /// The folder itself. What is wrong with it is said as it was typed.
    fn named(start: &Start) -> Result<Self, Stop> {
        let typed = start.folder.filter(|folder| !folder.is_empty());
        let folder = data::folder(typed);
        let shown = typed.or(folder.as_deref()).unwrap_or(".");
        let folder = folder.as_deref().filter(|folder| Path::new(folder).is_dir()).ok_or_else(|| view::no_folder(shown))?;
        let common = if start.no_repo { None } else { Some(Place::common(folder)?.ok_or_else(|| view::no_repo(shown))?) };
        Ok(Place { folder: folder.to_owned(), common })
    }
}

struct Starts<'a> {
    start: Start<'a>,
    place: Place,
    /// The name of the project in the settings.
    project: String,
    coordinator: New,
    general: New,
    /// The branch that new ones begin at. None without a repository.
    base: Option<String>,
    agent: &'static dyn Agent,
    /// Whether there is a user to ask, who sees how it goes.
    in_terminal: bool,
    /// The herdr that this has begun, if none ran before.
    herdr: Option<herdr::Begun>,
    busy: Option<Busy>,
    said: &'a mut Said,
}

impl Starts<'_> {
    // --- What it says ---

    fn busy(&mut self, what: &'static str) {
        self.calm();
        self.busy = Some(Busy::new(what));
    }

    fn calm(&mut self) {
        self.busy = None;
    }

    fn says(&mut self, line: impl Into<String>) {
        self.calm();
        self.said.adds(line.into());
    }

    /// Something to know that stops nothing.
    fn note(&mut self, line: impl Into<String>) {
        self.calm();
        self.said.note(line.into());
    }

    /// That is done. Only for someone who watches.
    fn done(&mut self, what: &str) {
        self.calm();
        if self.in_terminal {
            self.says(view::done(what));
        }
    }

    /// What didn't work, below what herdr said about that.
    fn fails(&mut self, failed: &Failed, what: String) -> Stop {
        self.calm();
        self.said.words_of(failed);
        what.into()
    }

    // --- How it goes ---

    fn all(mut self) -> Result<Last, Stop> {
        let is_init = self.start.by == By::Init;
        let _stops = is_init.then(|| Stops::with(view::STOPPED));
        if is_init {
            self.checks_project()?;
            self.meets_agent()?;
            self.meets_github();
            self.starts_herdr()?;
        }
        if claude_meets::is_logged_out() {
            return Err(view::logged_out(self.agent.name()).into());
        }
        // One that is there already comes back, as after a start that was stopped halfway.
        let back = if is_init { self.brings_back()? } else { None };
        if back.is_some() && !self.start.sets.is_empty() {
            self.note(view::NOT_USED);
        }
        if back.is_none() && herdr::agent(&self.coordinator.who).is_ok() {
            return Err(view::is_taken(&self.coordinator.who).into());
        }
        if let Some(file) = Settings::named(&self.project).unread() {
            return Err(view::unread(&file).into());
        }
        self.checks_models()?;
        // Beside a coordinator that is back, general is only started for someone who types this: /heel is for the coordinator.
        let general = self.start.general && (back.is_none() || self.in_terminal && !self.has_general());
        // Before anything is created, so it doesn't stop with half of it up.
        if general && herdr::agent(&self.general.who).is_ok() {
            return Err(view::without_general(&view::is_taken(&self.general.who)).into());
        }
        self.base = self.place.common.is_some().then(|| git::At(&self.place.folder).default_branch());

        let (both, up) = match back {
            Some(brought) => {
                self.finishes(brought);
                let both = self.reads(options::both);
                if !general {
                    return Ok(self.goes_there());
                }
                (both?, None)
            }
            None => {
                if let Some(last) = self.first_look()? {
                    return Ok(last);
                }
                self.checks_mode()?;
                let (both, its, up) = self.starts_coordinator(general)?;
                (both, Some((its, up)))
            }
        };
        if general {
            self.starts_general(&both)?;
        }
        let last = if is_init { self.goes_there() } else { Last::Ends };
        // Whoever typed init is there now. The rest is for Claude, and for other scripts.
        if let Some((its, up)) = up.filter(|_| !(is_init && self.in_terminal)) {
            let with = With { mode: &its.mode, model: &its.model, effort: &its.effort, compact: its.compact };
            self.says(view::coordinator(&self.coordinator, &up, &with));
            let files = Settings::named(&self.project).files();
            files.iter().filter(|file| Path::new(file).exists()).for_each(|file| self.says(view::settings(file)));
        }
        Ok(last)
    }

    // --- What has to be there first ---

    /// Stops where no coordinator can work.
    fn checks_project(&mut self) -> Result<(), Stop> {
        match open::data::cant_start(&self.its_project()?) {
            Some(cant) => Err(open::view::cant_start(&cant, &self.place.folder).into()),
            None => Ok(()),
        }
    }

    fn its_project(&self) -> Result<Project, Stop> {
        let Place { folder, common } = &self.place;
        Ok(data::project(folder, common.clone()).ok_or_else(|| view::cant_open(folder))?)
    }

    /// Claude Code's own questions, where it hasn't been used yet: its login, and whether the user trusts this folder. Worktrees of a
    /// repository go by the answer for its main checkout.
    fn meets_agent(&mut self) -> Result<(), Stop> {
        if !self.in_terminal {
            return Ok(());
        }
        // As Claude notes it down: without links.
        let folder = self.its_project()?.folder;
        if !claude_meets::is_logged_out() && claude_meets::knows_folder(&folder) {
            return Ok(());
        }
        let name = self.agent.name();
        if !claude_meets::meet(&folder, |line| self.says(line)) {
            return Err(view::not_met(name).into());
        }
        self.done(&view::has_met(name));
        Ok(())
    }

    /// GitHub's own login, if there is none yet. The coordinator starts without it too.
    fn meets_github(&mut self) {
        if !self.in_terminal || self.place.common.is_none() {
            return;
        }
        let url = git::At(&self.place.folder).origin().unwrap_or_default();
        let Some(host) = logic::host(&url) else { return self.says(view::NOT_ON_GITHUB) };
        if !github::is_there() {
            return self.says(view::NO_GH);
        }
        if github::has_login(host) {
            return;
        }
        if !logic::is_github(host) {
            return self.says(view::other_host(host));
        }
        self.says(view::LOGS_IN);
        if github::logs_in(host, !url.starts_with("http")) {
            self.says("");
            self.done(view::GITHUB);
        } else {
            self.says(view::NOT_LOGGED_IN);
        }
    }

    fn starts_herdr(&mut self) -> Result<(), Stop> {
        if herdr::is_there() || herdr::spaces().is_ok() {
            return Ok(());
        }
        self.busy(view::STARTS_HERDR);
        self.herdr = Some(data::starts_herdr().ok_or_else(|| view::NO_HERDR.to_owned())?);
        self.done(view::HERDR_RUNS);
        Ok(())
    }

    /// The coordinator, if the project has this one: with what is to say about that. None if it hasn't.
    fn brings_back(&mut self) -> Result<Option<String>, Stop> {
        let project = self.its_project()?;
        self.busy(view::COORDINATOR);
        let mut said = Said::new(false);
        let is_back = open::brings_back(&project, Some(&self.coordinator.who), true, &mut said);
        self.calm();
        match is_back {
            Ok(None) => Ok(None),
            Ok(Some(true)) => Ok(Some(said.lines.join("\n"))),
            Ok(Some(false)) => Err(said.all().into()),
            Err(Stop(why, _)) => {
                said.note(format!("heel: {why}"));
                Err(said.all().into())
            }
        }
    }

    /// Whether there is a general session, once one whose start was stopped halfway, or that lost its Claude, is brought back.
    fn has_general(&self) -> bool {
        let Place { folder, common } = &self.place;
        let (who, in_repo) = (&self.general.who, common.is_some());
        if herdr::agent(who).is_ok() {
            return true;
        }
        if in_repo && !git::At(folder).has(who) {
            return false;
        }
        resume::one(who, None, true, &mut Said::new(false)) || in_repo
    }

    // --- The settings ---

    /// The models and the efforts, which only the agent knows.
    fn checks_models(&mut self) -> Result<(), Stop> {
        let sets = self.start.sets.clone();
        for set in &sets {
            let Key::Model(role) = set.key else { continue };
            let note =
                data::check(&self.project, set).map_err(|why| Stop::wrong(self.start.by, &logic::Wrong::Model(set.flag, why)))?;
            // The coordinator's is said at its start.
            if role != Role::Coordinator && !note.is_empty() {
                self.note(view::about_model(set.flag, &note));
            }
        }
        Ok(())
    }

    /// Whether Claude Code would start with the permissions that are set, unless a flag sets others.
    fn checks_mode(&mut self) -> Result<(), Stop> {
        if self.start.sets.iter().any(|set| set.key == Key::Permissions) {
            return Ok(());
        }
        let mode = options::mode(&Settings::named(&self.project), &mut vec![]);
        mode.map(drop).map_err(|no| view::no_options(&no, &self.project).into())
    }

    /// Each flag sets a line for this project alone. The rest of its file, and the settings for all projects, stay as they are.
    fn sets(&mut self) -> Result<(), Stop> {
        let sets = self.start.sets.clone();
        for set in &sets {
            let (notes, wrong) = data::sets(&self.project, set);
            notes.into_iter().for_each(|note| self.note(note));
            if let Some(why) = wrong {
                self.note(why);
                return Err(Stop(String::new(), 1));
            }
        }
        Ok(())
    }

    /// Something of the project's settings as they are now, with what there is to know about them said.
    fn reads<T>(
        &mut self,
        read: impl FnOnce(&Settings, &mut Vec<resume::logic::Note>) -> Result<T, resume::logic::No>,
    ) -> Result<T, Stop> {
        let mut notes = vec![];
        let its = read(&Settings::named(&self.project), &mut notes);
        notes.iter().for_each(|note| self.note(resume::view::note(note, &self.project)));
        its.map_err(|no| view::no_options(&no, &self.project).into())
    }

    /// The settings, as a table to change them in, before the first coordinator of a project starts. Enter starts with what it shows.
    /// Not for who gave some in the command, or has set some for this project. With how it ends if nothing is to start.
    fn first_look(&mut self) -> Result<Option<Last>, Stop> {
        if !self.in_terminal || !self.start.sets.is_empty() || Settings::named(&self.project).has_own() {
            return Ok(None);
        }
        let in_window = data::is_in_window(); // as `heel open` runs this, for the key in herdr
        match data::shows_settings(&open::heel(), &self.place.folder) {
            Look::Seen => {
                self.done(view::SETTINGS);
                Ok(None)
            }
            Look::None => {
                self.says(view::NO_TABLE);
                // Whoever pressed the key may have meant another project. Without a repository `heel open` has asked.
                if !in_window || self.place.common.is_none() {
                    return Ok(None);
                }
                let (question, without) = open::view::question(&self.its_project()?);
                let answer = ask::user(&question);
                self.says("");
                if open::logic::is_yes(answer.as_deref(), without) {
                    return Ok(None);
                }
                self.says(open::view::NOT_STARTED);
                Ok(Some(Last::Ends))
            }
            // It closes, and there is no command to run again.
            Look::Left if in_window => Ok(Some(Last::Ends)),
            Look::Left => {
                if let Some(begun) = self.herdr.take() {
                    begun.ends();
                }
                self.note(view::LEFT);
                Err(Stop(String::new(), 1))
            }
        }
    }

    // --- The two ---

    /// What a coordinator that is back still lacks if its start was stopped halfway: the panes beside it, and its first message. herdr
    /// goes on starting Claude after a Ctrl-C here.
    fn finishes(&mut self, brought: String) {
        if !self.in_terminal {
            return self.says(brought);
        }
        self.busy(view::COORDINATOR);
        let who = self.coordinator.who.clone();
        if let Ok(agent) = herdr::agent(&who) {
            if data::has_dashboard() {
                layout::again(&agent.space.unwrap_or_default(), None, &mut |_| {});
            }
            // Only one that nobody has spoken to: herdr has seen no turn of it, and there is no conversation either.
            if agent.turns.is_none() && Talk::latest(&agent.cwd, &who).is_none() {
                herdr::waits(&who, &["idle"], Some(PATIENCE));
                self.sets_going();
            }
        }
        self.done(view::COORDINATOR);
    }

    /// A new session waits for a first message. With that the coordinator does its start routine without the user.
    fn sets_going(&mut self) {
        let mut said = Said::new(false);
        resume::sets_going(&self.coordinator.who, resume::view::STARTED, &mut said);
        said.lines.into_iter().for_each(|line| self.note(line));
    }

    fn starts_coordinator(&mut self, with_general: bool) -> Result<(Both, Options, Up), Stop> {
        if self.place.common.is_some() {
            let at = git::At(&self.place.folder);
            let is_there = |new: &New| at.has(&new.who).then(|| view::has_branch(&new.who, &self.place.folder));
            if let Some(why) = is_there(&self.coordinator) {
                return Err(why.into());
            }
            if let Some(why) = is_there(&self.general).filter(|_| with_general) {
                return Err(view::without_general(&why).into());
            }
            if self.start.by == By::Init {
                self.opens_project()?;
            }
        }
        let new = self.coordinator.clone();
        let up = self.opens(&new, "coordinator")?;
        // The role reads them at each start.
        self.sets()?;
        let (who, folder) = (new.who, up.folder.clone());
        let (both, its) = self.reads(|settings, notes| {
            let both = options::both(settings, notes)?;
            let its = options::coordinator(&new.name, &who, &folder, &both, settings, notes)?;
            Ok((both, its))
        })?;
        if self.start.by == By::Init {
            self.busy(view::COORDINATOR);
        }
        if let Err(failed) = herdr::start(&who, self.agent.kind(), &up.pane, Some(PATIENCE), &its.args) {
            return Err(self.fails(&failed, view::not_ready(self.agent.name(), &who, &up.pane)));
        }
        // The report and the usage beside it. The coordinator works without them. Before its first message, as its start routine looks
        // after the panes too.
        if !data::has_dashboard() {
            self.note(view::no_dashboard(&who));
        } else if let Err(why) = layout::beside(&up.pane, &folder, self.place.common.is_none()) {
            self.note(why);
            self.note(view::half_a_dashboard(&who));
        }
        self.sets_going();
        self.done(view::COORDINATOR);
        Ok((both, its, up))
    }

    fn starts_general(&mut self, both: &Both) -> Result<(), Stop> {
        let new = self.general.clone();
        let up = self.opens(&new, "general")?;
        let (of, base) = (self.coordinator.name.clone(), self.base.clone().unwrap_or_default());
        let its = self.reads(|_, notes| Ok(options::general(&new.name, &of, &base, both, notes)))?;
        self.busy("general");
        if let Err(failed) = herdr::start(&new.who, self.agent.kind(), &up.pane, Some(PATIENCE), &its.args) {
            return Err(self.fails(&failed, view::general_not_ready(&new.who, &up.pane)));
        }
        self.done(view::GENERAL);
        if !self.in_terminal {
            self.says(view::general(&new, &up));
        }
        Ok(())
    }

    /// The main checkout's own workspace, which the worktrees of its topics hang off.
    fn opens_project(&mut self) -> Result<(), Stop> {
        let folder = self.place.folder.clone();
        if herdr::main_space(&folder)?.is_none() {
            if let Err(failed) = herdr::new_agents_space(&folder, &self.coordinator.name) {
                return Err(self.fails(&failed, view::cant_open_in_herdr(&folder)));
            }
        }
        Ok(())
    }

    /// Its workspace, in its place in herdr's sidebar. Its tab gets that name.
    fn opens(&mut self, new: &New, tab: &str) -> Result<Up, Stop> {
        let folder = self.place.folder.clone();
        let opened = match &self.base {
            Some(base) => herdr::new_agents_worktree(&folder, &new.who, base, &new.label)?,
            None => herdr::new_agents_space(&folder, &new.label)?,
        };
        // Without a worktree of its own it's in the folder that was given, whatever herdr calls that.
        let its = opened.folder.filter(|_| self.base.is_some());
        let space = opened.space.unwrap_or_default();
        order::in_order(&space);
        if !names_tab(&opened.pane, tab) {
            self.note(resume::view::no_tab(tab));
        }
        Ok(Up { space, pane: opened.pane, folder: its.unwrap_or(folder), base: self.base.clone() })
    }

    /// To the coordinator, for whoever typed this.
    fn goes_there(&mut self) -> Last {
        let in_herdr = herdr::is_there();
        if !self.in_terminal {
            if !in_herdr {
                self.says(view::TO_SEE_IT);
            }
            return Last::Ends;
        }
        let _ = herdr::goes_to(&self.coordinator.who);
        if in_herdr {
            return Last::Ends;
        }
        self.says(view::OPENS_HERDR);
        ask::pause(Duration::from_secs(2)); // to read that
        Last::Herdr
    }
}

/// How long herdr waits until one is ready, in milliseconds.
const PATIENCE: &str = "60000";

#[cfg(test)]
mod tests;
