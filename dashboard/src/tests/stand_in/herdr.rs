//! A made-up herdr: what its socket answers, and what its command does. For the tests in Rust and in shell, which both only write
//! down what it has, see files.rs. As herdr's own JSON, one after the other:
//!
//! - `workspaces`, `tabs` and `agents`, as it lists them. The label of an agent's pane, its `tokens`, are kept with the agent
//! - `panes`: `pane_id`, `workspace_id`, `tab_id`, `label`, `cwd`, `rect`, `focused`, and what it's told by the tests: what `runs` in it, ""
//!   for a shell at its prompt, the number of that `shell`, what is `typed` there, and with a `pid` Claude, as that process
//! - `other-shells`: the number of the shell in each pane that says none, for a test that looks at real processes. Else it's 100
//! - `screen-<pane>`: what is on its screen. Else there is zsh's prompt, or that in `prompt`, and at the {} what is typed
//!
//! What makes something go wrong, or another way, is a file that is there or not. Each is said where it counts.

use super::files::Files;
use super::said::Said;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

/// More than any computer has: a small one can be anything's, in a container even one of the tests.
const NOBODY: u32 = 99_999_999;

// --- Its socket ---

/// What it answers to a request, None to one that it doesn't know here. What was asked is in `looked`, and what it was told to do in
/// `told`, as the whole request.
pub fn answer(files: &mut Files, request: &Value) -> Option<Value> {
    let (method, params) = (request["method"].as_str().unwrap_or_default(), &request["params"]);
    match method.rsplit('.').next() {
        Some("list" | "get" | "subscribe" | "process_info") => files.add_line("looked", method),
        _ => files.push("told", request.clone()),
    }
    let error = |code: &str, message: &str| Some(json!({"id": "heel", "error": {"code": code, "message": message}}));
    let result = match method {
        // `no-list`: it doesn't list these, such as `agent.list`.
        _ if files.text("no-list").is_some_and(|no| no == method) => return error("internal_error", "not now"),
        "workspace.list" => json!({"workspaces": files.list("workspaces")}),
        "tab.list" => json!({"tabs": files.list("tabs")}),
        "agent.list" => json!({"agents": files.list("agents")}),
        "pane.list" => json!({"panes": panes(files, text(&params["workspace_id"]))}),
        "pane.process_info" => {
            let shell = pane(files, text(&params["pane_id"])).and_then(|pane| pane.get("shell").cloned());
            json!({"process_info": {"shell_pid": shell.unwrap_or(json!(NOBODY))}})
        }
        // The pane that asks is on the screen, unless `hidden` is there.
        "pane.get" => json!({"pane": {"workspace_id": "here", "tab_id": "here:t1"}}),
        "workspace.get" => json!({"workspace": {"focused": !files.has("hidden"), "active_tab_id": "here:t1"}}),
        "workspace.move_block" => {
            let ids: Vec<&str> = params["workspace_ids"].as_array()?.iter().map(text).collect();
            let before = params["before_workspace_id"].as_str();
            if let Err((code, why)) = files.change("workspaces", |all| move_before(all, &ids, before)) {
                return error(code, &why);
            }
            json!({})
        }
        // `refuses`: an older one, that takes nothing for its sidebar.
        "pane.report_metadata" | "workspace.report_metadata" | "agent.view.set" if files.has("refuses") => {
            return error("invalid_request", "unknown variant");
        }
        // `closed`: a pane that was closed a moment ago, and is still in the lists.
        "pane.report_metadata" if files.text("closed").is_some_and(|closed| params["pane_id"] == closed.trim_end()) => {
            return error("pane_not_found", "no such pane");
        }
        "pane.report_metadata"
        | "workspace.report_metadata"
        | "agent.view.set"
        | "agent.focus"
        | "pane.focus"
        | "pane.report_agent_session" => json!({}),
        "events.subscribe" => json!({}),
        _ => return None,
    };
    Some(json!({"id": "heel", "result": result}))
}

