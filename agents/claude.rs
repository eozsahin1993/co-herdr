//! Claude Code's logs: the tokens for the usage pane, and what a session waits for. It's part of the
//! panes' program in dashboard/.

use indexmap::IndexMap;
use memchr::memmem;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn all_logs() -> PathBuf {
    crate::home().join(".claude/projects")
}

/// The folder Claude Code keeps the logs of a session started in path in.
fn folder_name(path: &str) -> String {
    path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// What a session that waits on the user asks, from the end of its log: a question's own words, or
/// the tool it wants to use. The log may not have it yet.
pub fn waits_for(folder: &str, session: &str) -> String {
    let path = all_logs().join(folder_name(folder)).join(format!("{session}.jsonl"));
    let mut asked = IndexMap::new();
    for line in end_of(&path, 200_000).unwrap_or_default().split(|&b| b == b'\n') {
        let Ok(mut entry) = serde_json::from_slice::<Value>(line) else { continue };
        let Some(Value::Array(parts)) = entry.pointer_mut("/message/content").map(Value::take) else { continue };
        for part in parts {
            match part["type"].as_str() {
                Some("tool_use") => {
                    let Some(id) = part["id"].as_str() else { break };
                    asked.insert(id.to_owned(), part);
                }
                Some("tool_result") => {
                    let Some(id) = part["tool_use_id"].as_str() else { break };
                    asked.shift_remove(id);
                }
                _ => {}
            }
        }
    }
    let ask = |part: &Value| match part["name"].as_str()? {
        "AskUserQuestion" => Some(format!("asks: {}", part.pointer("/input/questions/0/question")?.as_str()?)),
        tool => Some(format!("asks to use {tool}")),
    };
    asked.values().rev().find_map(ask).unwrap_or_else(|| "waits for your answer".to_owned())
}

fn end_of(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let mut log = File::open(path)?;
    log.seek(SeekFrom::Start(log.metadata()?.len().saturating_sub(most)))?;
    let mut end = Vec::new();
    log.read_to_end(&mut end)?;
    Ok(end)
}

/// The tokens of one topic today, and when the last were.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    pub topic: String,
    pub again: f64,
    pub new: f64,
    pub last: f64,
}

struct Message {
    topic: Arc<str>,
    at: f64,
    again: f64,
    new: f64,
}

/// Tokens today, from Claude Code's logs. Each look reads only what was added since the
/// last. Nothing of the logs is kept but the counts, by message id, and only in memory.
pub struct Tokens {
    /// The project's worktrees are the folders in these. Without a repository, it's one of them itself.
    roots: Vec<String>,
    worktrees: bool,
    read: HashMap<PathBuf, u64>,
    topic_of: HashMap<PathBuf, Option<Arc<str>>>,
    messages: IndexMap<String, Message>,
    #[cfg(test)]
    parsed: usize,
}

impl Tokens {
    pub fn new(root: &Path, worktrees: bool) -> Self {
        let mut roots = vec![root.to_string_lossy().into_owned()];
        let real = real(root).to_string_lossy().into_owned();
        if real != roots[0] {
            roots.push(real);
        }
        Tokens {
            roots,
            worktrees,
            read: HashMap::new(),
            topic_of: HashMap::new(),
            messages: IndexMap::new(),
            #[cfg(test)]
            parsed: 0,
        }
    }

