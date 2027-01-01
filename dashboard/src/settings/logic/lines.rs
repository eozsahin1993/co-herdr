//! What a settings file says, line by line, and what it says after a change. ../data/files.rs reads and writes them.
//!
//! A setting is a line "- Key: value". What is indented below it belongs to it, such as an exception, also after a blank
//! line. The list "## Next up" isn't settings or rules: an idea there may look like one. Of a setting that is there twice
//! the first line with a value counts. Whatever a file has that isn't known here stays as it is, in its order.

use super::catalog::{Key, Role};
use std::collections::HashSet;

/// Which of the files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    Shared,
    Own,
    Notes,
}

const SHARED_WORDS: &str = "What the coordinator follows in all your projects. A project's own settings, in projects/, win \
                                over these. Who merges is only set there.";
const NOTES_WORDS: &str =
    "What the coordinator follows in this project, and what is next up. Tell it to change something, or edit this file.";
/// The words of a project's file from when it had its rules too, until January 2027.
const OLD_WORDS: &str = "What the coordinator follows in this project. Tell it to change something, or edit this file.";
const OWN_WORDS: &str = "The settings of this project alone: they win ";

fn own_words(project: &str) -> String {
    format!(
        "{OWN_WORDS}over those for all projects, in settings.md. Its rules and \"Next up\" are in projects/notes/{project}.md."
    )
}

/// The bytes of a file or an argument as text, and `bytes` gives exactly those again. One that isn't UTF-8 becomes a
/// character at the very end of Unicode, which nobody uses.
pub fn text(bytes: &[u8]) -> String {
    const LAST: std::ops::RangeInclusive<char> = '\u{10ff80}'..='\u{10ffff}';
    let mut text = String::with_capacity(bytes.len());
    let odd = |byte: &u8| char::from_u32(0x10_ff00 + u32::from(*byte)).unwrap_or_default();
    for chunk in bytes.utf8_chunks() {
        for letter in chunk.valid().chars() {
            if LAST.contains(&letter) {
                text.extend(letter.encode_utf8(&mut [0; 4]).as_bytes().iter().map(odd));
            } else {
                text.push(letter);
            }
        }
        text.extend(chunk.invalid().iter().map(odd));
    }
    text
}

pub fn bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for letter in text.chars() {
        match u32::from(letter).checked_sub(0x10_ff00) {
            Some(byte @ 0x80..=0xff) => bytes.push(byte as u8),
            _ => bytes.extend(letter.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}

fn is_blank(line: &str) -> bool {
    line.bytes().all(|byte| byte == b' ' || byte == b'\t')
}

/// It belongs to the line above.
fn is_indented(line: &str) -> bool {
    line.starts_with([' ', '\t']) && !is_blank(line)
}

fn is_heading(line: &str) -> bool {
    line.starts_with('#') && line.trim_start_matches('#').starts_with(' ')
}

fn starts_list(line: &str) -> bool {
    line.strip_prefix("## Next up").is_some_and(|rest| rest.bytes().all(|byte| byte == b' '))
}

fn is_item(line: &str) -> bool {
    line.starts_with("- ")
}

/// The name and the value of a line "- Name: value".
fn split(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.strip_prefix("- ")?.split_once(':')?;
    Some((name, value.trim_start_matches(' ')))
}

/// The value of a line for that name, which can have a ":" itself.
fn value_for<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    Some(line.strip_prefix("- ")?.strip_prefix(name)?.strip_prefix(':')?.trim_start_matches(' '))
}

/// The setting that a line sets.
fn key(line: &str) -> Option<Key> {
    split(line).and_then(|(name, _)| Key::named(name))
}

/// How a line for that setting starts.
pub fn start(key: Key) -> String {
    format!("- {}:", key.name())
}

/// An empty one, beside a line for Worker model, says that leads have none of their own.
fn no_lead() -> String {
    start(Key::Model(Role::Lead))
}

fn joined<T: AsRef<str>>(lines: impl IntoIterator<Item = T>) -> String {
    lines.into_iter().fold(String::new(), |text, line| text + line.as_ref() + "\n")
}

/// A new file, with its title.
fn new_file(title: &str, words: &str) -> String {
    format!("# {title}\n\n{words}\n\n")
}

/// Where lines go in a file.
#[derive(Clone, Copy, PartialEq)]
pub enum To {
    /// Below the last of the settings and rules.
    Rules,
    /// To the end of the list "Next up".
    List,
}

/// How an item of a list starts, to find its place again, and whether a setting's line says more than its value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub more: bool,
    pub below: String,
}

