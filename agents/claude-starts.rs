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
    use crate::world::World;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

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

    /// Its --settings, taken out of what it's started with.
    fn settings_of(start: &mut Start) -> Value {
        let at = start.args.iter().position(|arg| arg == "--settings").unwrap() + 1;
        serde_json::from_str(&std::mem::replace(&mut start.args[at], "{}".to_owned())).unwrap()
    }

    /// The hook of that script here, for so many seconds.
    fn runs(name: &str, seconds: u32) -> Value {
        json!({"type": "command", "command": format!("'{}/{name}'", crate::clone().display()), "timeout": seconds})
    }

    /// What wakes a coordinator or a general session after a restart.
    fn wakes() -> Value {
        json!([{"hooks": [{
            "type": "command",
            "command": format!("'{}/skills/heel-watch/hook.sh' begun", crate::clone().display()),
            "timeout": 180,
            "asyncRewake": true,
            "rewakeSummary": "Heel: herdr was restarted, so this goes on",
        }]}])
    }

    /// Those of a coordinator that has nothing special, and no status line.
    fn plain_coordinator(agent: &str) -> Value {
        let (guard, on) = (runs("bin/guard.sh", 10), json!([{"hooks": [runs("skills/heel-watch/hook.sh", 20)]}]));
        json!({
            "enableArtifact": false,
            "permissions": lighter()["permissions"],
            "skillOverrides": lighter()["skillOverrides"],
            "env": {"HEEL_REVIEW_HOOK": "1", "TURN_START": format!(r#"["heel","resume","{agent}","--back","<conversation>"]"#)},
            "hooks": {
                "PreToolUse": [{"matcher": "Bash|Monitor|Edit|Write|NotebookEdit", "hooks": [guard]}],
                "UserPromptSubmit": [{"hooks": [guard]}],
                "SubagentStop": on, "Stop": on, "StopFailure": on, "Interrupt": on, "SessionEnd": on,
                "PostToolUse": [{"matcher": "TaskStop", "hooks": [runs("skills/heel-watch/hook.sh", 20)]}],
                "SessionStart": wakes(),
            },
        })
    }

    const PLAIN: Coordinator = Coordinator {
        name: "a",
        agent: "a-coord",
        folder: "/code/x",
        mode: "auto",
        role: "/the role",
        compact: None,
        color: "",
        model: "",
        effort: "",
    };

    #[test]
    fn a_coordinator_starts_with_all_that_its_project_says() {
        let w = World::new();
        has_status_line(&w, ITS_LINE);
        let args = |name: &str, mode: &str, more: &[&str]| {
            let args = ["--remote-control", name, "--name", name, "--permission-mode", mode];
            words(&[&args, &["--append-system-prompt-file", "/the role", "--settings", "{}"][..], more].concat())
        };
        let compacts = |at: u64| json!({"autoCompactWindow": at, "env": {"CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS": at.to_string()}});
        let mut with_all = compacts(150_000);
        merge(&mut with_all, json!({"theme": "custom:heel-theme", "maxProseWidth": 90}));
        for (its, args, more) in [
            (PLAIN, args("a", "auto", &[]), json!({})),
            (
                Coordinator {
                    name: "web-coord",
                    agent: "web-coord",
                    mode: "acceptEdits",
                    compact: Some(150_000),
                    color: "theme",
                    model: "opus",
                    effort: "high",
                    ..PLAIN
                },
                args("web-coord", "acceptEdits", &["--model", "opus", "--effort", "high"]),
                with_all,
            ),
            (
                Coordinator { mode: "manual", compact: Some(100_000), color: "off", effort: "max", ..PLAIN },
                args("a", "manual", &["--effort", "max"]),
                compacts(100_000),
            ),
        ] {
            let mut start = coordinator(&its);
            let mut settings = plain_coordinator(its.agent);
            merge(&mut settings, json!({"statusLine": {"padding": 1, "type": "command", "command": "/code/x"}}));
            merge(&mut settings, more);
            assert_eq!(settings_of(&mut start), settings);
            assert_eq!((start.args, start.notes), (args, vec![]));
        }
    }

    #[test]
    fn a_coordinator_goes_without_what_its_role_never_uses() {
        let its = lighter();
        let deny = "Workflow, ReportFindings, ScheduleWakeup, Agent(claude-code-guide), Agent(statusline-setup), Agent(Plan)";
        assert_eq!(its["permissions"], json!({"deny": deny.split(", ").collect::<Vec<_>>()}));
        let its_own = "claude-api claude-approvals claude-in-chrome code-review dataviz eval-builder fewer-permission-prompts init \
                       keybindings-help loop plugin-authoring run schedule security-review ship-local simplify steward update-config \
                       workflow-authoring";
        let of_the_site = "android-widget-builder built-in-browser chrome-browser computer-use deep-research docs docx \
                           google-workspace import-memory iphone-widget-builder morning pdf pptx skill-creator xlsx";
        let of_the_site = of_the_site.split(' ').map(|name| format!("anthropic-skills:{name}"));
        let skills: Map<String, Value> =
            its_own.split(' ').map(str::to_owned).chain(of_the_site).map(|name| (name, json!("name-only"))).collect();
        assert_eq!(its["skillOverrides"], Value::Object(skills));
    }

    #[test]
    fn a_coordinator_has_its_hooks_whatever_its_status_line_says() {
        let w = World::new();
        let twice = "echo '{}'; echo '{}'";
        for line in ["exit 0", "exit 3", "echo '{}'; exit 3", "echo no JSON", "echo '{} no JSON'", "echo '[1]'", twice] {
            has_status_line(&w, line);
            let mut start = coordinator(&PLAIN);
            assert_eq!(settings_of(&mut start), plain_coordinator("a-coord"), "{line}");
        }
    }

    #[test]
    fn a_general_session_knows_its_coordinator_and_how_to_keep_up() {
        let _w = World::new();
        let update = " You run in your own worktree, which falls behind: before you answer about the code, bring it up to date by running: git fetch -q && git merge --ff-only origin/main.";
        let look = json!({"theme": "custom:heel-theme", "maxProseWidth": 90});
        let pink = "heel: Message color in the project's settings isn't off or theme: pink. Going without";
        for (name, of, base, color, update, look, notes) in [
            ("web-general", "web", "main", "theme", update, look, vec![]),
            ("a", "b", "", "", "", json!({}), vec![]),
            ("a", "b", "", "pink", "", json!({}), vec![pink.to_owned()]),
        ] {
            let mut start = general(name, of, "manual", base, color);
            let mut settings = json!({
                "env": {"TURN_START": format!(r#"["heel","resume","{of}-general","--back","<conversation>"]"#)},
                "hooks": {"Stop": [{"hooks": [runs("skills/heel-watch/hook.sh", 20)]}], "SessionStart": wakes()},
            });
            merge(&mut settings, look);
            assert_eq!(settings_of(&mut start), settings);
            let role = format!(
                "You are the general session for {of}, for the user's questions and research from the phone: about the project or not. \
                 Answer and look things up yourself.{update} Don't change the project's files: anything to build or fix goes to the \
                 coordinator, the Claude session named {of}, which you reach with ListAgents and SendMessage. Keep replies short."
            );
            let args = ["--remote-control", name, "--name", name, "--permission-mode", "manual"];
            let args = words(&[&args, &["--append-system-prompt", &role, "--settings", "{}"][..]].concat());
            assert_eq!((start.args, start.notes), (args, notes));
        }
    }

    #[test]
    fn without_its_theme_it_goes_without() {
        let w = World::new();
        w.write(".claude/themes", "a file");
        let start = general("a", "b", "auto", "", "theme");
        assert_eq!(start.args, general("a", "b", "auto", "", "").args);
        assert!(start.notes[0].starts_with("heel: couldn't write Claude's theme: "), "{}", start.notes[0]);
        let why = "heel: the theme for Message color isn't there, so going without: in a terminal, run Heel's install.sh again";
        assert_eq!(start.notes[1..], [why]);
    }

    #[test]
    fn it_goes_on_by_the_id_of_its_conversation() {
        assert_eq!(Claude.resumes("a-1").unwrap(), ["--resume", "a-1"]);
        assert_eq!(resume_command("a-1"), "claude --resume a-1");
        assert_eq!(found_nothing("a-1"), "No conversation found with session ID: a-1");
    }
}
