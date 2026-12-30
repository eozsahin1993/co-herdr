//! How Claude Code is started, and with what: a lead, a worker, a coordinator and its general session. All that is for one session
//! goes into its --settings, so that the user's own settings stay as they are.

use super::{claude_theme, Start, Topic};
use crate::ask::run;
use crate::shared::turn::Role;
use crate::system::save;
use crate::{clone, colors, data};
use serde_json::{json, Map, Value};
use std::path::Path;

/// What the user sees in the chat where one goes on after a restart: without it that says "Stop hook feedback".
const RESTARTED: &str = "Heel: herdr was restarted, so this goes on";

/// For the coordinator that has them: to compact early. Whom it starts goes without.
pub const NOT_FOR_OTHERS: &[&str] = &["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"];

/// What goes in front of the rest to go on with that conversation, in the folder where it was started.
pub fn resumes(talk: &str) -> Vec<String> {
    words(&["--resume", talk])
}

/// What herdr types to continue one.
pub fn resume_command(talk: &str) -> String {
    format!("claude --resume {talk}")
}

/// What Claude Code says to that if there is none.
pub fn found_nothing(talk: &str) -> String {
    format!("No conversation found with session ID: {talk}")
}

/// A lead or a worker. Its settings are in a file beside the one for its turns, so that herdr can start it with the same again after a
/// restart: the heel-watch skill's hook.sh tells it. A worker notifies nobody, and can't ask the user anything. That it's a worker is
/// in there too, as herdr doesn't give its tab the variable again.
pub fn topic(topic: &Topic) -> Start {
    let mut args = words(&["--permission-mode", topic.mode]);
    args.extend(model(topic.model, topic.effort));
    let (look, notes) = look(topic.color);
    let mut settings = status_line(topic.folder);
    if topic.role == Role::Worker {
        merge(
            &mut settings,
            json!({
                "preferredNotifChannel": "notifications_disabled",
                "agentPushNotifEnabled": false,
                "inputNeededNotifEnabled": false,
                "permissions": {"deny": ["AskUserQuestion"]},
                "env": {"HEEL_WORKER": "1"},
            }),
        );
    }
    merge(&mut settings, hooks(topic.turns));
    add(&mut settings, look);
    args.push("--settings".to_owned());
    let kept = topic.turns.and_then(|turns| {
        let file = turns.with_extension("settings.json");
        let name = file.to_string_lossy().into_owned();
        let mut start = words(&["claude", "--resume", "<conversation>"]);
        start.extend(args.iter().cloned().chain([name.clone()]));
        let mut settings = settings.clone();
        settings["env"]["TURN_START"] = json!(json!(start).to_string());
        save(&file, &settings).ok().map(|()| name)
    });
    args.push(kept.unwrap_or_else(|| settings.to_string()));
    Start { args, notes }
}

/// A coordinator to start.
pub struct Coordinator<'a> {
    /// Its name on the phone.
    pub name: &'a str,
    /// Its name in herdr.
    pub agent: &'a str,
    pub folder: &'a str,
    pub mode: &'a str,
    /// The file with its role.
    pub role: &'a str,
    /// The size to compact at, also while it's idle. It beats the user's own /autocompact, which decides without one.
    pub compact: Option<u64>,
    pub color: &'a str,
    pub model: &'a str,
    pub effort: &'a str,
}

pub fn coordinator(its: &Coordinator) -> Start {
    let (look, notes) = look(its.color);
    let mut settings = status_line(its.folder);
    add(&mut settings, lighter());
    let mut held = guard();
    merge(&mut held, tells(its.agent));
    merge(&mut held, hooks(None));
    add(&mut settings, held);
    add(&mut settings, look);
    if let Some(at) = its.compact {
        merge(&mut settings, json!({"autoCompactWindow": at, "env": {(NOT_FOR_OTHERS[0]): at.to_string()}}));
    }
    let mut args = words(&["--remote-control", its.name, "--name", its.name, "--permission-mode", its.mode]);
    args.extend(words(&["--append-system-prompt-file", its.role, "--settings", &settings.to_string()]));
    args.extend(model(its.model, its.effort));
    Start { args, notes }
}