/// An older file of a project, sorted.
pub struct Sorted {
    /// Its settings.
    pub own: String,
    /// The user's rules, and the list "Next up".
    pub rules: Vec<String>,
    pub list: Vec<String>,
}

/// The lines of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    all: Vec<String>,
    /// For each, whether it's in the list "Next up", with its heading.
    listed: Vec<bool>,
}

impl Lines {
    pub fn of(text: &str) -> Self {
        let mut lines = Lines::default();
        let mut listed = false;
        for line in text.strip_suffix('\n').unwrap_or(text).split('\n').filter(|_| !text.is_empty()) {
            if is_heading(line) {
                listed = starts_list(line);
            }
            lines.all.push(line.to_owned());
            lines.listed.push(listed);
        }
        lines
    }

    /// The same, or a new file with its title if there is nothing in it.
    pub fn started(&self, file: In, project: &str) -> Self {
        match file {
            _ if !self.is_empty() => self.clone(),
            In::Shared => Lines::of(&new_file("All projects", SHARED_WORDS)),
            In::Own => Lines::of(&new_file(project, &own_words(project))),
            In::Notes => Lines::of(&new_file(project, NOTES_WORDS)),
        }
    }

    /// Each line that isn't in the list, with its number.
    fn unlisted(&self) -> impl Iterator<Item = (usize, &str)> {
        self.all.iter().map(String::as_str).enumerate().filter(|(i, _)| !self.listed[*i])
    }

    /// The last line that belongs to that one: itself if there is nothing below it.
    fn last_below(&self, at: usize) -> usize {
        let below = self.all.iter().enumerate().skip(at + 1);
        below
            .take_while(|(_, line)| is_blank(line) || is_indented(line))
            .filter(|(_, line)| is_indented(line))
            .last()
            .map_or(at, |(i, _)| i)
    }

    /// Whether that line sets that, a setting or a rule with a name.
    fn sets(&self, at: usize, name: &str) -> bool {
        !self.listed[at] && value_for(&self.all[at], name).is_some()
    }

    /// What it says for that name, if there is a line for it. It can be empty.
    pub fn line_for(&self, name: &str) -> Option<&str> {
        let value = self.unlisted().find_map(|(_, line)| value_for(line, name))?;
        Some(Key::named(name).map_or(value, |key| key.counts_as(value)))
    }

    /// What it says for a setting, "" if nothing. A line without a value is as if it weren't there: one further down counts then.
    pub fn value(&self, key: Key) -> &str {
        let mut values = self.unlisted().filter_map(|(_, line)| value_for(line, key.name()));
        values.find(|value| !is_blank(value)).map_or("", |value| key.counts_as(value))
    }

    /// Whether its Worker model is for leads too: until January 2027 it was, and the file itself says which it is, as several
    /// machines can share it, some with an older Heel. A `Worker model` in a file without any line for `Lead model` is
    /// from before. So nothing here ever leaves one alone.
    pub fn is_older(&self) -> bool {
        self.line_for(Key::Model(Role::Lead).name()).is_none()
    }

    /// The line for a role's model, as it's written.
    pub fn model(&self, role: Role) -> &str {
        self.value(Key::Model(if role == Role::Lead && self.is_older() { Role::Worker } else { role }))
    }

    /// The user's own lines: not the title, the words below it or the list. With `settings`, as in the file for all projects,
    /// not the settings either, nor what is indented below one: `more` has that. In a project's notes nothing is a
    /// setting, whatever it looks like.
    pub fn rules(&self, settings: bool) -> Vec<String> {
        let mut rules: Vec<String> = Vec::new();
        let (mut at, mut gap) = (0, false);
        while let Some(line) = self.all.get(at) {
            let title = at == 0 && line.starts_with("# ");
            if self.listed[at] || title || [SHARED_WORDS, NOTES_WORDS].contains(&line.as_str()) {
            } else if settings && key(line).is_some() {
                at = self.last_below(at);
            } else if is_blank(line) {
                gap = !rules.is_empty();
            } else {
                if std::mem::take(&mut gap) {
                    rules.push(String::new());
                }
                rules.push(line.clone());
            }
            at += 1;
        }
        rules
    }

