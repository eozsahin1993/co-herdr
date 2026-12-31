//! What `heel resume` was called for, whom it's about, and what the settings make of a new start.

use crate::settings::logic::catalog::Key;
use crate::shared::pane::Pane;
use crate::shared::topic::Space;

/// What it's called with. herdr and Heel itself use the last three, and `--pane`.
#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    Typed(Typed<'a>),
    /// When herdr starts, for all of them.
    AfterRestart,
    /// In place of the Claude that herdr would start in that pane.
    Back {
        who: &'a str,
        talk: &'a str,
    },
    /// Once that one is there.
    Settle {
        who: &'a str,
        process: &'a str,
    },
}

#[derive(Debug, Default, PartialEq)]
pub struct Typed<'a> {
    pub wanted: Option<&'a str>,
    /// Only in that workspace.
    pub only: Option<&'a str>,
    /// In that pane, once it's at its prompt.
    pub into: Option<&'a str>,
    pub fresh: bool,
}

#[derive(Debug, PartialEq)]
pub enum Wrong<'a> {
    NoValue(&'a str),
    Unknown(&'a str),
    Second(&'a str),
    FreshForAll,
    RestartForOne,
    OnlyOurs,
    /// Those with a name that isn't one of a session.
    NotASession,
}

pub fn call<'a>(words: &[&'a str]) -> Result<Call<'a>, Wrong<'a>> {
    let mut its = Typed::default();
    let (mut restarted, mut back, mut settles) = (false, None, None);
    let mut words = words.iter().copied();
    while let Some(word) = words.next() {
        let place = match word {
            "--fresh" => {
                its.fresh = true;
                continue;
            }
            "--after-restart" => {
                restarted = true;
                continue;
            }
            "--workspace" => &mut its.only,
            "--pane" => &mut its.into,
            "--back" => &mut back,
            "--settle" => &mut settles,
            flag if flag.starts_with('-') => return Err(Wrong::Unknown(flag)),
            name if its.wanted.is_some() => return Err(Wrong::Second(name)),
            name => {
                its.wanted = Some(name).filter(|name| !name.is_empty());
                continue;
            }
        };
        *place = Some(words.next().filter(|value| !value.is_empty()).ok_or(Wrong::NoValue(word))?);
    }
    if its.fresh && its.wanted.is_none() {
        return Err(Wrong::FreshForAll);
    }
    if restarted && (its.wanted.is_some() || its.only.is_some()) {
        return Err(Wrong::RestartForOne);
    }
    if its.into.is_some() && its.only.is_none() {
        return Err(Wrong::OnlyOurs);
    }
    if restarted {
        return Ok(Call::AfterRestart);
    }
    let who = || its.wanted.filter(|who| is_name(who)).ok_or(Wrong::NotASession);
    match (back, settles) {
        (Some(talk), _) => Ok(Call::Back { who: who()?, talk }),
        (None, Some(process)) => Ok(Call::Settle { who: who()?, process }),
        (None, None) => Ok(Call::Typed(its)),
    }
}

const GENERAL: &str = "-general";
const COORDINATOR: &str = "-coord";

/// Whether a coordinator or a general session can be called that in herdr.
pub fn is_name(who: &str) -> bool {
    let project = who.strip_suffix(COORDINATOR).or_else(|| who.strip_suffix(GENERAL)).unwrap_or_default();
    project.starts_with(|c: char| c.is_ascii_lowercase())
        && project.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// Whether that workspace is called like one of theirs.
pub fn is_theirs(space: &Space) -> bool {
    let label = space.label.as_str();
    ["coordinator", "general"].contains(&label) || label.ends_with(COORDINATOR) || label.ends_with(GENERAL)
}

/// A coordinator or a general session that is open in herdr.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Its workspace.
    pub space: String,
    /// Its name in herdr.
    pub who: String,
    /// Its worktree. None without a repository.
    pub place: Option<String>,
}

impl Session {
    pub fn is_general(&self) -> bool {
        self.who.ends_with(GENERAL)
    }

    /// Its name on the phone, unless the user gave it another one there.
    pub fn short(&self) -> &str {
        self.who.strip_suffix(COORDINATOR).unwrap_or(&self.who)
    }

    /// Of a general session, the coordinator that it's beside.
    pub fn coordinator(&self) -> &str {
        self.who.strip_suffix(GENERAL).unwrap_or(&self.who)
    }

    /// What its tab is called.
    pub fn tab(&self) -> &'static str {
        if self.is_general() {
            "general"
        } else {
            "coordinator"
        }
    }

    /// Whether the user means this one: both of a project have its name in front.
    pub fn is_called(&self, wanted: &str) -> bool {
        wanted == self.who || [COORDINATOR, GENERAL].iter().any(|end| self.who.strip_suffix(end) == Some(wanted))
    }
}

/// Whether that pane can be a session's own. Those of the dashboard never are, nor the terminal that an earlier version opened.
pub fn can_be_its(pane: &Pane) -> bool {
    !["terminal", "report", "usage", "settings"].iter().any(|name| pane.is_called(name))
}

