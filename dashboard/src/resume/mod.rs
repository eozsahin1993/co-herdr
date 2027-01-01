//! `heel resume`: brings coordinators and general sessions back after a restart of herdr's server.
//!
//!     heel resume                  every one open in herdr that needs it
//!     heel resume <name> [--fresh]  one, or both of a project
//!     ... --workspace <id>         only in that herdr workspace: for /heel, as repos can share a name
//!     ... --pane <id>              in that pane, once it's at its prompt: what this leaves behind when it's typed
//!                                  in the very pane that one belongs in
//!     heel resume --after-restart  what herdr's plugin runs when herdr starts: see after_restart
//!     heel resume <name> --back <conversation>  what herdr itself runs in the pane then: see back
//!     heel resume <name> --settle <pid>        what the hook of that Claude runs once it's there: see settle_in
//!
//! herdr starts each session once after a restart, by the command that the session's own hook has told it (the heel-watch skill's
//! hook.sh). Without one, as before a session's first turn has ended, that is a plain `claude --resume <id>`, and with
//! resume_agents_on_restore off it starts nothing. So a complete session is one whose Claude runs with Remote Control and a role among
//! its arguments: that one is left alone. Any other is ended, only while it's idle, and its conversation continued with the options of a
//! new start. The conversation is the one Claude or herdr says the pane has, or else the latest one of that name in that folder. --fresh
//! starts a new one where there is none. How to find a conversation and a running session is the agent's: agents/claude-talks.rs.

pub mod data;
pub mod logic;
pub mod view;

use crate::agents::claude_starts::resumes;
use crate::agents::claude_talks::{Process, Talk};
use crate::agents::{self, Agent, COORDINATORS};
use crate::ask::beside::side_by_side;
use crate::ask::prompt::{self, Ended};
use crate::ask::{self, forget, git, go_on_as, herdr, lock, pause, Failed, Result as Asked, Why};
use crate::shared::pane::Pane;
use crate::shared::prompt::Empty;
use crate::start::Stop;
use crate::time::now;
use crate::{coordinator, layout, order, print};
use data::moves::{elsewhere, is_about_to, Move};
use data::options::{has_role, options, role, Options, Settings};
use data::{Front, Turn};
use logic::{Call, Cant, Elsewhere, No, Note, Resume, Session, Typed, Where, Wrong};
use std::fmt::Display;
use std::process::exit;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// What this program does last. A test stops before that.
#[derive(Debug, PartialEq)]
enum Last {
    Ends(i32),
    /// Leaves a `heel resume` behind with these words, which goes on once this one has ended, and ends with that status.
    Leaves(Vec<String>, i32),
    /// Becomes Claude Code with these words, in this very process.
    Becomes(Vec<String>),
}

/// How it went with a session.
enum Back {
    /// It's there, or it's to stay as it is.
    There,
    /// It comes back in the pane that this runs in, once this has ended: by a `heel resume` with these words.
    Later(Vec<String>),
}

/// Why it isn't back. That is said by then.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Left {
    /// It still needs something of the user's.
    Needs,
    /// herdr hasn't started its pane yet.
    NotYet,
    /// It or its pane is in use right now.
    InUse,
}

/// How one is to come back.
#[derive(Clone, Copy, Default)]
struct Way<'a> {
    /// With a new conversation, if there is none.
    fresh: bool,
    /// In that pane.
    into: Option<&'a str>,
    /// By itself, after a restart of herdr.
    restarted: bool,
}

/// What it says.
pub struct Said {
    /// Whether that is printed line by line. Else it's kept, to be printed as a whole.
    at_once: bool,
    pub lines: Vec<String>,
}

impl Said {
    pub fn new(at_once: bool) -> Self {
        Said { at_once, lines: vec![] }
    }

    fn line(&mut self, who: &str, text: impl Display) {
        self.adds(view::line(who, &text.to_string()));
    }

    pub fn adds(&mut self, line: String) {
        if self.at_once {
            print(&line);
        }
        self.lines.push(line);
    }

    /// Something to know that isn't about how it went: that goes where errors go.
    pub fn note(&mut self, line: String) {
        if self.at_once {
            crate::warn(&line);
        }
        self.lines.push(line);
    }

