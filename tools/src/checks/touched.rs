//! Which checks go with a change, the nearest first: for `tests/run.sh --touched`.
//!
//! What changed is what differs from two commits, both of which HEAD has: main, and the last push. What came in from main was checked
//! there, and what was pushed before had its turn. The checks come in this order:
//!
//! - those that read the repo's own files, as any change can break them
//! - the others, by how much a check's text has in common with the changed lines: the words of both, and a word that few checks have
//!   counts for more. One that was changed itself is far in front, and one with little in common isn't picked
//!
//! So there is no list to keep. On the failures that CI had seen until this was written, that was better than going by which script
//! calls which.
//!
//!     tools/run.sh touched <since> <main>    which they would be

use super::list::Check;
use crate::run::{asked, git, Done, Stop};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Of the nearest one's score. The furthest of those failures had a quarter of it.
const AT_LEAST: f64 = 0.2;

pub struct Change {
    /// Heel's program, a script that its tests run, or what goes for all Rust.
    pub is_in_the_program: bool,
    /// tools/, or the checks there.
    pub is_in_the_tools: bool,
    /// Of the changed lines, and of the files that they are in.
    words: BTreeSet<String>,
}

impl Change {
    pub fn since(since: &str, main: &str) -> Done<Self> {
        // Of a renamed file both names, as something may still go by the old one.
        let files = |since: &str| {
            let files = asked(&mut git(&["diff", "--name-only", "--no-renames", since, "HEAD"])).ok_or_else(Stop::said)?;
            Ok::<BTreeSet<String>, Stop>(files.lines().map(str::to_owned).collect())
        };
        let files: Vec<String> = files(since)?.intersection(&files(main)?).cloned().collect();
        let mut lines = String::new();
        for file in files.iter().filter(|file| !file.ends_with(".md")) {
            lines += &format!("{file}\n");
            let changed = asked(&mut git(&["diff", "-U0", since, "HEAD", "--", file])).ok_or_else(Stop::said)?;
            let is_changed = |line: &&str| line.starts_with(['+', '-']) && !line.starts_with("+++ ") && !line.starts_with("--- ");
            changed.lines().filter(is_changed).for_each(|line| lines += &format!("{}\n", &line[1..]));
        }
        let is_any = |is_one: fn(&str) -> bool| files.iter().any(|file| is_one(file));
        Ok(Change {
            is_in_the_program: is_any(is_of_the_program) || Path::new("dashboard/tests").is_dir() && is_any(is_run_by_its_tests),
            is_in_the_tools: is_any(|file| {
                file.starts_with("tools/") || file.starts_with("tests/checks/") || file == "rustfmt.toml"
            }),
            words: words(&lines),
        })
    }
}

fn is_of_the_program(file: &str) -> bool {
    file == "rustfmt.toml"
        || ["dashboard/src/", "dashboard/tests/", "dashboard/Cargo."].iter().any(|start| file.starts_with(start))
        || file.starts_with("agents/") && file.ends_with(".rs")
}

/// The tests in Rust run the scripts too: those in dashboard/tests/real/ and program/. What bin/installed.sh and lock.sh say is in Rust
/// too, and its tests hold both to the same. And dashboard/tests/sources/ reads them all.
fn is_run_by_its_tests(file: &str) -> bool {
    let is_one_of = |folder: &str| file.strip_prefix(folder).is_some_and(|name| !name.contains('/'));
    ["bin/heel", "install.sh", "tests/stand-in.sh"].contains(&file)
        || file.starts_with("tests/fakes/")
        || file.ends_with(".sh") && (file.starts_with("skills/") || ["dashboard/", "agents/", "bin/"].into_iter().any(is_one_of))
}

/// Those that go with that change.
pub fn nearest(checks: Vec<Check>, change: &Change) -> Vec<Check> {
    let mut files = BTreeMap::<PathBuf, Source>::new();
    let texts: Vec<String> = checks
        .iter()
        .map(|check| {
            let source = files.entry(check.file()).or_insert_with_key(|file| {
                let text = fs::read(file).map(|text| String::from_utf8_lossy(&text).into_owned()).unwrap_or_default();
                Source::new(&text, check.is_rust())
            });
            source.text_of(&check.name)
        })
        .collect();
    let has: Vec<BTreeSet<String>> = texts.iter().map(|text| words(text)).collect();
    let mut often = BTreeMap::<&str, usize>::new();
    has.iter().flatten().for_each(|word| *often.entry(word).or_default() += 1);
    let score = |some: &BTreeSet<String>| {
        let weight = |word: &String| (has.len() as f64 / often[word.as_str()] as f64).ln();
        some.intersection(&change.words).map(weight).sum::<f64>() / (some.len().max(1) as f64).sqrt()
    };
    let scores: Vec<f64> = has.iter().map(score).collect();
    let least = AT_LEAST * scores.iter().copied().fold(0.0, f64::max);

    let mut first = Vec::new();
    let mut near = Vec::new();
    for ((check, text), score) in checks.into_iter().zip(&texts).zip(scores) {
        let reads = if check.is_rust() { rust_reads_the_repo(text) } else { shell_reads_the_repo(text) };
        if reads {
            first.push(check);
        } else if score > least {
            near.push((score, check));
        }
    }
    near.sort_by(|(one, check), (other, that)| other.total_cmp(one).then_with(|| check.id().cmp(&that.id())));
    first.extend(near.into_iter().map(|(_, check)| check));
    first
}

/// check.rs has these for what a check says of a file of this repo itself.
fn rust_reads_the_repo(text: &str) -> bool {
    ["files(", "of_the_repo("].iter().any(|call| text.contains(call))
}

