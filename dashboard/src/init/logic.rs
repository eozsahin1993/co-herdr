//! What `heel init` and `heel <name>` are called with, whether that can be, and what the new ones are called then.

use crate::resume::logic::{is_mode, tokens};
use crate::settings::logic::catalog::{Key, Role};

/// Which of the two it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Init,
    /// `heel <name>`.
    Name,
}

/// The flags that set something for the project, in the order in which it's written.
const SETS: [(&str, Key); 11] = [
    ("--review", Key::Review),
    ("--merge", Key::Merge),
    ("--prs", Key::PRs),
    ("--permissions", Key::Permissions),
    ("--busy-at-once", Key::Workers),
    ("--coordinator-model", Key::Model(Role::Coordinator)),
    ("--lead-model", Key::Model(Role::Lead)),
    ("--worker-model", Key::Model(Role::Worker)),
    ("--compact-at", Key::CompactAt),
    ("--animations", Key::Animations),
    ("--message-color", Key::MessageColor),
];

/// A flag with its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set<'a> {
    pub flag: &'static str,
    pub key: Key,
    pub value: &'a str,
}

#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    /// The help on that.
    Help(&'a str),
    Start(Start<'a>),
}

#[derive(Debug, PartialEq)]
pub struct Start<'a> {
    pub by: By,
    /// "" for init, which takes that of the project.
    pub name: &'a str,
    /// None if there was no word for it, which can also be "". Both are the folder that this runs in.
    pub folder: Option<&'a str>,
    pub no_repo: bool,
    /// With a general session beside it.
    pub general: bool,
    pub sets: Vec<Set<'a>>,
}

