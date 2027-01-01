//! Which checks go with a change, the nearest first: for `tests/run.sh --touched`.
//!
//! What changed is what differs from two commits, both of which HEAD has: main, and the last push. What came in from main was checked
//! there, and what was pushed before had its turn. The checks come in this order:
//!
//! - those that read the repo's own files, as any change can break them
//! - those in a file that is named like a changed one or a folder that it's in, as uninstall.rs for dashboard/src/uninstall/. ALSO has
//!   the few that go by another name
//! - after a change of the tools, all the others that are about them. Else those of Heel that have enough in common with the change
//!
//! Each of these by how much a check's text has in common with the changed lines: the words of both, and a word that few checks have
//! counts for more. So one that was changed itself is far in front.
//!
//! This was measured in December 2026, with 38 mistakes made on purpose and with 89 commits that brought checks of their own. The first
//! check that belongs to one came at place 8 and 3, in the middle. By the words alone it was 34 and 6, and for 11 of them none came at
//! all, instead of 2.
//!
//!     tools/run.sh touched <since> <main>    which they would be

use super::list::Check;
use crate::run::{asked, git, Done, Stop};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Of the nearest one's score.
const AT_LEAST: f64 = 0.2;

/// What a file or a folder is about besides the checks of its own name.
pub(super) const ALSO: [(&str, &[&str]); 12] = [
    ("binary", &["install", "version"]),
    ("build", &["install"]),
    ("checks", &["run"]),
    ("fetch", &["install", "version"]),
    ("install", &["version"]), // an update runs it
    ("installed", &["install"]),
    ("program", &["version-program"]),
    ("settings-program", &["install"]),
    ("touched", &["before-push"]),
    ("tried", &["as-merged", "at-github"]),
    ("try", &["at-github"]),
    ("update", &["version"]),
];

/// The files of checks that are about what whoever works on Heel has, and not about Heel. Both have words of their own, so each side is
/// scored by itself.
pub(super) const OF_THE_TOOLS: [&str; 7] =
    ["as-merged", "at-github", "before-push", "release", "run", "version-program", "workflows"];

pub struct Change {
    /// Heel's program, a script that its tests run, or what goes for all Rust.
    pub is_in_the_program: bool,
    /// tools/, or the checks there.
    pub is_in_the_tools: bool,
    /// What its files are called, and the folders that they are in, and whether that is one of the tools.
    names: BTreeSet<(String, bool)>,
    /// What its files in tests/checks/ are called: also check.rs and the like, that the others there are written with.
    in_checks: BTreeSet<String>,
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
        for file in files.iter().filter(|file| is_about_something(file)) {
            let changed = asked(&mut git(&["diff", "-U0", since, "HEAD", "--", file])).ok_or_else(Stop::said)?;
            let is_changed = |line: &&str| line.starts_with(['+', '-']) && !line.starts_with("+++ ") && !line.starts_with("--- ");
            changed.lines().filter(is_changed).for_each(|line| lines += &format!("{}\n", &line[1..]));
        }
        Ok(Self::of(&files, &lines))
    }

    /// Of these files, with these lines that are there no more or that are new.
    pub(super) fn of(files: &[String], lines: &str) -> Self {
        let is_any = |is_one: fn(&str) -> bool| files.iter().any(|file| is_one(file));
        let about: Vec<&str> = files.iter().map(String::as_str).filter(|file| is_about_something(file)).collect();
        Change {
            is_in_the_program: is_any(is_of_the_program) || Path::new("dashboard/tests").is_dir() && is_any(is_run_by_its_tests),
            is_in_the_tools: is_any(|file| {
                file.starts_with("tools/") || file.starts_with("tests/checks/") || file == "rustfmt.toml"
            }),
            names: about.iter().flat_map(|file| names_of(file).into_iter().map(|name| (name, is_a_tool(file)))).collect(),
            in_checks: about.iter().filter_map(|file| names_of(file.strip_prefix("tests/checks/")?).pop()).collect(),
            words: words(&format!("{}\n{lines}", about.join("\n"))),
        }
    }

    fn is_of(&self, tools: bool) -> bool {
        self.names.iter().any(|(_, is_a_tool)| *is_a_tool == tools)
    }

    /// Whether it's in something that those checks are named after: dashboard/tests/program/ is nothing of the tools' program.rs.
    fn names(&self, suite: &str) -> bool {
        let is_it = |name: &str| name == suite || ALSO.iter().any(|(other, suites)| *other == name && suites.contains(&suite));
        self.names.iter().any(|(name, is_a_tool)| is_it(name) && *is_a_tool == OF_THE_TOOLS.contains(&suite))
    }
}

