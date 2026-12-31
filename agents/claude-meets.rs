//! What only the user can answer to Claude Code: their login, and whether they trust a folder. It asks for that when it starts, where
//! nobody may be looking, so Heel has it asked before that. What it knows is in a file of its own, which may change.

use crate::ask::{in_terminal, says};
use crate::system::load;
use serde_json::Value;
use std::env;
use std::path::PathBuf;

/// Whether it says that nobody is logged in: it would then only show its login screen, which herdr takes for a session that is ready.
/// One too old to say counts as logged in.
pub fn is_logged_out() -> bool {
    let said = says("claude", &["auth", "status", "--json"]).unwrap_or_default();
    serde_json::from_str::<Value>(&said).is_ok_and(|said| said["loggedIn"] == false)
}

/// What it knows of the user and their folders.
struct Notes(Value);

impl Notes {
    fn read() -> Self {
        // Not in the tests: there it would be that of whoever runs them.
        let set = if cfg!(test) { None } else { env::var_os("CLAUDE_CONFIG_DIR").filter(|set| !set.is_empty()) };
        Notes(load(&set.map_or_else(crate::home, PathBuf::from).join(".claude.json")))
    }

    /// Whether anyone has used it here before.
    fn has_begun(&self) -> bool {
        self.0["hasCompletedOnboarding"] == true
    }

    fn trusts(&self, folder: &str) -> bool {
        self.0["projects"][folder]["hasTrustDialogAccepted"] == true
    }

    /// The conversation that it had last in that folder.
    fn last(&self, folder: &str) -> Option<&str> {
        self.0["projects"][folder]["lastSessionId"].as_str()
    }
}

pub fn knows_folder(folder: &str) -> bool {
    Notes::read().trusts(folder)
}

/// Has it ask the user, in this terminal, what only they can answer: the login, and whether they trust the folder. Then it closes.
/// False without a yes to that. `say` gets what to print before it asks.
pub fn meet(folder: &str, mut say: impl FnMut(&str)) -> bool {
    let before = Notes::read();
    if before.has_begun() && is_logged_out() {
        say("\nYou aren't logged in to Claude yet. This is Claude Code's own login.\n");
        if in_terminal(None, "claude", &["auth", "login"]).is_err() {
            return false;
        }
    }
    let before = Notes::read();
    if before.trusts(folder) {
        return true;
    }
    say(&format!(
        "\nClaude Code {}. Choose with the arrow keys, then press Enter.\n",
        if before.has_begun() { "asks whether you trust this folder" } else { "is new here, and asks a few things first" }
    ));
    // With /exit as its first prompt, it closes by itself.
    if in_terminal(Some(folder), "claude", &["/exit"]).is_err() {
        return false;
    }
    say("");
    if is_logged_out() {
        return false;
    }
    // After Esc at the question it says that all is well too. A yes is noted down. In a folder below one they trust it may ask nothing:
    // then it's enough that it ran.
    let now = Notes::read();
    now.trusts(folder) || now.last(folder) != before.last(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;
    use serde_json::json;
    use std::fs;

    #[test]
    fn it_asks_the_user_only_what_is_missing() {
        const LOGIN: &str = "\nYou aren't logged in to Claude yet. This is Claude Code's own login.\n\n";
        const TRUST: &str = "\nClaude Code asks whether you trust this folder. Choose with the arrow keys, then press Enter.\n\n";
        const NEW: &str =
            "\nClaude Code is new here, and asks a few things first. Choose with the arrow keys, then press Enter.\n\n";
        const ALL: [&str; 5] = ["yes", "esc", "trusted above", "no", ""];
        // Whether they are logged out, have used it before, and trust the folder. What it says then, and the answers that are enough.
        for (out, begun, trusted, asks, enough) in [
            (false, true, true, vec![], &ALL[..]),
            (false, true, false, vec![TRUST], &["yes", "trusted above"]),
            (false, false, false, vec![NEW], &["yes", "trusted above"]),
            (true, true, true, vec![LOGIN], &ALL[..4]),
            (true, true, false, vec![LOGIN, TRUST], &["yes", "trusted above"]),
            // Its first run asks for the login too.
            (true, false, false, vec![NEW], &["yes"]),
        ] {
            for answer in ALL {
                let w = World::new();
                let folder = w.folder().join("a project");
                fs::create_dir(&folder).unwrap();
                let folder = folder.to_str().unwrap();
                let mut notes = json!({"projects": {"/elsewhere": {"hasTrustDialogAccepted": true}}});
                if begun {
                    notes["hasCompletedOnboarding"] = json!(true);
                }
                if trusted {
                    notes["projects"][folder] = json!({"hasTrustDialogAccepted": true, "lastSessionId": "old"});
                }
                w.write(".claude.json", &notes.to_string());
                if out {
                    w.with("logged-out");
                }
                if !answer.is_empty() {
                    w.says("answers", answer);
                }
                assert_eq!((is_logged_out(), knows_folder(folder)), (out, trusted));
                let mut said = String::new();
                let has = meet(folder, |text| said += &format!("{text}\n"));
                let case = format!("{out} {begun} {trusted} {answer}");
                assert_eq!(has, enough.contains(&answer), "{case}");
                // Without the login it asks nothing more.
                let asks = if out && begun && answer.is_empty() { &asks[..1] } else { &asks[..] };
                assert_eq!(said.trim_end(), asks.concat().trim_end(), "{case}");
                assert_eq!(knows_folder(folder), trusted || answer == "yes", "{case}");
            }
        }
    }

    #[test]
    fn what_it_doesnt_say_counts_as_fine() {
        let w = World::new();
        assert!(!is_logged_out());
        assert!(!knows_folder("/x"), "there is no file");
        w.write(".claude.json", "{half");
        assert!(!knows_folder("/x"));
        w.with("logged-out");
        assert!(is_logged_out());
        w.with("old-claude");
        assert!(!is_logged_out());
    }
}