/// Before that one, or to the end without one. If not, herdr's code for it, and why.
fn move_before(all: &mut Vec<Value>, ids: &[&str], before: Option<&str>) -> Result<(), (&'static str, String)> {
    let id = |space: &Value| space["workspace_id"].as_str().unwrap_or_default().to_owned();
    if let Some(unknown) = ids.iter().chain(&before).find(|one| !all.iter().any(|space| id(space) == **one)) {
        return Err(("workspace_not_found", format!("workspace {unknown} not found")));
    }
    if ids.is_empty() || before.is_some_and(|before| ids.contains(&before)) {
        return Err(("workspace_move_block_failed", "none to move, or one before itself".to_owned()));
    }
    let (moved, mut rest): (Vec<Value>, _) = all.drain(..).partition(|space| ids.contains(&id(space).as_str()));
    let at = rest.iter().position(|space| Some(id(space).as_str()) == before).unwrap_or(rest.len());
    let in_order = ids.iter().filter_map(|one| moved.iter().find(|space| id(space) == *one).cloned());
    rest.splice(at..at, in_order);
    *all = rest;
    Ok(())
}

// --- Its command ---

/// What it does with those words, None if it doesn't know them here. Each call is in `calls`.
pub fn run(files: &mut Files, args: &[&str]) -> Option<Said> {
    let word = |at: usize| args.get(at).copied().unwrap_or_default();
    let named = |name: &str| option(args, name);
    files.add_line("calls", &format!("herdr {}", args.join(" ")));
    // `herdr-says`: a command that ends like that first, then its status, and what it says in the rest.
    let odd = files.text("herdr-says").unwrap_or_default();
    if let Some((status, words)) =
        odd.split_once('\n').filter(|odd| args.join(" ").ends_with(odd.0)).and_then(|odd| odd.1.split_once('\n'))
    {
        let status = status.parse().ok()?;
        return Some(if status == 0 { Said::text(words) } else { Said::fails(status, words.trim_end()) });
    }
    let compacts = |name: &str| ["CLAUDE_CODE_IDLE_COMPACT", "CLAUDE_CODE_AUTO_COMPACT"].iter().any(|one| name.starts_with(one));
    for (name, value) in files.set().into_iter().filter(|(name, _)| compacts(name)) {
        files.add_line("compact-env", &format!("{} {} {name}={value}", word(0), word(1)));
    }
    let id = word(2);
    match (word(0), word(1)) {
        // --- Workspaces, tabs and worktrees ---
        // `herdr-down`: it doesn't run yet.
        ("workspace", "list") if files.has("herdr-down") => Said::fails(1, "herdr isn't running"),
        ("workspace", "list") => listed(files, "workspaces"),
        ("tab", "list") => listed(files, "tabs"),
        ("workspace", "create") => created(files, named("--cwd"), named("--label"), &common),
        ("tab", "create") => created(files, named("--cwd"), "", &common),
        ("tab", "rename") if files.has("tab-rename-fails") => Said::fails(1, ""),
        ("tab", "rename") => {
            files.change("tabs", |tabs| each(tabs, "tab_id", id, |tab| tab["label"] = json!(word(3))));
            Said::json(&json!({}))
        }
        ("worktree", "list") => {
            Said::json(&json!({"result": {"worktrees": [{"is_linked_worktree": false, "open_workspace_id": "wMain"}]}}))
        }
        ("worktree", "create") => {
            let (cwd, branch) = (or(named("--cwd"), "."), named("--branch"));
            let path = match named("--path") {
                "" => format!("{}/worktrees/{branch}", files.folder().display()),
                path => path.to_owned(),
            };
            match git(files, &["-C", cwd, "worktree", "add", "-q", "-b", branch, &path, named("--base")]) {
                Ok(_) => created(files, &path, named("--label"), &common),
                Err(words) => Said::fails(1, &words),
            }
        }
        ("worktree", "open") => {
            let of = format!("branch refs/heads/{}", named("--branch"));
            let trees = git(files, &["-C", named("--cwd"), "worktree", "list", "--porcelain"]).unwrap_or_default();
            let its = trees.split("\n\n").find(|tree| tree.lines().any(|line| line == of));
            let Some(path) = its.and_then(|tree| tree.lines().next()?.strip_prefix("worktree ")) else {
                return Some(Said::fails(1, ""));
            };
            files.put("lists-new", ""); // resume has to find it
            created(files, path, named("--label"), &common)
        }
        // Its workspace closes with it.
        ("worktree", "remove") => {
            let spaces = files.list("workspaces");
            let its = spaces.iter().find(|space| space["workspace_id"] == named("--workspace"));
            let Some(path) = its.and_then(|space| space["worktree"]["checkout_path"].as_str()) else {
                return Some(Said::fails(1, ""));
            };
            let force: &[&str] = if word(4).is_empty() { &[] } else { &[word(4)] };
            match git(files, &[&["worktree", "remove", path], force].concat()) {
                Ok(_) => {
                    files.change("workspaces", |all| all.retain(|space| space["worktree"]["checkout_path"] != path));
                    Said::nothing()
                }
                Err(words) => Said::fails(1, &words),
            }
        }

        // --- Panes ---
        ("pane", "list") => Said::json(&json!({"result": {"panes": panes(files, named("--workspace"))}})),
        // `scrolled`: how far up somebody has gone there, and `scrollback` how far one can.
        ("pane", "get") => match pane(files, id) {
            Some(mut pane) => {
                let first = |names: &[&str]| names.iter().map(|name| &pane[*name]).find(|one| !one.is_null()).cloned();
                let (from, most) = (first(&["scrolled"]), first(&["scrolled", "scrollback"]));
                let (from, most) = (from.unwrap_or(json!(0)), most.unwrap_or(json!(0)));
                let focused = pane["focused"] == true;
                pane["focused"] = json!(focused);
                pane["scroll"] = json!({"offset_from_bottom": from, "max_offset_from_bottom": most});
                Said::json(&json!({"result": {"pane": pane}}))
            }
            None => Said::fails(1, ""),
        },
        ("pane", "split") => split(files, args),
        ("pane", "rename") if files.has("rename-fails") => Said::fails(1, ""),
        ("pane", "rename") => on_pane(files, id, |pane| pane["label"] = json!(word(3))),
        ("pane", "run") => on_pane(files, id, |pane| pane["runs"] = json!(word(3))),
        ("pane", "send-text") => on_pane(files, id, |pane| pane["typed"] = json!(format!("{}{}", text(&pane["typed"]), word(3)))),
        // An agent's name goes with its pane, and the focus to another one.
        ("pane", "close") => {
            files.change("panes", |panes| {
                let had_focus = panes.iter().any(|pane| pane["pane_id"] == id && pane["focused"] == true);
                panes.retain(|pane| pane["pane_id"] != id);
                if let Some(last) = panes.last_mut().filter(|_| had_focus) {
                    last["focused"] = json!(true);
                }
            });
            files.change("agents", |agents| agents.retain(|agent| agent["pane_id"] != id));
            Said::nothing()
        }
        ("pane", "swap") => {
            let (one, other) = (named("--source-pane"), named("--target-pane"));
            files.change("panes", |panes| {
                let at =
                    |id: &str| panes.iter().find(|pane| pane["pane_id"] == id).map_or(Value::Null, |pane| pane["rect"].clone());
                let (first, second) = (at(one), at(other));
                each(panes, "pane_id", one, |pane| pane["rect"] = second.clone());
                each(panes, "pane_id", other, |pane| pane["rect"] = first.clone());
                panes.iter_mut().for_each(|pane| pane["focused"] = json!(pane["pane_id"] == one));
            });
            Said::nothing()
        }
        ("pane", "layout") => layout(files, named("--pane")),
        ("pane", "process-info") => processes(files, named("--pane")),
        ("pane", "read") => match (screen(files, id), pane(files, id)) {
            (Some(screen), _) => screen,
            (None, Some(pane)) => {
                let prompt = files.text("prompt").unwrap_or("me@mac DIR % {}".to_owned());
                let folder = text(&pane["cwd"]).rsplit('/').next().unwrap_or_default();
                let shown = prompt.trim_end_matches('\n').replace("DIR", folder).replace("{}", text(&pane["typed"]));
                Said::text(&format!("{shown}\n"))
            }
            (None, None) => Said::nothing(),
        },
        // `no-labels`: an older one, that knows no labels.
        ("pane", "report-metadata") if files.has("no-labels") => Said::fails(2, "unknown option"),
        ("pane", "report-metadata") => {
            let (set, clear) = (named("--token"), named("--clear-token"));
            if !set.is_empty() && named("--ttl-ms").parse::<u64>().unwrap_or(0) == 0 {
                return Some(Said::fails(1, "")); // a label must not stay for ever
            }
            files.change("agents", |agents| {
                each(agents, "pane_id", id, |agent| match set.split_once('=') {
                    Some((name, value)) => agent["tokens"][name] = json!(value),
                    None => drop(agent["tokens"].as_object_mut().map(|tokens| tokens.remove(clear))),
                });
            });
            Said::nothing()
        }

        // --- Agents ---
        ("agent", "list") => listed(files, "agents"),
        ("agent", "get") => match agent(files, id) {
            Some(agent) => Said::json(&json!({"result": {"agent": agent}})),
            None => Said::fails(1, ""),
        },
        ("agent", "read") => {
            agent(files, id).and_then(|agent| screen(files, text(&agent["pane_id"]))).unwrap_or_else(Said::nothing)
        }
        ("agent", "wait") => wait(files, id, args),
        ("agent", "start") => start(files, id),
        ("agent", "prompt") => prompt(files, id, word(3)),
        // Esc closes a question, unless `esc-fails` says how many presses do nothing. Something else may come up meanwhile: `next-screen`.
        ("agent", "send-keys") => {
            let left = files.text("esc-fails").and_then(|left| left.trim().parse::<u32>().ok()).unwrap_or(0);
            if left == 0 {
                files.change("agents", |agents| each(agents, "name", id, |agent| agent["agent_status"] = json!("idle")));
                return Some(Said::nothing());
            }
            files.put("esc-fails", &format!("{}\n", left - 1));
            if let (Some(screen), Some(agent)) = (files.text("next-screen"), agent(files, id)) {
                files.remove("next-screen");
                files.put(&format!("screen-{}", text(&agent["pane_id"])), &screen);
            }
            Said::nothing()
        }
        ("agent", "focus") | ("notification", "show") | ("pane", "report-agent-session") => Said::nothing(),

        // --- herdr itself ---
        // The config that it was asked about is kept in `checked`. `config-problem` is what it finds wrong. The real one says ok to a
        // file that isn't there. Here that fails, as it's a mistake in the script.
        ("config", "check") => {
            if let Some(config) = files.set().get("HERDR_CONFIG_PATH") {
                match fs::read_to_string(config) {
                    Ok(text) => files.put("checked", &text),
                    Err(error) => return Some(Said::fails(1, &format!("{config}: {error}"))),
                }
            }
            match files.text("config-problem") {
                Some(problem) => Said { out: problem, words: String::new(), status: 1 },
                None => Said::text("config: ok\n"),
            }
        }
        ("integration", "status") => {
            let claude = if files.has("no-integration") { "not installed" } else { "current (v11)" };
            let home = files.set().remove("HOME").unwrap_or_default();
            Said::text(&format!("pi: not installed (x)\nclaude: {claude} ({home}/.claude/hooks/herdr-agent-state.sh)\n"))
        }
        // Another session of herdr, where `agents-elsewhere` run.
        ("--session", "default") if args[2..] == ["agent", "list"] => {
            Said::json(&json!({"result": {"agents": files.list("agents-elsewhere")}}))
        }
        // `reload`: what it says in place of `applied`, and `reload-session` the same for the one that is asked by its name.
        ("server", "reload-config") => reload(files.text("reload")),
        ("--session", "default") if args[2..] == ["server", "reload-config"] => reload(files.text("reload-session")),
        ("--session", "default") | ("plugin", "pane") => Said::nothing(),
        ("--skill", "") => Said::text("skill\n"),
        ("session", "list") if files.has("no-sessions") => Said::fails(2, "error: unrecognized subcommand 'session'"),
        // `sessions`: that, in place of one that runs and one that doesn't.
        ("session", "list") if files.has("sessions") => Said::text(&files.text("sessions").unwrap_or_default()),
        ("session", "list") => {
            Said::json(&json!({"sessions": [{"name": "default", "running": true}, {"name": "old", "running": false}]}))
        }
        // `plugins`: their ids, one per line.
        ("plugin", "list") => {
            let plugins = files.text("plugins").unwrap_or_default();
            let plugins: Vec<Value> = plugins.lines().map(|id| json!({"plugin_id": id})).collect();
            Said::json(&json!({"result": {"plugins": plugins}}))
        }
        ("plugin", "uninstall") => {
            let plugins = files.text("plugins").unwrap_or_default();
            files.put("plugins", &plugins.lines().filter(|one| *one != id).map(|one| format!("{one}\n")).collect::<String>());
            Said::nothing()
        }
        // `no-start`: it's gone again right away.
        ("server", "") if files.has("no-start") => Said::nothing(),
        ("server", "") if !files.has("herdr-down") => Said::fails(1, "error: herdr server is already running"),
        ("server", "") => {
            files.remove("herdr-down");
            Said::nothing()
        }
        ("server", "stop") => {
            files.put("herdr-down", "");
            Said::nothing()
        }
        ("", "") => Said::text("herdr opened\n"),
        _ => return None,
    }
    .into()
}

