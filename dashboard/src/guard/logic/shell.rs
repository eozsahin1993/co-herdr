//! Reads a command as a shell does, and has judge.rs look at each one in it.

use super::bytes::{assignment, is_blank, is_in_name, name, split, unescaped};
use super::paths::{full, Places};
use super::{says_yourself, Commit, Env, Found, Text, UNKNOWN};
use std::collections::VecDeque;
use std::mem::take;

const RESERVED: [&[u8]; 14] =
    [b"if", b"then", b"elif", b"else", b"do", b"while", b"until", b"!", b"{", b"}", b"fi", b"done", b"time", b"coproc"];
/// So many texts are read for one call: what eval, `bash -c` and backticks run is one of its own.
const MOST_TEXTS: usize = 50;
/// So deep can one command be in another, as in $(a $(b)). What is deeper isn't read.
pub const DEEPEST: usize = 200;
/// So many bytes are filled in for variables, and for the {} of find. After that they count as unknown: `x=$x$x` a few times over is more than any computer has.
const MOST_FILLED_IN: usize = 1_000_000;

fn fits(value: &[u8], filled_in: usize) -> bool {
    value.len() <= MOST_FILLED_IN - filled_in
}

pub struct Reader<'a> {
    env: &'a Env,
    pub places: &'a Places,
    found: Option<Text>,
    merges: Vec<Commit>,
    /// The texts still to read, each with the folder it runs in.
    texts: VecDeque<(Text, Text)>,
    queued: usize,
    /// The one that is read, and how far.
    text: Text,
    at: usize,
    /// Where it runs, which cd changes.
    pub folder: Text,
    variables: Env,
    filled_in: usize,
    /// The here-documents of this text, and how many of them have been read.
    pub documents: Vec<Document>,
    documents_read: usize,
    /// Whether a $ is only that, as in the word that ends a here-document.
    is_literal: bool,
    /// Within a=(...), where the words are no command.
    is_quiet: bool,
    /// What the last command prints, as far as that can be told.
    pub output: Text,
    /// Whether no command of this $(...) was read yet.
    is_first: bool,
    /// Whether this one is that, and what it prints surely goes there.
    is_beginning: bool,
    /// Whether that one has printed something. Then nothing after it is the beginning of the message.
    pub has_begun: bool,
    pub depth: usize,
}

#[derive(Default)]
pub struct Document {
    end: Text,
    /// Whether the tabs before each line don't count, as with <<-.
    is_indented: bool,
    pub read_by: ReadBy,
}

/// Only what a shell or a script reads counts.
#[derive(Clone, Default)]
pub enum ReadBy {
    #[default]
    Other,
    Shell,
    /// cat, as in "$(cat <<E ...)", where it's the text of a message, and whether it's the beginning.
    Printed(bool),
    /// Python and the like, with these arguments, in quotes.
    Script(Text),
}

/// A command, as far as it's read.
#[derive(Default)]
struct Line {
    words: Vec<Text>,
    /// The here-document and the <<< that it reads.
    document: Option<usize>,
    input: Text,
    /// With a > or a |.
    is_elsewhere: bool,
    /// Within [[ ]].
    is_test: bool,
    /// How many `case` there are without their esac: their ) end no subshell.
    cases: i32,
}

impl Line {
    /// Whether a command begins here: nothing is before it, or only a word such as if or while.
    fn begins(&self) -> bool {
        self.words.last().is_none_or(|word| is_reserved(word))
    }
}

fn is_reserved(word: &[u8]) -> bool {
    RESERVED.contains(&word)
}

impl<'a> Reader<'a> {
    pub fn new(env: &'a Env, places: &'a Places, folder: Text) -> Self {
        Reader {
            env,
            places,
            found: None,
            merges: Vec::new(),
            texts: VecDeque::new(),
            queued: 0,
            text: Text::new(),
            at: 0,
            folder,
            variables: Env::new(),
            filled_in: 0,
            documents: Vec::new(),
            documents_read: 0,
            is_literal: false,
            is_quiet: false,
            output: Text::new(),
            is_first: false,
            is_beginning: false,
            has_begun: false,
            depth: 0,
        }
    }

