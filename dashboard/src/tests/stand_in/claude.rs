//! What the made-up claude does: what Heel asks it about itself, in the words of 2.1.358, and what it asks the user the first time.
//!
//! These say what is so, each by its name in files.rs:
//!
//!     logged-out     nobody is logged in
//!     old-claude     it's too old to say whether somebody is
//!     effort-set     the effort that it runs at whatever it's asked for, as with CLAUDE_CODE_EFFORT_LEVEL
//!     runs-as        what it says of the model that it's set up to run on. Else that's Opus 5.6 at xhigh

use super::files::Files;
use super::said::Said;
use serde_json::{json, Value};
use std::io::{BufRead as _, Write as _};
use std::path::Path;
use std::{fs, io};

/// None for a command that it doesn't know.
pub fn run(files: &mut Files, args: &[&str]) -> Option<Said> {
    let call = format!("claude {}", args.join(" "));
    Some(match args {
        ["auth", "status", "--json"] if files.has("old-claude") => Said::fails(1, "error: unknown command"),
        ["auth", "status", "--json"] => {
            let out = files.has("logged-out");
            Said { status: i32::from(out), ..Said::json(&json!({"loggedIn": !out})) }
        }
        ["auth", "login"] => {
            files.add_line("calls", &call);
            files.remove("logged-out");
            Said::nothing()
        }
        ["/exit"] => {
            files.only_in_shell();
            let set = files.set();
            print!("Trust this folder? ");
            let mut answer = String::new();
            let read = io::stdout().flush().and_then(|()| io::stdin().lock().read_line(&mut answer));
            meets(files, &set["PWD"], Path::new(&set["HOME"]), (read.unwrap_or(0) > 0).then_some(answer.trim()))
        }
        ["--safe-mode", "--no-session-persistence", options @ .., "-p", command] => {
            let (mut model, mut effort) = ("", "");
            for option in options.chunks(2) {
                match option {
                    ["--model", value] => model = value,
                    ["--effort", value] => effort = value,
                    _ => return None,
                }
            }
            let said = match *command {
                "/effort status" => effort_with(files, model, effort),
                "/model" if effort.is_empty() => model_now(files, model),
                _ => return None,
            };
            files.add_line("calls", &call);
            said
        }
        _ => return None,
    })
}

fn effort_with(files: &Files, model: &str, effort: &str) -> Said {
    let mut words = String::new();
    if model == "opsu" {
        words += "Claude Code doesn't recognize the model \"opsu\". Did you mean \"opus\"?\n";
    }
    let used = if model == "claude-haiku-4-5" { " · Effort isn't used on claude-haiku-4-5" } else { "" };
    let out = if ["low", "medium", "high", "xhigh", "max"].contains(&effort) {
        let set = files.text("effort-set");
        format!("Current effort level: {} (some words){used}\n", set.as_deref().unwrap_or(effort))
    } else {
        if !effort.is_empty() {
            words += &format!("Warning: Unknown --effort value '{effort}' — ignoring it and using the default effort. ");
            words += "Valid values: low, medium, high, xhigh, max.\n";
        }
        format!("Effort level: auto (currently medium){used}\n")
    };
    Said { words, ..Said::text(&out) }
}

fn model_now(files: &Files, model: &str) -> Said {
    let now = match model {
        "" => files.text("runs-as").unwrap_or("Current model: `Opus 5.6` (effort: xhigh)".to_owned()),
        "opus" => "Current model: `Opus 5.6`".to_owned(),
        _ => format!("Current model: `{model}`"),
    };
    let usage = "Usage: /model <name>. Available: sonnet, opus, haiku, fable, default, or a full model ID.";
    Said::text(&format!("{}\n{usage}\n", now.trim_end()))
}

/// What it does after that answer to what it asks the first time. `yes`: it notes that down, runs /exit and is gone. Esc leaves
/// nothing, and it ends as well then.
pub fn meets(files: &mut Files, folder: &str, home: &Path, answer: Option<&str>) -> Said {
    let notes = home.join(".claude.json");
    files.add_line("calls", &format!("claude /exit in {folder}"));
    let mut noted = match fs::read_to_string(&notes) {
        Ok(text) => serde_json::from_str(&text).expect("~/.claude.json isn't JSON"),
        Err(_) => json!({}),
    };
    match answer.unwrap_or_default() {
        "yes" => {
            files.remove("logged-out");
            noted["hasCompletedOnboarding"] = Value::Bool(true);
            noted["projects"][folder]["hasTrustDialogAccepted"] = Value::Bool(true);
        }
        "esc" => return Said::nothing(),
        // It trusts a folder above, and asks nothing about this one.
        "trusted above" => noted["projects"][folder] = json!({"hasTrustDialogAccepted": false, "lastSessionId": "new"}),
        _ => return Said::fails(1, ""),
    }
    fs::write(notes, format!("{noted:#}\n")).expect("can't write ~/.claude.json");
    Said::nothing()
}
