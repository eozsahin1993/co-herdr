//! Each window of the program, and each script that has moved into it, is a folder in dashboard/src/. It has data, which asks and saves,
//! logic, which decides what is so from what it's given, and view, which draws or prints it. So a change of how something looks touches
//! only a view, and a change of what is true none. data may use logic, and never the other way round.
//!
//! That holds by the names, so a new window is covered by itself. ui/, which they are all drawn with, knows only the terminal. ask/, the
//! one place that asks herdr, git and GitHub, knows no window, and shared/, the types of what it's told, asks nothing.

use crate::code::{paths, tokens, without_tests};
use crate::{files_in, root};
use std::collections::BTreeSet;
use std::fs;

/// Of Rust, for all.
const PLAIN: [&str; 7] = ["std::borrow", "std::cmp", "std::collections", "std::fmt", "std::iter", "std::mem", "std::ops"];

/// What ui/ may have of the program and of Rust: nothing that asks, not even for the theme of herdr. And what there is of libc for a
/// terminal, the signals and the waiting: with another function of it, a file can be written, too.
const IN_UI: [&str; 11] = [
    "crate::ui",
    "crate::press",
    "crate::text",
    "crate::bell",
    "serde_json",
    "std::panic",
    "std::ptr",
    "std::str",
    "std::sync",
    "std::time",
    "std::io::Error",
];
const OF_A_TERMINAL: [&str; 23] = [
    "c_int",
    "pollfd",
    "sigaction",
    "sighandler_t",
    "sigemptyset",
    "termios",
    "winsize",
    "ioctl",
    "isatty",
    "tcgetattr",
    "tcsetattr",
    "poll",
    "read",
    "write",
    "pipe",
    "fcntl",
    "fork",
    "setsid",
    "close",
    "_exit",
    "__error",
    "__errno_location",
    "_POSIX_VDISABLE",
];

/// The same for a view, beside the logic and the views of all windows.
const IN_VIEW: [&str; 12] = [
    "crate::ui::draw",
    "crate::ui::live::Beat",
    "crate::ui::mouse::page",
    "crate::ui::mouse::Target",
    "crate::ui::theme::light",
    "crate::ui::theme::Palette",
    "crate::ui::theme::OWN",
    "crate::ui::theme::WHITE",
    "crate::press",
    "crate::text",
    "crate::shared",
    "std::time::Duration",
];

/// What asks, and so isn't for logic, nor for shared/. With what time it is, which it is told.
const ASKS: [&str; 23] = [
    "crate::ui",
    "crate::ask",
    "crate::agents",
    "crate::colors",
    "crate::go",
    "crate::installed",
    "crate::shown",
    "crate::system",
    "crate::bell",
    "crate::state",
    "crate::data",
    "crate::clone",
    "crate::repo",
    "crate::coordinator",
    "std::env",
    "std::fs",
    "std::io",
    "std::net",
    "std::os",
    "std::process",
    "std::thread",
    "libc",
    "crate::time::now",
];

const IN_ASK: [&str; 9] = [
    "crate::ask",
    "crate::shared",
    "crate::system",
    "crate::text",
    "crate::time",
    "crate::home",
    "crate::state",
    "crate::clone",
    "crate::world",
];

/// Whether that is one of these, or in one.
fn is_in(path: &str, these: &[&str]) -> bool {
    these.iter().any(|one| path.strip_prefix(one).is_some_and(|rest| rest.is_empty() || rest.starts_with("::")))
}

/// Whether that is this part of a window, or in it. Any window, and what only looks like one.
fn is_part(path: &str, part: &str) -> bool {
    let mut names = path.split("::");
    names.next() == Some("crate") && names.next().is_some() && names.next() == Some(part)
}

/// Whether that is a window, or in one. They are there as crate::<name>.
fn is_of(path: &str, windows: &BTreeSet<String>) -> bool {
    windows.iter().any(|window| is_in(path, &[window]))
}

