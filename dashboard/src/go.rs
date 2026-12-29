//! Where a click goes. ui/ finds out what was clicked, and this has herdr show it, or the browser.

use crate::herdr;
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
            if herdr::ask("agent.focus", json!({"target": pane})).is_err() {
                start("herdr", &["agent", "focus", &pane]);
            }
        }
        // herdr can't have a browser opened on another computer, but the clipboard it writes to is that of
        // whoever clicked. It doesn't say who that was: with both kinds attached, it's both.
        Target::Page(url) => {
            let seats = herdr::seats();
            if seats.away {
                live::copied(&url);
            }
            if seats.here {
                start(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }, &[&url]);
            }
        }
    });
}

/// Run it to its end. In a group of its own: a browser that it starts isn't ended by Ctrl-C in the pane.
fn start(command: &str, args: &[&str]) {
    let mut command = Command::new(command);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let _ = command.status();
}
