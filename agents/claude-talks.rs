//! Claude Code's own record of its conversations, and the sessions that have them open. The files and the few fields read here are
//! its own and may change: then nothing is found.

use super::Pull;
use crate::ask::{herdr, says};
use crate::time;
use memchr::memmem;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// A conversation: the file that Claude Code keeps it in.
#[derive(Debug, PartialEq)]
pub struct Talk(pub PathBuf);

impl Talk {
    /// The one with that id.
    pub fn of(id: &str) -> Option<Talk> {
        let name = format!("{id}.jsonl");
        if id.is_empty() || id.contains('/') {
            return None;
        }
        let folders = fs::read_dir(crate::home().join(".claude/projects")).ok()?;
        folders.flatten().map(|folder| folder.path().join(&name)).find(|file| file.exists()).map(Talk)
    }

    /// The latest one in that folder that ever had that name in herdr.
    pub fn latest(folder: &str, name: &str) -> Option<Talk> {
        let mut talks: Vec<_> = in_folder(folder)
            .into_iter()
            .map(|file| (fs::metadata(&file).and_then(|about| about.modified()).ok(), file))
            .collect();
        talks.sort_by(|(a, one), (b, other)| b.cmp(a).then_with(|| one.cmp(other)));
        talks.into_iter().map(|(_, file)| Talk(file)).find(|talk| talk.folder().as_deref() == Some(folder) && talk.is_of(name))
    }