    /// The topic a log belongs to, or None if it isn't this project's.
    fn topic(&mut self, folder: &str, path: &Path) -> Option<Arc<str>> {
        let place = all_logs().join(folder);
        let mut within = path.strip_prefix(&place).ok()?.components();
        let mut session = place.join(within.next()?);
        if within.next().is_some() {
            // A subagent's log, in a folder named after its session.
            session.as_mut_os_string().push(".jsonl");
        }
        if let Some(topic) = self.topic_of.get(&session) {
            return topic.clone();
        }
        // Without one, it's maybe not written yet: look again next time.
        let cwd = session_folder(folder, &[&session, path])?;
        let mut topic = None;
        for root in &self.roots {
            if !self.worktrees && cwd == *root {
                topic = Path::new(root).file_name().map(|name| name.to_string_lossy().into());
            } else if let Some(below) =
                cwd.strip_prefix(root.as_str()).filter(|_| self.worktrees).and_then(|rest| rest.strip_prefix('/'))
            {
                // As the log folder spells it: the encoding keeps the length.
                let name = below.split('/').next().unwrap_or_default().chars().count();
                topic = Some(folder.chars().skip(root.chars().count() + 1).take(name).collect::<String>().into());
            }
        }
        self.topic_of.insert(session, topic.clone());
        topic
    }

    fn logs(&self) -> Vec<(String, PathBuf)> {
        let names: Vec<String> = self.roots.iter().map(|root| folder_name(root)).collect();
        let mut found = Vec::new();
        for folder in fs::read_dir(all_logs()).into_iter().flatten().flatten() {
            let Ok(folder) = folder.file_name().into_string() else { continue };
            let ours = |name: &String| match folder.strip_prefix(name.as_str()) {
                Some(rest) => {
                    if self.worktrees {
                        rest.starts_with('-')
                    } else {
                        rest.is_empty()
                    }
                }
                None => false,
            };
            if names.iter().any(ours) {
                let mut paths = Vec::new();
                walk(&all_logs().join(&folder), &mut paths);
                found.extend(paths.into_iter().map(|path| (folder.clone(), path)));
            }
        }
        found
    }

    /// The totals since that time, which is midnight, the biggest first.
    pub fn look(&mut self, day: f64) -> Vec<Total> {
        for (folder, path) in self.logs() {
            let Ok(info) = fs::metadata(&path) else { continue };
            let changed = info.mtime() as f64 + info.mtime_nsec() as f64 / 1e9;
            if changed < day || self.read.get(&path) == Some(&info.len()) {
                continue;
            }
            if let Some(topic) = self.topic(&folder, &path).filter(|topic| !topic.is_empty()) {
                let _ = self.read_log(&path, info.len(), &topic, day);
            }
        }
        self.messages.retain(|_, message| message.at >= day);
        let mut sums = IndexMap::<&str, Total>::new();
        for Message { topic, at, again, new } in self.messages.values() {
            let sum = sums.entry(topic).or_insert_with(|| Total { topic: topic.to_string(), again: 0.0, new: 0.0, last: 0.0 });
            sum.again += again;
            sum.new += new;
            sum.last = sum.last.max(*at);
        }
        let mut totals: Vec<Total> = sums.into_values().collect();
        totals.sort_by(|a, b| (b.again + b.new).total_cmp(&(a.again + a.new)));
        totals
    }

    fn read_log(&mut self, path: &Path, size: u64, topic: &Arc<str>, day: f64) -> io::Result<()> {
        // More was read than there is: another file is in its place.
        let mut at = self.read.get(path).copied().filter(|&at| at <= size).unwrap_or(0);
        let mut log = BufReader::new(File::open(path)?);
        log.seek(SeekFrom::Start(at))?;
        let (has_usage, mut line) = (memmem::Finder::new("\"usage\""), Vec::new());
        loop {
            line.clear();
            log.read_until(b'\n', &mut line)?;
            if line.last() != Some(&b'\n') {
                break; // the end, or still being written
            }
            at += line.len() as u64;
            if has_usage.find(&line).is_none() {
                continue;
            }
            #[cfg(test)]
            {
                self.parsed += 1;
            }
            // One message is logged several times, once per part, each with the usage so far.
            if let Some((id, message)) = reply(&line, topic).filter(|(_, message)| message.at >= day) {
                self.messages.insert(id.unwrap_or_else(|| format!("{}:{at}", path.display())), message);
            }
        }
        self.read.insert(path.to_owned(), at);
        Ok(())
    }
}

