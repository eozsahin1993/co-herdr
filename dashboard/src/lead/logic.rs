//! What is asked for, whether there's a place for it, and what the queue has of it then.

use crate::shared::queue::Entry;
use crate::start::logic::{is_coordinators, Given};
use std::collections::BTreeSet;

/// The words that it was called with.
#[derive(Debug, Default, PartialEq)]
pub struct Call<'a> {
    pub branch: &'a str,
    /// The file with its brief.
    pub file: Option<&'a str>,
    pub base: Option<&'a str>,
    pub setup: Option<&'a str>,
    pub given: Given<'a>,
    /// The pane where one that has ended goes on.
    pub again: Option<&'a str>,
}

/// None if nobody could know what these words are to say.
pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    let (branch, mut rest) = words.split_first()?;
    let mut call = Call { branch, ..Call::default() };
    while let [option, value, more @ ..] = rest {
        let its = match *option {
            "--brief" => &mut call.file,
            "--base" => &mut call.base,
            "--setup" => &mut call.setup,
            "--again" => &mut call.again,
            "--model" => &mut call.given.model,
            "--effort" => &mut call.given.effort,
            _ => return None,
        };
        *its = Some(*value).filter(|value| !value.is_empty());
        its.as_ref()?;
        rest = more;
    }
    let is_new = call.file.or(call.base).or(call.setup).is_some();
    (rest.is_empty() && !(call.again.is_some() && is_new)).then_some(call)
}

/// Why no topic can be called so.
#[derive(Debug, PartialEq)]
pub enum No {
    Branch,
    /// A push is tried on branches of that type, where CI never fails: see ci-runs.sh of heel-watch.
    Try,
    /// herdr takes no such name.
    Name(String),
    Coordinators(String),
}

/// What the lead of a branch is called, and its worktree. One that has run already can go on whatever its type is.
pub fn name(branch: &str, again: bool) -> Result<String, No> {
    let low = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    let is_type = |kind: &str| !kind.is_empty() && kind.bytes().all(|c| c.is_ascii_lowercase());
    let is_slug = |slug: &str| {
        slug.starts_with(|c: char| low(c as u8) && c.is_ascii()) && slug.bytes().all(|c| low(c) || b"._-".contains(&c))
    };
    let Some((kind, _)) = branch.split_once('/').filter(|(kind, slug)| is_type(kind) && is_slug(slug)) else {
        return Err(No::Branch);
    };
    if kind == "try" && !again {
        return Err(No::Try);
    }
    let name = branch.replace('/', "-");
    if name.len() > 32 || name.contains('.') {
        return Err(No::Name(name));
    }
    if is_coordinators(&name) {
        return Err(No::Coordinators(name));
    }
    Ok(name)
}

/// All that it's started with. What isn't said is "".
#[derive(Debug, Default, PartialEq)]
pub struct Topic {
    pub brief: String,
    pub base: String,
    pub setup: String,
    pub model: String,
    pub effort: String,
}

impl Topic {
    /// What was given now counts before what the queue has kept.
    pub fn of(call: &Call, brief: Option<String>, kept: Option<&Entry>) -> Self {
        let or_kept = |given: Option<&str>, kept: Option<&Option<String>>| {
            given.map(str::to_owned).or_else(|| kept?.clone()).unwrap_or_default()
        };
        Topic {
            brief: or_kept(brief.as_deref(), kept.map(|entry| &entry.brief)),
            base: or_kept(call.base, kept.map(|entry| &entry.base)),
            setup: or_kept(call.setup, kept.map(|entry| &entry.setup)),
            model: or_kept(call.given.model, kept.map(|entry| &entry.model)),
            effort: or_kept(call.given.effort, kept.map(|entry| &entry.effort)),
        }
    }

    pub fn given(&self) -> Given<'_> {
        let said = |word| Some(word).filter(|word: &&str| !word.is_empty());
        Given { model: said(&self.model), effort: said(&self.effort) }
    }
}

/// Why there's no place for it now.
#[derive(Debug, PartialEq)]
pub enum Full {
    /// So many are busy, and may be.
    Busy(usize, usize),
    /// The places that are left are for those that were queued before it: that is the first of them.
    After(String),
}

/// Given who is busy, and how many may be. Those that are busy have their place already.
pub fn is_full(all: &[Entry], branch: &str, busy: &BTreeSet<Option<&String>>, max: usize) -> Option<Full> {
    if busy.len() >= max {
        return Some(Full::Busy(busy.len(), max));
    }
    let before = all.iter().take_while(|entry| !entry.is(branch)).filter(|entry| !busy.contains(&Some(&entry.name())));
    let mut before = before.filter_map(|entry| entry.branch.as_ref());
    let first = before.next()?;
    (busy.len() + 1 + before.count() >= max).then(|| Full::After(first.clone()))
}

/// Has the queue keep it, for that process if one starts it now: in the place that it has, or else as the last one. Nothing that was
/// kept is lost as it isn't said again.
pub fn keep(all: &mut Vec<Entry>, branch: &str, topic: &Topic, by: Option<String>, now: f64) {
    let at = all.iter().position(|entry| entry.is(branch)).unwrap_or_else(|| {
        all.push(Entry { branch: Some(branch.to_owned()), at: Some(now.floor()), ..Entry::default() });
        all.len() - 1
    });
    let entry = &mut all[at];
    entry.by = by;
    for (kept, said) in [
        (&mut entry.brief, &topic.brief),
        (&mut entry.base, &topic.base),
        (&mut entry.setup, &topic.setup),
        (&mut entry.model, &topic.model),
        (&mut entry.effort, &topic.effort),
    ] {
        if !said.is_empty() {
            *kept = Some(said.clone());
        }
    }
}