    /// What a command said, before it's said here what failed with it. All of it: with git, the reason can be below its hints.
    pub fn words_of(&mut self, failed: &Failed) {
        if let Why::Ended(_, words) = &failed.why {
            self.words(words);
        }
    }

    /// The same of one that ended well.
    pub fn words(&mut self, words: &str) {
        words.trim_end().lines().for_each(|line| self.note(crate::text::clean(line)));
    }

    /// All of it, as a message begins that has `heel: ` in front.
    pub fn all(&self) -> String {
        let all = self.lines.join("\n");
        all.strip_prefix("heel: ").map(str::to_owned).unwrap_or(all)
    }

    /// Tells the user in herdr, where nobody sees what this prints: what it said last of that one.
    fn tells(&self, who: &str) {
        let all = self.lines.join("\n");
        data::tells(&view::isnt_back(who), all.rsplit(&view::line(who, "")).next().unwrap_or_default());
    }
}

pub fn run(words: &[&str]) -> ! {
    let ended = resume(words, &mut Said::new(true)).and_then(|last| match last {
        Last::Ends(status) => Ok(status),
        Last::Leaves(words, status) => Ok(data::leaves(&words).map(|()| status)?),
        Last::Becomes(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            Err(go_on_as(COORDINATORS, &words).into())
        }
    });
    exit(ended.unwrap_or_else(|Stop(why, status)| {
        crate::warn(&format!("heel: {why}"));
        status
    }))
}

/// Brings back the one of that name, in that workspace if one is given, for another command. False if it isn't back, as that says then.
pub fn one(who: &str, space: Option<&str>, fresh: bool, said: &mut Said) -> bool {
    let its = Typed { wanted: Some(who), only: space, into: None, fresh };
    let ended = typed(&its, said).and_then(|last| match last {
        Last::Ends(status) => Ok(status),
        Last::Leaves(words, status) => Ok(data::leaves(&words).map(|()| status)?),
        Last::Becomes(_) => Ok(1), // which only herdr asks for
    });
    ended.unwrap_or_else(|Stop(why, status)| {
        said.note(format!("heel: {why}"));
        status
    }) == 0
}

fn resume(words: &[&str], said: &mut Said) -> Result<Last, Stop> {
    let call = logic::call(words);
    if matches!(call, Ok(_) | Err(Wrong::NotASession)) && !herdr::is_there() {
        return Err(view::NO_HERDR.to_owned().into());
    }
    let call = call.map_err(|wrong| {
        let (why, status) = view::wrong(&wrong);
        Stop(why, status)
    })?;
    // This may run in another coordinator, whose size to compact at isn't meant for whom it starts.
    forget(agent().not_for_others());
    match call {
        Call::AfterRestart => after_restart(said),
        Call::Back { who, talk } => back(who, talk, said),
        Call::Settle { who, process } => Ok(settle_in(who, process, said)),
        Call::Typed(its) => typed(&its, said),
    }
}

/// What they all run on.
fn agent() -> &'static dyn Agent {
    agents::seen(Some(COORDINATORS))
}

fn sessions() -> Result<Vec<Session>, Stop> {
    data::sessions().map_err(|_| view::NO_SPACES.to_owned().into())
}

fn typed(its: &Typed, said: &mut Said) -> Result<Last, Stop> {
    let is_its_project = |session: &Session, name: &str| {
        let project = session.place.as_ref().map(|place| data::project_of(place, true));
        project.is_some_and(|project| project.is_ok_and(|project| project == name))
    };
    let is_meant = |session: &Session| {
        its.only.is_none_or(|only| session.space == only)
            && its.wanted.is_none_or(|name| session.is_called(name) || is_its_project(session, name))
    };
    let all: Vec<Session> = sessions()?.into_iter().filter(is_meant).collect();
    if all.is_empty() {
        return Err(view::nobody(its).into());
    }
    let way = Way { fresh: its.fresh, into: its.into, restarted: false };
    let (mut status, mut later) = (0, None);
    for session in &all {
        order::in_order(&session.space);
        match if its.into.is_some() { into_pane(session, way, said) } else { alone(session, way, said) } {
            Ok(Back::There) => {}
            Ok(Back::Later(words)) => later = Some(words),
            Err(_) => status = 1,
        }
    }
    Ok(later.map_or(Last::Ends(status), |words| Last::Leaves(words, status)))
}