#[derive(Debug, PartialEq)]
pub enum Wrong<'a> {
    NoValue(&'a str),
    NoFlag(&'a str),
    SecondFolder(&'a str),
    NoName,
    TooMany(&'a str),
    OnlyForInit,
    /// The value of that flag can't be one.
    Value(&'static str, Key),
    /// The model, or its effort, can't be one, as that says.
    Model(&'static str, String),
    /// A word alone may well be a command that was typed wrong: it can't be a name, or this isn't in herdr.
    NoCommand(&'a str),
    NoCommandHere(&'a str),
    NotInHerdr,
    NotAName,
}

pub fn call<'a>(by: By, words: &[&'a str]) -> Result<Call<'a>, Wrong<'a>> {
    let (mut no_repo, mut general, mut values, mut others) = (false, None, [""; SETS.len()], vec![]);
    let mut words = words.iter().copied();
    while let Some(word) = words.next() {
        // What --busy-at-once was called before goes on working.
        let flag = if word == "--workers" { "--busy-at-once" } else { word };
        if let Some(at) = SETS.iter().position(|(its, _)| *its == flag) {
            values[at] = words.next().ok_or(Wrong::NoValue(word))?;
            continue;
        }
        match word {
            "--no-repo" => no_repo = true,
            "--general" => general = Some(true),
            "--no-general" => general = Some(false),
            "-h" | "--help" => return Ok(Call::Help(if by == By::Init { "init" } else { "name" })),
            _ if word.starts_with('-') => return Err(Wrong::NoFlag(word)),
            _ => others.push(word),
        }
    }
    let (name, folder) = match (by, &others[..]) {
        (By::Init, [_, second, ..]) => return Err(Wrong::SecondFolder(second)),
        (By::Init, folder) => ("", folder.first().copied()),
        (By::Name, []) => return Err(Wrong::NoName),
        // After a flag.
        (By::Name, ["help", rest @ ..]) => return Ok(Call::Help(rest.first().copied().unwrap_or_default())),
        (By::Name, [_, _, third, ..]) => return Err(Wrong::TooMany(third)),
        (By::Name, [name, folder @ ..]) => (*name, folder.first().copied()),
    };
    let sets = SETS.into_iter().zip(values).filter(|(_, value)| !value.is_empty());
    let sets = sets.map(|((flag, key), value)| Set { flag, key, value }).collect();
    Ok(Call::Start(Start { by, name, folder, no_repo, general: general.unwrap_or(by == By::Init), sets }))
}

impl<'a> Start<'a> {
    /// What is wrong with it, apart from the models: only the agent knows those. It compacts at `least` tokens or more.
    pub fn wrong(&self, least: u64) -> Option<Wrong<'a>> {
        if self.general && self.by == By::Name {
            return Some(Wrong::OnlyForInit);
        }
        let is_wrong = |set: &&Set| !can_be(set.key, set.value, least);
        self.sets.iter().find(is_wrong).map(|set| Wrong::Value(set.flag, set.key))
    }

    /// Its name can't be one, or nobody can be started here.
    pub fn no_name(&self, name: &str, in_herdr: bool) -> Option<Wrong<'a>> {
        let (by_name, is_alone) = (self.by == By::Name, self.folder.is_none());
        match (is_name(name), in_herdr) {
            (false, _) if by_name && is_alone => Some(Wrong::NoCommand(self.name)),
            (_, false) if by_name && is_alone => Some(Wrong::NoCommandHere(self.name)),
            // Only init starts herdr too.
            (_, false) if by_name => Some(Wrong::NotInHerdr),
            (false, _) => Some(Wrong::NotAName),
            (true, _) => None,
        }
    }
}

fn can_be(key: Key, value: &str, least: u64) -> bool {
    match key {
        Key::Review => ["none", "skim", "thorough"].contains(&value),
        Key::Merge => ["you", "me", "coordinator", "the coordinator"].contains(&value),
        Key::PRs => ["single", "stacked"].contains(&value),
        Key::Permissions => is_mode(value),
        Key::Workers => value == "none" || !value.starts_with('0') && value.bytes().all(|digit| digit.is_ascii_digit()),
        Key::CompactAt => tokens(value, least).is_some(),
        Key::Animations => ["on", "off"].contains(&value),
        Key::MessageColor => ["off", "theme"].contains(&value),
        _ => true,
    }
}

/// Whether herdr and the phone can call one that.
fn is_name(name: &str) -> bool {
    let is_its = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-';
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.len() <= LONGEST && name.bytes().all(is_its)
}

/// How long a name in herdr can be.
const LONGEST: usize = 32;

/// The name of a project's folder as one of those: short enough that it also fits with -general behind it.
pub fn name_of(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    let is_its = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    let name: String = name.chars().map(|c| if is_its(c) { c } else { '-' }).collect();
    name.trim_start_matches(|c: char| !c.is_ascii_lowercase()).chars().take(24).collect()
}

/// One that is to start. On the phone the coordinator is <name>. In herdr its branch and its agent are <name>-coord, so it stands out
/// from the leads.
#[derive(Clone, Debug, PartialEq)]
pub struct New {
    /// Its name on the phone.
    pub name: String,
    /// Its name in herdr, and that of its branch.
    pub who: String,
    /// What its workspace is called. After init in a repository, herdr groups them under the project, so a plain "coordinator" and
    /// "general" are clear.
    pub label: String,
}

/// The coordinator, and the general session that can be beside it. Err with one that is too long for herdr.
pub fn names(by: By, name: &str, in_repo: bool) -> Result<(New, New), String> {
    let short = if by == By::Name { name.strip_suffix("-coord").unwrap_or(name) } else { name };
    let who = format!("{short}-coord");
    if who.len() > LONGEST {
        return Err(who);
    }
    let general = format!("{name}-general");
    let label = |plain: &str, who: &str| if by == By::Init && in_repo { plain } else { who }.to_owned();
    let coordinator = New { name: name.to_owned(), label: label("coordinator", &who), who };
    Ok((coordinator, New { name: general.clone(), label: label("general", &general), who: general }))
}

/// The host of a repository, by where git gets it from. None if that isn't on another computer.
pub fn host(url: &str) -> Option<&str> {
    let behind = |host: &'_ str| host.rfind('@').map_or(0, |at| at + 1);
    let host = if let Some((_, rest)) = url.split_once("://") {
        let host = rest.split('/').next().unwrap_or_default();
        host[behind(host)..].split(':').next().unwrap_or_default()
    } else if url.starts_with(['/', '.']) {
        return None;
    } else {
        let host = url.split_once(':')?.0;
        &host[behind(host)..]
    };
    // Names that people give it in their ssh config, for a second account.
    let is_github = host.starts_with("github.com-") || host.starts_with("github-") || host == "ssh.github.com";
    Some(if is_github { "github.com" } else { host }).filter(|host| !host.is_empty())
}

/// Whether that host is GitHub's own. Any other can be one that somebody runs, or none at all.
pub fn is_github(host: &str) -> bool {
    host == "github.com" || host.ends_with(".ghe.com")
}

/// How the table of the settings ended, which comes before the first start in a project.
#[derive(Debug, PartialEq)]
pub enum Look {
    /// The user went on.
    Seen,
    /// It can't be shown.
    None,
    /// They left it.
    Left,
}