/// Those of that workspace, or of all if it's "". Without `panes`, each has one, called like it.
fn panes(files: &Files, space: &str) -> Vec<Value> {
    if !files.has("panes") {
        return vec![json!({"pane_id": space})];
    }
    files.list("panes").into_iter().filter(|pane| space.is_empty() || pane["workspace_id"] == space).collect()
}

/// herdr reads its config again. `down`: it doesn't run. `old`: it's another version than the one that asks. It ends well with any other.
fn reload(says: Option<String>) -> Said {
    match says.as_deref() {
        Some("down") => {
            let error = json!({"code": "server_not_running", "message": "no herdr server is running at herdr.sock"});
            Said::fails(1, &json!({"id": "cli:server:reload-config", "error": error}).to_string())
        }
        Some("old") => {
            let error = json!({"code": "protocol_mismatch", "message": "restart the Herdr server"});
            Said::fails(1, &json!({"id": "cli:server:reload-config", "error": error}).to_string())
        }
        status => {
            let result = json!({"diagnostics": [], "status": status.unwrap_or("applied"), "type": "config_reload"});
            Said::json(&json!({"id": "cli:server:reload-config", "result": result}))
        }
    }
}

fn listed(files: &Files, what: &str) -> Said {
    Said::json(&json!({"result": {what: files.list(what)}}))
}

