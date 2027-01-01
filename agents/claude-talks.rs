//! Claude Code's own record of its conversations, and the sessions that have them open. The files and the few fields read here are
//! its own and may change: then nothing is found.

use super::Pull;
use crate::ask::{herdr, lock, processes, run, Failed, Result, Why};
use crate::time;
use memchr::{memchr, memmem};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
        let entries = entries(&self.0, |line| line.starts_with(br#"{"type":"custom-title""#).then_some(0));
        entries.flatten().filter_map(|entry| Some(entry["customTitle"].as_str()?.to_owned())).collect()
    }

    /// Where it was started. Claude Code goes on with it only there.
    pub fn folder(&self) -> Option<String> {
        let has = memmem::Finder::new(r#""cwd""#);
        let mut entries = entries(&self.0, |line| has.find(line).map(|_| 0)).flatten();
        entries.find_map(|entry| Some(entry["cwd"].as_str()?.to_owned()))
    }

    /// Whether it ever had that name in herdr. On the phone, web-coord is web, or web-coord if it was started by that name.
    pub fn is_of(&self, name: &str) -> bool {
        let short = name.strip_suffix("-coord").unwrap_or(name);
        self.names().iter().any(|its| its == name || its == short)
    }

    /// The folders for its temporary files, each as often as it was told of it. A failure stands for a line that can't be read.
    pub fn scratchpads(&self) -> impl Iterator<Item = Result<PathBuf>> {
        // In what somebody said, there is a \ before each of these quotes.
        let has = memmem::Finder::new(r#""scratchpadDirectory":"#);
        let entries = entries(&self.0, move |line| has.find(line).map(|_| 0));
        entries.filter_map(|entry| {
            let entry = match entry {
                Ok(entry) => entry,
                Err(failed) => return Some(Err(failed)),
            };
            let its = &entry["attachment"];
            let is_told = entry["type"] == "attachment" && its["type"] == "environment";
            its["snapshot"]["scratchpadDirectory"].as_str().filter(|_| is_told).map(|folder| Ok(folder.into()))
        })
    }

    /// The pull requests that were opened or worked with in it, also some whose address was only printed. Fails if one can be missing.
    pub fn pulls(&self) -> Result<BTreeSet<Pull>> {
        const LINK: &[u8] = br#"{"type":"pr-link""#;
        let link = memmem::Finder::new(LINK);
        let is_whole = |line: &[u8]| serde_json::from_slice::<Value>(line).is_ok();
        let entries = entries(&self.0, |line| match link.find(line) {
            Some(0) => Some(0),
            // It goes on right after a line that is only half written. One in the middle of a whole one is something that was said.
            Some(at) => (!is_whole(line)).then_some(at),
            // This one may be half of it.
            None => (!line.is_empty() && LINK.starts_with(line)).then_some(0),
        });
        let pull = |entry: Value| Some((entry["prRepository"].as_str()?.to_owned(), entry["prNumber"].as_i64()?));
        let odd = || {
            Failed::new(
                format!("the conversation {}", self.id()),
                Why::Broken("it names a pull request in another way".to_owned()),
            )
        };
        entries.map(|entry| pull(entry?).ok_or_else(odd)).collect()
    }
}

/// Its entries on the lines that can be about what is looked for, by a quick look at their bytes, which says where on the line one
/// begins. A failure stands for one of those that
/// is broken, as the last one may only be half written, or for all the rest if the file can't be read. Where a computer went down, there
/// can be NUL bytes, and the next entry goes on right after them.
fn entries(file: &Path, may: impl Fn(&[u8]) -> Option<usize>) -> impl Iterator<Item = Result<Value>> {
    let name = format!("the conversation {}", file.file_stem().unwrap_or_default().to_string_lossy());
    let failed = move |why: &str| Err(Failed::new(&name, Why::Broken(why.to_owned())));
    let mut lines = File::open(file).map(BufReader::new);
    let (mut line, mut found, mut ended) = (Vec::new(), VecDeque::new(), false);
    std::iter::from_fn(move || loop {
        if ended || !found.is_empty() {
            return found.pop_front();
        }
        line.clear();
        let read = match &mut lines {
            Ok(lines) => lines.read_until(b'\n', &mut line).map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        match read {
            Ok(length) => ended = length == 0,
            Err(why) => {
                ended = true;
                found.push_back(failed(&why));
            }
        }
        let mut rest = line.as_slice();
        while !rest.is_empty() {
            let end = memchr(0, rest).unwrap_or(rest.len());
            if let Some(at) = may(&rest[..end]) {
                found.push_back(serde_json::from_slice(&rest[at..end]).or_else(|_| failed("a line of it is broken")));
            }
            rest = rest.get(end + 1..).unwrap_or_default();
        }
    })
}

/// A folder's name there, before it's cut short: a dash for all but letters and digits, and two for an emoji and the like, as it
/// counts in UTF-16.
fn kept_as(folder: &str) -> String {
    folder.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { "-".repeat(c.len_utf16()) }).collect()
}

/// The conversations that can be of that folder: Claude Code keeps them in one named after it, which it cuts short if that is long.
pub fn in_folder(folder: &str) -> Vec<PathBuf> {
    let name = kept_as(folder);
    let name = &name[..name.len().min(200)];
    let all = fs::read_dir(crate::home().join(".claude/projects")).into_iter().flatten().flatten();
    let its = all.filter(|one| one.file_name().to_string_lossy().starts_with(name));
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
        entries(file, |line| has.find(line).map(|_| 0)).flatten().any(|entry| {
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
            let words = Process::words(one);
            let is_claude = words.iter().take(2).any(|word| word.rsplit('/').next() == Some("claude"));
            let cwd = one["cwd"].as_str().unwrap_or_default().to_owned();
            (is_claude && !words.iter().any(|word| word == "-p")).then_some(Process { pid: one["pid"].as_i64()?, words, cwd })
        };
        let mut all: Vec<Process> = info["foreground_processes"].as_array()?.iter().filter_map(of).collect();
        let first = all.iter().position(|one| info["foreground_process_group_id"] == one.pid).unwrap_or(0);
        (first < all.len()).then(|| all.swap_remove(first))
    }

    /// What a process was started with, by what herdr says of it.
    pub fn words(one: &Value) -> Vec<String> {
        match &one["argv"] {
            Value::Array(words) => words.iter().filter_map(|word| Some(word.as_str()?.to_owned())).collect(),
            _ => one["cmdline"].as_str().unwrap_or_default().split(' ').map(str::to_owned).collect(),
        }
    }

    /// Whether it was started as a coordinator or a general session, with all its options.
    pub fn is_complete(&self) -> bool {
        let has = |option: &str| self.words.iter().any(|word| word == option);
        has("--remote-control") && (has("--append-system-prompt-file") || has("--append-system-prompt"))
    }

    /// The id of the conversation that it has open.
    pub fn talk(&self) -> Option<String> {
        talk_of(self.pid)
    }
}

/// The id of the conversation that the Claude with that process has open. None as long as it hasn't written that down.
pub fn talk_of(process: i64) -> Option<String> {
    let session = crate::system::load(&crate::home().join(SESSIONS).join(format!("{process}.json")));
    session["sessionId"].as_str().filter(|id| !id.is_empty()).map(str::to_owned)
}

/// Whether another live Claude Code has that conversation open, and not the one in that pane, or that process. Of another pane that
/// herdr says it of, `has_it` tells whether it's so. Fails if nobody is known to and someone can't be asked: then leave the conversation
/// alone, as two sessions on one would mix it up.
pub fn is_open_elsewhere(id: &str, pane: &str, process: Option<i64>, has_it: impl Fn(&str) -> bool) -> Result<bool> {
    let its_files = session_files()?;
    let in_processes = its_files.iter().map(|file| is_in_process(id, file, process));
    let mut unknown = None;
    for has in std::iter::once_with(|| is_in_pane(id, pane, has_it)).chain(in_processes) {
        match has {
            Ok(true) => return has,
            Ok(false) => {}
            Err(failed) => drop(unknown.get_or_insert(failed)),
        }
    }
    unknown.map_or(Ok(false), Err)
}

/// Where Claude Code has a file for each of its processes that runs.
const SESSIONS: &str = ".claude/sessions";

fn session_files() -> Result<Vec<PathBuf>> {
    let files = match fs::read_dir(crate::home().join(SESSIONS)).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(Failed::new(SESSIONS, Why::Broken(error.to_string()))),
    };
    // Next to them are others, with keys: those are none of ours to read.
    Ok(files.into_iter().map(|file| file.path()).filter(|file| file.extension().is_some_and(|end| end == "json")).collect())
}

/// The conversations that any Claude Code has open. Fails if that can't be told of one that runs.
pub fn all_open() -> Result<Vec<String>> {
    let mut all = vec![];
    for session in session_files()?.iter().filter_map(|file| Session::of(file)) {
        let Some(process) = session.process.filter(|process| processes::is_there(*process) && session.is_of(*process)) else {
            continue;
        };
        all.push(session.talk.ok_or_else(|| cant_be_read(process))?);
    }
    Ok(all)
}

fn cant_be_read(process: i64) -> Failed {
    let what = "it can't be read which conversation it has open. If that stays so, close that session first";
    Failed::new(format!("Claude Code's process {process}"), Why::Broken(what.to_owned()))
}

/// Whether herdr knows that conversation in another pane than that one, and it's there. Also where herdr names no agent: in a pane
/// that it brings back it names one for the first half second of the shell only, and then once Claude runs.
fn is_in_pane(id: &str, but: &str, has_it: impl Fn(&str) -> bool) -> Result<bool> {
    let says = |other: &Value| {
        other["pane_id"] != but && other["agent_session"]["agent"] == "claude" && other["agent_session"]["value"] == id
    };
    let has = |other: &Value| says(other) && has_it(other["pane_id"].as_str().unwrap_or_default());
    let panes = herdr::ask_or_run("pane.list", json!({}), &["pane", "list"])?;
    let panes = panes["panes"].as_array().ok_or_else(|| Failed::new("herdr pane list", Why::Odd))?;
    Ok(panes.iter().any(has))
}

/// The file that Claude Code has for one of its processes.
struct Session {
    process: Option<i64>,
    /// None if that can't be read, as when it's only half written.
    talk: Option<String>,
    /// When that process started, in the system's words.
    started: Option<String>,
    /// When the file was last written, in seconds.
    at: Option<f64>,
}

impl Session {
    /// None if there is no such file, as once that Claude has ended.
    fn of(file: &Path) -> Option<Self> {
        let text = match fs::read(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            text => text.unwrap_or_default(),
        };
        let its: Value = serde_json::from_slice(&text).unwrap_or_default();
        // The file is named after its process too, which says whose one is that can't be read.
        let name = || file.file_stem()?.to_str()?.parse().ok();
        let written = || Some(fs::metadata(file).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs_f64());
        Some(Session {
            process: its["pid"].as_i64().or_else(name),
            talk: its["sessionId"].as_str().map(str::to_owned),
            started: its["procStart"].as_str().map(str::to_owned),
            at: written(),
        })
    }

    /// Whether it's of that process, whatever its name, as through a link. A file can outlive its Claude, and another program then gets the
    /// number: that one has started at another time, and after the last write. But a time in other words says nothing, and a clock can be set.
    /// So it is if one of the two says so. Some seconds more, as an age is in whole ones. In doubt it is, but not of one that is gone.
    fn is_of(&self, process: i64) -> bool {
        let started = process.try_into().ok().and_then(lock::started);
        if self.started.as_ref().zip(started).is_some_and(|(its, now)| its.split_whitespace().eq(now.split_whitespace())) {
            return true;
        }
        match self.at.zip(processes::began(process)) {
            Some((at, began)) => began < at + 5.0,
            None => processes::is_there(process),
        }
    }
}

/// Whether that process, which runs, is a Claude that has the conversation open. None if it is one, and which it has can't be read.
pub fn has_open(process: i64, id: &str) -> Option<bool> {
    let session = Session::of(&crate::home().join(SESSIONS).join(format!("{process}.json")));
    let is_another = |session: &Session| session.talk.as_ref().is_some_and(|talk| talk != id);
    match session.filter(|session| !is_another(session) && session.is_of(process)) {
        Some(session) => session.talk.map(|_| true),
        None => Some(false),
    }
}

/// Whether the process with that file has the conversation open, if it's another one than that.
fn is_in_process(id: &str, file: &Path, but: Option<i64>) -> Result<bool> {
    let Some(session) = Session::of(file) else { return Ok(false) }; // it ended just now
    if session.talk.as_ref().is_some_and(|talk| talk != id) {
        return Ok(false);
    }
    let Some(its) = session.process.filter(|its| Some(*its) != but) else { return Ok(false) };
    let runs = match run("ps", &["-p", &its.to_string(), "-o", "args="]) {
        Ok(words) => words.contains("claude") || session.is_of(its),
        Err(Failed { why: Why::Ended(Some(1), words), .. }) if words.trim().is_empty() => false,
        // A small Linux has no ps. One that is gone has nothing open all the same.
        Err(_) if !processes::is_there(its) => false,
        Err(failed) => return Err(failed),
    };
    match session.talk {
        None if runs => Err(cant_be_read(its)),
        _ => Ok(runs),
    }
}

#[cfg(test)]
mod tests {
    use super::super::claude::Claude;
    use super::super::Agent as _;
    use super::*;
    use crate::world::World;
    use std::time::Duration;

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
        }
        for id in ["none", "a", "*", ""] {
            assert_eq!(Talk::of(id), None, "{id}");
        }
        for (id, names, folder) in [
            ("a1", vec!["app", "app two"], Some("/code/app")),
            ("a2", vec!["web-coord"], Some("/code/app")),
            ("a3", vec!["app-coord"], Some("/code/app")),
            ("a6", vec![], Some("/code/app")),
            ("a7", vec![], None),
            ("b1", vec!["app"], Some(long.as_str())),
        ] {
            let its = Talk::of(id).unwrap();
            assert_eq!((its.id().as_str(), its.names()), (id, names.into_iter().map(str::to_owned).collect()));
            assert_eq!(its.folder().as_deref(), folder, "{id}");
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
            link(json!("you/web"), json!(1)),
            json!({"type": "user", "prNumber": 5, "prRepository": "me/app"}),
        ];
        talk(&w, "a1", "/code/app", 100, &lines);
        talk(&w, "a2", "/code/app", 100, &[]);
        for (id, pulls) in [("a1", "me/app 3\nme/app 7\nyou/web 1"), ("a2", "")] {
            assert_eq!(pulls_of(id).unwrap(), pulls);
        }
    }

    fn pulls_of(id: &str) -> std::result::Result<String, String> {
        let pulls = Claude.pulls(id).map_err(|failed| failed.to_string())?;
        Ok(pulls.into_iter().map(|(repo, number)| format!("{repo} {number}")).collect::<Vec<_>>().join("\n"))
    }

    /// Its worktree would be removed, with a pull request open.
    #[test]
    fn where_a_pull_request_can_be_missing_it_says_so() {
        let w = World::new();
        let link = r#"{"type":"pr-link","prNumber":7,"prRepository":"me/app"}"#;
        w.write(".claude/projects/-code-app/a1.jsonl", &format!("{link}\n{}", &link[..30]));
        fs::create_dir_all(w.folder().join(".claude/projects/-code-app/a2.jsonl")).unwrap();
        w.write(".claude/projects/-code-app/a4.jsonl", &link[..12]);
        w.write(".claude/projects/-code-app/a5.jsonl", &format!("{}{link}\n", &link[..30]));
        w.write(".claude/projects/-code-app/a6.jsonl", &format!("{{\"type\":\"user\",\"te{}{link}\n", &link[..30]));
        w.write(".claude/projects/-code-app/a3.jsonl", &format!("{link}\n{}\n", link.replace("prRepository", "repo")));
        for (id, why) in [
            ("a1", "the conversation a1: a line of it is broken"),
            ("a2", "the conversation a2: Is a directory"),
            ("a3", "the conversation a3: it names a pull request in another way"),
            ("a4", "the conversation a4: a line of it is broken"),
            ("a5", "the conversation a5: a line of it is broken"),
            ("a6", "the conversation a6: a line of it is broken"),
            ("none", "the conversation none: Claude Code has no record of it"),
            ("", "the conversation : Claude Code has no record of it"),
        ] {
            let said = pulls_of(id).unwrap_err();
            assert!(said.starts_with(why), "{said}");
        }
    }

    /// Claude Code was killed while it wrote the line before.
    #[test]
    fn one_that_goes_on_after_half_a_line_is_found() {
        let w = World::new();
        let link = r#"{"type":"pr-link","prNumber":7,"prRepository":"me/app"}"#;
        let said = json!({"type": "user", "message": {"content": link}, "result": {"type": "pr-link", "prNumber": 9, "prRepository": "me/app"}});
        for half in [r#"{"type":"user","cwd":"/co"#, r#"{"type":"user","message":{"content":"see \u"#, "{"] {
            w.write(".claude/projects/-code-app/a1.jsonl", &format!("{said}\n{half}{link}\n{said}\n"));
            assert_eq!(pulls_of("a1").unwrap(), "me/app 7", "{half}");
        }
    }

    /// As when Claude Code is writing it right now, or the computer went down while it did. The shell loses what comes after such a line.
    #[test]
    fn what_is_broken_in_a_conversation_hides_nothing_else() {
        let w = World::new();
        let (from, title) =
            (r#"{"type":"user","cwd":"/code/app"}"#, |name: &str| format!(r#"{{"type":"custom-title","customTitle":"{name}"}}"#));
        let link = r#"{"type":"pr-link","prNumber":7,"prRepository":"me/app"}"#;
        let half = &title("app")[..30];
        for lines in [
            format!("{from}\n{}\n{link}\n{half}", title("app")),
            format!("{from}\n{half}\n{}\n{link}\n", title("app")),
            format!("{{\"type\":\"user\",\"cwd\":\"/co\n{from}\n{}\n{link}\n", title("app")),
            format!("{half}{}{from}\n\0\0{}\n\0{link}\0\n", "\0".repeat(5000), title("app")),
        ] {
            w.write(".claude/projects/-code-app/a1.jsonl", &lines);
            let talk = Talk::latest("/code/app", "app-coord").unwrap_or_else(|| panic!("not found: {lines:?}"));
            assert_eq!((talk.names(), pulls_of("a1")), (vec!["app".to_owned()], Ok("me/app 7".to_owned())), "{lines:?}");
        }
        let told = r#"{"type":"user","cwd":"/code/app","timestamp":"2026-03-01T12:00:00Z","message":{"content":"Fix it"}}"#;
        w.write(".claude/projects/-code-app/a1.jsonl", &format!("{{\"type\":\n\0\0{told}\n{half}"));
        assert!(Claude.was_told("/code/app", 0.0, "Fix it"));
    }

    /// Named as Claude Code 2 did it when it was tried. The shell goes by the locale there: without one of UTF-8, it takes an umlaut for two.
    #[test]
    fn a_folder_with_more_than_ascii_in_its_name_is_found() {
        let w = World::new();
        let deep = format!("/code/{}/{}", "\u{1f980}".repeat(20), "d".repeat(180));
        for (id, folder, kept) in [
            ("a1", "/code/\u{fc}ml\u{e4}ut", "-code--ml-ut".to_owned()),
            ("a2", "/code/a\u{1f980}b", "-code-a--b".to_owned()),
            ("a3", "/code/\u{65e5}\u{672c}", "-code---".to_owned()),
            ("a4", &deep, format!("-code-{}-{}-mwmz0y", "-".repeat(40), "d".repeat(153))),
        ] {
            let lines = format!("{}\n{}\n", json!({"type": "user", "cwd": folder}), json!({"type": "x"}));
            w.write(&format!(".claude/projects/{kept}/{id}.jsonl"), &format!("{lines}{}\n", named("app")));
            assert_eq!(Talk::latest(folder, "app").map(|talk| talk.id()).as_deref(), Some(id), "{folder}");
        }
    }

    /// After /clear a session has a new conversation, without a name at first. One that is gone on with under a new id begins with what
    /// was said before.
    #[test]
    fn a_chat_that_was_cleared_or_goes_on_under_a_new_id_is_found() {
        let w = World::new();
        let folder = "/code/app";
        let told = |text: &str| json!({"type": "user", "cwd": folder, "timestamp": "2026-03-01T12:00:00Z", "message": {"content": text}});
        let link = |number: i64| json!({"type": "pr-link", "prNumber": number, "prRepository": "me/app"});
        let latest = |id: &str| {
            assert_eq!(Talk::latest(folder, "app").map(|talk| talk.id()).as_deref(), Some(id));
        };
        talk(&w, "a1", folder, 100, &[named("app"), told("the brief"), link(7)]);
        w.write(".claude/sessions/21.json", r#"{"pid": 21, "sessionId": "a1"}"#);
        w.runs(21, 1, "claude --name app");
        assert_eq!(is_open_elsewhere("a1", "w1:p1", None, |_| true), Ok(true));

        w.write(".claude/sessions/21.json", r#"{"pid": 21, "sessionId": "a2"}"#);
        talk(&w, "a2", folder, 200, &[told("/clear"), link(8)]);
        latest("a1");
        assert_eq!(
            (is_open_elsewhere("a1", "w1:p1", None, |_| true), is_open_elsewhere("a2", "w1:p1", None, |_| true)),
            (Ok(false), Ok(true))
        );
        talk(&w, "a2", folder, 200, &[told("/clear"), link(8), named("app")]);
        latest("a2");
        // Each has only its own: who wants all of a session has to know both ids.
        assert_eq!((pulls_of("a1").unwrap(), pulls_of("a2").unwrap()), ("me/app 7".to_owned(), "me/app 8".to_owned()));
        assert!(Claude.was_told(folder, 0.0, "the brief"));

        talk(&w, "a3", folder, 300, &[named("app"), told("the brief"), link(7), told("go on"), link(9)]);
        latest("a3");
        assert_eq!(pulls_of("a3").unwrap(), "me/app 7\nme/app 9");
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
        let talk = |pid: i64| (pid == 7).then(|| "a1".to_owned());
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
            assert_eq!(here.as_ref().map(|one| one.pid), pid, "{info}");
            let Some(here) = here else { continue };
            assert!(here.words.len() > 1 || pid == Some(5), "{info}");
            assert_eq!(here.cwd, "/x", "{info}");
            assert_eq!(here.is_complete(), is_complete, "{info}");
            assert_eq!(here.talk(), talk(here.pid), "{info}");
        }
    }

    #[test]
    fn a_conversation_can_be_open_in_another_session() {
        let w = World::new();
        for (pane, kind, id) in [("w1:p1", "claude", "a1"), ("w2:p1", "codex", "a2"), ("w3:p1", "claude", "a6")] {
            w.list("panes").push(json!({"pane_id": pane, "agent": kind, "agent_session": {"agent": kind, "value": id}}));
        }
        w.list("panes").push(json!({"pane_id": "w4:p1"}));
        w.list("panes").push(json!({"pane_id": "w5:p1", "agent_session": {"agent": "claude", "value": "a7"}}));
        for (pid, id) in [(21, "a3"), (22, "a4"), (23, "a5")] {
            session(&w, &pid.to_string(), &json!({"pid": pid, "sessionId": id}).to_string(), 3.0 * DAY);
        }
        w.runs(21, 1, "claude --resume a3");
        w.runs(22, 1, "vi notes"); // it began later
        for (id, pane, process, open) in [
            ("a1", "w1:p1", None, false),
            ("a1", "w2:p1", None, true),
            ("a2", "w1:p1", None, false),
            ("a7", "w1:p1", None, true),
            ("a7", "w5:p1", None, false),
            ("a3", "w1:p1", None, true),
            ("a3", "w1:p1", Some(21), false),
            ("a4", "w1:p1", None, false),
            ("a5", "w1:p1", None, false),
        ] {
            assert_eq!(is_open_elsewhere(id, pane, process, |_| true), Ok(open), "{id} {pane} {process:?}");
        }
    }

    const DAY: f64 = 86400.0;

    /// The file of the session with that process, last written that long ago.
    fn session(w: &World, process: &str, text: &str, ago: f64) {
        let name = format!(".claude/sessions/{process}.json");
        w.write(&name, text);
        let at = UNIX_EPOCH + Duration::from_secs_f64(w.state().now - ago);
        File::options().write(true).open(w.folder().join(name)).unwrap().set_modified(at).unwrap();
    }

    /// Such as `cc`, a link to it. Who else has got the number of one that has ended came later.
    #[test]
    fn a_session_counts_under_any_name() {
        let w = World::new();
        w.runs(21, 1, "cc --model opus");
        let open =
            |id: &str, but: Option<i64>| is_open_elsewhere(id, "w1:p1", but, |_| true).map_err(|failed| failed.to_string());
        // That process has run for two days and a minute, and five seconds more are given.
        for (ago, is_its) in [(DAY, true), (2.0 * DAY + 64.0, true), (2.0 * DAY + 66.0, false), (3.0 * DAY, false)] {
            session(&w, "21", r#"{"pid": 21, "sessionId": "a1", "procStart": "at another time"}"#, ago);
            assert_eq!((open("a1", None), has_open(21, "a1")), (Ok(is_its), Some(is_its)), "{ago}");
            assert_eq!((open("a1", Some(21)), open("a2", None), has_open(21, "a2")), (Ok(false), Ok(false), Some(false)));
            for text in ["", "{\"pid\": 21, \"sess"] {
                session(&w, "21", text, ago);
                assert_eq!((open("a1", None).is_err(), has_open(21, "a1").is_none()), (is_its, is_its), "{ago} {text}");
            }
        }
        // Where the clock was set since, its start still is the same.
        let mut real = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let (process, name) = (i64::from(real.id()), real.id().to_string());
        w.runs(real.id(), 1, "cc");
        let started = lock::started(process.try_into().unwrap()).unwrap();
        let all = [(started.replace(' ', "  "), true), (format!("{started}1"), false), (String::new(), false)];
        let found = all.map(|(started, is_its)| {
            session(&w, &name, &json!({"sessionId": "a1", "procStart": started}).to_string(), 3.0 * DAY);
            (open("a1", None), has_open(process, "a1")) == (Ok(is_its), Some(is_its))
        });
        real.kill().unwrap();
        real.wait().unwrap();
        assert_eq!(found, [true; 3]);
        // Where its age can't be told, it is, unless it's gone by then.
        w.with("no-ps");
        for process in ["21", "22"] {
            session(&w, process, r#"{"sessionId": "a1"}"#, 3.0 * DAY);
        }
        assert_eq!((has_open(21, "a1"), has_open(22, "a1"), has_open(23, "a1")), (Some(true), Some(false), Some(false)));
    }

    /// A second session on it would mix up both.
    #[test]
    fn whether_it_is_open_can_be_unknown() {
        let w = World::new();
        let open = |id: &str| is_open_elsewhere(id, "w1:p1", Some(20), |_| true).map_err(|failed| failed.to_string());
        let unknown = |id: &str, why: &str| {
            let said = open(id).unwrap_err();
            assert!(said.starts_with(why), "{id}: {said}");
        };
        w.runs(20, 1, "claude");
        w.runs(21, 1, "claude --resume a1");
        w.runs(22, 1, "vi notes");
        assert_eq!(open("a1"), Ok(false)); // without any file of its own
        w.write(".claude/sessions/21.json", r#"{"pid": 21, "sessionId": "a1"}"#);
        w.with("herdr-down");
        // What is known counts, also if someone else can't say.
        assert_eq!(open("a1"), Ok(true));
        unknown("a2", "herdr pane list: ");
        w.without("herdr-down");
        w.says("socket-says", r#"{"id": "heel", "result": {"rooms": []}}"#);
        unknown("a2", "herdr pane list: its answer can't be read");
        w.without("socket-says");
        assert_eq!(open("a2"), Ok(false));

        w.with("no-ps");
        unknown("a1", "ps: that isn't installed");
        // Of this one, nobody is to be asked about.
        assert_eq!(open("a2"), Ok(false));
        // One that was killed leaves its file behind.
        w.write(".claude/sessions/24.json", r#"{"pid": 24, "sessionId": "a4"}"#);
        assert_eq!(open("a4"), Ok(false));
        w.without("no-ps");

        // One that is only half written, of this process, of none, and of one that isn't Claude Code. And a key, which isn't read.
        for name in ["20.json", "22.json", "23.json", "21.key", "x.json"] {
            w.write(&format!(".claude/sessions/{name}"), r#"{"pid": 2"#);
        }
        session(&w, "22", r#"{"pid": 2"#, 3.0 * DAY);
        assert_eq!(open("a2"), Ok(false));
        w.write(".claude/sessions/21.json", r#"{"pid": 21, "sess"#);
        unknown("a2", "Claude Code's process 21: it can't be read which conversation it has open");
        w.write(".claude/sessions/21.json", r#"{"pid": 21, "session": "a2"}"#);
        unknown("a2", "Claude Code's process 21: it can't be read which conversation it has open");
        w.write(".claude/sessions/21.json", r#"{"sessionId": "a2"}"#);
        assert_eq!(open("a2"), Ok(true));
        fs::remove_dir_all(w.folder().join(".claude/sessions")).unwrap();
        w.write(".claude/sessions", "a file");
        unknown("a2", ".claude/sessions: ");
    }
}
