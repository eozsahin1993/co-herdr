//! What goes into herdr's config, and what comes out of it again. It's the user's: a line that isn't surely ours is never touched.

pub mod key;
pub mod sidebar;

/// Why it can't be changed. A tool for dotfiles, such as Nix, writes one that nobody may change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cant {
    Read,
    Write,
    /// The old one couldn't be kept beside it.
    WriteFolder,
}

/// Why a change didn't get into it, and what is left of it then.
#[derive(Debug, PartialEq)]
pub struct Unwritten {
    pub why: String,
    pub left: Left,
}

#[derive(Debug, PartialEq)]
pub enum Left {
    /// It wasn't touched, or there was none.
    AsItWas,
    /// It has its old content again. That is also in this file beside it.
    Back(String),
    /// Its old content is only in this file beside it.
    OnlyIn(String),
}

/// herdr's config, as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub path: String,
    /// None if there is none, or if it can't be read.
    pub text: Option<String>,
    pub cant: Option<Cant>,
}

impl Config {
    fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.as_deref().unwrap_or_default().lines()
    }

    /// With these lines at its end.
    pub fn with(&self, lines: &str) -> String {
        let mut text = self.text.clone().unwrap_or_default();
        if !text.is_empty() {
            text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
        }
        text + lines + "\n"
    }

    /// Without these lines, and without the empty one that came with them. None if they aren't there as they were written. They
    /// stay, too, where the user added a setting right below them: without ours, that would be in the table above.
    pub fn without(&self, lines: &str) -> Option<String> {
        let (ours, all): (Vec<&str>, Vec<&str>) = (lines.split('\n').collect(), split(self.text.as_deref()?));
        let is_ours = |from: &[&str]| from.starts_with(&ours) && ends_a_table(from.get(ours.len()..).unwrap_or_default());
        let (mut left, mut at, mut is_there) = (Vec::new(), 0, false);
        while at < all.len() {
            if is_ours(&all[at..]) {
                is_there = true;
                at += ours.len();
                if left.last() == Some(&"") {
                    left.pop();
                }
            } else {
                left.push(all[at]);
                at += 1;
            }
        }
        is_there.then(|| left.iter().map(|line| format!("{line}\n")).collect())
    }
}

const BLANK: [char; 2] = [' ', '\t'];

/// Whether no setting comes next, which would be in the table that is above these lines.
fn ends_a_table(below: &[&str]) -> bool {
    let next = below.iter().map(|line| line.trim_start_matches(BLANK)).find(|line| !line.is_empty() && !line.starts_with('#'));
    next.is_none_or(|line| line.starts_with('['))
}

/// Its lines, each with the \r that it may end with.
fn split(text: &str) -> Vec<&str> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.strip_suffix('\n').unwrap_or(text).split('\n').collect()
    }
}

/// What is behind `<name> =`, in a line that sets that.
fn value_of<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    Some(line.trim_start().strip_prefix(name)?.trim_start().strip_prefix('=')?.trim_start())
}

/// What is in the quotes that it begins with.
fn in_quotes(value: &str) -> Option<&str> {
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    value[1..].split_once(quote).map(|(text, _)| text)
}
