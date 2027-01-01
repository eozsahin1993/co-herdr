//! herdr: what it lists and does, who sits at it, and what its config asks for, but for its theme: see colors.rs. It's asked over
//! its socket, which costs far less than starting `herdr`, and with its command where that doesn't answer.

use super::{end_within, run, says, set, End, Failed, Group, Result, Why, LIMIT};
use crate::shared::agent::Agent;
use crate::shared::pane::{Layout, Pane, Rect};
use crate::shared::topic::{Herd, Space, Tab};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use std::{env, fs};

pub fn socket() -> Option<String> {
    set("HERDR_SOCKET_PATH")
}

pub fn pane() -> Option<String> {
    set("HERDR_PANE_ID")
}

/// The workspace that this pane is in.
pub fn space() -> Option<String> {
    set("HERDR_WORKSPACE_ID")
}

/// Whether this runs in one of its panes.
pub fn is_there() -> bool {
    set("HERDR_ENV").as_deref() == Some("1")
}

/// One that this program began, and whether it's gone again. It is at once if there was one already.
pub struct Begun(Box<dyn FnMut() -> bool>);

/// Starts it in the background, at home, where it goes on when this terminal closes. It takes a moment until it answers.
pub fn begins() -> Result<Begun> {
    let args = ["server"];
    if cfg!(test) {
        let is_gone = run("herdr", &args).is_err(); // the made-up one
        return Ok(Begun(Box::new(move || is_gone)));
    }
    let mut its = super::beside::outlives_in(Some(&crate::home()), Path::new("/dev/null"), "herdr", &args)?;
    Ok(Begun(Box::new(move || its.is_over())))
}

impl Begun {
    /// Ends it, with all that runs in it. Never another one, which herdr's own command would end too.
    pub fn ends(mut self) {
        if !self.0() {
            let _ = run("herdr", &["server", "stop"]);
        }
    }
}

/// This program becomes herdr, in this terminal. Gives why that failed: else it never returns.
pub fn takes_over() -> Failed {
    super::go_on_as("herdr", &[])
}

/// Whether this runs in the tab of a worker, where start-worker.sh has herdr set that.
pub fn is_workers() -> bool {
    set("HEEL_WORKER").is_some()
}

/// Who sets the labels, as herdr knows them.
const LABELS: &str = "heel-review";

/// A connection with that request sent.
pub fn connect(line: &str) -> io::Result<UnixStream> {
    let mut herdr = UnixStream::connect(socket().ok_or(io::ErrorKind::NotFound)?)?;
    herdr.set_read_timeout(Some(Duration::from_secs(2)))?;
    herdr.set_write_timeout(Some(Duration::from_secs(2)))?;
    herdr.write_all(format!("{line}\n").as_bytes())?;
    Ok(herdr)
}

/// herdr's answer to one request, as it is.
pub fn tell(request: &str) -> io::Result<String> {
    if super::within(super::DAY).is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    #[cfg(test)]
    if let Some(answer) = crate::world::herdr_answers(request) {
        return answer;
    }
    let mut answer = String::new();
    BufReader::new(connect(request)?).read_line(&mut answer)?;
    Ok(answer)
}

pub fn request(method: &str, params: Value) -> String {
    json!({"id": "heel", "method": method, "params": params}).to_string()
}

/// What its socket answers to one request.
pub fn ask(method: &str, params: Value) -> Result<Value> {
    tell(&request(method, params))
        .map_err(|error| Why::Broken(error.to_string()))
        .and_then(|told| result(serde_json::from_str(&told).map_err(|_| Why::Odd)?))
        .map_err(|why| Failed::new(format!("herdr {}", method.replace('.', " ")), why))
}

/// What is in an answer of its, whatever that is: valid JSON can also be a list, or a word.
fn result(mut answer: Value) -> std::result::Result<Value, Why> {
    let error = &answer["error"];
    if !error.is_null() {
        let said = |name: &str| error[name].as_str().unwrap_or_default().to_owned();
        return Err(Why::Refused(said("code"), said("message")));
    }
    answer.get_mut("result").map(Value::take).ok_or(Why::Odd)
}

/// The same, or what its command answers with those words if the socket doesn't, or if the herdr there has another name for the
/// request, as a newer one can: its own command knows that. If herdr says no to anything else, that's its answer.
pub fn ask_or_run(method: &str, params: Value, command: &[&str]) -> Result<Value> {
    let answer = ask(method, params);
    if !has_no_socket(&answer) {
        return answer;
    }
    result(super::json("herdr", command)?).map_err(|why| Failed::new(super::named("herdr", command), why))
}

/// Whether only the command can tell: there is no socket, or herdr doesn't know that there.
fn has_no_socket(answer: &Result<Value>) -> bool {
    match answer.as_ref().map_err(|failed| &failed.why) {
        Err(Why::Broken(_) | Why::Odd) => true,
        Err(Why::Refused(code, _)) => code == "invalid_request",
        _ => false,
    }
}

pub fn agents() -> Result<Vec<Agent>> {
    listed("agent", Agent::new)
}