/// A line's message id and its tokens, if it's a reply of Claude's.
fn reply(line: &[u8], topic: &Arc<str>) -> Option<(Option<String>, Message)> {
    let entry: Value = serde_json::from_slice(line).ok()?;
    if entry["type"] != "assistant" {
        return None;
    }
    let message = &entry["message"];
    let usage = message["usage"].as_object()?;
    let count = |name: &str| usage.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    let id = message["id"].as_str().filter(|id| !id.is_empty()).map(str::to_owned);
    let new = count("input_tokens") + count("cache_creation_input_tokens") + count("output_tokens");
    let at = crate::time::parse(entry["timestamp"].as_str()?)?;
    Some((id, Message { topic: Arc::clone(topic), at, again: count("cache_read_input_tokens"), new }))
}

/// The folder a session started in, from the first of its logs that says. `folder`
/// alone can't tell app's worktree two-x from app-two's x: both are ...-app-two-x.
fn session_folder(folder: &str, logs: &[&Path]) -> Option<String> {
    let has_cwd = memmem::Finder::new("\"cwd\"");
    let mut seen = HashSet::new();
    for path in logs.iter().filter(|path| seen.insert(**path)) {
        let Ok(file) = File::open(path) else { continue };
        let (mut log, mut line) = (BufReader::new(file), Vec::new());
        while log.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
            if has_cwd.find(&line).is_some() {
                let cwd = serde_json::from_slice::<Value>(&line).ok().and_then(|entry| Some(entry["cwd"].as_str()?.to_owned()));
                if let Some(cwd) = cwd.filter(|cwd| folder_name(cwd) == folder) {
                    return Some(cwd);
                }
            }
            line.clear();
        }
    }
    None
}

/// Every log in a folder and those below it, but not through links.
fn walk(folder: &Path, found: &mut Vec<PathBuf>) {
    let mut below = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            below.push(path);
        } else if path.as_os_str().as_encoded_bytes().ends_with(b".jsonl") && !path.is_dir() {
            found.push(path);
        }
    }
    below.iter().for_each(|folder| walk(folder, found));
}

/// The path without links, also where the end of it isn't there yet.
fn real(path: &Path) -> PathBuf {
    match (path.canonicalize(), path.parent(), path.file_name()) {
        (Ok(path), _, _) => path,
        (_, Some(parent), Some(name)) => real(parent).join(name),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // The only test that sets HOME.
    #[test]
    fn only_what_was_added_is_read() {
        let home = std::env::temp_dir().join(format!("heel-panes-test-{}", std::process::id()));
        std::env::set_var("HOME", &home);
        let root = home.join(".herdr/worktrees/app");
        let cwd = root.join("feat-x").to_string_lossy().into_owned();
        let path = all_logs().join(folder_name(&cwd)).join("s1.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let line = |id| {
            format!(
                "{}\n",
                serde_json::json!({"type": "assistant", "cwd": cwd, "timestamp": "2026-03-01T12:00:00.000Z",
                    "message": {"id": id, "usage": {"input_tokens": 1000}}})
            )
        };
        let add = |text: &str| {
            fs::OpenOptions::new().create(true).append(true).open(&path).unwrap().write_all(text.as_bytes()).unwrap()
        };
        let (mut tokens, second) = (Tokens::new(&root, true), line("m2"));
        add(&line("m1"));
        assert_eq!(tokens.look(0.0)[0].new, 1000.0);
        tokens.parsed = 0;
        add(&second[..40]);
        tokens.look(0.0);
        assert_eq!(tokens.parsed, 0);
        add(&second[40..]);
        tokens.look(0.0);
        let totals = tokens.look(0.0);
        assert_eq!((tokens.parsed, totals.len(), totals[0].new, totals[0].topic.as_str()), (1, 1, 2000.0, "feat-x"));
        fs::remove_dir_all(&home).unwrap();
    }
}