/// Brings it back in that pane, once whoever typed that has their prompt back. They only see in herdr if it goes wrong.
fn into_pane(session: &Session, way: Way, said: &mut Said) -> Result<Back, Left> {
    for _ in 0..120 {
        if way.into.is_some_and(prompt::is_at_prompt) {
            break;
        }
        pause(data::MOMENT);
    }
    let mut kept = Said::new(false);
    let ended = alone(session, way, &mut kept);
    if ended.is_err() {
        kept.tells(&session.who);
    }
    kept.lines.into_iter().for_each(|line| said.adds(line));
    ended
}

/// Brings back each one that ran when herdr's server stopped, side by side, except in projects with the setting Resume off, or with one
/// that can't be told. herdr starts their Claude only once someone opens herdr, so this waits for that, however long it takes. Who has
/// started to use one by then isn't interrupted: after two minutes it's left as it is, and they are told.
fn after_restart(said: &mut Said) -> Result<Last, Stop> {
    forget(&["HERDR_PANE_ID"]); // herdr says the pane that has the focus, and this doesn't run in it
    let turn = Turn::begin()?;
    let mut all = sessions()?;
    all.retain(|session| {
        if session.place.as_ref().is_some_and(|place| stays_away(session, place, said)) {
            return false;
        }
        let ran = data::was_running(session);
        if !ran {
            said.line(&session.who, view::HAD_ENDED);
        }
        ran
    });
    let said = Mutex::new(said);
    side_by_side(all, |session| {
        let kept = come_back(&session, &turn);
        let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
        kept.lines.into_iter().for_each(|line| said.adds(line));
    });
    turn.end();
    Ok(Last::Ends(0))
}

/// What there was to say when it was back, or when it was left. Nothing if herdr has started again meanwhile, or its workspace is gone.
fn come_back(session: &Session, turn: &Turn) -> Said {
    // One that nobody has written to has no conversation yet, and general is often left alone at first. So it just starts again.
    let way = Way { fresh: session.is_general(), into: None, restarted: true };
    let (began, mut in_use) = (now(), None);
    while turn.is_ours() && data::is_open(session) {
        let mut said = Said::new(false);
        let Err(left) = alone(session, way, &mut said) else { return said };
        let waits = match left {
            Left::Needs => false,
            Left::NotYet => true,
            Left::InUse => now() - *in_use.get_or_insert_with(now) < data::patience(),
        };
        if !waits {
            said.tells(&session.who);
            return said;
        }
        pause(Duration::from_secs(logic::rest(now() - began)));
    }
    Said::new(false)
}

/// Whether the sessions of the project in that folder don't come back by themselves, as its settings say. That is said then. They only do
/// without a line for Resume, or with a clear on. For anything else the user is told in herdr too.
fn stays_away(session: &Session, folder: &str, said: &mut Said) -> bool {
    let (resume, stays) = its_resume(session, folder, said);
    if stays && resume != Resume::Off {
        said.tells(&session.who);
    }
    stays
}

fn its_resume(session: &Session, folder: &str, said: &mut Said) -> (Resume, bool) {
    let (resume, notes) = data::resume(folder, session.place.is_some());
    notes.iter().for_each(|note| said.note(view::note(note, "")));
    let stays = view::stays(&resume);
    if let Some(why) = &stays {
        said.line(&session.who, why);
    }
    (resume, stays.is_some())
}

/// Becomes the complete Claude of that name, in this very process, with the options of now. So herdr starts it once, and nothing has to
/// be ended. Without Resume, or if something is missing, it becomes the plain one that herdr starts by itself.
fn back(who: &str, id: &str, said: &mut Said) -> Result<Last, Stop> {
    let talk = Talk::of(id).ok_or_else(|| logic::found_nothing(id, who))?;
    // A slow shell can run this long after herdr has typed it.
    let is_open = |open: &Elsewhere| view::line(who, &logic::is_open(who, open));
    let isnt_open = || stays_open(id).map_or(Ok(()), |open| Err(is_open(&open)));
    isnt_open()?;
    let complete = complete(who, &talk, said)?;
    // That can take seconds, in which another one can have opened it.
    isnt_open()?;
    // Two that couldn't see each other, as herdr didn't answer, both come here.
    if !data::takes_talk(id) {
        return Err(is_open(&Elsewhere::Somewhere).into());
    }
    let Some(args) = complete else { return Ok(Last::Becomes(resumes(id))) };
    // Without its mark it only goes without what settle_in does.
    let _ = data::marks_back();
    Ok(Last::Becomes(args))
}