/// The one of that name.
pub fn agent(name: &str) -> Result<Agent> {
    let args = ["agent", "get", name];
    let answer = super::json("herdr", &args)?;
    answer.pointer("/result/agent").map(Agent::new).ok_or_else(|| Failed::new(super::named("herdr", &args), Why::Odd))
}

/// Its workspaces, their tabs, and the agents.
pub fn herd() -> Result<Herd> {
    Ok(Herd { spaces: spaces()?, tabs: tabs()?, agents: agents()? })
}

pub fn tabs() -> Result<Vec<Tab>> {
    listed("tab", Tab::new)
}

/// Its workspaces, in the order of its sidebar.
pub fn spaces() -> Result<Vec<Space>> {
    listed("workspace", Space::new)
}

fn listed<T>(kind: &str, new: fn(&Value) -> T) -> Result<Vec<T>> {
    let answer = ask_or_run(&format!("{kind}.list"), json!({}), &[kind, "list"])?;
    let rows = answer[format!("{kind}s")].as_array();
    Ok(rows.ok_or_else(|| Failed::new(format!("herdr {kind} list"), Why::Odd))?.iter().map(new).collect())
}

/// Has it do that, for as long as it takes. It goes on with what it was told when nobody waits any more: what it opens then would be
/// left there, without a name, and opened once more by the next run.
fn does(args: &[&str]) -> Result<String> {
    super::run_to_its_end("herdr", args)
}

/// The same for what it says of a new one.
fn makes(args: &[&str]) -> Result<Value> {
    serde_json::from_str(&does(args)?).map_err(|_| Failed::new(super::named("herdr", args), Why::Odd))
}

/// A new tab there with that name, for a worker, without the focus: its number and its pane.
pub fn new_workers_tab(space: &str, folder: &str, name: &str) -> Result<(String, String)> {
    let args = ["tab", "create", "--workspace", space, "--cwd", folder, "--label", name, "--env", "HEEL_WORKER=1", "--no-focus"];
    let new = makes(&args)?;
    let id = |path: &str| new.pointer(path)?.as_str().map(str::to_owned);
    let its = id("/result/tab/tab_id").zip(id("/result/root_pane/pane_id"));
    its.ok_or_else(|| Failed::new(super::named("herdr", &args), Why::Broken(format!("unexpected reply: {new}"))))
}

/// A workspace that has just opened, with its first tab and pane.
pub struct Opened {
    pub space: Option<String>,
    pub tab: Option<String>,
    pub pane: String,
    /// The worktree that it's of.
    pub folder: Option<String>,
}

/// Has it open a workspace, for as long as that takes: with a new worktree, all of its files are written.
fn opens(args: &[&str]) -> Result<Opened> {
    let odd = |told: &str| Failed::new("unexpected herdr reply", Why::Broken(told.trim_end().to_owned()));
    let told = does(args)?;
    let new: Value = serde_json::from_str(&told).map_err(|_| odd(&told))?;
    let id = |path: &str| new.pointer(path)?.as_str().map(str::to_owned);
    let (space, tab) = (id("/result/workspace/workspace_id"), id("/result/tab/tab_id"));
    let folder = id("/result/workspace/worktree/checkout_path");
    Ok(Opened { space, tab, pane: id("/result/root_pane/pane_id").ok_or_else(|| odd(&told))?, folder })
}

/// The workspace of that main checkout, which its new worktrees hang off, if it's open. herdr knows it from the list of its worktrees
/// even before that of the workspaces says that it's one of git.
pub fn main_space(checkout: &str) -> Result<Option<String>> {
    let trees = super::json("herdr", &["worktree", "list", "--cwd", checkout])?;
    let mut all = trees.pointer("/result/worktrees").and_then(Value::as_array).into_iter().flatten();
    let open = all.find_map(|tree| tree["open_workspace_id"].as_str().filter(|_| tree["is_linked_worktree"] == false));
    Ok(open.map(str::to_owned))
}

/// Opens one for that folder, without the focus.
pub fn new_space(checkout: &str, name: &str) -> Result<String> {
    let args = ["workspace", "create", "--cwd", checkout, "--label", name, "--no-focus"];
    let new = makes(&args)?;
    let id = new.pointer("/result/workspace/workspace_id").and_then(Value::as_str).map(str::to_owned);
    id.ok_or_else(|| Failed::new(super::named("herdr", &args), Why::Odd))
}

/// A new worktree there, on a new branch that begins at what the remote has of that other one, and a workspace for it.
pub fn new_worktree(space: &str, branch: &str, base: &str, folder: &str, name: &str) -> Result<Opened> {
    let base = format!("origin/{base}");
    let place = ["--workspace", space, "--branch", branch, "--base", &base, "--path", folder];
    opens(&[&["worktree", "create"], &place[..], &["--label", name, "--no-focus"]].concat())
}

/// The same with that branch as the name of the agent in it, beginning at one that is here, and in the folder that herdr picks.
pub fn new_agents_worktree(checkout: &str, branch: &str, base: &str, name: &str) -> Result<Opened> {
    let args = ["worktree", "create", "--cwd", checkout, "--branch", branch, "--base", base, "--label", name, "--no-focus"];
    let opened = opens(&args)?;
    // Nobody could be started there without it.
    if opened.folder.is_none() {
        Err(Failed::new(super::named("herdr", &args), Why::Odd))
    } else {
        Ok(opened)
    }
}