/// Given the part that a file is, whether it may not know that.
fn is_wrong(part: &str, path: &str, windows: &BTreeSet<String>) -> bool {
    let moment = path.strip_prefix("std::time::").unwrap_or(path);
    let is_now = ["crate::time", "std::time"].contains(&path) || ["Instant::now", "SystemTime::now"].contains(&moment);
    let asks = is_now || is_in(path, &ASKS);
    let first = path.split("::").next().unwrap();
    let is_outside = ["crate", "std"].contains(&first) || crates().iter().any(|one| one == first);
    match part {
        "ui" => {
            let of_terminal =
                |name: &str| name.starts_with(|first: char| first.is_ascii_uppercase()) || OF_A_TERMINAL.contains(&name);
            let may = is_in(path, &PLAIN)
                || is_in(path, &IN_UI)
                || is_in(path, &["std::io::ErrorKind"])
                || path == "std::thread::Result"
                || path.strip_prefix("libc::").is_some_and(of_terminal);
            is_outside && !may
        }
        "view" => {
            let may = is_in(path, &PLAIN) || is_in(path, &IN_VIEW) || is_part(path, "logic") || is_part(path, "view");
            (is_outside || ["Instant", "SystemTime"].contains(&first)) && !may
        }
        // A whole window has its view in it.
        "data" => windows.contains(path) || is_in(path, &["crate::ui"]) || is_part(path, "view"),
        "ask" => first == "crate" && !is_in(path, &IN_ASK),
        "shared" => asks || is_of(path, windows),
        // Of a window, its own too, only the logic: not what is asked there, nor what joins the three.
        _ => asks || is_of(path, windows) && !is_part(path, "logic"),
    }
}

/// Those that the program is built with, as it names them.
fn crates() -> Vec<String> {
    let text = fs::read_to_string(root().join("dashboard/Cargo.toml")).unwrap();
    let lines = text.lines().skip_while(|line| *line != "[dependencies]").skip(1).take_while(|line| !line.is_empty());
    lines.filter_map(|line| Some(line.split_once(" = ")?.0.replace('-', "_"))).collect()
}

/// Which part that file is: ui, ask, shared, data, logic or view. None for what joins them.
fn part(name: &str) -> Option<&str> {
    let (folder, rest) = name.split_once('/')?;
    if ["ui", "ask", "shared"].contains(&folder) {
        return Some(folder);
    }
    let part = rest.split_once('/').map_or_else(|| rest.strip_suffix(".rs"), |(part, _)| Some(part))?;
    ["data", "logic", "view"].contains(&part).then_some(part)
}

/// What a file names that its part may not know. Each name counts in full: `use super::{data, logic}` in usage/view.rs is
/// crate::usage::data and crate::usage::logic. What would hide where something is from is wrong in itself: `use super::*`, and another
/// name for a module, as in `use crate as c`. A type can have one: it's written with a capital.
fn mixed_in(name: &str, text: &str, windows: &BTreeSet<String>) -> Vec<String> {
    let Some(part) = part(name) else { return vec![] };
    let here = name.strip_suffix(".rs").unwrap();
    let here: Vec<&str> = ["crate"].into_iter().chain(here.strip_suffix("/mod").unwrap_or(here).split('/')).collect();
    let is_module = |name: &str| !name.starts_with(|first: char| first.is_uppercase());
    let mut wrong = vec![];
    for path in paths(&tokens(&without_tests(text))) {
        let mut names: Vec<&str> = path.names.iter().map(String::as_str).collect();
        if let Some(other) = path.other.as_deref().filter(|other| *other != "_" && is_module(names[names.len() - 1])) {
            wrong.push(format!("{} as {other}", names.join("::")));
        }
        if names[names.len() - 1] == "*" {
            if names.len() > 1 && is_module(names[names.len() - 2]) {
                wrong.push(names.join("::"));
            }
            names.pop();
        }
        if names.len() < 2 {
            continue; // of this very module
        }
        if ["self", "super"].contains(&names[0]) {
            let begin = usize::from(names[0] == "self");
            let up = names[begin..].iter().take_while(|name| **name == "super").count();
            names = [&here[..here.len() - up], &names[begin + up..]].concat();
        }
        if names[names.len() - 1] == "self" {
            names.pop();
        }
        let full = names.join("::");
        if is_wrong(part, &full, windows) {
            wrong.push(full);
        }
    }
    wrong.into_iter().map(|one| format!("{name}: {one}")).collect()
}

