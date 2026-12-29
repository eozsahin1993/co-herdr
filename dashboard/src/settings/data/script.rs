//! settings.sh from outside: where its output goes, and how it ends.

use crate::settings::logic::commands::Wrong;
use crate::settings::logic::lines::bytes;
use std::io::{self, IsTerminal, Write};
use std::process::exit;
use std::{env, fs};

/// Whether what it prints is read in a terminal, where headings can be bold.
pub fn is_for_a_terminal() -> bool {
    let set = |name| env::var_os(name).unwrap_or_default();
    io::stdout().is_terminal() && set("NO_COLOR").is_empty() && !["", "dumb"].iter().any(|dumb| set("TERM") == *dumb)
}

/// Print these, each with whether it's a warning, and end with the status that says whether something was wrong. Its own first
/// lines say what there is, when it was called with something else.
pub fn end(told: impl Iterator<Item = (bool, String)>, wrong: Option<Wrong>) -> ! {
    let write = |to: &mut dyn Write, line: &str| to.write_all(&bytes(&format!("{line}\n"))).and_then(|()| to.flush());
    let warn = |line: &str| drop(write(&mut io::stderr(), line));
    let mut unsaid = None;
    for (is_warning, line) in told {
        if is_warning {
            warn(&line);
        } else if unsaid.is_none() {
            unsaid = write(&mut io::stdout().lock(), &line).err();
        }
    }
    // Who reads a value from a file on a full disk must not take nothing for "not set". One that stops reading has enough.
    if let Some(error) = unsaid.filter(|error| error.kind() != io::ErrorKind::BrokenPipe) {
        warn(&format!("settings.sh: not all that it has to say could be written: {error}"));
        if wrong.is_none() {
            exit(1);
        }
    }
    match wrong {
        None => exit(0),
        Some(Wrong::Said(why)) => {
            if !why.is_empty() {
                warn(&format!("settings.sh: {why}"));
            }
            exit(1)
        }
        Some(Wrong::Usage) => {
            let script = fs::read_to_string(crate::clone().join("skills/heel-settings/settings.sh")).unwrap_or_default();
            let usage = script.lines().skip_while(|line| !line.starts_with("#   settings.sh "));
            usage.map_while(|line| line.strip_prefix("# ")).for_each(warn);
            exit(2)
        }
    }
}