/// The git folder of the one that is there, if it's one of git. In the made-up world a new workspace that isn't a worktree is in none.
fn common(files: &Files, path: &str) -> Option<String> {
    if files.is_made_up() {
        return None;
    }
    git(files, &["-C", path, "rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()
}

/// A new workspace or tab there. With `lists-new` it's a workspace w-<label>, which is listed from then on. Its tab has herdr's own
/// name. Each new one is the same pane and tab here. `checkout` has the one that it says, if that isn't the folder.
pub fn created(files: &mut Files, path: &str, label: &str, common: &dyn Fn(&Files, &str) -> Option<String>) -> Said {
    let mut space = "wNew".to_owned();
    if files.has("lists-new") {
        space = format!("w-{label}");
        let mut new = json!({"workspace_id": space, "label": label});
        if let Some(key) = common(files, path) {
            let key = key.trim_end();
            new["worktree"] =
                json!({"is_linked_worktree": key != format!("{path}/.git"), "repo_key": key, "checkout_path": path});
        }
        files.change("workspaces", |spaces| spaces.push(new));
    }
    files.change("tabs", |tabs| {
        tabs.retain(|tab| tab["tab_id"] != "wNew:t1");
        tabs.push(json!({"workspace_id": space, "tab_id": "wNew:t1", "number": 1, "label": "1"}));
    });
    files.change("panes", |panes| {
        if !panes.iter().any(|pane| pane["pane_id"] == "pNew") {
            panes.push(new_pane("pNew", &space, "wNew:t1", path, &json!({"x": 0, "y": 0, "width": 300, "height": 80})));
        }
    });
    let checkout = files.text("checkout").unwrap_or(path.to_owned());
    Said::json(&json!({"result": {"root_pane": {"pane_id": "pNew"}, "tab": {"tab_id": "tNew"},
        "workspace": {"workspace_id": space, "worktree": {"checkout_path": checkout}}}}))
}

fn new_pane(id: &str, space: &str, tab: &str, cwd: &str, rect: &Value) -> Value {
    json!({"pane_id": id, "workspace_id": space, "tab_id": tab, "label": null, "cwd": cwd, "runs": "", "rect": rect})
}

/// The panes that it opens are p1, p2 and so on. The split with the number in `split-fails` fails. With `split-focus` it gets the focus
/// all the same, and with `split-runs` its shell is still starting.
fn split(files: &mut Files, args: &[&str]) -> Said {
    let calls = files.text("calls").unwrap_or_default();
    let mut n = calls.lines().filter(|line| line.starts_with("herdr pane split")).count();
    if files.text("split-fails").is_some_and(|fails| fails.trim() == n.to_string()) {
        return Said::fails(1, "no room");
    }
    let (focus, runs) = (files.has("split-focus"), if files.has("split-runs") { "starting" } else { "" });
    let ratio: f64 = option(args, "--ratio").parse().unwrap_or(0.5);
    let new = files.change("panes", |panes| {
        while panes.iter().any(|pane| pane["pane_id"] == format!("p{n}")) {
            n += 1;
        }
        let id = format!("p{n}");
        let old = panes.iter_mut().find(|pane| pane["pane_id"] == args[2])?;
        let (mut kept, mut rest) = (old["rect"].clone(), old["rect"].clone());
        if kept.is_null() {
            kept = json!({"x": 0, "y": 0, "width": 300, "height": 80});
            rest = kept.clone();
        }
        let (at, size) = if option(args, "--direction") == "down" { ("y", "height") } else { ("x", "width") };
        let (from, all) = (kept[at].as_i64()?, kept[size].as_i64()?);
        let part = (all as f64 * ratio).floor() as i64;
        kept[size] = json!(part);
        (rest[at], rest[size]) = (json!(from + part), json!(all - part));
        old["rect"] = kept;
        let mut new = new_pane(&id, text(&old["workspace_id"]), text(&old["tab_id"]), option(args, "--cwd"), &rest);
        new["runs"] = json!(runs);
        panes.push(new);
        if focus {
            panes.iter_mut().for_each(|pane| pane["focused"] = json!(pane["pane_id"] == id));
        }
        Some(id)
    });
    match new {
        Some(id) => Said::json(&json!({"result": {"pane": {"pane_id": id}}})),
        None => Said::fails(1, ""),
    }
}

/// `zoomed`: whether one pane has the whole tab just now.
fn layout(files: &Files, id: &str) -> Said {
    let Some(asked) = pane(files, id) else { return Said::nothing() };
    let its: Vec<Value> = files.list("panes").into_iter().filter(|pane| pane["tab_id"] == asked["tab_id"]).collect();
    let ends = |pane: &Value| Some(pane["rect"]["x"].as_i64()? + pane["rect"]["width"].as_i64()?);
    let focused = its.iter().find(|pane| pane["focused"] == true).map(|pane| &pane["pane_id"]);
    Said::json(&json!({"result": {"layout": {
        "zoomed": files.has("zoomed"),
        "area": {"width": its.iter().filter_map(ends).max()},
        "focused_pane_id": focused,
        "panes": its,
    }}}))
}

/// A pane with a `pid` runs Claude with its `argv`, as that process, and is a shell once that is gone. `no-front`: the pane that it can't
/// tell this of, as before it has started it. Of one that is `unnamed` it doesn't say what runs there.
fn processes(files: &mut Files, id: &str) -> Said {
    if files.text("no-front").is_some_and(|no| no.trim_end() == id) {
        return Said::nothing();
    }
    let Some(mut pane) = pane(files, id) else { return Said::nothing() };
    let other = files.text("other-shells").and_then(|process| process.trim().parse::<i64>().ok()).unwrap_or(100);
    let shell = if pane["shell"].is_null() { json!(other) } else { pane["shell"].clone() };
    if let Some(pid) = pane["pid"].as_i64() {
        if files.runs(pid) {
            return Said::json(&json!({"result": {"process_info": {"shell_pid": shell, "foreground_process_group_id": pid,
                "foreground_processes": [{"pid": 300, "name": "caffeinate", "argv": ["caffeinate"]},
                    {"pid": pid, "name": "2.1", "argv": pane["argv"], "cwd": pane["cwd"]}]}}}));
        }
        pane.as_object_mut().map(|pane| pane.remove("pid"));
        files.change("panes", |panes| each(panes, "pane_id", id, |one| *one = pane.clone()));
    }
    let (group, front) = match text(&pane["runs"]) {
        "" => (shell.clone(), json!({"pid": shell, "name": "zsh", "cmdline": "-zsh", "cwd": pane["cwd"]})),
        runs => (json!(200), json!({"pid": 200, "name": "Python", "cmdline": runs, "cwd": pane["cwd"]})),
    };
    let all = if pane["unnamed"] == true { json!([]) } else { json!([front]) };
    Said::json(&json!({"result": {"process_info": {"shell_pid": shell, "foreground_process_group_id": group,
        "foreground_processes": all}}}))
}

/// Without --until, its turn is over at once. With it, one that is in such a state already returns at once. Else a prompt just sent
/// (--timeout) times out, and a wait for its next turn ends with the status in `next-status`, or it's gone by then. A script in
/// `meanwhile` runs once, as what happens during a wait with --until that would time out.
fn wait(files: &mut Files, name: &str, args: &[&str]) -> Said {
    kill_after(files, "wait");
    let now = agent(files, name).map(|agent| text(&agent["agent_status"]).to_owned()).unwrap_or_default();
    let is_so = args.windows(2).any(|words| words[0] == "--until" && words[1] == now);
    if is_so || !args.contains(&"--until") {
        return Said::nothing();
    }
    if args.contains(&"--timeout") {
        if let Some(meanwhile) = files.text("meanwhile") {
            files.remove("meanwhile");
            files.put("meanwhile.ran", &meanwhile);
            files.only_in_shell();
            let _ = Command::new("bash").arg("-c").arg(meanwhile).status();
        }
        return Said::fails(1, "");
    }
    let next = files.text("next-status");
    files.change("agents", |agents| match &next {
        Some(status) => each(agents, "name", name, |agent| agent["agent_status"] = json!(status.trim_end())),
        None => agents.retain(|agent| agent["name"] != name),
    });
    if next.is_some() {
        Said::nothing()
    } else {
        Said::fails(1, "")
    }
}

/// `start-errors`: one line for each start that fails. With `leads-run` it's listed from then on, idle, in the workspace that `lists-new`
/// gave its worktree.
fn start(files: &mut Files, name: &str) -> Said {
    let letters = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-';
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || name.len() > 32 || !name.bytes().all(letters) {
        return Said::fails(1, &format!("not a herdr name: {name}"));
    }
    let errors = files.text("start-errors").unwrap_or_default();
    if let Some(first) = errors.lines().next() {
        files.put("start-errors", errors.split_once('\n').map_or("", |(_, rest)| rest));
        return Said::fails(1, first);
    }
    if files.has("leads-run") {
        let at = format!("w-{name}");
        let tree = files
            .list("workspaces")
            .iter()
            .find(|space| space["workspace_id"] == at)
            .map(|space| space["worktree"]["checkout_path"].clone());
        let new = json!({"workspace_id": at, "pane_id": format!("p-{name}"), "name": name, "agent_status": "idle", "cwd": tree});
        files.change("agents", |agents| agents.push(new));
    }
    Said::json(&json!({}))
}

/// `prompt-fails`: it asks something just now, and herdr says so from then on if there is `blocked` in it. With `leads-run` the agent works from then on, and keeps its own record of that prompt, as
/// Claude Code writes it.
fn prompt(files: &mut Files, name: &str, said: &str) -> Said {
    if let Some(how) = files.text("prompt-fails") {
        if how == "blocked" {
            files.change("agents", |agents| each(agents, "name", name, |agent| agent["agent_status"] = json!("blocked")));
        }
        return Said::fails(1, "agent_blocked");
    }
    if files.has("leads-run") {
        files.change("agents", |agents| each(agents, "name", name, |agent| agent["agent_status"] = json!("working")));
        // Around a test in Rust, the home folder and the time are that of its world, which calls `records` itself.
        if let Some(home) = files.set().get("HOME") {
            let now = Command::new("/bin/date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]).output().expect("no date");
            records(files, Path::new(home), name, said, String::from_utf8_lossy(&now.stdout).trim_end());
        }
    }
    kill_after(files, "prompt");
    Said::json(&json!({}))
}

/// The agent of that name keeps a record of what it was told, if its workspace is listed.
pub fn records(files: &Files, home: &Path, name: &str, said: &str, now: &str) {
    let spaces = files.list("workspaces");
    let mut its = spaces.iter().filter(|space| space["label"] == name);
    let Some(path) = its.find_map(|space| space["worktree"]["checkout_path"].as_str()) else { return };
    let folder: String = path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let folder = home.join(".claude/projects").join(folder);
    let line = json!({"type": "user", "timestamp": now, "cwd": path, "message": {"role": "user", "content": said}});
    fs::create_dir_all(&folder).expect("can't make the folder of its log");
    let mut log = fs::read_to_string(folder.join("one.jsonl")).unwrap_or_default();
    log.push_str(&format!("{line}\n"));
    fs::write(folder.join("one.jsonl"), log).expect("can't write its log");
}

/// `kill-after`: with that word in it, whoever ran this is killed right then.
fn kill_after(files: &mut Files, word: &str) {
    if files.text("kill-after").is_some_and(|after| after.trim_end() == word) {
        files.remove("kill-after");
        files.only_in_shell();
        // SAFETY: the script that called this, as nothing is between the two.
        unsafe { libc::kill(libc::getppid(), libc::SIGKILL) };
    }
}

// --- What these need ---

/// The value after that word, "" without it.
fn option<'a>(args: &[&'a str], name: &str) -> &'a str {
    args.windows(2).find(|words| words[0] == name).map_or("", |words| words[1])
}

