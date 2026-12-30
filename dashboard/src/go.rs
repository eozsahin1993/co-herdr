//! Where a click goes. ui/ finds out what was clicked, and this has herdr show it, or the browser.

use crate::ask::herdr;
use crate::ui::live;
use crate::ui::mouse::Target;
use serde_json::json;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;

/// Go there, on a thread of its own. What is gone meanwhile is left alone.
pub fn go(target: Target) {
    thread::spawn(move || match target {
        Target::Agent(pane) => {
            let _ = herdr::ask_or_run("agent.focus", json!({"target": pane}), &["agent", "focus", &pane]);
        }
        // herdr can't have a browser opened on another computer, but the clipboard it writes to is that of
        // whoever clicked. It doesn't say who that was: with both kinds attached, it's both.
        Target::Page(url) => {
            let seats = herdr::seats();
            if seats.away {
                live::copied(&url);
            }
            if seats.here {
                browse(&url);
            }
        }
    });
}

/// Open that page. In a group of its own: a browser that this starts isn't ended by Ctrl-C in the pane.
fn browse(url: &str) {
    let mut command = Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    command.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let _ = command.status();
}