/// What the complete Claude of that name starts with, in the folder of its conversation, where this goes. None if it can only be plain.
fn complete(who: &str, talk: &Talk, said: &mut Said) -> Result<Option<Vec<String>>, Stop> {
    let folder = talk.folder();
    if let Some(folder) = &folder {
        ask::enter(folder).map_err(|_| view::cant_enter(folder))?;
    }
    let folder = folder.or_else(ask::folder).unwrap_or_default();
    let place = git::At(&folder).is_linked().then(|| folder.clone());
    let session = Session { space: String::new(), who: who.to_owned(), place };
    // The user is told of a Resume that can't be read by after_restart.
    if its_resume(&session, &folder, said).1 || !has_role() {
        return Ok(None);
    }
    Ok(its_options(&session, &folder, Some(talk), said).map(|options| options.args))
}

/// Where else that conversation is open, or about to be, if it still is after a few seconds: a session can be just ending, or only
/// just writing down what it has. If herdr doesn't list its panes even then, or what a session has can't be read, it comes back, as
/// nothing else may bring it. herdr can bring two panes back with the same one: while both are at it, only the one goes on whose pane has
/// the first id, in the order of letters.
fn stays_open(id: &str) -> Option<Elsewhere> {
    let (began, here) = (now(), herdr::pane().unwrap_or_default());
    loop {
        let open = elsewhere(id, &here, None, |pane| pane < here.as_str());
        if matches!(open, Ok(None)) || now() - began > 5.0 {
            return open.unwrap_or(None);
        }
        pause(data::MOMENT);
    }
}

/// How long that may take. Its hook ends after 180 seconds, and then the coordinator wouldn't hear that it's back.
const SETTLES: Duration = Duration::from_secs(110);

/// For a Claude that came back like that, once: what belongs around it. It says then what the coordinator is to do next, where errors go,
/// and ends with 2, as a hook does that wakes it.
fn settle_in(who: &str, process: &str, said: &mut Said) -> Last {
    if !data::takes_mark(process) {
        return Last::Ends(0);
    }
    let session = Session { space: herdr::space().unwrap_or_default(), who: who.to_owned(), place: None };
    let is_complete = herdr::pane().filter(|_| !session.space.is_empty()).is_none_or(|pane| {
        ask::all_within(SETTLES, || {
            order::in_order(&session.space);
            let learned = prompt::learn(&pane, &ask::folder().unwrap_or_default());
            settle(&session, &pane, learned.empty.as_ref(), &mut Said::new(false));
            // One can take longer to start than the layout waits.
            let is_soon = || {
                pause(Duration::from_secs(1));
                layout::is_complete(&session.space)
            };
            session.is_general() || layout::is_complete(&session.space) || (0..10).any(|_| is_soon())
        })
    });
    if session.is_general() {
        return Last::Ends(0);
    }
    said.note(view::RESTARTED.to_owned());
    if !is_complete {
        said.note(view::YOUR_DASHBOARD.to_owned());
    }
    Last::Ends(2)
}

/// What belongs around it: the name of its tab, and a coordinator's dashboard.
fn settle(session: &Session, pane: &str, empty: Option<&Empty>, said: &mut Said) {
    names_tab(session, pane, said);
    if !session.is_general() && !layout::again(&session.space, empty, &mut |line| said.line(&session.who, line)) {
        said.line(&session.who, view::NO_DASHBOARD);
    }
}

fn names_tab(session: &Session, pane: &str, said: &mut Said) {
    if !data::names_tab(pane, session.tab()) {
        said.note(view::no_tab(session.tab()));
    }
}