fn or<'a>(text: &'a str, other: &'a str) -> &'a str {
    if text.is_empty() {
        other
    } else {
        text
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn pane(files: &Files, id: &str) -> Option<Value> {
    files.list("panes").into_iter().find(|pane| pane["pane_id"] == id)
}

fn agent(files: &Files, name: &str) -> Option<Value> {
    files.list("agents").into_iter().find(|agent| agent["name"] == name)
}

/// What is on the screen of that pane, None if the test has said nothing of it. One that is no file can't be read.
fn screen(files: &Files, pane: &str) -> Option<Said> {
    let name = format!("screen-{pane}");
    let read = || files.text(&name).map_or_else(|| Said::fails(1, "it can't be read"), |screen| Said::text(&screen));
    files.has(&name).then(read)
}

/// Change each one that has that there.
fn each(all: &mut [Value], what: &str, is: &str, change: impl Fn(&mut Value)) {
    all.iter_mut().filter(|one| one[what] == is).for_each(change);
}

fn on_pane(files: &mut Files, id: &str, change: impl Fn(&mut Value)) -> Said {
    if pane(files, id).is_none() {
        return Said::fails(1, "pane_not_found");
    }
    files.change("panes", |panes| each(panes, "pane_id", id, change));
    Said::nothing()
}

/// The real git. What it says, or what it says went wrong.
fn git(files: &Files, args: &[&str]) -> Result<String, String> {
    let done = files.git().args(args).output().map_err(|error| error.to_string())?;
    let text = |out: &[u8]| String::from_utf8_lossy(out).into_owned();
    if done.status.success() {
        Ok(text(&done.stdout))
    } else {
        Err(text(&done.stderr))
    }
}