/// A workspace in that folder itself.
pub fn new_agents_space(folder: &str, name: &str) -> Result<Opened> {
    opens(&["workspace", "create", "--cwd", folder, "--label", name, "--no-focus"])
}

/// A workspace for a worktree that is there.
pub fn open_worktree(checkout: &str, branch: &str, name: &str) -> Result<Opened> {
    opens(&["worktree", "open", "--cwd", checkout, "--branch", branch, "--label", name, "--no-focus"])
}

/// The panes there.
pub fn panes(space: &str) -> Result<Vec<Pane>> {
    panes_of(json!({"workspace_id": space}), &["pane", "list", "--workspace", space])
}

/// Those of all workspaces.
pub fn all_panes() -> Result<Vec<Pane>> {
    panes_of(json!({}), &["pane", "list"])
}

fn panes_of(which: Value, args: &[&str]) -> Result<Vec<Pane>> {
    let answer = ask_or_run("pane.list", which, args)?;
    let all = answer["panes"].as_array().and_then(|panes| panes.iter().map(Pane::new).collect());
    all.ok_or_else(|| Failed::new("herdr pane list", Why::Odd))
}

/// How the panes lie in the tab of that one.
pub fn layout(pane: &str) -> Result<Layout> {
    let args = ["pane", "layout", "--pane", pane];
    let answer = super::json("herdr", &args)?;
    let layout = answer.pointer("/result/layout").and_then(Layout::new);
    layout.ok_or_else(|| Failed::new(super::named("herdr", &args), Why::Odd))
}

/// Opens a pane in that folder, below another one or at its right, which keeps that share of its room. Without the focus.
pub fn split(pane: &str, direction: &str, share: f64, folder: &str) -> Result<String> {
    split_by(makes, pane, direction, share, folder)
}

/// The same below it with half of its room, for a look at a prompt, which a herdr that hangs mustn't hold up. After 30 seconds nobody
/// waits any more, and if it opens after that, it stays.
pub fn split_for_a_look(pane: &str, folder: &str) -> Result<String> {
    split_by(|args| super::json("herdr", args), pane, "down", 0.5, folder)
}

fn split_by(asks: impl Fn(&[&str]) -> Result<Value>, pane: &str, direction: &str, share: f64, folder: &str) -> Result<String> {
    let share = share.to_string();
    let new = asks(&["pane", "split", pane, "--direction", direction, "--ratio", &share, "--cwd", folder, "--no-focus"])?;
    let id = new.pointer("/result/pane/pane_id").and_then(Value::as_str).map(str::to_owned);
    id.ok_or_else(|| Failed::new("herdr pane split", Why::Odd))
}

pub fn name_pane(pane: &str, name: &str) -> Result<()> {
    does(&["pane", "rename", pane, name]).map(drop)
}

pub fn close_pane(pane: &str) -> Result<()> {
    does(&["pane", "close", pane]).map(drop)
}

/// The two change places. The first one gets the focus, from wherever that is.
pub fn swap(pane: &str, other: &str) -> Result<()> {
    does(&["pane", "swap", "--source-pane", pane, "--target-pane", other]).map(drop)
}

/// Gives a pane the focus. Only its socket can do that. This waits for its answer, so that it's done by then.
pub fn focus(pane: &str) -> bool {
    tell(&request("pane.focus", json!({"pane_id": pane}))).is_ok_and(|answer| !answer.is_empty())
}

/// Shows an agent, by its name or its pane.
pub fn goes_to(agent: &str) -> Result<()> {
    let answer = ask("agent.focus", json!({"target": agent}));
    // What the command prints doesn't matter.
    if has_no_socket(&answer) { run("herdr", &["agent", "focus", agent]) } else { answer.map(|_| String::new()) }.map(drop)
}

/// Opens that window of a plugin of herdr's, in that folder.
pub fn opens_window(plugin: &str, window: &str, folder: &str) -> Result<()> {
    does(&["plugin", "pane", "open", "--plugin", plugin, "--entrypoint", window, "--cwd", folder]).map(drop)
}

/// Types that command in a pane, with Enter. Only where surely nothing else is typed: see prompt.rs.
pub fn run_in(pane: &str, command: &str) -> Result<()> {
    does(&["pane", "run", pane, command]).map(drop)
}

/// Removes the worktree of that workspace, with its tabs and whoever runs in them. git refuses one with files that aren't committed,
/// unless it's told to go on all the same.
pub fn remove_worktree(space: &str, all_the_same: bool) -> Result<()> {
    let force: &[&str] = if all_the_same { &["--force"] } else { &[] };
    super::run_to_its_end("herdr", &[&["worktree", "remove", "--workspace", space], force].concat()).map(drop)
}

/// Shows the user a message, wherever they are in herdr.
pub fn notify(title: &str, text: &str) -> Result<()> {
    run("herdr", &["notification", "show", title, "--body", text]).map(drop)
}