/// By the names of the files.
fn windows<'a>(names: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    let is_one = |name: &&str| part(name).is_some_and(|part| ["data", "logic", "view"].contains(&part));
    names.filter(is_one).map(|name| format!("crate::{}", name.split('/').next().unwrap())).collect()
}

/// The program's own.
fn sources() -> Vec<(String, String)> {
    let mut files = files_in("dashboard/src");
    files.retain(|(name, _)| name.ends_with(".rs"));
    assert!(files.len() > 100, "found only {} files", files.len());
    files
}

#[test]
fn each_part_knows_only_what_it_may() {
    let files = sources();
    let windows = windows(files.iter().map(|(name, _)| name.as_str()));
    let wrong: Vec<String> = files.iter().flat_map(|(name, text)| mixed_in(name, text, &windows)).collect();
    assert_eq!(wrong, [""; 0]);
}

/// Whether it runs herdr, git or gh, or starts anything by itself, however that is broken into lines.
fn asks(text: &str) -> Vec<&'static str> {
    let tokens = tokens(&without_tests(text));
    let runs = tokens.windows(2).any(|two| two[0] == "(" && ["\"git", "\"gh", "\"herdr"].contains(&&*two[1]));
    let is_command =
        |names: &[String]| names.windows(2).any(|two| two[0] == "process" && (two[1].starts_with("Command") || two[1] == "*"));
    let starts = paths(&tokens).iter().any(|path| is_command(&path.names)) || tokens.iter().any(|token| token == "UnixStream");
    [("runs it", runs), ("starts something", starts)].into_iter().filter(|(_, is)| *is).map(|(what, _)| what).collect()
}

/// Only ask/ runs herdr, git and gh, and reaches herdr's socket. And nobody else starts a command by itself but for these two: a browser,
/// which is not waited for, and cp, given a path that can be no text.
#[test]
fn only_one_place_asks() {
    let files = [sources(), files_in("agents").into_iter().filter(|(name, _)| name.ends_with(".rs")).collect()].concat();
    let found = files.iter().flat_map(|(name, text)| asks(text).into_iter().map(move |what| format!("{name} {what}")));
    let (mut inside, others): (Vec<String>, Vec<String>) = found.partition(|one| one.starts_with("ask/"));
    assert_eq!(others, ["go.rs starts something", "settings/data/files.rs starts something"]);
    inside.retain(|one| one.starts_with("ask/git.rs ") || one.starts_with("ask/mod.rs "));
    assert_eq!(inside, ["ask/git.rs runs it", "ask/mod.rs starts something"]);
    assert_eq!(asks("let out = run(\n    \"git\",\n    &[\"status\"],\n);\n"), ["runs it"]);
    assert_eq!(asks("use std::process::{\n    Stdio,\n    Command,\n};\n"), ["starts something"]);
    assert_eq!(asks("use std::{fs, process::{self, *}};"), ["starts something"]);
    assert_eq!(asks("use std::process;\nfn a() { process::Command::new(x) }"), ["starts something"]);
    assert_eq!(asks("use std::os::unix::process::CommandExt;"), ["starts something"]);
    assert_eq!(asks("std::os::unix::net::UnixStream::connect(x)"), ["starts something"]);
    assert_eq!(asks("// run(\"git\")\nsay(\"gh says\"); std::process::exit(1)"), [""; 0]);
}