    pub fn read(&mut self, text: &[u8]) {
        self.queue(text.to_vec());
        while let Some((text, folder)) = self.texts.pop_front() {
            (self.text, self.at, self.folder) = (text, 0, folder);
            self.documents.clear();
            self.documents_read = 0;
            while self.goes_on() {
                self.list(false);
            }
        }
    }

    pub fn found(self) -> Found {
        let Some(mut found) = self.found else {
            return if self.merges.is_empty() { Found::Nothing } else { Found::Merges(self.merges) };
        };
        // On one line, and not longer than anyone reads.
        found.dedup_by(|next, before| (1..32).contains(next) && (1..32).contains(before));
        found.iter_mut().filter(|c| (1..32).contains(*c)).for_each(|c| *c = b' ');
        found.truncate(120);
        Found::Change(String::from_utf8_lossy(&found).into_owned())
    }

    /// The first one counts.
    pub fn refuse(&mut self, what: impl Into<Text>) {
        self.found.get_or_insert_with(|| what.into());
    }

    pub fn merges(&mut self, commit: Commit) {
        self.merges.push(commit);
    }

    /// That would be written, in that way.
    pub fn change(&mut self, path: &[u8], how: &[u8]) {
        let full = full(path, &self.folder);
        if !path.is_empty() && full.is_some_and(|full| !self.places.has(&full)) {
            self.refuse([how, b" ", path].concat());
        }
    }

    /// The same, and a path that can't be known counts too.
    pub fn change_surely(&mut self, path: &[u8], how: &[u8]) {
        if !path.is_empty() && full(path, &self.folder).is_none() {
            self.refuse(how);
        }
        self.change(path, how);
    }

    /// Reads that later, as a command that runs in the folder of now.
    pub fn queue(&mut self, text: Text) {
        if !text.is_empty() && self.queued < MOST_TEXTS {
            self.queued += 1;
            self.texts.push_back((text, self.folder.clone()));
        }
    }

    /// Only a text that begins with /heel yourself counts.
    pub fn prints(&mut self, text: &[u8]) {
        if !self.has_begun && says_yourself(text) {
            self.output = b"/heel yourself".to_vec();
        }
        self.has_begun |= self.is_beginning && !text.iter().all(|&c| is_blank(c) || c == UNKNOWN);
    }

    /// The same for a file.
    pub fn prints_a_file(&mut self) {
        self.has_begun |= self.is_beginning;
    }

    /// The same for a here-document, whose text comes later.
    pub fn prints_later(&mut self, document: Option<usize>) {
        if !self.has_begun {
            self.reads(document, ReadBy::Printed(self.is_beginning));
        }
    }

    pub fn set(&mut self, name: &[u8], value: Text) {
        self.variables.insert(name.to_vec(), value);
    }

    fn value(&mut self, name: &[u8]) -> Text {
        let known = if name == b"PWD" { Some(&self.folder) } else { self.variables.get(name).or_else(|| self.env.get(name)) };
        let Some(value) = known.filter(|value| fits(value, self.filled_in)) else { return vec![UNKNOWN] };
        self.filled_in += value.len();
        value.clone()
    }

    /// The same for a text that find puts in a command.
    pub fn fill_in(&mut self, value: &[u8]) -> Text {
        if !fits(value, self.filled_in) {
            return vec![UNKNOWN];
        }
        self.filled_in += value.len();
        value.to_vec()
    }

    fn goes_on(&self) -> bool {
        self.at < self.text.len() && self.found.is_none()
    }

    fn next(&self, after: usize) -> Option<u8> {
        self.text.get(self.at + after).copied()
    }

    /// Goes to the next one of these, or to the end.
    fn skip_to(&mut self, is_one: impl Fn(u8) -> bool) {
        let rest = self.text.get(self.at..).unwrap_or_default();
        self.at += rest.iter().position(|&c| is_one(c)).unwrap_or(rest.len());
    }