pub fn first_pane(space: &str) -> Result<Option<String>> {
    let all = super::json("herdr", &["pane", "list", "--workspace", space])?;
    Ok(all.pointer("/result/panes/0/pane_id").and_then(Value::as_str).map(str::to_owned))
}

/// The folder that a pane is in: that of what runs there, or else its own.
pub fn folder_of(pane: &str) -> Option<String> {
    let told = super::json("herdr", &["pane", "get", pane]).ok()?;
    let its = told.pointer("/result/pane")?;
    let folder = [&its["foreground_cwd"], &its["cwd"]].into_iter().find(|folder| !folder.is_null())?;
    folder.as_str().filter(|folder| !folder.is_empty()).map(str::to_owned)
}

pub fn rename_tab(tab: &str, name: &str) -> Result<()> {
    run("herdr", &["tab", "rename", tab, name]).map(drop)
}

/// Tells an agent that, as if it was typed there.
pub fn prompt(name: &str, text: &str) -> Result<()> {
    super::run_to_its_end("herdr", &["agent", "prompt", name, text]).map(drop)
}

/// The same, and waits until it's at it or asks something, but only so long. Fails if neither.
pub fn sets_going(name: &str, text: &str) -> Result<()> {
    let until = ["--wait", "--until", "working", "--until", "blocked", "--timeout", "15000"];
    super::run_to_its_end("herdr", &[&["agent", "prompt", name, text], &until[..]].concat()).map(drop)
}

/// Presses that key there.
pub fn press(name: &str, key: &str) -> Result<()> {
    run("herdr", &["agent", "send-keys", name, key]).map(drop)
}

/// What an agent shows, or that much of what it showed.
pub fn read(name: &str, how: &[&str]) -> Result<String> {
    run("herdr", &[&["agent", "read", name], how].concat())
}

/// Waits until that agent is in one of these states, or if there are none, until its turn is over: idle, done or blocked. If need be
/// only so long, in milliseconds. herdr says when it is, so nothing is asked again and again. False if it isn't, or if that can't be told.
pub fn waits(name: &str, states: &[&str], patience: Option<&str>) -> bool {
    let mut args = vec!["agent", "wait", name];
    args.extend(states.iter().flat_map(|state| ["--until", state]));
    args.extend(patience.iter().flat_map(|limit| ["--timeout", limit]));
    super::run_to_its_end("herdr", &args).is_ok()
}

/// Waits until that agent works or asks something, but only so long. If it doesn't, that says nothing.
pub fn until_busy(name: &str, patience: &str) {
    waits(name, &["working", "blocked"], Some(patience));
}

/// Starts an agent of that kind and name in a pane, and waits until it's ready: so many milliseconds, or as long as herdr does it by
/// itself.
pub fn start(name: &str, kind: &str, pane: &str, patience: Option<&str>, args: &[String]) -> Result<()> {
    let mut words = vec!["agent", "start", name, "--kind", kind, "--pane", pane];
    words.extend(patience.iter().flat_map(|limit| ["--timeout", limit]));
    words.push("--");
    words.extend(args.iter().map(String::as_str));
    super::run_to_its_end("herdr", &words).map(drop)
}

/// What runs in a pane now.
pub fn front(pane: &str) -> Option<Value> {
    front_within(super::LIMIT, pane)
}

pub fn front_within(limit: Duration, pane: &str) -> Option<Value> {
    let answer = super::output_within(limit, "herdr", &["pane", "process-info", "--pane", pane]).ok()?;
    serde_json::from_slice::<Value>(&answer).ok()?.pointer_mut("/result/process_info").map(Value::take)
}

/// Gives a pane a label for two hours: one of a process that is killed must not stay for ever.
pub fn label(pane: &str, name: &str, text: &str) -> Result<()> {
    let label = format!("{name}={text}");
    run("herdr", &["pane", "report-metadata", pane, "--source", LABELS, "--token", &label, "--ttl-ms", "7200000"]).map(drop)
}

/// It goes by itself some day, so this waits only for a moment: Claude Code gives a hook 20 seconds, for all that it does.
pub fn drop_label(pane: &str, name: &str) -> Result<()> {
    let args = ["pane", "report-metadata", pane, "--source", LABELS, "--clear-token", name];
    super::output_within(Duration::from_secs(5), "herdr", &args).map(drop)
}

/// What a pane shows now.
pub fn screen(pane: &str) -> Result<String> {
    run("herdr", &["pane", "read", pane, "--source", "visible"])
}

/// The same with its colors.
pub fn colored_screen(pane: &str) -> Result<String> {
    run("herdr", &["pane", "read", pane, "--source", "visible", "--ansi"])
}

/// From now on it starts the Claude in that pane again with that command, once herdr was started again itself.
pub fn starts_again_with(pane: &str, id: &str, command: &[&str]) -> Result<Value> {
    let said = json!({"pane_id": pane, "source": "turns", "agent": "claude", "agent_session_id": id, "resume_argv": command});
    let words = ["pane", "report-agent-session", pane, "--source", "turns", "--agent", "claude", "--agent-session-id", id, "--"];
    ask_or_run("pane.report_agent_session", said, &[&words, command].concat())
}