/// What is written for people breaks only what reads all files.
fn is_about_something(file: &str) -> bool {
    !file.ends_with(".md")
}

/// The names of the folders on the way to a file, and its own, as the checks have them: with a dash between the words. The folders of
/// the tests are about nothing.
fn names_of(file: &str) -> Vec<String> {
    let file = file.strip_prefix("tests/").map_or(file, |file| file.rsplit('/').next().unwrap_or(file));
    let name = |part: &str| {
        let part = part.split('.').next().unwrap_or_default().replace('_', "-");
        part.strip_prefix("test-").map(str::to_owned).unwrap_or(part)
    };
    file.split('/').map(name).filter(|name| !name.is_empty()).collect()
}

/// Whether it's for whoever works on Heel: also the checks of that.
fn is_a_tool(file: &str) -> bool {
    let is_about_one = || names_of(file).iter().any(|name| name == "try" || OF_THE_TOOLS.contains(&name.as_str()));
    ["tools/", "release/", ".github/"].iter().any(|folder| file.starts_with(folder))
        || file.starts_with("tests/") && is_about_one()
}

fn is_of_the_program(file: &str) -> bool {
    file == "rustfmt.toml"
        || ["dashboard/src/", "dashboard/tests/", "dashboard/Cargo."].iter().any(|start| file.starts_with(start))
        || file.starts_with("agents/") && file.ends_with(".rs")
}

/// The tests in Rust run the scripts too: those in dashboard/tests/real/ and program/, which also read what Claude Code and herdr go by.
/// What bin/installed.sh and lock.sh say is in Rust too, and its tests hold both to the same. And dashboard/tests/sources/ reads them all.
fn is_run_by_its_tests(file: &str) -> bool {
    let is_one_of = |folder: &str| file.strip_prefix(folder).is_some_and(|name| !name.contains('/'));
    ["bin/heel", "herdr-plugin.toml", "install.sh", "tests/stand-in.sh"].contains(&file)
        || file.starts_with("tests/fakes/")
        || file.starts_with("skills/") && (file.ends_with(".sh") || file.ends_with(".md"))
        || file.ends_with(".sh") && ["dashboard/", "agents/", "bin/"].into_iter().any(is_one_of)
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
    let of_the_tools = |check: &Check| OF_THE_TOOLS.contains(&check.suite.as_str());
    let [heels, tools] = [false, true].map(|tools| {
        let those = checks.iter().zip(&texts).filter(|(check, _)| of_the_tools(check) == tools);
        scores(&those.map(|(_, text)| words(text)).collect::<Vec<_>>(), &change.words)
    });
    let (mut heels, mut tools) = (heels.into_iter(), tools.into_iter());
    let all_need_it = change.in_checks.iter().any(|name| !checks.iter().any(|check| check.suite == *name));

    let mut near = Vec::new();
    for (check, text) in checks.into_iter().zip(&texts) {
        let of_the_tools = of_the_tools(&check);
        let score = if of_the_tools { tools.next() } else { heels.next() }.unwrap_or_default();
        let reads = if check.is_rust() { rust_reads_the_repo(text) } else { shell_reads_the_repo(text) };
        let place = if reads {
            0
        } else if change.names(&check.suite) {
            1
        } else if of_the_tools && change.is_of(true) || check.is_rust() && all_need_it {
            2
        } else if !of_the_tools && change.is_of(false) && score > AT_LEAST {
            3
        } else {
            continue;
        };
        near.push((place, score, check));
    }
    near.sort_by(|(place, score, check), (other, than, that)| {
        place.cmp(other).then(than.total_cmp(score)).then_with(|| check.id().cmp(&that.id()))
    });
    near.into_iter().map(|(_, _, check)| check).collect()
}

/// How much each of these has in common with the change, as a part of what the nearest one has.
fn scores(checks: &[BTreeSet<String>], change: &BTreeSet<String>) -> Vec<f64> {
    let mut often = BTreeMap::<&str, usize>::new();
    checks.iter().flatten().for_each(|word| *often.entry(word).or_default() += 1);
    let score = |check: &BTreeSet<String>| {
        let weight = |word: &String| (checks.len() as f64 / often[word.as_str()] as f64).ln();
        check.intersection(change).map(weight).sum::<f64>() / (check.len().max(1) as f64).sqrt()
    };
    let scores: Vec<f64> = checks.iter().map(score).collect();
    let most = scores.iter().copied().fold(0.0, f64::max);
    scores.iter().map(|score| if most > 0.0 { score / most } else { 0.0 }).collect()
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
