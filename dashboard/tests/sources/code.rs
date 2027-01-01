//! What a Rust file names: as much of the language as it takes to tell that.

use std::mem::take;

/// Its lines without the module of its tests: `#[cfg(test)]`, then `mod <name> {` to its end. What else is only for the tests stays, as a
/// line of the program can come behind it.
pub fn without_tests(text: &str) -> String {
    let (mut program, mut held, mut inside) = (String::new(), String::new(), false);
    for line in text.lines() {
        let is_module = line.starts_with("mod ") && line.ends_with(" {");
        if inside {
            inside = line != "}";
        } else if line.starts_with("#[") {
            held += &format!("{line}\n");
        } else if is_module && held.lines().any(|one| one == "#[cfg(test)]") {
            (held, inside) = (String::new(), true);
        } else {
            program += &format!("{}{line}\n", take(&mut held));
        }
    }
    program + &held
}

/// Its words and signs without the comments. A text in it begins with its quote and has no end, and `::` is one sign. A character, a
/// lifetime and the `$` of a macro are left out.
pub fn tokens(text: &str) -> Vec<String> {
    let (all, mut tokens) = (text.chars().collect::<Vec<_>>(), vec![]);
    let (is, mut at) = (|at: usize, what: &str| what.chars().enumerate().all(|(n, one)| all.get(at + n) == Some(&one)), 0);
    let word = |at: usize| all[at..].iter().take_while(|one| one.is_alphanumeric() || **one == '_').collect::<String>();
    while let Some(&one) = all.get(at) {
        let its = word(at);
        let behind = at + its.chars().count();
        let marks = all[behind..].iter().take_while(|one| **one == '#').count();
        if is(at, "//") {
            at += all[at..].iter().take_while(|one| **one != '\n').count();
        } else if is(at, "/*") {
            let mut depth = 0;
            while at < all.len() {
                let (begins, ends) = (is(at, "/*"), is(at, "*/"));
                depth = depth + usize::from(begins) - usize::from(ends);
                at += if begins || ends { 2 } else { 1 };
                if depth == 0 {
                    break;
                }
            }
        } else if matches!(&*its, "r" | "br" | "cr") && is(behind + marks, "\"") {
            let (begin, end) = (behind + marks + 1, format!("\"{}", "#".repeat(marks)));
            let long = (begin..all.len()).take_while(|at| !is(*at, &end)).count();
            tokens.push(format!("\"{}", all[begin..begin + long].iter().collect::<String>()));
            at = begin + long + end.len();
        } else if one == '"' || matches!(&*its, "b" | "c") && is(behind, "\"") {
            let begin = behind + 1;
            at = begin;
            while at < all.len() && all[at] != '"' {
                at += if all[at] == '\\' { 2 } else { 1 };
            }
            tokens.push(format!("\"{}", all[begin..at.min(all.len())].iter().collect::<String>()));
            at += 1;
        } else if !its.is_empty() {
            tokens.push(its);
            at = behind;
        } else if one == '\'' && is(at + 1, "\\") {
            at += 3; // the one behind the backslash can be a quote
            at += all[at..].iter().take_while(|one| **one != '\'').count() + 1;
        } else if one == '\'' {
            at += if is(at + 2, "'") { 3 } else { 1 + word(at + 1).chars().count() };
        } else if is(at, "::") {
            tokens.push("::".to_owned());
            at += 2;
        } else {
            tokens.extend(Some(one).filter(|one| !one.is_whitespace() && *one != '$').map(String::from));
            at += 1;
        }
    }
    tokens
}

/// One of the names in it, in full: `use a::{b, c as d}` has a::b and a::c.
#[derive(Debug, PartialEq)]
pub struct Path {
    /// The last one is `*` for all that is in there.
    pub names: Vec<String>,
    /// What it's called from there on.
    pub other: Option<String>,
}