/// How wide it is, for its own bar, which it sets these for.
pub fn width() -> Option<f64> {
    let command = set("HERDR_BIN_PATH").unwrap_or("herdr".to_owned());
    let layout = super::json(&command, &["pane", "layout", "--pane", &set("HERDR_ACTIVE_PANE_ID")?]).ok()?;
    layout.pointer("/result/layout/area/width")?.as_f64()
}

impl Space {
    fn new(space: &Value) -> Self {
        let (text, tree) = (|text: &Value| text.as_str().map(str::to_owned), &space["worktree"]);
        Space {
            id: text(&space["workspace_id"]),
            label: text(&space["label"]).unwrap_or_default(),
            repo: text(&tree["repo_key"]),
            linked: tree["is_linked_worktree"] == true,
            path: text(&tree["checkout_path"]),
            status: text(&space["agent_status"]),
        }
    }
}

impl Pane {
    /// None for one without a name of herdr's.
    fn new(pane: &Value) -> Option<Self> {
        let text = |name: &str| pane[name].as_str().map(str::to_owned);
        let talk = &pane["agent_session"];
        let of = talk["agent"].as_str().unwrap_or_default().to_owned();
        Some(Pane {
            id: text("pane_id")?,
            space: text("workspace_id"),
            tab: text("tab_id"),
            status: text("agent_status"),
            talk: talk["value"].as_str().filter(|id| !id.is_empty()).map(|id| (of, id.to_owned())),
            label: text("label"),
            cwd: text("cwd"),
            agent: text("agent"),
            focused: pane["focused"] == true,
        })
    }
}

impl Layout {
    fn new(layout: &Value) -> Option<Self> {
        let pane = |pane: &Value| {
            let side = |name: &str| pane["rect"][name].as_f64().unwrap_or_default();
            let rect = Rect { x: side("x"), y: side("y"), width: side("width"), height: side("height") };
            Some((pane["pane_id"].as_str()?.to_owned(), rect))
        };
        Some(Layout {
            zoomed: layout["zoomed"] == true,
            focused: layout["focused_pane_id"].as_str().map(str::to_owned),
            panes: layout["panes"].as_array()?.iter().filter_map(pane).collect(),
        })
    }
}

impl Tab {
    fn new(tab: &Value) -> Self {
        let text = |name: &str| tab[name].as_str().map(str::to_owned);
        Tab { id: text("tab_id"), number: tab["number"].as_i64(), label: text("label") }
    }
}

impl Agent {
    fn new(agent: &Value) -> Self {
        let text = |name: &str| agent[name].as_str().map(str::to_owned);
        Agent {
            space: text("workspace_id"),
            tab: text("tab_id"),
            pane: text("pane_id"),
            name: text("name"),
            status: text("agent_status"),
            kind: text("agent"),
            cwd: text("cwd").unwrap_or_default(),
            session: agent["agent_session"]["value"].as_str().unwrap_or("None").to_owned(),
            title: text("terminal_title_stripped").unwrap_or_default(),
            changes: agent["state_change_seq"].clone(),
            turns: agent["completion_seq"].as_i64(),
            reviewers: agent["tokens"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| name.starts_with("review_"))
                .filter_map(|(_, label)| Some(label.as_str()?.split_whitespace().next()?.to_owned()))
                .collect(),
        }
    }
}

/// Where the users of this herdr sit: at this computer, at another one, or some at each.
#[derive(Debug, PartialEq)]
pub struct Seats {
    pub here: bool,
    pub away: bool,
}

/// herdr doesn't tell, but what shows it to someone is a process on this computer. Where none is found, it's here.
pub fn seats() -> Seats {
    let Some(socket) = socket() else {
        let away = env::var_os("SSH_CONNECTION").is_some();
        return Seats { here: !away, away };
    };
    let list = run("ps", &["x", "-o", "pid=,ppid=,args="]).unwrap_or_default();
    let seats = seated(&list, session(&socket));
    Seats { here: seats.here || !seats.away, ..seats }
}

/// The name of the session with that socket: .../sessions/<name>/herdr.sock, and the usual one has none.
fn session(socket: &str) -> Option<&str> {
    let mut parts = socket.rsplit('/').skip(1);
    let name = parts.next()?;
    (parts.next()? == "sessions").then_some(name)
}

