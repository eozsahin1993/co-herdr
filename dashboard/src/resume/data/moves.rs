//! From one Claude to the next: the plain one ends, and a complete one starts in its pane, or in a new one beside it. herdr types the
//! command there, with Enter, so that is done only where surely nothing is typed: see ../../ask/prompt.rs. In every doubt the user's
//! panes stay as they are. And herdr can still bring it back by itself in the pane it had, so nothing starts beside that before one more
//! look there: two on one conversation would mix it up.

use super::{Front, MOMENT};
use crate::agents::claude_talks::is_open_elsewhere;
use crate::agents::{claude_starts, COORDINATORS};
use crate::ask::prompt::{self, Opened};
use crate::ask::{herdr, pause, processes, Result as Asked};
use crate::resume::logic::{found_nothing, says_is_open, Cant, Elsewhere, Where};
use crate::shared::prompt::{is_waiting, Empty, Rows};
use std::cell::RefCell;

pub struct Move<'a> {
    pub who: &'a str,
    pub folder: &'a str,
    /// The pane it had.
    pub old: &'a str,
    pub old_closed: bool,
    /// The Claude that ran there and was ended for it.
    pub has_ended: Option<i64>,
    /// The conversation that goes on, if there is one.
    pub talk: Option<String>,
    /// The one that herdr knows of that pane, also if it's gone.
    pub had: Option<&'a str>,
    /// How an empty prompt looks here, if that can be told.
    pub empty: Option<Empty>,
    /// What a new shell here starts by itself, if that can be told.
    pub own: Option<Vec<String>>,
    pub new: Option<New>,
    /// What it's started with.
    pub args: Vec<String>,
}

/// A pane that was opened for it.
pub struct New {
    pane: Opened,
    /// How it looked before anyone could type there. Blank if that can't be told.
    as_opened: Rows,
}

/// Why it didn't start in a pane.
enum No {
    /// The prompt may not be empty.
    Typed,
    NameTaken,
    Other,
    /// It would be there twice, or that can't be told.
    Twice(Cant),
}