/// All those of more than one part, and all that are in a `use`.
pub fn paths(tokens: &[String]) -> Vec<Path> {
    let mut reads = Reads { tokens, at: 0, paths: vec![] };
    while let Some(token) = reads.next() {
        if token == "extern" && reads.peek() == "crate" {
            reads.at += 1;
            reads.tree(&[]);
        } else if token == "use" && reads.peek() != "<" {
            reads.tree(&[]);
        } else if is_name(token) && reads.peek() == "::" {
            let mut names = vec![token.to_owned()];
            while reads.peek() == "::" && reads.tokens.get(reads.at + 1).is_some_and(|next| is_name(next)) {
                names.push(reads.tokens[reads.at + 1].clone());
                reads.at += 2;
            }
            reads.paths.push(Path { names, other: None });
        }
    }
    reads.paths
}

fn is_name(token: &str) -> bool {
    token.starts_with(|first: char| first.is_alphabetic() || first == '_')
}

struct Reads<'a> {
    tokens: &'a [String],
    at: usize,
    paths: Vec<Path>,
}

impl<'a> Reads<'a> {
    fn next(&mut self) -> Option<&'a str> {
        self.at += 1;
        self.tokens.get(self.at - 1).map(String::as_str)
    }

    fn peek(&self) -> &'a str {
        self.tokens.get(self.at).map_or("", String::as_str)
    }

    /// What a `use` has behind those names.
    fn tree(&mut self, before: &[String]) {
        let mut names = before.to_vec();
        while let Some(token) = self.next() {
            match token {
                "::" => {}
                "{" => {
                    while !matches!(self.peek(), "}" | "") {
                        self.tree(&names);
                        self.at += usize::from(self.peek() == ",");
                    }
                    self.at += 1;
                    return;
                }
                name => {
                    names.push(name.to_owned());
                    if self.peek() != "::" {
                        break;
                    }
                }
            }
        }
        let is_renamed = self.peek() == "as";
        self.at += usize::from(is_renamed);
        let other = if is_renamed { self.next().map(str::to_owned) } else { None };
        self.paths.push(Path { names, other });
    }
}

#[test]
fn the_tests_of_a_file_are_left_out() {
    let text =
        "a\n#[cfg(test)]\nuse b;\n#[cfg(test)]\n#[allow(c)]\nmod tests {\n    d {\n    }\n}\ne\n#[cfg(test)]\nmod f;\n#[g]\n";
    assert_eq!(without_tests(text), "a\n#[cfg(test)]\nuse b;\ne\n#[cfg(test)]\nmod f;\n#[g]\n");
}

#[test]
fn a_text_or_a_comment_names_nothing() {
    let text = r####"a /* b /* c */ d */ "e \" // f" '"' '\'' '\\' '\u{1b}' &'g r#"h " i"# br##"j"# "## b"k" b'l' m // n
        o"####;
    assert_eq!(tokens(text), ["a", "\"e \\\" // f", "&", "\"h \" i", "\"j\"# ", "\"k", "b", "m", "o"]);
    assert_eq!(tokens("a::b:c 1..2"), ["a", "::", "b", ":", "c", "1", ".", ".", "2"]);
}

#[test]
fn each_name_is_there_in_full() {
    let text = "use a::{self, b::{C, d as e}, f::*}; extern crate self as g; fn h() -> impl I + use<'j> { k::l::<M>(); n::O{} } use ::p; use $crate::q::{r};";
    let all: Vec<String> = paths(&tokens(text))
        .iter()
        .map(|path| path.names.join("::") + &path.other.as_ref().map(|other| format!(" as {other}")).unwrap_or_default())
        .collect();
    assert_eq!(all, ["a::self", "a::b::C", "a::b::d as e", "a::f::*", "self as g", "k::l", "n::O", "p", "crate::q::r"]);
}

/// Else something in them was taken for the begin of a text, and what comes behind it isn't seen.
#[test]
fn the_sources_are_read_to_their_end() {
    for (name, text) in [crate::files_in("dashboard/src"), crate::files_in("agents")].concat() {
        if !name.ends_with(".rs") {
            continue;
        }
        let tokens = tokens(&text);
        let count = |sign: &str| tokens.iter().filter(|token| *token == sign).count();
        for (begin, end) in [("{", "}"), ("(", ")"), ("[", "]")] {
            assert_eq!(count(begin), count(end), "{name}: {begin}{end}");
        }
    }
}