/// The ones that a list of processes has for that session. `herdr --remote` runs a bridge here, and a
/// plain `herdr` is at another computer too if it was started over SSH.
fn seated(list: &str, session: Option<&str>) -> Seats {
    let processes: HashMap<&str, (&str, Vec<&str>)> = list
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, (words.next()?, words.collect())))
        })
        .collect();
    let over_ssh = |mut pid| {
        // No more steps than there are processes, should the list ever have a circle.
        (0..processes.len()).any(|_| {
            let Some((parent, words)) = processes.get(pid) else { return false };
            pid = parent;
            let name = words.first().and_then(|path| path.rsplit('/').next()).unwrap_or_default();
            name.starts_with("sshd") || name == "mosh-server"
        })
    };
    let mut seats = Seats { here: false, away: false };
    for (pid, (_, words)) in &processes {
        let Some((program, mut rest)) = words.split_first() else { continue };
        if program.rsplit('/').next() != Some("herdr") {
            continue;
        }
        let mut its = None;
        if let ["--session", name, more @ ..] = rest {
            (its, rest) = (Some(*name), more);
        }
        let bridge = rest.first() == Some(&"remote-client-bridge");
        if let ["session", "attach", name] = rest {
            (its, rest) = (Some(*name), &[]);
        }
        if its.filter(|name| *name != "default") != session || !(bridge || rest.is_empty()) {
            continue;
        }
        let away = bridge || over_ssh(pid);
        seats.away |= away;
        seats.here |= !away;
    }
    seats
}

pub fn is_installed() -> bool {
    super::has("herdr")
}

/// Its skill for an agent, as this version of it prints that. None from an older one.
pub fn skill() -> Option<String> {
    super::run("herdr", &["--skill"]).ok().filter(|skill| !skill.is_empty())
}

/// Whether it says that its hook isn't in the settings of that kind of agent. In doubt it is.
pub fn lacks_its_hook(kind: &str) -> bool {
    hook_is_there(kind) == Ok(false)
}

/// Whether its hook is there for that kind of agent. Fails with a herdr that can't say it.
pub fn hook_is_there(kind: &str) -> super::Result<bool> {
    let not = format!("{kind}: not installed");
    let all = super::run("herdr", &["integration", "status"])?;
    Ok(!all.lines().any(|line| line.starts_with(&not)))
}

/// Puts its hook into the settings of that kind of agent. What it prints goes into `log`.
pub fn adds_hook(log: &Path, kind: &str) -> Result<()> {
    super::printed_to(log, "/", "herdr", &["integration", "install", kind])
}

/// It takes the plugin in that folder, which stays there. What it prints goes into `log`.
pub fn adds_plugin(log: &Path, folder: &str) -> Result<()> {
    super::printed_to(log, "/", "herdr", &["plugin", "link", folder])
}

/// herdr's config file, which is the user's.
pub fn config_path() -> PathBuf {
    let set = |name| set(name).map(PathBuf::from);
    set("HERDR_CONFIG_PATH")
        .unwrap_or_else(|| set("XDG_CONFIG_HOME").unwrap_or_else(|| crate::home().join(".config")).join("herdr/config.toml"))
}

/// Whether it accepts that file as its config. If not, all that it says.
pub fn accepts(config: &Path) -> std::result::Result<(), String> {
    let set = format!("HERDR_CONFIG_PATH={}", config.display());
    match end_within(LIMIT, Group::Ours, None, "env", &[&set, "herdr", "config", "check"]) {
        Ok(End { status: Some(0), .. }) => Ok(()),
        Ok(End { out, words, .. }) => {
            Err((String::from_utf8_lossy(&out).into_owned() + &words).trim_end_matches('\n').to_owned())
        }
        Err(failed) => Err(failed.why.to_string()),
    }
}

/// Every herdr that runs reads its config again. False if one of them hasn't taken all of it, as it can be older than the herdr that is
/// installed, or if that isn't known.
pub fn reload_config() -> bool {
    let (ends, sessions) = everywhere(&["server", "reload-config"]);
    sessions.is_ok() && ends.iter().all(has_read)
}

/// Whether the herdr that ended so has read its whole config again, or doesn't run. It ends well too if it left a part of it out, or
/// all: that only its answer says.
fn has_read(end: &Result<End>) -> bool {
    end.as_ref().is_ok_and(|end| match end.status {
        Some(0) => serde_json::from_slice::<Value>(&end.out).is_ok_and(|said| said["result"]["status"] == "applied"),
        _ => doesnt_run(end),
    })
}

fn doesnt_run(end: &End) -> bool {
    end.words.contains("\"server_not_running\"")
}

/// The agents in every herdr that runs. One in more than one answer is there more than once. Fails if one is there but doesn't say them,
/// as one that is older than the herdr that asks: nobody knows then what runs in it.
pub fn agents_everywhere() -> Result<Vec<Agent>> {
    let args = ["agent", "list"];
    let (ends, sessions) = everywhere(&args);
    // One that isn't installed has none, and one from before it had sessions has only the one that was asked.
    let is_known = |failed: &Failed| matches!(failed.why, Why::NotThere) || failed.says("unrecognized subcommand");
    if let Some(failed) = sessions.err().filter(|failed| !is_known(failed)) {
        return Err(failed);
    }
    let mut all = Vec::new();
    for end in ends {
        let end = match end {
            Err(Failed { why: Why::NotThere, .. }) => continue,
            end => end?,
        };
        match end.status {
            Some(0) => {
                let answer: Value = serde_json::from_slice(&end.out).map_err(|_| odd(&args))?;
                let agents =
                    answer["result"]["agents"].as_array().filter(|all| all.iter().all(is_agent)).ok_or_else(|| odd(&args))?;
                all.extend(agents.iter().map(Agent::new));
            }
            _ if doesnt_run(&end) => {}
            status => return Err(Failed::new(super::named("herdr", &args), Why::Ended(status, end.words))),
        }
    }
    Ok(all)
}