impl Move<'_> {
    /// Opens a pane below the one it had. False if herdr doesn't.
    pub fn opens(&mut self) -> bool {
        let Ok(mut pane) = Opened::below(self.old, self.folder) else { return false };
        let mut as_opened = Rows::default();
        if pane.settles() {
            pane.note_jobs();
            if pane.is_untouched(&pane.screen) {
                as_opened = pane.screen.clone();
            }
        }
        self.new = Some(New { pane, as_opened });
        true
    }

    /// Whether it can start in the new one: with an empty prompt, or as it was when it had just opened. A prompt can also change by itself,
    /// as when the shell is through with a slow start. It has, if the focus never was there.
    pub fn is_free(&mut self) -> bool {
        if self.is_empty(true) {
            return true;
        }
        let Some(New { pane, as_opened }) = &mut self.new else { return false };
        // Once the old one is closed, the focus can have come from there, so it says nothing any more.
        if self.old_closed || pane.was_used || !pane.settles() || pane.was_used {
            return false;
        }
        as_opened.clone_from(&pane.screen);
        true
    }

    /// Closes the new one again, if surely nothing is in it. Else it stays: that is the pane.
    pub fn puts_away(&mut self) -> Option<String> {
        let New { mut pane, as_opened } = self.new.take()?;
        pane.look();
        pane.close_if_like(&as_opened).err()
    }

    /// Asks its Claude to end, and waits for the shell. It may have ended by itself meanwhile, as herdr's own claude --resume does a moment
    /// after it found no conversation. False if it goes on.
    pub fn ends(&mut self, process: i64) -> bool {
        if !processes::end(process) && processes::is_there(process) {
            return false;
        }
        for _ in 0..40 {
            if !processes::is_there(process) && prompt::is_at_prompt(self.old) {
                self.has_ended = Some(process);
                return true;
            }
            self.waits();
        }
        false
    }

    /// Until the prompt in the old one is drawn, but only so long.
    pub fn awaits_prompt(&mut self) {
        for _ in 0..8 {
            if self.is_empty(false) {
                break;
            }
            self.waits();
        }
    }

    /// Whether the prompt is empty at this moment, in the new one or in the old one.
    fn is_empty(&self, new: bool) -> bool {
        let is = |pane: &str| self.empty.as_ref().is_some_and(|empty| prompt::is_empty(pane, empty));
        match &self.new {
            Some(New { pane, as_opened }) if new => is(&pane.pane) || pane.looks_like(as_opened),
            _ => !new && is(self.old),
        }
    }

    /// A short wait, in which the focus of the new one doesn't go unnoticed.
    fn waits(&mut self) {
        if let Some(new) = self.new.as_mut().filter(|_| !self.old_closed) {
            new.pane.look();
        }
        pause(MOMENT);
    }

    /// In the pane it had, if its prompt is surely empty, and else beside it.
    pub fn starts(&mut self) -> Result<Where, Cant> {
        let mut no = match self.starts_in(false) {
            Ok(()) => return Ok(Where::There),
            Err(no) => no,
        };
        let mut is_new = false;
        if matches!(no, No::Typed) {
            if self.new.is_none() && !self.opens() {
                return Err(Cant::NoRoom(self.old.to_owned()));
            }
            is_new = true;
            no = match self.starts_in(true) {
                Ok(()) => return Ok(Where::Beside),
                Err(no) => no,
            };
        }
        if matches!(no, No::NameTaken) && self.had.is_some_and(|had| self.closes_old(had)) {
            is_new = true;
            no = match self.starts_in(true) {
                Ok(()) => return Ok(Where::Instead),
                Err(no) => no,
            };
        }
        let new = self.new.as_ref().filter(|_| is_new).map(|new| new.pane.pane.clone());
        Err(match (no, new) {
            (No::NameTaken, Some(new)) if self.old_closed => Cant::NameLost(new),
            (No::NameTaken, _) => Cant::NameTaken(self.old.to_owned()),
            (No::Typed, new) => Cant::Typed(new.unwrap_or(self.old.to_owned())),
            (No::Other, new) => Cant::NotReady(new.unwrap_or(self.old.to_owned())),
            (No::Twice(cant), _) => cant,
        })
    }

    /// herdr can take a moment to see that the one before is gone, and until then the name or the pane is taken, and the shell a moment to
    /// take a long line.
    fn starts_in(&mut self, new: bool) -> Result<(), No> {
        let mut no = No::Other;
        for _ in 0..10 {
            let is_ready = if new { self.is_free() } else { self.is_empty(false) };
            if !is_ready {
                return Err(No::Typed);
            }
            match self.is_only_one() {
                Ok(()) => {}
                // Such as while another session is only just writing down which conversation it has.
                Err(cant @ Cant::MayBeOpen(_)) => {
                    no = No::Twice(cant);
                    (0..4).for_each(|_| self.waits());
                    continue;
                }
                Err(cant) => return Err(No::Twice(cant)),
            }
            // That took a moment too, and what is typed by now would run together with ours. If only the prompt has changed, it can start
            // later, but not before both were looked at again: to wait for a prompt takes long.
            if !self.is_empty(new) {
                no = No::Typed;
                continue;
            }
            let pane = self.new.as_ref().filter(|_| new).map_or(self.old, |new| &new.pane.pane);
            let Err(failed) = herdr::start(self.who, COORDINATORS, pane, Some("60000"), &self.args) else { return Ok(()) };
            let says = |code: &str| failed.says(code);
            no = if says("agent_name_taken") { No::NameTaken } else { No::Other };
            if !(says("agent_name_taken") || says("agent_pane_busy") || says("agent_start_input_failed")) {
                break;
            }
            (0..4).for_each(|_| self.waits());
        }
        Err(no)
    }

    /// Whether it still is nowhere else, as all since the first look took a moment.
    fn is_only_one(&self) -> Result<(), Cant> {
        if !self.old_closed && self.has_come_up() {
            return Err(Cant::ComesUp(self.old.to_owned()));
        }
        match self.talk.as_ref().map_or(Ok(None), |talk| elsewhere(talk, self.old, self.has_ended, |_| true)) {
            Ok(None) => Ok(()),
            Ok(Some(open)) => Err(Cant::IsOpen(open)),
            Err(failed) => Err(Cant::MayBeOpen(failed.to_string())),
        }
    }

    /// Whether one is there again in the pane it had, or about to be. herdr's own shows as another program first. But where we have
    /// ended one, herdr starts none any more, so another program is the user's.
    fn has_come_up(&self) -> bool {
        let is_coming = |front: Front| match self.has_ended {
            Some(_) => front.claude.is_some(),
            None => !front.is_prompt() || self.had.is_some_and(|had| is_about_to(self.old, &front, had).is_some()),
        };
        // Without an answer, herdr may not have started that pane yet. But one that is gone has nothing.
        Front::of(self.old).map_or_else(|| self.has_ended.is_none() && self.has_old() != Some(false), is_coming)
    }

    /// Whether the pane it had is still there, None if herdr can't tell. The user can have closed it too.
    fn has_old(&self) -> Option<bool> {
        Some(herdr::all_panes().ok()?.iter().any(|pane| pane.id == self.old))
    }

    /// Closes the old one if there is only herdr's own in it, and a new one can be used. Where its claude --resume, or our --back, found no
    /// conversation, or one that was open elsewhere, a pane keeps the name for as long as it's there.
    fn closes_old(&mut self, had: &str) -> bool {
        if !self.has_only_herdrs(had) || self.new.is_none() && !self.opens() {
            return false;
        }
        // That took a moment. And it only closes if the new one can be used.
        self.old_closed = self.is_free() && self.has_only_herdrs(had) && herdr::close_pane(self.old).is_ok();
        self.old_closed
    }

    fn has_only_herdrs(&self, had: &str) -> bool {
        let (empty, own) = (self.empty.as_ref(), self.own.as_deref());
        let [plain, ours] = herdrs(self.who, had);
        let has_ours = |said: &str| {
            let why = said.strip_prefix("heel: ");
            why.is_some_and(|why| why == found_nothing(had, self.who) || says_is_open(why, self.who))
        };
        prompt::is_only_herdrs(self.old, &plain, |said| said == claude_starts::found_nothing(had), empty, own)
            || prompt::is_only_herdrs(self.old, &ours, has_ours, empty, own)
    }

    /// The one where it is then.
    pub fn pane(&self, at: Where) -> String {
        let new = self.new.as_ref().filter(|_| at != Where::There);
        new.map_or(self.old, |new| &new.pane.pane).to_owned()
    }

    /// Whether the new one is of no use when it has failed so. It is where it's the only one left, or where something is typed or asked.
    pub fn leaves_new_unused(&self, cant: &Cant) -> bool {
        match cant {
            Cant::NameTaken(_) | Cant::NoRoom(_) | Cant::ComesUp(_) | Cant::IsOpen(_) | Cant::MayBeOpen(_) => {
                self.has_old() == Some(true)
            }
            Cant::NameLost(_) => false,
            Cant::Typed(pane) | Cant::NotReady(pane) => pane == self.old,
        }
    }
}