/// Not one that reads a single script, which is about that, or copies the checkout to run it.
fn shell_reads_the_repo(text: &str) -> bool {
    const READ: [&str; 10] = ["grep", "sed", "awk", "cat", "head", "jq", "cksum", "cmp", "diff", "for"];
    let reads = |line: &str| {
        let lists = line.split_once("ls-files").is_some_and(|(_, after)| !is_a_word_in("tar", after));
        lists
            || line.match_indices("$root").any(|(at, root)| {
                let after = &line[at + root.len()..];
                let Some(path) = after.strip_prefix('"').unwrap_or(after).strip_prefix('/') else { return false };
                let path = path.split(|one: char| !(is_of_a_word(one) || "./*-".contains(one))).next().unwrap_or_default();
                let of_the_command = line[..at].rsplit([';', '|', '&']).next().unwrap_or_default();
                let is_read = READ.iter().any(|command| is_a_word_in(command, of_the_command));
                let is_a_script = path.ends_with(".sh") && !path.contains('*');
                after.starts_with('/') && path.contains(".md") || is_read && !path.starts_with("tests/") && !is_a_script
            })
    };
    text.lines().any(reads)
}

fn is_of_a_word(one: char) -> bool {
    one.is_alphanumeric() || one == '_'
}

fn is_a_word_in(word: &str, text: &str) -> bool {
    text.split(|one| !is_of_a_word(one)).any(|one| one == word)
}

/// The names and the options in a text, without its comments.
fn words(text: &str) -> BTreeSet<String> {
    let is_code = |line: &&str| {
        !line.trim_start().starts_with("//") && (!line.trim_start().starts_with('#') || line.trim_start().starts_with("#["))
    };
    let mut found = BTreeSet::new();
    for mut part in text.lines().filter(is_code).flat_map(|line| line.split(|one| !is_of_a_word(one) && one != '-')) {
        while let Some(first) = part.chars().next() {
            let is_option = part.strip_prefix("--").is_some_and(|name| name.starts_with(is_of_a_word));
            if is_option || first.is_alphabetic() || first == '_' {
                let word = if is_option { part } else { part.trim_end_matches('-') };
                if word.chars().count() > 2 {
                    found.insert(word.to_owned());
                }
                break;
            }
            part = &part[first.len_utf8()..];
        }
    }
    found
}

/// What is in a file of checks: each function by its name, and what stands outside of them by the names that it gives.
struct Source {
    functions: BTreeMap<String, String>,
    values: BTreeMap<String, String>,
    whole: String,
}

impl Source {
    fn new(text: &str, is_rust: bool) -> Self {
        let mut source = Source { functions: BTreeMap::new(), values: BTreeMap::new(), whole: text.to_owned() };
        let names: [Names; 2] = if is_rust { [rust_function, rust_value] } else { [shell_function, shell_value] };
        let [function, value] = names;
        let mut inside: Option<String> = None;
        for line in text.lines() {
            // Also if the one before it ended in the middle of a line.
            if let Some(name) = function(line) {
                source.functions.insert(name.to_owned(), format!("{line}\n"));
                inside = (!ends_a_function(line)).then(|| name.to_owned());
            } else if let Some(name) = &inside {
                source.functions.entry(name.clone()).or_default().push_str(&format!("{line}\n"));
                if line.starts_with('}') || !is_rust && line.starts_with(')') {
                    inside = None;
                }
            } else if let Some(name) = value(line) {
                source.values.insert(name.to_owned(), format!("{line}\n"));
            }
        }
        source
    }

    /// A check's text, with that of the functions and the values of its file that it uses. If it can't be told, the whole file.
    fn text_of(&self, name: &str) -> String {
        let (mut text, mut seen, mut next) = (String::new(), BTreeSet::new(), vec![name]);
        while let Some(name) = next.pop() {
            if !seen.insert(name) {
                continue;
            }
            if let Some(function) = self.functions.get(name) {
                text += function;
                next.extend(function.split(|one| !is_of_a_word(one)));
            } else if let Some(value) = self.values.get(name) {
                text += value;
            }
        }
        if self.functions.contains_key(name) {
            text
        } else {
            self.whole.clone()
        }
    }
}

/// What a line gives that name to, if it does.
type Names = fn(&str) -> Option<&str>;

/// `name() {`, or with a `(`.
fn shell_function(line: &str) -> Option<&str> {
    let (name, rest) = line.split_once("()")?;
    (is_a_name(name) && rest.trim_start_matches(' ').starts_with(['{', '('])).then_some(name)
}

fn shell_value(line: &str) -> Option<&str> {
    line.split_once('=').map(|(name, _)| name).filter(|name| is_a_name(name))
}

fn rust_function(line: &str) -> Option<&str> {
    let line = line.strip_prefix("pub ").unwrap_or(line).strip_prefix("fn ")?;
    line.split(['(', '<']).next().filter(|name| is_a_name(name))
}

fn rust_value(line: &str) -> Option<&str> {
    let line = line.strip_prefix("const ").or_else(|| line.strip_prefix("static "))?;
    line.split(':').next().filter(|name| is_a_name(name))
}

fn is_a_name(name: &str) -> bool {
    name.chars().all(is_of_a_word) && name.starts_with(|one: char| one.is_alphabetic() || one == '_')
}

/// On the line that it begins in, perhaps with a comment behind it.
fn ends_a_function(line: &str) -> bool {
    let code = line.rsplit_once('#').filter(|(code, _)| code.trim_end().ends_with(['}', ')'])).map_or(line, |(code, _)| code);
    code.trim_end().ends_with(['}', ')'])
}