/// ui/ is what the views draw with, ask/ and shared/ are for all who ask, and tests/ is for all of them. Every other folder is a window.
#[test]
fn each_window_has_the_same_three() {
    let folder = root().join("dashboard/src");
    let names_in = |folder: &std::path::Path| -> Vec<String> {
        let all = fs::read_dir(folder).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap());
        all.filter(|name| !name.starts_with('.')).collect()
    };
    let mut windows = names_in(&folder);
    windows.retain(|name| folder.join(name).is_dir() && !["ui", "ask", "shared", "tests"].contains(&&**name));
    assert!(windows.len() >= 20, "found only {windows:?}");
    for window in windows {
        let can_be = window.bytes().all(|one| one.is_ascii_alphanumeric() || one == b'_');
        assert!(can_be, "{window} can't be the name of a module");
        let its = folder.join(&window);
        for part in ["data", "logic", "view"] {
            let is_there = its.join(part).with_extension("rs").is_file() || its.join(part).join("mod.rs").is_file();
            assert!(is_there, "{window} has no {part}");
        }
        let mut others = names_in(&its);
        others.retain(|name| !["data", "logic", "view"].contains(&name.strip_suffix(".rs").unwrap_or(name)));
        others.retain(|name| !["mod.rs", "tests"].contains(&&**name));
        assert_eq!(others, [""; 0], "in {window}");
    }
}

/// A file of the made-up window shop, or one of another folder, and what is in there.
const WRONG: &str = r#"
view.rs|use super::data::Limits;
view.rs|use super::{data, logic};
view.rs|use crate::{ask::herdr, text::clean};
view.rs|use crate::report::{logic::facts, data::{project, topics::Known}};
view/pane.rs|use super::super::data;
view/pane.rs|let now = crate::time::now();
view/pane.rs|let text = std::fs::read_to_string("a");
view/pane.rs|use std::time::{Duration, Instant};
view/pane.rs|use serde_json::Value;
view/pane.rs|use crate::ui::theme::{self, Palette};
view/pane.rs|let p = crate::ui::theme::palette();
logic.rs|use crate::ui::draw::Rgb;
logic.rs|use super::view::color;
logic.rs|use crate::{ask, text};
logic.rs|use crate::shown::Shown;
logic.rs|use crate::agents::Agent;
logic.rs|use crate::repo::Repo;
logic.rs|use crate::coordinator;
logic.rs|use std::process::Command;
data.rs|use crate::ui::theme::Palette;
data.rs|use super::view;
view.rs|use super::*; let now = now();
view.rs|use super::{logic::Facts, *};
view.rs|use crate as c; let now = c::time::now();
view/pane.rs|use super::super as shop; let limits = shop::data::limits();
view/pane.rs|use std::{self as s, fmt}; let text = s::fs::read_to_string("a");
logic.rs|pub(crate) use super::*;
logic.rs|use super as s;
logic.rs|extern crate self as c;
logic/rows.rs|use crate::shop; let color = shop::view::color();
logic.rs|use super::data::{Files, In};
logic.rs|use super::data;
logic/rows.rs|use crate::shop2::data::Files;
logic/rows.rs|use crate::shop::Files;
logic/rows.rs|let files = super::super::data::files();
logic.rs|let now = crate::time::now();
logic.rs|use crate::time::{self, parse}; let now = time::now();
logic.rs|use std::time::{Duration, Instant}; let now = Instant::now();
logic.rs|use std::time; let now = time::Instant::now();
view.rs|use crate as C; let now = C::time::now();
view.rs|use crate as _c; let now = _c::time::now();
view.rs|use super::logic::Facts; use crate as c; let now = c::time::now();
view.rs|#[rustfmt::skip] use crate as c;
view.rs|use crate::{self as C, text}; let now = C::time::now();
shop2/view.rs|use crate::ask::herdr;
shop2/view/pane.rs|use super::super::data;
shop2/logic.rs|use crate::ask::git::Branches;
shop2/logic.rs|use super::data::Files;
shop2/data.rs|use crate::ui::draw::Rgb;
shop2/data.rs|use crate::shop2;
data.rs|use crate::shop2::view::color;
data.rs|use crate::*;
ui/mouse.rs|use crate::ask::herdr;
ui/mouse.rs|use crate::shared::topic::Topic;
ui/mouse.rs|use crate::{go, press::Press};
ui/mouse.rs|use std::process::{Command, Stdio};
ui/mouse.rs|use crate::*;
ui/theme.rs|let config = crate::ask::herdr::config();
ui/theme.rs|use std::{collections::HashMap, fs};
ui/theme.rs|let home = std::env::home_dir();
ui/theme.rs|use crate::report::logic::facts::Row;
ui/terminal.rs|use crate::system::{load, save};
ui/terminal.rs|let file = crate::state().join("terminal.json");
ui/live.rs|use std::thread;
ui/live.rs|let file = libc::open(path, 0);
ui/live.rs|use std::io::{self, Write};
ask/herdr.rs|use crate::ui::draw::Line;
ask/herdr.rs|use crate::report::logic::facts::Turn;
ask/github.rs|use crate::shop::logic::Key;
ask/github.rs|use crate::*;
shared/topic.rs|use crate::ask::git;
shared/topic.rs|use crate::shop::logic::Key;
shared/topic.rs|let now = crate::time::now();
shared/topic.rs|use std::fs;
"#;