/// Whether it says what every agent has. Another list would look like one of agents without a name, which are no coordinators.
fn is_agent(agent: &Value) -> bool {
    ["pane_id", "agent_status"].iter().all(|name| agent[name].is_string())
}

/// Asks that of every herdr that runs, as there can be more sessions than one. In the install of a plugin, herdr doesn't say which one
/// that is in. With how each of them ended, and the names of those that run, if it says them.
fn everywhere(args: &[&str]) -> (Vec<Result<End>>, Result<Vec<String>>) {
    let asks = |command: &str, args: &[&str]| end_within(LIMIT, Group::Ours, None, command, args);
    let mut ends = vec![asks("herdr", args)];
    let list = ["session", "list", "--json"];
    let sessions = super::json("herdr", &list).and_then(|said| running(&said).ok_or_else(|| odd(&list)));
    for name in sessions.iter().flatten() {
        let other = ["-u", "HERDR_SOCKET_PATH", "-u", "HERDR_SESSION", "herdr", "--session", name];
        ends.push(asks("env", &[&other[..], args].concat()));
    }
    (ends, sessions)
}

/// It takes the plugin away again. The folder stays.
pub fn removes_plugin(id: &str) -> Result<()> {
    does(&["plugin", "uninstall", id]).map(drop)
}

/// The names of those that run. None if that is no list of them, which says it of each.
fn running(said: &Value) -> Option<Vec<String>> {
    let all = [&said["sessions"], &said["result"]["sessions"]].into_iter().find_map(Value::as_array)?;
    let said: Option<Vec<(&str, bool)>> =
        all.iter().map(|one| Some((one["name"].as_str()?, one["running"].as_bool()?))).collect();
    Some(said?.into_iter().filter(|(_, runs)| *runs).map(|(name, _)| name.to_owned()).collect())
}

/// It answered, but not that.
fn odd(args: &[&str]) -> Failed {
    Failed::new(super::named("herdr", args), Why::Odd)
}

/// Whether it knows the plugin with that name.
pub fn has_plugin(id: &str) -> bool {
    knows_plugin(id).unwrap_or(false)
}

/// The same, which fails with a herdr that has no plugins, or doesn't say them.
pub fn knows_plugin(id: &str) -> super::Result<bool> {
    let list = ["plugin", "list", "--json"];
    let said = super::json("herdr", &list)?;
    let all = said["result"]["plugins"].as_array().ok_or_else(|| odd(&list))?;
    Ok(all.iter().any(|one| one["plugin_id"] == id))
}

/// Where it keeps what is open in it, to start that again: a file for its session, and one for each other session by a name.
pub fn kept() -> Vec<PathBuf> {
    let folder = set("XDG_CONFIG_HOME").map_or_else(|| crate::home().join(".config"), PathBuf::from).join("herdr");
    let named = fs::read_dir(folder.join("sessions")).into_iter().flatten().flatten().map(|session| session.path());
    let all = std::iter::once(folder).chain(named).map(|folder| folder.join("session.json"));
    all.filter(|file| file.exists()).collect()
}

pub fn config() -> Option<String> {
    Some(String::from_utf8_lossy(&fs::read(config_path()).ok()?).into_owned())
}

/// Whether it types the commands into its panes that bring back what ran there, when it starts. It does unless its config says no, and
/// has nothing wrong in it, as herdr goes by its defaults then. It has read that when it started, so a change since then doesn't show.
pub fn brings_back() -> bool {
    let is_no = |line: &str| {
        let set = line.split('#').next().and_then(|line| line.split_once('='));
        set.is_some_and(|(name, value)| name.trim().ends_with("resume_agents_on_restore") && value.trim() == "false")
    };
    !config().unwrap_or_default().lines().any(is_no) || accepts(&config_path()).is_err()
}

/// Whether the herdr that is installed has a theme of that name, asked once for each name: `herdr config
/// check` names those it doesn't know. If it can't be asked, the theme counts as one that it has.
pub fn has_theme(name: &str) -> bool {
    static SAID: Mutex<Option<(String, bool)>> = Mutex::new(None);
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, has)) = said.as_ref().filter(|(of, _)| of == name) {
        return *has;
    }
    let has = !says("herdr", &["config", "check"]).unwrap_or_default().contains(&format!("= {name:?}; using "));
    *said = Some((name.to_owned(), has));
    has
}

/// Whether herdr's config has that text, other than in a comment.
pub fn mentions(text: &str) -> bool {
    mentions_all(&[text])
}

/// In one line.
pub fn mentions_all(texts: &[&str]) -> bool {
    let has = |line: &str| !line.trim_start().starts_with('#') && texts.iter().all(|text| line.contains(text));
    config().is_some_and(|config| config.lines().any(has))
}

/// How many columns herdr's sidebar starts with. One that was dragged since isn't known here.
pub fn sidebar_width() -> i64 {
    width_in(&config().unwrap_or_default())
}

