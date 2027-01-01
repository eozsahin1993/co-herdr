//! hook.sh in a made-up world, with a real file for the turns. As a process among others it's in dashboard/tests/real/turns.rs, without
//! Heel's program in dashboard/tests/real/without_program.rs, and after a restart of herdr in dashboard/tests/real/restart.rs.

mod orders;
mod restart;
mod turns;

use super::data::Hook;
use super::logic::Then;
use super::view::{kept, sent_back};
use crate::ask::turns as files;
use crate::shared::turn::{By, Handover, How, Notes, Record, Role, State};
use crate::world::{and, World};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const ORDER: &str = "From the coordinator: do it";
/// A job of its own is over.
const ITSELF: &str = "<task-notification>it ended</task-notification>";

/// An agent in the worktree of feat/x, with the hook. Its process is this one.
struct Its {
    w: World,
    file: PathBuf,
    role: Role,
    /// How herdr is to start it again.
    start: Vec<String>,
}

/// The topic's lead, which has just started.
fn lead() -> Its {
    let w = World::new();
    w.topic("w1", "feat/x", "idle");
    w.notes("feat/x", "feat-x", "{}");
    let file = PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json");
    let its = Its { w, file, role: Role::Lead, start: vec![] };
    its.starts("startup");
    its
}

fn worker() -> Its {
    Its { role: Role::Worker, ..lead() }
}

fn job() -> Value {
    json!([{"type": "shell", "status": "running", "command": "npm test"}])
}

/// What it has scheduled: again and again, or once.
fn cron(prompt: &str, again: bool) -> Value {
    json!([{"id": "a", "prompt": prompt, "recurring": again}])
}

impl Its {
    fn hook(&self, input: &Value) -> Hook {
        let (file, start) = (Some(self.file.clone()), self.start.clone());
        let pid = Some(i64::from(std::process::id()));
        let note = sent_back("/heel/skills/heel-watch/handover.sh");
        let (role, since) = (self.role.clone(), files::Since::now());
        Hook { input: input.to_string(), file, start, pid, role, since, pause: Duration::ZERO, note, kept }
    }

    /// The hook gets that event, a second after the one before.
    fn event(&self, name: &str, more: Value) -> Then {
        self.w.passes(1);
        self.hook(&and(json!({"hook_event_name": name}), more)).then(false)
    }

    /// The same for one that nothing is ever answered to.
    #[track_caller]
    fn is_told(&self, name: &str, more: Value) {
        assert_eq!(self.event(name, more), Then::Nothing, "{name}");
    }

    #[track_caller]
    fn prompt(&self, text: &str) {
        self.is_told("UserPromptSubmit", json!({"prompt": text}));
    }

    #[track_caller]
    fn starts(&self, source: &str) {
        self.is_told("SessionStart", json!({"source": source}));
    }

    #[track_caller]
    fn answers(&self, more: Value) {
        self.is_told("PostToolUse", and(json!({"tool_name": "AskUserQuestion"}), more));
    }

    /// The user closes it with /exit.
    #[track_caller]
    fn is_closed(&self) {
        self.is_told("SessionEnd", json!({"reason": "prompt_input_exit"}));
    }

    /// Its turn ends, and that is fine.
    #[track_caller]
    fn stops(&self, more: Value) {
        assert_eq!(self.event("Stop", and(json!({"last_assistant_message": "All done."}), more)), Then::Nothing);
        assert!(self.turn().ended.is_some());
    }

    /// Its turn would end, but it's to hand over first.
    #[track_caller]
    fn is_sent_back(&self, more: Value) {
        let Then::Say(answer) = self.event("Stop", more) else { panic!("it wasn't sent back") };
        assert_eq!(answer["hookSpecificOutput"]["hookEventName"], "Stop");
        let note = answer["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
        assert!(note.contains("skills/heel-watch/handover.sh ready, answered or stuck: "), "{note}");
        assert!(self.turn().ended.is_none(), "its turn goes on");
    }

    /// As handover.sh does it.
    fn hands_over(&self) {
        let commit = Some(self.w.head("feat/x"));
        let at = self.w.state().now;
        self.change(|record| {
            let turn = record.turn.as_ref().and_then(|turn| turn.n);
            let new = Handover { state: Some(State::Answered), at: Some(at), turn, commit, ..Handover::default() };
            record.handover = Some(new);
        });
    }

    fn change(&self, change: impl FnOnce(&mut Record)) {
        files::change(&self.file, change).unwrap();
    }

    #[track_caller]
    fn record(&self) -> Record {
        match files::notes(&self.file) {
            Notes::Some(record) => *record,
            other => panic!("{other:?}"),
        }
    }

    #[track_caller]
    fn turn(&self) -> crate::shared::turn::Turn {
        self.record().turn.unwrap()
    }

    /// Who began or took over its turn, and whether that is still owed.
    #[track_caller]
    fn is_by(&self, by: By, owed: bool) {
        let record = self.record();
        assert_eq!((record.turn.unwrap().by, record.owed), (Some(by), owed));
    }

    #[track_caller]
    fn ended(&self, how: How) {
        let turn = self.turn();
        assert!(turn.ended.is_some());
        assert_eq!(turn.how, Some(how));
    }

    /// Whether the user wrote to it since the coordinator did.
    #[track_caller]
    fn talks(&self) -> bool {
        self.record().word(self.w.state().now).is_some()
    }

    /// What its hook does beside a session that has begun.
    fn begun(&self, source: &str) -> Then {
        self.hook(&json!({"hook_event_name": "SessionStart", "source": source, "session_id": "abc-1"})).then(true)
    }

    /// herdr has started it again.
    fn again(&self) -> Then {
        self.starts("resume");
        self.begun("resume")
    }
}