/// With which options it would start now. If there are none, that is said.
fn its_options(session: &Session, folder: &str, talk: Option<&Talk>, said: &mut Said) -> Option<Options> {
    let mut notes: Vec<Note> = vec![];
    let settings = Settings::of(folder, session.place.is_some());
    let its = match &settings {
        Ok(settings) => options(session, folder, talk, settings, &mut notes),
        Err(failed) => Err(No::Project(failed.to_string())),
    };
    let project = settings.map(|settings| settings.project).unwrap_or_default();
    notes.iter().for_each(|note| said.note(view::note(note, &project)));
    match its {
        Ok(its) => Some(its),
        Err(no) => {
            if let Some(why) = view::no_options(&no) {
                said.line(&session.who, why);
            }
            None
        }
    }
}

/// Not while another `heel resume` is at it: herdr's plugin and the user may both run it.
fn alone(session: &Session, way: Way, said: &mut Said) -> Result<Back, Left> {
    let mut one = One { session, way, said };
    match lock::unless_locked(&format!("bring-back-{}", session.space), || one.comes_back()) {
        Ok(Some(ended)) => ended,
        Ok(None) => one.left(view::BUSY, Left::InUse),
        Err(failed) => one.left(view::no_lock(&failed), Left::Needs),
    }
}

/// The session at hand.
struct One<'a> {
    session: &'a Session,
    way: Way<'a>,
    said: &'a mut Said,
}