/// What herdr types in a pane to bring that conversation back: Claude Code's own command, or ours.
fn herdrs(who: &str, talk: &str) -> [String; 2] {
    [claude_starts::resume_command(talk), format!("heel resume {who} --back {talk}")]
}

/// herdr's command that brings a conversation back, in a pane where the shell hasn't run it yet.
#[derive(Clone, Copy, PartialEq)]
enum Command {
    /// It's to be seen there.
    Typed,
    /// It isn't, but the shell is still new, and can clear its screen before it reads what was typed.
    MayBe,
    /// There is none.
    Never,
    /// It can't be told whether there is one.
    Unknown,
}

/// Whether herdr has typed a command there that brings that conversation back, and the shell hasn't run it yet, as while it's still
/// starting: Claude Code's own, or ours, under whatever name, if that counts. Where none is to be seen, an old shell has none, but for one
/// that is still at what it started with. Nor has any if herdr is set not to type them.
fn has_yet_to_run(pane: &str, front: &Front, talk: &str, ours_counts: bool) -> Command {
    let text = prompt::read(pane);
    let waits = |begins: &str, has: &str| is_waiting(text.as_deref()?, begins, has);
    let plain = waits(&claude_starts::resume_command(talk), "");
    let ours = waits("heel resume ", &format!(" --back {talk}"));
    match (plain, ours) {
        (None, None) if !herdr::brings_back() => Command::Never,
        (None, None) => match front.has_new_shell() {
            Some(true) => Command::MayBe,
            Some(false) if text.is_some() && !front.came_with_shell() => Command::Never,
            _ => Command::Unknown,
        },
        (Some(true), _) => Command::Typed,
        (_, Some(true)) if ours_counts => Command::Typed,
        _ => Command::Never,
    }
}

/// Whether herdr is about to bring that conversation back in the pane that it had itself, where all of them count. If so, whether its
/// command is to be seen there.
pub fn is_about_to(pane: &str, front: &Front, talk: &str) -> Option<bool> {
    match has_yet_to_run(pane, front, talk, true) {
        Command::Typed => Some(true),
        Command::MayBe => Some(false),
        Command::Never | Command::Unknown => None,
    }
}

/// Where that conversation is open already, or about to be, but for that pane, and that process. Fails if that can't be told.
/// `ours_counts`: whether our `--back` does in that pane, see has_it.
pub fn elsewhere(talk: &str, but: &str, process: Option<i64>, ours_counts: impl Fn(&str) -> bool) -> Asked<Option<Elsewhere>> {
    let found = RefCell::new(None);
    let has = |pane: &str| {
        found.replace(has_it(pane, talk, ours_counts(pane)));
        found.borrow().is_some()
    };
    let is_open = is_open_elsewhere(talk, but, process, has)?;
    Ok(is_open.then(|| found.into_inner().unwrap_or(Elsewhere::Somewhere)))
}

/// Whether that conversation is open in another pane that herdr says it of, or about to be. herdr says so from the moment when it brings
/// a pane back, before anything runs there, and goes on saying it until a Claude has come and gone. So where only a shell is, or another
/// program, nobody has it, unless herdr's command waits there, or can still come, as in the first minute of a shell. And where our
/// `--back` is at it, or waits, that counts if `ours_counts`. In doubt, it may be about to open.
fn has_it(pane: &str, talk: &str, ours_counts: bool) -> Option<Elsewhere> {
    let soon = |is: bool| is.then(|| Elsewhere::Soon(pane.to_owned()));
    let Some(front) = Front::of(pane) else { return soon(true) }; // herdr types it there as soon as it starts that pane
    let has_open = front.has_open(talk);
    if front.claude.is_some() || has_open == Some(true) {
        return Some(Elsewhere::In(pane.to_owned()));
    }
    if front.is_this() {
        return None; // typed in that very pane, so nothing else goes on there
    }
    if front.brings_back(talk) {
        return soon(ours_counts);
    }
    soon(has_open.is_none() || front.may_have(talk) || has_yet_to_run(pane, &front, talk, ours_counts) != Command::Never)
}