const FINE: &str = r#"
view.rs|use super::logic::{Facts, Window};
view/pane.rs|use super::super::logic; use super::{color, dot}; use crate::{press::Press, text::clean, ui::draw::{fit, span}};
view/pane.rs|use std::{collections::HashMap, fmt::{self, Display}, time::Duration};
logic.rs|use crate::{press::Press, text::clean, time::parse}; use std::time::{Duration, Instant}; fn since(now: Instant) {}
logic/rows.rs|use super::super::logic::In; use super::lines::Lines; use crate::shop2::logic::Key; let key = self::key();
data.rs|use super::logic::facts; use crate::{ask::herdr, shared::topic::Topic, state}; use std::fs; let now = crate::time::now();
data/files.rs|use crate::shop::logic::In; use crate::shop::Table; use crate::shop2::data::Watch; use super::place::Place;
logic.rs|use std::fmt::{Result as Written, Write as _}; let width = 3 as usize; use Stage::*;
shop2/view.rs|use super::logic::Facts; use crate::shop::logic::Key; use crate::ui::draw::fit;
mod.rs|use super::*; use crate::ui::draw::Line; use crate::ask::herdr;
view.rs|use crate::shared::pull::Pull;
logic/rows.rs|use crate::shared::{agent::Agent, topic::Topic};
ask/turns.rs|let script = crate::clone().join("a"); let folder = crate::state(); let now = crate::time::now(); use std::fs;
ask/github.rs|use super::{Failed, Result}; use crate::shared::pull::Pull; use crate::time::parse; use std::process::Command;
shared/topic.rs|use super::agent::Agent; use crate::text::clean; use serde_json::Value;
ui/live.rs|use crate::{bell, ui::draw::Line}; use std::sync::{Mutex, PoisonError}; fn live() -> std::thread::Result<()> { libc::write(libc::STDOUT_FILENO, a, 1); }
"#;

#[test]
fn what_is_mixed_is_found() {
    let lines = |all: &'static str| {
        all.lines().filter_map(|line| line.split_once('|')).map(|(name, line)| {
            let is_whole = ["ui/", "ask/", "shared/", "shop2/"].iter().any(|folder| name.starts_with(folder));
            (if is_whole { name.to_owned() } else { format!("shop/{name}") }, line)
        })
    };
    let names: Vec<String> = lines(WRONG).chain(lines(FINE)).map(|(name, _)| name).collect();
    let windows = windows(names.iter().map(String::as_str));
    assert_eq!(windows, BTreeSet::from(["crate::shop".to_owned(), "crate::shop2".to_owned()]));
    for (name, line) in lines(WRONG) {
        let text = format!("// use nothing::here\n#[cfg(test)]\npub use pane::dots;\n#[cfg(test)]\nmod tests {{\n}}\n{line}\n");
        assert_ne!(mixed_in(&name, &text, &windows), [""; 0], "missed in {name}: {line}");
    }
    let tests = "mod tests {\nuse super::super::data; use super::super::view; use crate::ui::draw; use super::*;\n}\n";
    for (name, line) in lines(FINE) {
        let text = format!("// use super::data, std::fs::read or crate::ui::draw\n{line}\n#[cfg(test)]\n{tests}");
        assert_eq!(mixed_in(&name, &text, &windows), [""; 0], "wrong for no reason: {name}: {line}");
    }
}
