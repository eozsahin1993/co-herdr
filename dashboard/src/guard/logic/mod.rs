//! What a tool call of a coordinator would change, and whether that may be.
//!
//! It reads a command as a shell does, as far as needed to tell a command from text: quotes, here-documents, $(...), subshells,
//! variables set in the command itself, and cd. So a brief that talks about `rm` or `>` is only text. What it can't tell, such as a
//! path from a variable it doesn't know, it lets through, except for sed -i and the like. docs/how-it-works.md says what it misses.
//!
//! shell.rs reads the command, and judge.rs says of each one in it what it changes. script.rs does so for a script in Python and the
//! like, and paths.rs knows where a coordinator may write. All of it is in bytes: no text is invalid.

mod bytes;
mod judge;
mod paths;
mod script;
mod shell;

use bytes::{after, is_blank};
use paths::Places;
use serde_json::{json, Value};
use shell::Reader;
use std::collections::HashMap;

pub type Text = Vec<u8>;
/// The variables that a tool gets, by their names.
pub type Env = HashMap<Text, Text>;

/// What stands in a text for what can't be known, such as the output of a command.
const UNKNOWN: u8 = 1;

/// How long the user's /heel yourself holds, in seconds, and how long a yes of may-merge.sh.
pub const FREE_FOR: f64 = 3600.0;
const YES_FOR: f64 = 600.0;

/// What Claude Code gives before a tool runs, or with a message of the user.
pub struct Call {
    pub is_message: bool,
    tool: Text,
    folder: Text,
    /// The one that the tool edits, or "".
    file: Text,
    /// The command, or the message.
    text: String,
}

impl Call {
    pub fn read(given: &Value) -> Self {
        let is_there = |value: &&Value| !matches!(value, Value::Null | Value::Bool(false));
        let first = |all: &[&Value]| match all.iter().copied().find(is_there) {
            Some(Value::String(text)) => text.replace('\0', ""), // as a shell, which can't have that in a text
            Some(other) => other.to_string(),
            None => String::new(),
        };
        let line = |all: &[&Value]| first(all).replace('\n', " ").into_bytes();
        let input = &given["tool_input"];
        Call {
            is_message: given["hook_event_name"] == "UserPromptSubmit",
            tool: line(&[&given["tool_name"]]),
            folder: line(&[&given["cwd"]]),
            file: line(&[&input["file_path"], &input["notebook_path"]]),
            text: first(&[&input["command"], &given["prompt"]]).trim_end_matches('\n').to_owned(),
        }
    }

    /// Whether it's the user's `/heel yourself <task>`, after which nothing is refused for a while.
    pub fn lifts_the_guard(&self) -> bool {
        self.is_message && says_yourself(self.text.as_bytes())
    }
}

/// Whether a text begins with that. The same for a message as for what a coordinator would send: else it could send one that counts.
fn says_yourself(text: &[u8]) -> bool {
    let words = after(text, is_blank).strip_prefix(b"/heel").filter(|rest| rest.first().is_some_and(|&c| is_blank(c)));
    let rest = words.and_then(|rest| after(rest, is_blank).strip_prefix(b"yourself"));
    rest.is_some_and(|rest| rest.first().is_none_or(|&c| is_blank(c) || c == UNKNOWN))
}

/// What a tool call would do.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// Nothing that a coordinator may not do.
    Nothing,
    /// That, in a few words.
    Change(String),
    /// It merges these, and does nothing else that it may not.
    Merges(Vec<Commit>),
}

/// The commit that a merge on GitHub names.
#[derive(Clone, Debug, PartialEq)]
pub enum Commit {
    Named(String),
    /// A stack is merged by its number: for that, any yes has to do.
    Any,
    /// It names none, or none that can be told.
    None,
}

pub fn find(call: &Call, env: &Env) -> Found {
    let places = Places::new(env);
    let mut reader = Reader::new(env, &places, call.folder.clone());
    if call.file.is_empty() {
        reader.read(call.text.as_bytes());
    } else {
        reader.change(&call.file, &call.tool);
    }
    reader.found()
}

/// Whether the user's word still holds, by the file that says until when.
pub fn is_free(until: &str, now: f64) -> bool {
    let until = until.lines().next().unwrap_or_default().trim();
    until.bytes().all(|c| c.is_ascii_digit()) && until.parse().is_ok_and(|until: f64| now.floor() < until)
}

/// Whether that yes for a merge still counts.
pub fn is_new(yes_at: Option<f64>, now: f64) -> bool {
    yes_at.is_some_and(|at| now - at < YES_FOR)
}

/// How a hook refuses a tool call: Claude reads the reason.
pub fn no(reason: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}})
}