    /// Reads commands to the end, or to the ) that it's within.
    fn list(&mut self, is_within: bool) {
        if self.depth == DEEPEST {
            self.at = self.text.len();
            return;
        }
        self.depth += 1;
        let mut line = Line::default();
        while self.goes_on() {
            match (self.text[self.at], self.next(1)) {
                (b' ' | b'\t' | b'\r', _) => self.at += 1,
                (b'\\', Some(b'\n')) => self.at += 2,
                (b'<' | b'>' | b'&' | b'|' | b'(' | b')' | b'\n', _) if line.is_test => self.at += 1, // [[ a > b ]]
                (b'\n', _) => {
                    self.finish(&mut line);
                    self.at += 1;
                    self.read_documents();
                }
                (b'#', _) => self.skip_to(|c| c == b'\n'),
                (b'&', Some(b'>')) => {
                    self.at += if self.next(2) == Some(b'>') { 3 } else { 2 };
                    line.is_elsewhere = true;
                    let file = self.next_word();
                    self.change(&file, b">");
                }
                (b';' | b'|' | b'&', next) => {
                    line.is_elsewhere |= self.text[self.at] == b'|' && next != Some(b'|');
                    self.finish(&mut line);
                    self.at += 1;
                }
                (b'(', Some(b'(')) if line.begins() || line.words[0] == b"for" => self.arithmetic(),
                (b'(', _) if line.begins() => {
                    self.at += 1;
                    self.subshell();
                    self.is_first = false;
                }
                // f() { ...; }
                (b'(', _) => {
                    self.at += 1;
                    self.skip_to(|c| c != b' ');
                    self.at += usize::from(self.next(0) == Some(b')'));
                    line.words.clear();
                }
                (b')', _) => {
                    self.finish(&mut line);
                    self.at += 1;
                    if is_within && line.cases <= 0 {
                        break;
                    }
                }
                (b'<', after) if after != Some(b'(') => self.input(&mut line),
                (b'>', after) if after != Some(b'(') => {
                    line.is_elsewhere = true;
                    self.output_to();
                }
                _ => {
                    let word = self.word();
                    if word.iter().all(u8::is_ascii_digit) && !word.is_empty() && matches!(self.next(0), Some(b'<' | b'>')) {
                        continue; // 2>
                    }
                    line.is_test = word != b"]]" && (line.is_test || line.begins() && word == b"[[");
                    line.words.push(word);
                }
            }
        }
        self.finish(&mut line);
        self.depth -= 1;
    }

    fn subshell(&mut self) {
        let (folder, has_begun) = (self.folder.clone(), take(&mut self.has_begun));
        let is_first = std::mem::replace(&mut self.is_first, true);
        self.list(true);
        (self.folder, self.has_begun, self.is_first) = (folder, has_begun, is_first);
    }

    /// Past ((...)).
    fn arithmetic(&mut self) {
        let mut open = 0;
        while let Some(c) = self.next(0) {
            self.at += 1;
            match c {
                b'(' => open += 1,
                b')' if open == 1 => return,
                b')' => open -= 1,
                _ => {}
            }
        }
    }

    /// `> file`, `>> file`, `>| file`, `>& file` and `>&2`.
    fn output_to(&mut self) {
        self.at += 1;
        self.at += usize::from(matches!(self.next(0), Some(b'>' | b'|')));
        let is_and = self.next(0) == Some(b'&');
        let is_number = is_and && self.next(1).is_some_and(|c| c == b'-' || c.is_ascii_digit());
        self.at += usize::from(is_and);
        if is_number {
            self.word();
        } else {
            let file = self.next_word();
            self.change(&file, b">");
        }
    }

    /// `< file`, `<<< text` and `<< end`. The text of a here-document comes after the end of the line.
    fn input(&mut self, line: &mut Line) {
        self.at += 1;
        match (self.next(0), self.next(1)) {
            (Some(b'<'), Some(b'<')) => {
                self.at += 2;
                line.input = self.next_word();
            }
            (Some(b'<'), after) => {
                let is_indented = after == Some(b'-');
                self.at += 1 + usize::from(is_indented);
                line.document = Some(self.documents.len());
                self.documents.push(Document { is_indented, ..Document::default() });
                self.is_literal = true;
                let end = self.next_word();
                self.is_literal = false;
                if let Some(document) = line.document.and_then(|at| self.documents.get_mut(at)) {
                    document.end = end;
                }
            }
            (after, _) => {
                self.at += usize::from(matches!(after, Some(b'&' | b'>')));
                self.next_word();
            }
        }
    }