/// Within its bounds, as herdr draws it. What isn't set is herdr's own.
fn width_in(config: &str) -> i64 {
    let number = |name: &str, own: i64| {
        let set = |line: &str| line.trim_start().strip_prefix(name)?.trim_start().strip_prefix('=').map(str::to_owned);
        config.lines().find_map(set).and_then(|value| value.split('#').next()?.trim().parse().ok()).unwrap_or(own)
    };
    let (least, most) = (number("sidebar_min_width", 18), number("sidebar_max_width", 36));
    let (least, most) = if least <= most { (least, most) } else { (18, 36) };
    number("sidebar_width", 26).clamp(least, most)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where all of a work has its limit.
    #[test]
    fn once_the_time_is_over_it_is_asked_nothing() {
        let _w = crate::world::World::new();
        assert!(ask("pane.list", json!({})).is_ok());
        assert!(super::super::all_within(Duration::ZERO, || ask("pane.list", json!({}))).is_err());
        assert!(ask("pane.list", json!({})).is_ok(), "it still counts after that");
    }

    #[test]
    fn it_types_the_commands_that_bring_back_unless_its_config_says_no() {
        let w = crate::world::World::new();
        assert!(brings_back());
        for (config, does) in [
            ("[session]\nresume_agents_on_restore = false\n", false),
            ("[session]\r\n  resume_agents_on_restore=false  # not here\r\n", false),
            ("session.resume_agents_on_restore = false", false),
            ("[session]\nresume_agents_on_restore = true\n", true),
            ("# resume_agents_on_restore = false\n", true),
            ("[session]\nresume_agents_on_restore = true # not false\n", true),
            ("[theme]\nname = \"nord\"\n", true),
        ] {
            w.write(".config/herdr/config.toml", config);
            assert_eq!(brings_back(), does, "{config}");
        }
        // Such as one that says it twice, or in another table.
        w.write(".config/herdr/config.toml", "[theme]\nresume_agents_on_restore = false\n");
        w.says("config-problem", "unknown config key theme.resume_agents_on_restore; ignoring key");
        assert!(brings_back());
    }

    #[test]
    fn who_is_attached_and_from_where() {
        let sshd = "7 1 sshd-session: me@ttys001\n8 7 -zsh\n";
        for (list, session, here, away) in [
            ("5 1 /usr/bin/herdr server\n6 5 herdr agent wait a\n9 5 herdr pane list", None, false, false),
            ("5 1 -zsh\n6 5 herdr", None, true, false),
            ("6 1 /opt/bin/herdr remote-client-bridge --idle-timeout-v1", None, false, true),
            ("6 1 herdr remote-client-bridge\n9 1 herdr", None, true, true),
            ("9 8 herdr", None, false, true), // it was started in a shell over SSH
            ("9 1 herdr --remote box", None, false, false),
            ("9 1 herdr --session work remote-client-bridge", None, false, false),
            ("9 1 herdr --session work remote-client-bridge", Some("work"), false, true),
            ("9 1 herdr session attach work", Some("work"), true, false),
            ("9 1 herdr --session default", None, true, false),
            ("9 1 herdr", Some("work"), false, false),
            ("9 9 herdr", None, true, false),
            ("odd\n\n9", None, false, false),
        ] {
            assert_eq!(seated(&format!("{sshd}{list}"), session), Seats { here, away }, "{list}");
        }
    }

    #[test]
    fn the_sidebar_is_as_wide_as_herdr_draws_it() {
        assert_eq!(width_in(""), 26);
        assert_eq!(width_in("[ui]\r\nsidebar_width = 32 # mine\r\n"), 32);
        assert_eq!(width_in("[ui]\n# sidebar_width = 30\nsidebar_width = 40"), 36);
        assert_eq!(width_in("[ui]\nsidebar_width = 40\nsidebar_max_width = 60"), 40);
        assert_eq!(width_in("[ui]\nsidebar_width = 10"), 18);
        assert_eq!(width_in("[ui]\nsidebar_width = 40\nsidebar_min_width = 50\nsidebar_max_width = 30"), 36);
    }

    #[test]
    fn what_it_opens_or_closes_is_waited_for() {
        let w = crate::world::World::new();
        w.says("herdr-late", "workspace create");
        assert!(new_space("/app", "app").is_ok_and(|space| !space.is_empty()));
        w.says("herdr-late", "tab create");
        assert!(new_workers_tab("w1", "/app", "tests").is_ok_and(|(tab, pane)| !tab.is_empty() && !pane.is_empty()));
        w.says("herdr-late", "pane close");
        assert!(close_pane("pNew").is_ok());
        w.says("herdr-late", "plugin pane open");
        assert_eq!(opens_window("heel", "ask", "/app"), Ok(()));
    }

    #[test]
    fn the_session_is_in_the_path_of_its_socket() {
        assert_eq!(session("/home/me/.config/herdr/herdr.sock"), None);
        assert_eq!(session("/home/me/.config/herdr/sessions/work/herdr.sock"), Some("work"));
        assert_eq!(session("s"), None);
    }
}