impl One<'_> {
    fn says(&mut self, text: impl Display) {
        self.said.line(&self.session.who, text);
    }

    /// It isn't back, as that says.
    fn left<T>(&mut self, why: impl Display, left: Left) -> Result<T, Left> {
        self.says(why);
        Err(left)
    }

    fn listed<T>(&mut self, what: &str, all: Asked<T>) -> Result<T, Left> {
        all.or_else(|failed| self.left(view::not_listed(what, &failed.why), Left::InUse))
    }

    fn comes_back(&mut self) -> Result<Back, Left> {
        let (who, way) = (self.session.who.as_str(), self.way);
        let panes = self.listed("panes", herdr::panes(&self.session.space))?;
        let has_claude = |pane: &&Pane| pane.agent.as_deref() == Some(COORDINATORS);
        let is_complete = |pane: &str| Front::of(pane).is_some_and(|front| front.is_complete());
        if let Some(pane) = panes.iter().filter(has_claude).find(|pane| is_complete(&pane.id)) {
            return Ok(self.is_complete(&pane.id));
        }
        let pane = self.its_pane(&panes)?;
        let front = self.front(&pane)?;
        if front.is_complete() {
            return Ok(self.is_complete(&pane));
        }

        // Its conversation.
        let its = panes.iter().find(|one| one.id == pane);
        let had = its.and_then(|pane| pane.talk.as_ref()).map(|(_, id)| id.as_str());
        let process = front.claude.as_ref().map(|claude| claude.pid);
        let id = front.claude.as_ref().and_then(Process::talk).or_else(|| had.map(str::to_owned));
        let talk = id.and_then(|id| Talk::of(&id));
        let folder = match (&self.session.place, &talk) {
            (Some(place), _) => Some(place.clone()),
            (None, Some(talk)) => talk.folder(),
            (None, None) => its.and_then(|pane| pane.cwd.clone()),
        };
        // Without a repo, it only shows here whose settings count.
        if way.restarted && self.session.place.is_none() {
            if let Some(folder) = &folder {
                if stays_away(self.session, folder, self.said) {
                    return Ok(Back::There);
                }
            }
        }

        // Run from inside that Claude, ending it would end this too.
        let is_here = herdr::pane().as_ref() == Some(&pane);
        if process.is_some() && is_here {
            return self.left(view::inside(agent().name()), Left::Needs);
        }
        let typed_there = is_here && front.is_this();
        if !typed_there && process.is_none() && !front.is_prompt() {
            return self.left(view::something_else(who, &pane), Left::InUse);
        }
        let comes_up = || is_about_to(&pane, &front, had?);
        if let Some(is_typed) = (!typed_there && process.is_none()).then(comes_up).flatten() {
            return self.left(view::comes_up(who, &pane, is_typed), Left::InUse);
        }
        let Some(folder) = folder.and_then(|folder| coordinator::real(&folder)) else {
            return self.left(view::NO_FOLDER, Left::Needs);
        };
        let talk = talk.or_else(|| Talk::latest(&folder, who));
        if talk.is_none() && !way.fresh {
            return self.left(view::no_talk(who), Left::Needs);
        }

        // Nothing may go wrong between ending the plain one and starting the complete one.
        if !has_role() {
            return self.left(view::no_role(&role()), Left::Needs);
        }
        if let Some(talk) = &talk {
            match elsewhere(&talk.id(), &pane, process, |_| true) {
                Ok(None) => {}
                Ok(Some(open)) => {
                    let left = if matches!(open, Elsewhere::Soon(_)) { Left::InUse } else { Left::Needs };
                    return self.left(logic::is_open(who, &open), left);
                }
                Err(failed) => return self.left(view::may_be_open(who, &failed), Left::InUse),
            }
            if talk.folder().as_ref() != Some(&folder) {
                return self.left(view::another_folder(&folder), Left::Needs);
            }
        }
        // Claude continues a conversation only in its folder, and starts in that of the shell, where the one before started too.
        let shell = if typed_there { ask::folder() } else { front.folder() };
        if shell.and_then(|shell| coordinator::real(&shell)).as_ref() != Some(&folder) {
            return self.left(view::shell_elsewhere(&folder), Left::Needs);
        }
        let options = its_options(self.session, &folder, talk.as_ref(), self.said).ok_or(Left::Needs)?;

        // Its pane is only free once this has ended, so another one goes on then.
        if typed_there {
            self.says(view::soon(talk.is_some()));
            let mut words = vec![who, "--workspace", &self.session.space, "--pane", &pane];
            if talk.is_none() {
                words.push("--fresh");
            }
            return Ok(Back::Later(words.into_iter().map(str::to_owned).collect()));
        }
        self.moves(&Its { pane: &pane, folder: &folder, process, had, talk: talk.as_ref().map(Talk::id) }, options)
    }

    fn is_complete(&mut self, pane: &str) -> Back {
        names_tab(self.session, pane, self.said);
        self.says(view::COMPLETE);
        Back::There
    }

    /// The pane that it belongs in.
    fn its_pane(&mut self, panes: &[Pane]) -> Result<String, Left> {
        let who = self.session.who.as_str();
        if let Some(pane) = self.way.into {
            return Ok(pane.to_owned());
        }
        // The one with its name, or with a conversation of ours.
        let agents = self.listed("agents", herdr::agents())?;
        if let Some(agent) = agents.into_iter().find(|agent| agent.name.as_deref() == Some(who)) {
            if agent.space.as_ref() != Some(&self.session.space) {
                return self.left(view::ELSEWHERE, Left::Needs);
            }
            if let Some(pane) = agent.pane {
                return Ok(pane);
            }
        }
        if let Some(pane) = data::with_its_talk(panes, who) {
            return Ok(pane.id.clone());
        }
        // Or, with Claude gone, the one that this is typed in, or else the only shell. Never one of the dashboard's.
        let mut free = panes.iter().filter(|pane| logic::can_be_its(pane));
        let is_typed_in = |pane: &str| Front::of(pane).is_some_and(|front| front.is_this() && front.claude.is_none());
        if let Some(pane) = herdr::pane().filter(|here| free.clone().any(|pane| pane.id == *here) && is_typed_in(here)) {
            return Ok(pane);
        }
        let mut shells = free.by_ref().filter(|pane| prompt::is_at_prompt(&pane.id));
        match (shells.next(), shells.next()) {
            (Some(pane), None) => Ok(pane.id.clone()),
            (Some(_), Some(_)) => self.left(view::TWO_SHELLS, Left::Needs),
            (None, _) => self.left(view::NO_PANE, Left::InUse),
        }
    }

    /// What runs there. A shell may be about to start the Claude that herdr types in, so it looks twice.
    fn front(&mut self, pane: &str) -> Result<Front, Left> {
        let mut front = Front::of(pane);
        if front.as_ref().is_some_and(|front| front.claude.is_none() && front.is_prompt()) {
            pause(Duration::from_secs(2));
            front = Front::of(pane);
        }
        front.map_or_else(|| self.left(view::NOT_YET, Left::NotYet), Ok)
    }

    /// Whether the Claude there works, asks something, or holds text that isn't sent, and if so, how that is said.
    fn in_use(&self, pane: &str) -> Option<String> {
        if let Some(status) = data::not_idle(&self.session.space, pane) {
            return Some(view::not_idle(&status));
        }
        match data::has_typed(pane) {
            Ok(false) => None,
            Ok(true) => Some(view::TYPED.to_owned()),
            Err(failed) => Some(view::not_seen(&failed.why)),
        }
    }

    fn puts_away(&mut self, its: &mut Move) {
        if let Some(pane) = its.puts_away() {
            self.says(view::new_stays(&pane));
        }
    }

    /// Ends the plain one, if one runs, and starts the complete one.
    fn moves(&mut self, its: &Its, options: Options) -> Result<Back, Left> {
        let (who, agent) = (self.session.who.as_str(), agent().name());
        if let Some(how) = its.process.and_then(|_| self.in_use(its.pane)) {
            return self.left(how, Left::InUse);
        }
        let learned = prompt::learn(its.pane, its.folder);
        match &learned.ended {
            Ended::AtRest | Ended::Restless => {}
            Ended::NoRoom => return self.left(view::NO_ROOM, Left::Needs),
            Ended::Failed(Failed { why: Why::TooLong(_), .. }) => return self.left(view::NEW_PANE_IS_LATE, Left::Needs),
            Ended::Failed(failed) => return self.left(view::no_new_pane(&failed.why.to_string()), Left::Needs),
        }
        if let Some(pane) = &learned.left {
            self.says(view::probe_stays(pane));
        }
        // Nothing ends before another one surely has a place. It has, if a new pane has just shown a prompt that we know, and is gone again:
        // then in the pane it had, or in one like that. If not, that one is opened first.
        let is_sure = learned.empty.is_some() && learned.left.is_none();
        let mut to = Move {
            who,
            folder: its.folder,
            old: its.pane,
            old_closed: false,
            has_ended: None,
            talk: its.talk.clone(),
            had: its.had,
            empty: learned.empty,
            own: learned.own,
            new: None,
            args: options.args,
        };
        if let Some(process) = its.process {
            if !is_sure && (learned.ended == Ended::Restless || !to.opens() || !to.is_free()) {
                self.puts_away(&mut to);
                return self.left(view::no_place(agent), Left::Needs);
            }
            // That took a moment.
            if let Some(how) = self.in_use(its.pane) {
                self.puts_away(&mut to);
                return self.left(how, Left::InUse);
            }
            if !to.ends(process) {
                self.puts_away(&mut to);
                return self.left(view::didnt_end(agent, its.pane), Left::Needs);
            }
            to.awaits_prompt();
        }
        let with_talk = its.talk.is_some();
        let at = match to.starts() {
            Ok(at) => at,
            Err(cant) => {
                if to.leaves_new_unused(&cant) {
                    self.puts_away(&mut to);
                }
                // Then it can be there in a moment.
                let may_come = matches!(cant, Cant::ComesUp(_) | Cant::MayBeOpen(_) | Cant::IsOpen(Elsewhere::Soon(_)));
                let left = if may_come { Left::InUse } else { Left::Needs };
                return self.left(view::not_started(&cant, agent, who, its.process.is_some(), !with_talk), left);
            }
        };
        let pane = to.pane(at);
        if at == Where::There {
            self.puts_away(&mut to);
        }
        self.says(view::back(with_talk, &options.name, &options.model, &options.effort, at));
        settle(self.session, &pane, to.empty.as_ref(), self.said);
        if !self.session.is_general() {
            sets_going(who, if with_talk { view::RESTARTED } else { view::STARTED }, self.said);
        }
        Ok(Back::There)
    }
}

/// Tells a coordinator that has just come up what to do first.
pub fn sets_going(who: &str, text: &str, said: &mut Said) {
    if let Err(failed) = herdr::sets_going(who, text) {
        said.words_of(&failed);
        said.note(view::not_told(who));
    }
}

/// What was found of it, before anything changes.
struct Its<'a> {
    pane: &'a str,
    folder: &'a str,
    /// The plain one that runs there.
    process: Option<i64>,
    /// The conversation that herdr knows of that pane, also if it's gone.
    had: Option<&'a str>,
    /// The one that goes on, if there is one.
    talk: Option<String>,
}

#[cfg(test)]
mod tests;