    /// The here-documents that begin on the line before.
    fn read_documents(&mut self) {
        while self.documents_read < self.documents.len() {
            let Document { end, is_indented, read_by } = take(&mut self.documents[self.documents_read]);
            self.documents_read += 1;
            let mut body = Text::new();
            while self.at < self.text.len() {
                let from = self.at;
                self.skip_to(|c| c == b'\n');
                let line = &self.text[from..self.at];
                self.at += 1;
                if (if is_indented { split(line, |c| c == b'\t').1 } else { line }) == end {
                    break;
                }
                body.extend(line);
                body.push(b'\n');
            }
            match read_by {
                ReadBy::Printed(is_beginning) => {
                    self.is_beginning = is_beginning;
                    self.prints(&body);
                }
                ReadBy::Other => {}
                ReadBy::Shell => self.queue(body),
                ReadBy::Script(args) => self.script(&body, &args),
            }
        }
    }

    fn next_word(&mut self) -> Text {
        self.skip_to(|c| c != b' ' && c != b'\t');
        self.word()
    }

    /// The next one, with its quotes taken off and the variables it knows filled in.
    fn word(&mut self) -> Text {
        let mut word = Text::new();
        let from = self.at;
        while let Some(c) = self.next(0) {
            match (c, self.next(1)) {
                (b' ' | b'\t' | b'\r' | b'\n' | b';' | b'&' | b'|' | b')', _) => break,
                (b'<' | b'>', Some(b'(')) if word.is_empty() => {
                    self.at += 2;
                    self.subshell();
                    word = vec![UNKNOWN];
                }
                (b'<' | b'>', _) => break,
                // a=(...)
                (b'(', _) if word.last() == Some(&b'=') => {
                    self.at += 1;
                    let was = std::mem::replace(&mut self.is_quiet, true);
                    self.subshell();
                    self.is_quiet = was;
                    word.push(UNKNOWN);
                }
                (b'(', _) => break,
                (b'\\', next) => {
                    word.extend(next.filter(|&c| c != b'\n'));
                    self.at += 2;
                }
                (b'\'', _) => {
                    self.at += 1;
                    let from = self.at;
                    self.skip_to(|c| c == b'\'');
                    word.extend(&self.text[from.min(self.at)..self.at]);
                    self.at += 1;
                }
                (b'"', _) => self.in_quotes(&mut word),
                (b'$', Some(b'\'')) => {
                    self.at += 2;
                    let from = self.at;
                    while let Some(c) = self.next(0).filter(|&c| c != b'\'') {
                        self.at += 1 + usize::from(c == b'\\');
                    }
                    word.extend(unescaped(&self.text[from.min(self.text.len())..self.at.min(self.text.len())]));
                    self.at += 1;
                }
                (b'$', Some(b'"')) => self.at += 1,
                (b'$', _) if !self.is_literal => word.extend(self.dollar()),
                (b'`', _) if !self.is_literal => word.extend(self.backticks()),
                (b'~', after)
                    if (self.at == from || assignment(&word).is_some_and(|(_, value)| value.is_empty()))
                        && after.is_none_or(|c| b"/ \t\n;&|)".contains(&c)) =>
                {
                    word.extend(&self.places.home);
                    self.at += 1;
                }
                _ => {
                    word.push(c);
                    self.at += 1;
                }
            }
        }
        self.at += usize::from(self.at == from); // never stand still
        word
    }

    /// "..."
    fn in_quotes(&mut self, word: &mut Text) {
        self.at += 1;
        while let Some(c) = self.next(0).filter(|&c| c != b'"') {
            match c {
                b'\\' => {
                    let next = self.next(1);
                    if !next.is_some_and(|c| b"\"\\$`\n".contains(&c)) {
                        word.push(c);
                    }
                    word.extend(next.filter(|&c| c != b'\n'));
                    self.at += 2;
                }
                b'$' if !self.is_literal => word.extend(self.dollar()),
                b'`' if !self.is_literal => word.extend(self.backticks()),
                _ => {
                    word.push(c);
                    self.at += 1;
                }
            }
        }
        self.at += 1;
    }