    pub fn id(&self) -> String {
        self.0.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// The names it was given, the oldest first.
    pub fn names(&self) -> Vec<String> {
        let entries = entries(&self.0, |line| line.starts_with(br#"{"type":"custom-title""#));
        entries.filter_map(|entry| Some(entry["customTitle"].as_str()?.to_owned())).collect()
    }

    /// Where it was started. Claude Code goes on with it only there.
    pub fn folder(&self) -> Option<String> {
        let has = memmem::Finder::new(r#""cwd""#);
        let found = entries(&self.0, |line| has.find(line).is_some()).find_map(|entry| Some(entry["cwd"].as_str()?.to_owned()));
        found
    }

    /// Whether it ever had that name in herdr. On the phone, web-coord is web, or web-coord if it was started by that name.
    pub fn is_of(&self, name: &str) -> bool {
        let short = name.strip_suffix("-coord").unwrap_or(name);
        self.names().iter().any(|its| its == name || its == short)
    }

    /// The pull requests that were opened or worked with in it, also some whose address was only printed.
    pub fn pulls(&self) -> BTreeSet<Pull> {
        let entries = entries(&self.0, |line| line.starts_with(br#"{"type":"pr-link""#));
        entries.filter_map(|entry| Some((entry["prRepository"].as_str()?.to_owned(), entry["prNumber"].as_i64()?))).collect()
    }
}

/// Its entries on the lines that can be about what is looked for, by a quick look at their bytes. One that is no JSON is left out: the
/// last one may only be half written.
fn entries(file: &Path, may: impl Fn(&[u8]) -> bool) -> impl Iterator<Item = Value> {
    let mut lines = File::open(file).ok().map(BufReader::new);
    let mut line = Vec::new();
    std::iter::from_fn(move || loop {
        line.clear();
        if lines.as_mut()?.read_until(b'\n', &mut line).ok()? == 0 {
            return None;
        }
        if may(&line) {
            if let Ok(entry) = serde_json::from_slice(&line) {
                return Some(entry);
            }
        }
    })
}

/// The conversations that can be of that folder: Claude Code keeps them in one named after it, which it cuts short if that is long.
fn in_folder(folder: &str) -> Vec<PathBuf> {
    let name: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(200).collect();
    let all = fs::read_dir(crate::home().join(".claude/projects")).into_iter().flatten().flatten();
    let its = all.filter(|one| one.file_name().to_string_lossy().starts_with(&name));
    let files = its.flat_map(|one| fs::read_dir(one.path())).flatten().flatten().map(|file| file.path());
    files.filter(|file| file.extension().is_some_and(|end| end == "jsonl")).collect()
}

/// Whether a session in that folder was given the text, at that time or later. Claude Code writes a message down when its turn
/// begins, or when it waits for one to end. Blanks don't count, as pasting changes them.
pub fn was_told(folder: &str, since: f64, text: &str) -> bool {
    let without_blanks = |text: &str| text.chars().filter(|c| *c > ' ' && *c != '\x7f').collect::<String>();
    let text = without_blanks(text);
    if text.is_empty() {
        return false;
    }
    let folder = fs::canonicalize(folder).map_or(folder.to_owned(), |real| real.to_string_lossy().into_owned());
    let has = memmem::Finder::new(r#""type""#);
    in_folder(&folder).iter().any(|file| {
        entries(file, |line| has.find(line).is_some()).any(|entry| {
            let said = match entry["type"].as_str() {
                Some("user") => &entry["message"]["content"],
                _ => &entry["attachment"]["prompt"],
            };
            let said = match said {
                Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect(),
                said => said.as_str().unwrap_or_default().to_owned(),
            };
            entry["cwd"] == folder.as_str()
                && entry["timestamp"].as_str().and_then(time::parse).is_some_and(|at| at.floor() >= since)
                && without_blanks(&said).contains(&text)
        })
    })
}

/// A Claude Code that runs in front in a pane.
#[derive(Debug, PartialEq)]
pub struct Process {
    pub pid: i64,
    pub words: Vec<String>,
    pub cwd: String,
}

impl Process {
    /// The one in front there, by what herdr says of the pane's processes. Not one that only answers something and ends (-p), as when
    /// it's asked about an effort.
    pub fn in_front(info: &Value) -> Option<Process> {
        let of = |one: &Value| {
            let words: Vec<String> = match &one["argv"] {
                Value::Array(words) => words.iter().filter_map(|word| Some(word.as_str()?.to_owned())).collect(),
                _ => one["cmdline"].as_str().unwrap_or_default().split(' ').map(str::to_owned).collect(),
            };
            let is_claude = words.iter().take(2).any(|word| word.rsplit('/').next() == Some("claude"));
            let cwd = one["cwd"].as_str().unwrap_or_default().to_owned();
            (is_claude && !words.iter().any(|word| word == "-p")).then_some(Process { pid: one["pid"].as_i64()?, words, cwd })
        };
        let mut all: Vec<Process> = info["foreground_processes"].as_array()?.iter().filter_map(of).collect();
        let first = all.iter().position(|one| info["foreground_process_group_id"] == one.pid).unwrap_or(0);
        (first < all.len()).then(|| all.swap_remove(first))
    }

    /// Whether it was started as a coordinator or a general session, with all its options.
    pub fn is_complete(&self) -> bool {
        let has = |option: &str| self.words.iter().any(|word| word == option);
        has("--remote-control") && (has("--append-system-prompt-file") || has("--append-system-prompt"))
    }

    /// The id of the conversation that it has open.
    pub fn talk(&self) -> Option<String> {
        let session = crate::system::load(&crate::home().join(format!(".claude/sessions/{}.json", self.pid)));
        session["sessionId"].as_str().filter(|id| !id.is_empty()).map(str::to_owned)
    }
}

/// Whether another live Claude Code has that conversation open, and not the one in that pane, or that process.
pub fn is_open_elsewhere(id: &str, pane: &str, process: Option<i64>) -> bool {
    let has = |other: &Value| other["pane_id"] != pane && other["agent"] == "claude" && other["agent_session"]["value"] == id;
    let panes = herdr::ask_or_run("pane.list", json!({}), &["pane", "list"]).unwrap_or_default();
    if panes["panes"].as_array().is_some_and(|panes| panes.iter().any(has)) {
        return true;
    }
    let files = fs::read_dir(crate::home().join(".claude/sessions")).into_iter().flatten().flatten();
    files.map(|file| crate::system::load(&file.path())).any(|session| {
        let its = session["pid"].as_i64().filter(|its| session["sessionId"] == id && Some(*its) != process);
        // A file can outlive its process, and another program then gets the number.
        its.is_some_and(|its| says("ps", &["-p", &its.to_string(), "-o", "args="]).is_ok_and(|words| words.contains("claude")))
    })
}

/// claude.sh has all of this too, for bin/ and the scripts that haven't moved. Both are asked the same here, about the same files.
#[cfg(test)]
mod tests {
    use super::super::claude::{tests::shell, Claude};
    use super::super::Agent as _;
    use super::*;
    use crate::world::World;
    use std::time::{Duration, UNIX_EPOCH};

    /// A conversation of that folder, last written to at that time.
    fn talk(w: &World, id: &str, folder: &str, at: u64, lines: &[Value]) {
        let kept: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let cut = if kept.len() > 200 { format!("{}-x7k2", &kept[..200]) } else { kept };
        let name = format!(".claude/projects/{cut}/{id}.jsonl");
        w.write(&name, &lines.iter().map(|line| format!("{line}\n")).collect::<String>());
        File::options()
            .write(true)
            .open(w.folder().join(name))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(at))
            .unwrap();
    }

    /// Its lines for a session of that name, with a field order as Claude Code has it.
    fn named(name: &str) -> Value {
        json!({"type": "custom-title", "customTitle": name, "sessionId": "s"})
    }

    #[test]
    fn a_conversation_is_found_by_its_name_and_its_folder() {
        let w = World::new();
        let long = format!("/code/{}", "deep/".repeat(60));
        let from = |folder: &str| json!({"type": "user", "cwd": folder});
        talk(&w, "a1", "/code/app", 100, &[json!({"type": "summary"}), from("/code/app"), named("app"), named("app two")]);
        talk(&w, "a2", "/code/app", 300, &[from("/code/app"), named("web-coord")]);
        talk(&w, "a3", "/code/app", 200, &[from("/code/app"), named("app-coord"), from("/elsewhere")]);
        talk(&w, "a4", "/code/app/web", 400, &[from("/code/app/web"), named("app")]);
        talk(&w, "a5", "/code/app.web", 500, &[from("/code/app.web"), named("app")]);
        talk(&w, "a6", "/code/app", 600, &[from("/code/app"), json!({"type": "user", "text": "custom-title app"})]);
        talk(&w, "a7", "/code/app", 700, &[]);
        talk(&w, "b1", &long, 100, &[from(&long), named("app")]);
        for (folder, name, id) in [
            ("/code/app", "app-coord", Some("a3")),
            ("/code/app", "app", Some("a1")),
            ("/code/app", "app two", Some("a1")),
            ("/code/app", "web-coord", Some("a2")),
            ("/code/app", "web", None),
            ("/code/app", "ap", None),
            ("/code/app/web", "app-coord", Some("a4")),
            ("/code/app.web", "app-coord", Some("a5")),
            ("/code/ap", "app", None),
            (&long, "app", Some("b1")),
        ] {
            assert_eq!(Talk::latest(folder, name).map(|talk| talk.id()).as_deref(), id, "{folder} {name}");
            assert_eq!(shell(r#"agent_latest "$1" "$2""#, &[folder, name], "").1, id.unwrap_or_default(), "{folder} {name}");
        }
        for id in ["a1", "a2", "a3", "a6", "a7", "b1", "none", "a", "*"] {
            let here = Talk::of(id);
            let there = shell(r#"agent_transcript "$1""#, &[id], "").1;
            if id == "*" {
                assert_eq!(here, None); // the shell takes it for a pattern
                continue;
            }
            assert_eq!(here.as_ref().map(|talk| talk.0.to_string_lossy().into_owned()).unwrap_or_default(), there, "{id}");
            let Some(here) = here else { continue };
            assert_eq!(here.names().join("\n"), shell(r#"agent_titles "$1" || true"#, &[&there], "").1, "{id}");
            assert_eq!(here.folder().unwrap_or_default(), shell(r#"agent_folder_of "$1" || true"#, &[&there], "").1, "{id}");
        }
    }

    #[test]
    fn a_conversation_knows_its_pull_requests() {
        let w = World::new();
        let link = |repo: Value, number: Value| json!({"type": "pr-link", "prNumber": number, "prRepository": repo});
        let lines = [
            link(json!("me/app"), json!(7)),
            link(json!("me/app"), json!(3)),
            link(json!("me/app"), json!(7)),
            link(json!(null), json!(9)),
            link(json!("you/web"), json!(1)),
            json!({"type": "user", "prNumber": 5, "prRepository": "me/app"}),
        ];
        talk(&w, "a1", "/code/app", 100, &lines);
        talk(&w, "a2", "/code/app", 100, &[]);
        for (id, pulls) in [("a1", "me/app 3\nme/app 7\nyou/web 1"), ("a2", ""), ("none", "")] {
            let here: Vec<String> = Claude.pulls(id).into_iter().map(|(repo, number)| format!("{repo} {number}")).collect();
            assert_eq!(here.join("\n"), pulls);
            assert_eq!(shell(r#"agent_pulls "$1""#, &[id], "").1, pulls);
        }
    }

    #[test]
    fn what_a_session_was_told_is_known_by_its_text_and_the_time() {
        let w = World::new();
        let folder = w.folder().join("code");
        fs::create_dir_all(&folder).unwrap();
        let folder = folder.to_str().unwrap();
        let at = |time: &str, more: Value| crate::world::and(json!({"cwd": folder, "timestamp": time}), more);
        let user = |content: Value| json!({"type": "user", "message": {"content": content}});
        talk(
            &w,
            "a1",
            folder,
            100,
            &[
                at("2026-03-01T12:00:00.900Z", user(json!("Fix the login.\n\n  Then \u{e4}nd more"))),
                at(
                    "2026-03-01T12:10:00Z",
                    user(json!([{"type": "text", "text": "In "}, {"type": "image"}, {"type": "text", "text": "parts"}])),
                ),
                at("2026-03-01T12:20:00.000Z", json!({"type": "attachment", "attachment": {"prompt": "It waits"}})),
                at("2026-03-01T12:30:00.000Z", json!({"type": "assistant", "message": {"content": "I say"}})),
                json!({"cwd": "/elsewhere", "timestamp": "2026-03-01T12:40:00.000Z", "type": "user", "message": {"content": "Not here"}}),
                at("no time", user(json!("Timeless"))),
                json!("\"type\":\"user\""),
            ],
        );
        let noon = 1_772_366_400;
        for (since, text, was) in [
            (noon, "Fix the login.\n\nThen \u{e4}nd more", true),
            (noon, "Fixthelogin.", true),
            (noon, "fix the login", false),
            (noon + 1, "Fix the login.", false),
            (noon + 600, "In parts", true),
            (noon + 601, "In parts", false),
            (noon, "It waits", true),
            (noon, "I say", false),
            (noon, "Not here", false),
            (noon, "Timeless", false),
            (noon, " \n\t", false),
            (noon, "", false),
        ] {
            assert_eq!(Claude.was_told(folder, since as f64, text), was, "{since} {text}");
            assert_eq!(
                shell(r#"agent_was_told "$1" "$2" "$3""#, &[folder, &since.to_string(), text], "").0,
                was,
                "in shell: {since} {text}"
            );
        }
    }

    #[test]
    fn the_process_in_front_is_found_with_all_that_it_was_started_with() {
        let w = World::new();
        let one = |pid: i64, words: &[&str]| json!({"pid": pid, "cwd": "/x", "argv": words});
        let complete = one(7, &["claude", "--remote-control", "app", "--append-system-prompt-file", "/role"]);
        let general = one(8, &["/bin/claude", "--remote-control", "app", "--append-system-prompt", "You are"]);
        let of = |group: i64, all: Value| json!({"foreground_process_group_id": group, "foreground_processes": all});
        w.write(".claude/sessions/7.json", r#"{"pid": 7, "sessionId": "a1"}"#);
        w.write(".claude/sessions/8.json", "half a fi");
        for (info, pid, is_complete) in [
            (of(7, json!([one(5, &["claude"]), complete])), Some(7), true),
            (of(9, json!([one(5, &["claude"]), complete])), Some(5), false),
            (of(8, json!([general])), Some(8), true),
            (of(8, json!([one(8, &["node", "/lib/claude", "--remote-control", "app"])])), Some(8), false),
            (of(8, json!([one(8, &["claude", "-p", "/effort status"])])), None, false),
            (of(8, json!([one(8, &["zsh"]), one(9, &["vi", "a", "claude"])])), None, false),
            (of(8, json!([{"pid": 8, "cwd": "/x", "cmdline": "claude --resume a1"}])), Some(8), false),
            (of(8, json!([])), None, false),
            (json!({}), None, false),
        ] {
            let here = Process::in_front(&info);
            let there = shell(r#"agent_process "$1""#, &[&info.to_string()], "").1;
            assert_eq!(here.as_ref().map(|one| one.pid), pid, "{info}");
            assert_eq!(
                here.as_ref().map(|one| json!({"pid": one.pid, "cwd": one.cwd, "argv": one.words})),
                serde_json::from_str(&there).ok(),
                "{info}"
            );
            let Some(here) = here else { continue };
            assert_eq!(here.is_complete(), is_complete, "{info}");
            assert_eq!(shell(r#"agent_is_complete "$1""#, &[&there], "").0, is_complete, "{info}");
            assert_eq!(
                here.talk().unwrap_or_default(),
                shell(r#"agent_session_of "$1""#, &[&here.pid.to_string()], "").1,
                "{info}"
            );
        }
    }

    #[test]
    fn a_conversation_can_be_open_in_another_session() {
        let w = World::new();
        for (pane, kind, id) in [("w1:p1", "claude", "a1"), ("w2:p1", "codex", "a2"), ("w3:p1", "claude", "a6")] {
            w.list("panes").push(json!({"pane_id": pane, "agent": kind, "agent_session": {"agent": kind, "value": id}}));
        }
        w.list("panes").push(json!({"pane_id": "w4:p1"}));
        for (pid, id) in [(21, "a3"), (22, "a4"), (23, "a5")] {
            w.write(&format!(".claude/sessions/{pid}.json"), &json!({"pid": pid, "sessionId": id}).to_string());
        }
        w.runs(21, 1, "claude --resume a3");
        w.runs(22, 1, "vi notes");
        let panes = json!({"result": {"panes": *w.list("panes")}}).to_string();
        let there = r#"herdr() { cat; }; ps() { case $2 in 21) echo "claude --resume a3" ;; 22) echo "vi notes" ;; *) return 1 ;; esac; }
            agent_open_elsewhere "$1" "$2" "$3""#;
        for (id, pane, process, open) in [
            ("a1", "w1:p1", None, false),
            ("a1", "w2:p1", None, true),
            ("a2", "w1:p1", None, false),
            ("a3", "w1:p1", None, true),
            ("a3", "w1:p1", Some(21), false),
            ("a4", "w1:p1", None, false),
            ("a5", "w1:p1", None, false),
        ] {
            assert_eq!(is_open_elsewhere(id, pane, process), open, "{id} {pane} {process:?}");
            let process = process.map(|pid| pid.to_string()).unwrap_or_default();
            assert_eq!(shell(there, &[id, pane, &process], &panes).0, open, "in shell: {id} {pane} {process}");
        }
    }
}