    pub fn text(&self) -> String {
        joined(&self.all)
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Each setting's line, in blocks with what is indented below it: from where to where, and whether it's not the first.
    fn settings(&self) -> Vec<(Key, usize, usize, bool)> {
        let mut found: Vec<(Key, usize, usize, bool)> = Vec::new();
        for (at, line) in self.unlisted() {
            if let Some(key) = key(line) {
                let again = found.iter().any(|(before, ..)| *before == key);
                found.push((key, at, self.last_below(at), again));
            }
        }
        found
    }

    /// What it says about settings besides their values: the lines indented below one, such as an exception, and any second
    /// line for it.
    pub fn more(&self) -> Vec<String> {
        let more = self.settings().into_iter().filter(|(_, at, last, again)| *again || last > at);
        more.flat_map(|(_, at, last, _)| self.all[at..=last].iter().cloned()).collect()
    }

    pub fn has_more(&self, key: Key) -> bool {
        self.settings().iter().any(|(one, at, last, again)| *one == key && (*again || last > at))
    }

    /// Where a setting's line is.
    pub fn place(&self, key: Key) -> Spot {
        let settings = self.settings();
        let Some((_, _, last, _)) = settings.iter().find(|(one, ..)| *one == key) else { return Spot::default() };
        let after = self.all[last + 1..].iter().take_while(|line| !is_heading(line)).find(|line| is_item(line));
        let below = after.map(|line| match self::key(line) {
            Some(key) => start(key),
            None => line.split('\t').next().unwrap_or_default().to_owned(),
        });
        Spot { more: self.has_more(key), below: below.unwrap_or_default() }
    }

    /// The items of the list "Next up", with their numbers.
    pub fn next(&self) -> Vec<String> {
        self.items().enumerate().map(|(i, (_, item))| format!("{}. {item}", i + 1)).collect()
    }

    fn items(&self) -> impl Iterator<Item = (usize, &str)> {
        let listed = self.all.iter().enumerate().filter(|(i, _)| self.listed[*i]);
        listed.filter_map(|(i, line)| Some((i, line.strip_prefix("- ")?)))
    }

    /// The file with those lines more. With `once`, not if that is just what is last there already.
    pub fn with(&self, block: &[String], to: To, once: bool) -> String {
        let mut lines: Vec<&str> = self.all.iter().map(String::as_str).collect();
        let list = to == To::List;
        let start = self.all.iter().position(|line| starts_list(line));
        let end = start
            .and_then(|start| self.all.iter().skip(start + 1).position(|line| is_heading(line)).map(|after| start + 1 + after));
        let start = match start {
            None if list && !block.is_empty() => {
                if lines.last().is_some_and(|line| !is_blank(line)) {
                    lines.push("");
                }
                lines.push("## Next up");
                Some(lines.len() - 1)
            }
            start => start,
        };
        // How many lines go before the new ones.
        let mut at = if list { end } else { start }.unwrap_or(lines.len());
        let filled = |at: usize| lines[..at].iter().rposition(|line| !is_blank(line)).map_or(0, |last| last + 1);
        if start.is_some() {
            at = filled(at);
        }
        let last = filled(at);
        let there = once && last >= block.len() && last <= self.all.len() && {
            let from = last - block.len();
            lines[from..last] == *block && self.listed[from..last].iter().all(|&listed| listed == list)
        };
        if there || block.is_empty() {
            return joined(lines);
        }
        let (above, below) = lines.split_at(at);
        let apart = above.last().is_some_and(|line| !is_blank(line) && !(is_item(line) && is_item(&block[0])));
        let ends = below.first().is_some_and(|line| !is_blank(line));
        let gap = |there: bool| there.then_some("");
        joined(
            above
                .iter()
                .copied()
                .chain(gap(apart))
                .chain(block.iter().map(String::as_str))
                .chain(gap(ends))
                .chain(below.iter().copied()),
        )
    }

    /// The file with that value, in place of the first line for it. What is indented below that stays, and so does a second
    /// line for it with something below: that would belong to another one otherwise. A new line goes above the item that
    /// starts with `below`, if there is such a one, or else to the end.
    pub fn with_value(&self, name: &str, value: &str, below: &str) -> String {
        let mut line = vec![format!("- {name}: {value}")];
        if name == Key::Model(Role::Worker).name() && self.is_older() {
            line.insert(0, no_lead());
        }
        let is_it: Vec<usize> = (0..self.all.len()).filter(|&i| self.sets(i, name)).collect();
        if let Some(first) = is_it.first() {
            let mut lines: Vec<&str> = Vec::new();
            for (i, old) in self.all.iter().enumerate() {
                if i == *first {
                    lines.extend(line.iter().map(String::as_str));
                } else if !is_it.contains(&i) || self.last_below(i) > i {
                    lines.push(old);
                }
            }
            return joined(lines);
        }
        let above = self.unlisted().find(|(_, line)| !below.is_empty() && line.starts_with(below)).map(|(i, _)| i);
        match above {
            Some(at) => joined(self.all[..at].iter().chain(&line).chain(&self.all[at..])),
            None => self.with(&line, To::Rules, false),
        }
    }

    /// The file without the lines for that name, or without that whole rule, and what is indented below them: that is given
    /// too. Of Lead model an empty line stays beside a Worker model, which would be for leads too otherwise.
    pub fn without(&self, name: &str) -> (String, Vec<String>) {
        let is_rule = |line: &str| line.strip_prefix("- ") == Some(name);
        let as_whole = self.unlisted().any(|(_, line)| is_rule(line)); // then only that, not one that begins with it
        let has_worker = self.unlisted().any(|(_, line)| key(line) == Some(Key::Model(Role::Worker)));
        let mut leave = name == Key::Model(Role::Lead).name() && has_worker;
        let (mut kept, mut gone) = (Vec::new(), Vec::new());
        let mut at = 0;
        while let Some(line) = self.all.get(at) {
            if self.listed[at] || !(if as_whole { is_rule(line) } else { self.sets(at, name) }) {
                kept.push(line.clone());
            } else {
                if std::mem::take(&mut leave) {
                    kept.push(no_lead());
                }
                let last = self.last_below(at);
                gone.extend_from_slice(&self.all[at..=last]);
                at = last;
            }
            at += 1;
        }
        (joined(kept), gone)
    }

    /// The file without the item of that number, from 1 on, of the list "Next up", and what is indented below it.
    pub fn without_item(&self, number: usize) -> Option<String> {
        let at = self.items().nth(number.checked_sub(1)?)?.0;
        Some(joined(self.all[..at].iter().chain(&self.all[self.last_below(at) + 1..])))
    }

    /// Where a Worker model is from before, and so for leads too: the file with that written down as Lead model, with what is
    /// indented below it. None if there is nothing to do.
    pub fn carried(&self) -> Option<String> {
        let worker = Key::Model(Role::Worker);
        let counts = |line: &str| value_for(line, worker.name()).is_some_and(|value| !is_blank(value));
        let at = self.unlisted().find(|(_, line)| self.is_older() && counts(line))?.0;
        let value = self.all[at].strip_prefix(&start(worker))?;
        let lead = format!("{}{value}", no_lead());
        let below = &self.all[at + 1..=self.last_below(at)];
        Some(joined(self.all[..at].iter().chain([&lead]).chain(below).chain(&self.all[at..])))
    }

    /// With each value that counts as another one written as that. None if there is none.
    pub fn renewed(&self) -> Option<String> {
        let mut lines = self.all.clone();
        for (at, line) in self.unlisted() {
            let Some((key, value)) = key(line).and_then(|key| Some((key, value_for(line, key.name())?))) else { continue };
            if key.counts_as(value) != value {
                lines[at] = format!("{} {}", start(key), key.counts_as(value));
            }
        }
        (lines != self.all).then(|| joined(lines))
    }

    /// How many of its lines set something.
    pub fn count(&self) -> usize {
        let sets = |line: &str| key(line).is_some() && split(line).is_some_and(|(_, value)| !value.is_empty());
        self.unlisted().filter(|(_, line)| sets(line)).count()
    }

    /// An older file of a project, sorted into its settings, the rules and the list. Every line ends up in one of them, except:
    ///   - the words below the title, which are written anew;
    ///   - a setting that the file for all projects says the same of. Never Merge, nor one that is there twice, where the
    ///     first counts, or that has lines of its own below it. Nor an older Worker model, and of Lead model an empty line stays.
    ///
    /// What is indented below a setting belongs to it.
    pub fn sorted(&self, project: &str, shared: &Lines) -> Sorted {
        let settings = self.settings();
        let times = |key: Key| settings.iter().filter(|(one, ..)| *one == key).count();
        // A model with its effort on one line, by hand, is read as two: then all lines for models and efforts stay.
        let both = settings.iter().any(|&(key, at, ..)| {
            let value = split(&self.all[at]).map_or("", |(_, value)| value);
            matches!(key, Key::Model(_)) && value.as_bytes().windows(2).any(|two| two[0] == b' ' && two[1] != b'(')
        });
        let has_title = self.all.first().is_some_and(|line| line.starts_with("# "));
        let title = if has_title { self.all[0].clone() } else { format!("# {project}") };
        let mut own = vec![title, String::new(), own_words(project), String::new()];
        let (mut rules, mut list) = (Vec::new(), Vec::new());
        // Whether a setting was right above.
        let mut taken = false;
        let mut at = usize::from(has_title);
        while let Some(line) = self.all.get(at) {
            if self.listed[at] {
                if !starts_list(line) {
                    list.push(line.clone());
                }
            } else if line.starts_with(OWN_WORDS) || line == OLD_WORDS {
            } else if let Some(key) = key(line) {
                taken = true;
                let last = self.last_below(at);
                let value = split(line).map_or("", |(_, value)| value);
                let same = !value.is_empty() && shared.value(key) == value;
                let stays = key == Key::Merge
                    || times(key) > 1
                    || last > at
                    || (key == Key::Model(Role::Worker) && times(Key::Model(Role::Lead)) == 0)
                    || (both && key.role().is_some());
                if stays || !same {
                    own.extend_from_slice(&self.all[at..=last]);
                } else if key == Key::Model(Role::Lead) && times(Key::Model(Role::Worker)) > 0 {
                    own.push(no_lead());
                }
                at = last;
            } else {
                // Not two blank lines where a setting was.
                let doubled = taken && is_blank(line) && rules.last().is_some_and(|line: &String| is_blank(line));
                if !doubled {
                    rules.push(line.clone());
                }
                taken = false;
            }
            at += 1;
        }
        // No blank lines at the start or the end.
        let trimmed = |lines: Vec<String>| {
            let from = lines.iter().position(|line| !is_blank(line)).unwrap_or(lines.len());
            let to = lines.iter().rposition(|line| !is_blank(line)).map_or(from, |last| last + 1);
            lines[from..to].to_vec()
        };
        Sorted { own: joined(own), rules: trimmed(rules), list: trimmed(list) }
    }

    /// Whether each of its lines is in one of those files, but for the words below the title and the heading of the list.
    pub fn is_kept_in(&self, files: &[&Lines]) -> bool {
        // However many spaces are before a setting's value.
        let plain = |line: &str| match (key(line), split(line)) {
            (Some(key), Some((_, value))) => format!("{} {value}", start(key)),
            _ => line.to_owned(),
        };
        let there: HashSet<String> = files.iter().flat_map(|file| &file.all).map(|line| plain(line)).collect();
        let needless = |line: &str| is_blank(line) || line == OLD_WORDS || starts_list(line) || line.starts_with(OWN_WORDS);
        !self.all.is_empty() && self.all.iter().all(|line| needless(line) || there.contains(&plain(line)))
    }
}

/// Those rules, each on one line that starts with "- ", without headings.
pub fn as_items(lines: &[String]) -> Vec<String> {
    let starts_one = |text: &str| {
        let rest = text.trim_start_matches(|digit: char| digit.is_ascii_digit());
        let numbered = rest.len() < text.len() && [". ", ") "].iter().any(|end| rest.starts_with(end));
        numbered || ["- ", "* ", "+ "].iter().any(|dash| text.starts_with(dash))
    };
    let (mut items, mut item, mut gap) = (Vec::new(), String::new(), false);
    let mut flush = |item: &mut String| {
        if !item.is_empty() {
            items.push(format!("- {}", std::mem::take(item)));
        }
    };
    for line in lines {
        if is_blank(line) {
            gap = true;
            continue;
        }
        if is_heading(line) {
            flush(&mut item);
            continue;
        }
        let text = line.trim_start_matches([' ', '\t']);
        if text.len() == line.len() && (gap || starts_one(text)) {
            flush(&mut item);
        }
        gap = false;
        if item.is_empty() {
            item.push_str(["- ", "* ", "+ "].iter().find_map(|dash| text.strip_prefix(dash)).unwrap_or(text));
        } else {
            item.push(' ');
            item.push_str(text);
        }
    }
    flush(&mut item);
    items
}