/// The general session of that coordinator. `base` is the project's default branch, or "" for a folder without a repository.
pub fn general(name: &str, coordinator: &str, mode: &str, base: &str, color: &str) -> Start {
    let update = if base.is_empty() {
        String::new()
    } else {
        format!(
            " You run in your own worktree, which falls behind: before you answer about the code, bring it up to date by running: \
             git fetch -q && git merge --ff-only origin/{base}."
        )
    };
    let prompt = format!(
        "You are the general session for {coordinator}, for the user's questions and research from the phone: about the project or not. \
         Answer and look things up yourself.{update} Don't change the project's files: anything to build or fix goes to the coordinator, \
         the Claude session named {coordinator}, which you reach with ListAgents and SendMessage. Keep replies short."
    );
    let (look, notes) = look(color);
    let mut settings = tells(&format!("{coordinator}-general"));
    add(&mut settings, look);
    let mut args = words(&["--remote-control", name, "--name", name, "--permission-mode", mode]);
    args.extend(words(&["--append-system-prompt", &prompt, "--settings", &settings.to_string()]));
    Start { args, notes }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn model(model: &str, effort: &str) -> Vec<String> {
    let given = [("--model", model), ("--effort", effort)].into_iter().filter(|(_, value)| !value.is_empty());
    given.flat_map(|(option, value)| words(&[option, value])).collect()
}

// --- What is in the settings ---

/// All of that on top of it, and what is within one of both is put together.
fn merge(settings: &mut Value, more: Value) {
    match (settings, more) {
        (Value::Object(settings), Value::Object(more)) => {
            for (name, value) in more {
                match settings.get_mut(&name) {
                    Some(before) => merge(before, value),
                    None => drop(settings.insert(name, value)),
                }
            }
        }
        (settings, more) => *settings = more,
    }
}

/// All of that on top of it, in place of what has the same name.
fn add(settings: &mut Value, more: Value) {
    if let (Value::Object(settings), Value::Object(more)) = (settings, more) {
        settings.extend(more);
    }
}

/// The status line that saves the plan limits, which Claude Code gives to nothing else, for a session in that folder.
fn status_line(folder: &str) -> Value {
    let script = Path::new(data()).join("dashboard/status-line.sh");
    let told = run(&script.to_string_lossy(), &["--settings", folder]).unwrap_or_default();
    serde_json::from_str(&told).ok().filter(Value::is_object).unwrap_or_else(|| json!({}))
}

/// The project's `Message color`: a background for the user's own messages in the chat, by a theme of Claude Code's that follows
/// herdr's, and replies that are wrapped narrower than that. Nothing if it's off or can't be used, and then why. A Claude Code that
/// doesn't know these settings starts as usual.
fn look(color: &str) -> (Value, Vec<String>) {
    let mut notes = vec![];
    match color {
        "" | "off" => return (json!({}), notes),
        "theme" => {}
        _ => {
            notes.push(format!("heel: Message color in the project's settings isn't off or theme: {color}. Going without"));
            return (json!({}), notes);
        }
    }
    if let Err(error) = claude_theme::write(&colors::now()) {
        notes.push(format!("heel: couldn't write Claude's theme: {error}"));
    }
    if !claude_theme::is_there() {
        notes.push(
            "heel: the theme for Message color isn't there, so going without: in a terminal, run Heel's install.sh again"
                .to_owned(),
        );
        return (json!({}), notes);
    }
    (json!({"theme": "custom:heel-theme", "maxProseWidth": 90}), notes)
}

/// What a coordinator goes without, as its context starts with all of it: tools and subagents its role never uses, artifacts, and the
/// descriptions of Claude Code's and claude.ai's own skills. Those stay listed by name, so they still work when asked for. deny takes
/// a tool out completely, for the coordinator's subagents too.
fn lighter() -> Value {
    let its_own = [
        "claude-api",
        "claude-approvals",
        "claude-in-chrome",
        "code-review",
        "dataviz",
        "eval-builder",
        "fewer-permission-prompts",
        "init",
        "keybindings-help",
        "loop",
        "plugin-authoring",
        "run",
        "schedule",
        "security-review",
        "ship-local",
        "simplify",
        "steward",
        "update-config",
        "workflow-authoring",
    ];
    let of_the_site = [
        "android-widget-builder",
        "built-in-browser",
        "chrome-browser",
        "computer-use",
        "deep-research",
        "docs",
        "docx",
        "google-workspace",
        "import-memory",
        "iphone-widget-builder",
        "morning",
        "pdf",
        "pptx",
        "skill-creator",
        "xlsx",
    ];
    let skills = its_own.iter().map(|name| (*name).to_owned());
    let skills = skills.chain(of_the_site.iter().map(|name| format!("anthropic-skills:{name}")));
    let by_name: Map<String, Value> = skills.map(|name| (name, json!("name-only"))).collect();
    json!({
        "enableArtifact": false,
        "permissions": {"deny": [
            "Workflow", "ReportFindings", "ScheduleWakeup", "Agent(claude-code-guide)", "Agent(statusline-setup)", "Agent(Plan)",
        ]},
        "skillOverrides": by_name,
    })
}

/// A script of this clone, as a word for the shell that Claude Code runs it in.
fn script(name: &str) -> String {
    format!("'{}'", clone().join(name).to_string_lossy().replace('\'', r"'\''"))
}

fn hook(command: &str, seconds: u32) -> Value {
    json!({"type": "command", "command": command, "timeout": seconds})
}

/// It runs beside the session, and wakes it if that was cut off by a restart.
fn begun(seconds: u32) -> Value {
    let mut hook = hook(&format!("{} begun", script("skills/heel-watch/hook.sh")), seconds);
    merge(&mut hook, json!({"asyncRewake": true, "rewakeSummary": RESTARTED}));
    hook
}

/// The one hook that a session gets, besides the coordinator's guard: the heel-watch skill's hook.sh. It ends a review with what the
/// reviewer said, which HEEL_REVIEW_HOOK tells review.sh, and, for a lead or a worker, writes down its turns in that file. An event
/// that a Claude Code doesn't know is skipped.
fn hooks(turns: Option<&Path>) -> Value {
    let hook = hook(&script("skills/heel-watch/hook.sh"), 20);
    let (mut env, mut on) = (json!({"HEEL_REVIEW_HOOK": "1"}), json!({}));
    for event in ["SubagentStop", "Stop", "StopFailure", "Interrupt", "SessionEnd"] {
        on[event] = json!([{"hooks": [hook]}]);
    }
    let mut tools = "TaskStop";
    if let Some(turns) = turns {
        env["TURN_FILE"] = json!(turns.to_string_lossy());
        on["UserPromptSubmit"] = json!([{"hooks": [hook]}]);
        tools = "TaskStop|AskUserQuestion";
    }
    on["PostToolUse"] = json!([{"matcher": tools, "hooks": [hook]}]);
    if turns.is_some() {
        on["SessionStart"] = json!([{"hooks": [hook, begun(60)]}]);
    }
    json!({"env": env, "hooks": on})
}

/// The hook by which a coordinator or a general session tells herdr how to start it again after a restart, and that sees to the rest
/// then. The same as a lead's, but its command reads the settings of that moment.
fn tells(agent: &str) -> Value {
    let start = json!(["heel", "resume", agent, "--back", "<conversation>"]).to_string();
    let hook = hook(&script("skills/heel-watch/hook.sh"), 20);
    json!({
        "env": {"TURN_START": start},
        "hooks": {"Stop": [{"hooks": [hook]}], "SessionStart": [{"hooks": [begun(180)]}]},
    })
}

/// The hooks that hold a coordinator, and its subagents, to its role: bin/guard.sh refuses changes to files, commits and pushes. The
/// user's own hooks run beside them.
fn guard() -> Value {
    let guard = hook(&script("bin/guard.sh"), 10);
    json!({"hooks": {
        "PreToolUse": [{"matcher": "Bash|Monitor|Edit|Write|NotebookEdit", "hooks": [guard]}],
        "UserPromptSubmit": [{"hooks": [guard]}],
    }})
}

#[cfg(test)]
mod tests {
    use super::super::claude::Claude;
    use super::super::Agent as _;
    use super::*;
    use crate::world::{shell, World};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    /// How claude.sh has it, with that called. What it says on the side is for the user. The program that it would have write the theme
    /// is the real one, so it's left out: call this one after that of the program, which has written it by then.
    fn in_shell(call: &str, args: &[&str]) -> Start {
        let script = format!(
            r#"data=$HOME/heel prompt_file="$HOME/the role"; source() {{ program=/usr/bin/true; }}
            {{ {call}; }} 2>"$HOME/said"; jq -nc '$ARGS.positional' --args -- "${{agent_args[@]}}""#
        );
        let (went, args) = shell(&script, args, "");
        let said = fs::read_to_string(crate::home().join("said")).unwrap();
        assert!(went, "{call} {args:?}: {said}");
        Start { args: serde_json::from_str(&args).unwrap(), notes: said.lines().map(str::to_owned).collect() }
    }

    /// The script of the status line, or one that fails.
    fn has_status_line(w: &World, script: &str) {
        w.write("heel/dashboard/status-line.sh", &format!("#!/bin/sh\n{script}\n"));
        let file = w.folder().join("heel/dashboard/status-line.sh");
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    const ITS_LINE: &str = r#"[ "$1" = --settings ] || exit 1
        jq -nc --arg folder "$2" '{statusLine: {padding: 1, type: "command", command: $folder}}'"#;

    /// The settings of a lead or a worker that has nothing special, with that file for its turns.
    fn plain(turns: &str) -> Value {
        let script = |words: &str| format!("'{}/skills/heel-watch/hook.sh'{words}", crate::clone().display());
        let its = json!({"type": "command", "command": script(""), "timeout": 20});
        let begun = json!({"type": "command", "command": script(" begun"), "timeout": 60, "asyncRewake": true, "rewakeSummary": RESTARTED});
        let on = json!([{"hooks": [its]}]);
        json!({
            "env": {"HEEL_REVIEW_HOOK": "1", "TURN_FILE": turns},
            "hooks": {
                "SubagentStop": on, "Stop": on, "StopFailure": on, "Interrupt": on, "SessionEnd": on, "UserPromptSubmit": on,
                "PostToolUse": [{"matcher": "TaskStop|AskUserQuestion", "hooks": [its]}],
                "SessionStart": [{"hooks": [its, begun]}],
            },
        })
    }

    const LEAD: Topic =
        Topic { role: Role::Lead, mode: "auto", model: "", effort: "", folder: "/code/x", color: "", turns: None };

    /// herdr starts it again after a restart by what is in there, so nobody else may read or write it.
    #[test]
    fn a_topics_settings_are_kept_beside_its_turns() {
        let w = World::new();
        has_status_line(&w, ITS_LINE);
        let turns = w.folder().join("a repo/turns/feat-x.json");
        let kept = w.folder().join("a repo/turns/feat-x.settings.json");
        let kept = kept.to_str().unwrap();
        let worker = json!({
            "preferredNotifChannel": "notifications_disabled",
            "agentPushNotifEnabled": false,
            "inputNeededNotifEnabled": false,
            "permissions": {"deny": ["AskUserQuestion"]},
            "env": {"HEEL_WORKER": "1"},
        });
        let theme = json!({"theme": "custom:heel-theme", "maxProseWidth": 90});
        let all = [
            (LEAD, vec!["--permission-mode", "auto"], json!({})),
            (
                Topic { mode: "manual", model: "opus", effort: "xhigh", folder: "/code/\u{e4} y'\"\\", color: "theme", ..LEAD },
                vec!["--permission-mode", "manual", "--model", "opus", "--effort", "xhigh"],
                theme,
            ),
            (
                Topic { role: Role::Worker, mode: "acceptEdits", model: "a \"b\"[1m]", color: "off", ..LEAD },
                vec!["--permission-mode", "acceptEdits", "--model", "a \"b\"[1m]"],
                worker,
            ),
        ];
        for (topic, mut args, more) in all {
            args.extend(["--settings", kept]);
            let start = Claude.starts(&Topic { turns: Some(&turns), ..topic }).unwrap();
            assert_eq!((start.args, start.notes), (words(&args), vec![]));
            let mut settings = plain(turns.to_str().unwrap());
            merge(&mut settings, json!({"statusLine": {"padding": 1, "type": "command", "command": topic.folder}}));
            merge(&mut settings, more);
            let again: Vec<&str> = ["claude", "--resume", "<conversation>"].into_iter().chain(args).collect();
            settings["env"]["TURN_START"] = json!(json!(again).to_string());
            assert_eq!(serde_json::from_str::<Value>(&fs::read_to_string(kept).unwrap()).unwrap(), settings);
            assert_eq!(fs::metadata(kept).unwrap().permissions().mode() & 0o777, 0o600);
            fs::remove_file(kept).unwrap();
        }
    }

    #[test]
    fn its_settings_go_along_if_they_cant_be_kept() {
        let w = World::new();
        w.write("turns", "a file");
        let turns = w.folder().join("turns/feat-x.json");
        let settings = |topic: &Topic| -> Value {
            let start = Claude.starts(topic).unwrap();
            assert_eq!(start.args[..3], words(&["--permission-mode", "auto", "--settings"]));
            serde_json::from_str(&start.args[3]).unwrap()
        };
        assert_eq!(settings(&Topic { turns: Some(&turns), ..LEAD }), plain(turns.to_str().unwrap()));
        // As without such a file: only the review's hook is in there then.
        let without = settings(&LEAD);
        assert_eq!(without["env"], json!({"HEEL_REVIEW_HOOK": "1"}));
        assert_eq!((&without["hooks"]["SessionStart"], &without["hooks"]["UserPromptSubmit"]), (&Value::Null, &Value::Null));
    }

    #[test]
    fn a_topic_starts_all_the_same_without_a_status_line_or_that_color() {
        let w = World::new();
        for line in ["exit 1", "echo no JSON", "echo '[1]'"] {
            has_status_line(&w, line);
            let start = Claude.starts(&Topic { color: "pink", ..LEAD }).unwrap();
            let settings: Value = serde_json::from_str(start.args.last().unwrap()).unwrap();
            assert_eq!((&settings["statusLine"], &settings["theme"]), (&Value::Null, &Value::Null), "{line}");
            let why = "heel: Message color in the project's settings isn't off or theme: pink. Going without";
            assert_eq!(start.notes, [why]);
        }
    }

    #[test]
    fn a_coordinator_starts_as_from_the_shell() {
        let w = World::new();
        has_status_line(&w, ITS_LINE);
        let role = w.folder().join("the role");
        for (name, agent, mode, compact, color, model, effort) in [
            ("web", "web-coord", "auto", None, "", "", ""),
            ("web-coord", "web-coord", "acceptEdits", Some(150_000), "theme", "opus", "high"),
            ("a", "a-coord", "manual", Some(100_000), "off", "", "max"),
        ] {
            let role = role.to_str().unwrap();
            let its = Coordinator { name, agent, folder: "/code/x", mode, role, compact, color, model, effort };
            let at = compact.map(|at| at.to_string()).unwrap_or_default();
            let start = coordinator(&its);
            let shell = in_shell(r#"agent_coordinator_args "$@""#, &[name, "/code/x", mode, &at, color, model, effort, agent]);
            assert_eq!(start, shell);
        }
    }

    #[test]
    fn a_coordinator_has_its_hooks_whatever_its_status_line_says() {
        let w = World::new();
        let twice = "echo '{}'; echo '{}'";
        for line in ["exit 0", "exit 3", "echo '{}'; exit 3", "echo no JSON", "echo '{} no JSON'", "echo '[1]'", twice] {
            has_status_line(&w, line);
            let its = Coordinator {
                name: "a",
                agent: "a-coord",
                folder: "/code/x",
                mode: "auto",
                role: "r",
                compact: None,
                color: "",
                model: "",
                effort: "",
            };
            let start = coordinator(&its);
            assert!(start.args.iter().any(|arg| arg.contains("bin/guard.sh")), "{line}: {:?}", start.args);
            let shell =
                in_shell(r#"prompt_file=r; agent_coordinator_args "$@""#, &["a", "/code/x", "auto", "", "", "", "", "a-coord"]);
            assert_eq!(start, shell, "{line}");
        }
    }

    #[test]
    fn a_general_session_starts_as_from_the_shell() {
        let _w = World::new();
        for (name, of, base, color) in [("web-general", "web", "main", "theme"), ("a", "b", "", ""), ("a", "b", "x/y", "pink")] {
            let start = general(name, of, "auto", base, color);
            let shell = in_shell(r#"agent_general_args "$@""#, &[name, of, "auto", base, color]);
            assert_eq!(start, shell);
        }
    }

    #[test]
    fn without_its_theme_it_goes_without() {
        let w = World::new();
        w.write(".claude/themes", "a file");
        let start = general("a", "b", "auto", "", "theme");
        let shell = in_shell(r#"agent_general_args a b auto "" theme"#, &[]);
        assert_eq!(start.args, shell.args);
        assert_eq!((start.notes.len(), start.notes.last()), (2, shell.notes.last()));
        assert!(start.notes[0].starts_with("heel: couldn't write Claude's theme: "), "{}", start.notes[0]);
    }

    #[test]
    fn it_goes_on_as_from_the_shell() {
        let script =
            r#"printf '%s\n' "${agent_resume_args[@]}" "$1" "$(agent_resume_command "$1")" "$(agent_found_nothing "$1")""#;
        let mut here = Claude.resumes("a-1").unwrap();
        here.extend([resume_command("a-1"), found_nothing("a-1")]);
        assert_eq!(shell(script, &["a-1"], ""), (true, here.join("\n")));
        // What it's told to take out of the environment is what the shell takes out.
        let names = Claude.not_for_others().join(" ");
        let script = r#"for name in $1 MINE; do export "$name=1"; done; agent_clean_env; for name in $1 MINE; do echo "${!name-gone}"; done"#;
        assert_eq!(shell(script, &[&names], ""), (true, "gone\ngone\n1".to_owned()));
        assert_eq!(shell(r#"echo "$agent_name""#, &[], ""), (true, Claude.name().to_owned()));
    }
}