    /// $name, ${name}, ${name:-other}, $(...) and $((...)).
    fn dollar(&mut self) -> Text {
        self.at += 1;
        match (self.next(0), self.next(1)) {
            (Some(b'('), Some(b'(')) => {
                self.arithmetic();
                b"0".to_vec()
            }
            (Some(b'('), _) => {
                self.at += 1;
                let before = std::mem::replace(&mut self.output, vec![UNKNOWN]);
                self.subshell();
                // What the $(...) around this one begins with stays.
                std::mem::replace(&mut self.output, if says_yourself(&before) { before } else { vec![UNKNOWN] })
            }
            (Some(b'{'), _) => {
                let inside = self.in_braces();
                let Some((name, rest)) = name(&inside) else { return vec![UNKNOWN] };
                let value = self.value(name);
                let other =
                    rest.strip_prefix(b":-").or(rest.strip_prefix(b"-")).filter(|_| value == [UNKNOWN] || value.is_empty());
                let Some(other) = other else { return value };
                if other.iter().any(|&c| c == b'$' || c == b'`') {
                    return vec![UNKNOWN];
                }
                other.iter().copied().filter(|&c| c != b'"' && c != b'\'').collect()
            }
            (Some(c), _) if is_in_name(c) && !c.is_ascii_digit() => {
                let from = self.at;
                self.skip_to(|c| !is_in_name(c));
                let name = self.text[from..self.at].to_vec();
                self.value(&name)
            }
            (Some(c), _) if c.is_ascii_digit() || b"@*#?$!-".contains(&c) => {
                self.at += 1;
                vec![UNKNOWN]
            }
            _ => b"$".to_vec(),
        }
    }

    /// What is in {...}, and past it.
    fn in_braces(&mut self) -> Text {
        let (mut open, mut inside) = (0, Text::new());
        while let Some(c) = self.next(0) {
            self.at += 1;
            match c {
                b'{' => open += 1,
                b'}' => open -= 1,
                _ => {}
            }
            if open == 0 {
                break;
            }
            inside.push(c);
        }
        inside.drain(..1.min(inside.len())); // the first {
        inside
    }

    fn backticks(&mut self) -> Text {
        let mut inside = Text::new();
        self.at += 1;
        while let Some(c) = self.next(0).filter(|&c| c != b'`') {
            self.at += usize::from(c == b'\\');
            inside.extend(self.next(0));
            self.at += 1;
        }
        self.at += 1;
        if !self.is_quiet {
            self.queue(inside);
        }
        vec![UNKNOWN]
    }

    /// The command read so far is complete.
    fn finish(&mut self, line: &mut Line) {
        let words = take(&mut line.words);
        let (document, input) = (line.document.take(), take(&mut line.input));
        line.is_test = false;
        let is_elsewhere = take(&mut line.is_elsewhere);
        let mut begins = words.len();
        for (at, word) in words.iter().enumerate() {
            match &word[..] {
                word if is_reserved(word) => {}
                b"case" => {
                    line.cases += 1;
                    break;
                }
                b"esac" => {
                    line.cases -= 1;
                    break;
                }
                b"for" | b"select" => {
                    if let Some(name) = words.get(at + 1) {
                        self.set(name, words.get(at + 3).cloned().unwrap_or_else(|| vec![UNKNOWN]));
                    }
                    break;
                }
                word => {
                    let Some((name, value)) = assignment(word) else {
                        begins = at;
                        break;
                    };
                    // One before a command is only for that.
                    if words.get(at + 1).is_none_or(|next| assignment(next).is_some()) {
                        self.set(name, value.to_vec());
                    }
                }
            }
        }
        if !words.is_empty() {
            // Not in { }, an if and the like, where it's not sure that it runs, and that it prints there.
            self.is_beginning = take(&mut self.is_first) && begins == 0 && !is_elsewhere;
        }
        if begins < words.len() && !self.is_quiet && self.found.is_none() {
            self.judge(words[begins..].to_vec(), document, &input);
        }
    }
}