/// What becomes of the sessions of a project when herdr has restarted.
#[derive(Debug, PartialEq)]
pub enum Resume {
    On,
    Off,
    /// Who wrote something else may have meant off.
    Neither(String),
    Unknown,
}

impl Resume {
    pub fn of(value: &str) -> Self {
        match value {
            "on" => Resume::On,
            "off" => Resume::Off,
            other => Resume::Neither(other.to_owned()),
        }
    }
}

/// Those that `heel settings` takes: with a wrong one Claude Code wouldn't start.
pub fn is_mode(mode: &str) -> bool {
    ["auto", "manual", "acceptEdits"].contains(&mode)
}

/// How many tokens that is, as 150000 or 150k. None if it's no such number, or fewer than the agent takes.
pub fn tokens(size: &str, least: u64) -> Option<u64> {
    let (number, times) = size.strip_suffix(['k', 'K']).map_or((size, 1), |number| (number, 1000));
    let is_number = !number.starts_with('0') && number.len() <= 9 && number.bytes().all(|digit| digit.is_ascii_digit());
    let tokens = number.parse::<u64>().ok().filter(|_| is_number)? * times;
    (tokens >= least).then_some(tokens)
}

/// What `heel resume <who> --back <conversation>` says without that conversation. A pane with only this in it has nothing of the user's.
pub fn found_nothing(talk: &str, who: &str) -> String {
    format!("the conversation {talk} isn't there any more. To start a new one, run in a terminal: heel resume {who} --fresh")
}

/// Where a conversation is open already, but for the pane that it's to come back in.
#[derive(Clone, Debug, PartialEq)]
pub enum Elsewhere {
    /// In that pane.
    In(String),
    /// Not yet, but it may be about to open in that one, as after a restart of herdr.
    Soon(String),
    /// In a session that herdr knows no pane of.
    Somewhere,
}

/// It is, or is about to be. `heel resume <who> --back` says it so too, with the name in front: see says_is_open.
pub fn is_open(who: &str, open: &Elsewhere) -> String {
    let is_it = match open {
        Elsewhere::In(pane) => format!("its conversation is open in pane {pane} too: close that one first"),
        Elsewhere::Soon(pane) => format!("its conversation may be about to open in pane {pane} too: if it isn't there in a minute, end what runs there or close that pane"),
        Elsewhere::Somewhere => "its conversation is open in another session too: close that one first".to_owned(),
    };
    format!("{is_it}, then run heel resume {who} again in a terminal")
}

/// Whether `--back` said that, of whatever pane: it can be gone by now. A pane with only this in it has nothing of the user's.
pub fn says_is_open(said: &str, who: &str) -> bool {
    let Some(said) = said.strip_prefix(&format!("{who}: ")) else { return false };
    let pane = said.split_once(" in pane ").and_then(|(_, then)| then.split(' ').next()).unwrap_or_default().to_owned();
    [Elsewhere::Somewhere, Elsewhere::In(pane.clone()), Elsewhere::Soon(pane)].iter().any(|open| said == is_open(who, open))
}

/// After how many seconds it looks once more, given how long it has waited already for one that someone uses, or that herdr hasn't
/// started yet.
pub fn rest(waited: f64) -> u64 {
    if waited < 60.0 {
        1
    } else {
        5
    }
}

/// Where it was started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// In the pane it had.
    There,
    /// In a new one, and the one it had is still open.
    Beside,
    /// In a new one, and the one it had is closed.
    Instead,
}

/// Why it couldn't be, and in which pane.
#[derive(Debug, PartialEq)]
pub enum Cant {
    /// Something may be typed there.
    Typed(String),
    /// The same in the one it had, and herdr opened no other one.
    NoRoom(String),
    /// herdr still has its name in the one it had, which may have something of the user's.
    NameTaken(String),
    /// herdr still has it though that one is closed. The new one is open.
    NameLost(String),
    /// Something has come up in the one it had meanwhile. That can be it.
    ComesUp(String),
    /// Its conversation has been opened in another session meanwhile, or is about to be.
    IsOpen(Elsewhere),
    /// The same, if that can't be told, and why.
    MayBeOpen(String),
    /// Whatever else herdr said.
    NotReady(String),
}

/// What there is to know about the settings of a new start.
#[derive(Debug, PartialEq)]
pub enum Note {
    /// As it is.
    Said(String),
    /// That setting can't be read, and why.
    Unread(&'static str, String),
    /// The model or the effort can't be one.
    NoWord(Key, String),
    /// Claude Code has no such effort, and says so.
    NoEffort(String),
    /// The size to compact at isn't one, with the least that it can be.
    NoSize(u64, String),
}

/// Why there is none.
#[derive(Debug, PartialEq)]
pub enum No {
    /// Which project that is.
    Project(String),
    File(String),
    /// Said already, as a note.
    Setting,
    Mode(String),
}
