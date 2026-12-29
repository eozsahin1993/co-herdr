//! Threads that look again and again, the commands they run, and small files.

use crate::herdr::Shown;
use serde_json::Value;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, thread};

/// Call work again and again, on a thread of its own, so a slow answer never stops the drawing.
/// `hidden` is the seconds between while nobody sees the pane.
pub fn every(shown: &Arc<Shown>, seconds: u64, hidden: u64, mut work: impl FnMut() + Send + 'static) {
    let shown = Arc::clone(shown);
    thread::spawn(move || loop {
        // Odd data must not end the thread: the next look may be fine.
        let _ = catch_unwind(AssertUnwindSafe(&mut work));
        shown.rest(seconds, hidden);
    });
}

/// What a command prints, or None if it fails or takes longer than 30 seconds.
pub fn run(command: &str, args: &[&str]) -> Option<String> {
    end_of(command, args).filter(|(passed, _)| *passed).map(|(_, out)| out)
}

/// What it prints, also if it fails.
pub fn says(command: &str, args: &[&str]) -> Option<String> {
    end_of(command, args).map(|(_, out)| out)
}

/// It took longer than it may.
#[derive(Debug, PartialEq)]
pub struct TooLong;

/// What a command prints, or None if it fails, for one that may take only so long.
pub fn run_within(limit: Duration, command: &str, args: &[&str]) -> Result<Option<String>, TooLong> {
    Ok(end_within(limit, command, args)?.filter(|(passed, _)| *passed).map(|(_, out)| out))
}

/// Whether it passed, and what it printed.
fn end_of(command: &str, args: &[&str]) -> Option<(bool, String)> {
    end_within(Duration::from_secs(30), command, args).ok()?
}

fn end_within(limit: Duration, command: &str, args: &[&str]) -> Result<Option<(bool, String)>, TooLong> {
    let end = Instant::now() + limit;
    let child = Command::new(command).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else { return Ok(None) };
    let Some(mut stdout) = child.stdout.take() else { return Ok(None) };
    let (tell, told) = channel();
    thread::spawn(move || {
        let mut out = Vec::new();
        let _ = tell.send(stdout.read_to_end(&mut out).map(|_| out));
    });
    let out = told.recv_timeout(end.saturating_duration_since(Instant::now()));
    if out.is_err() {
        let _ = child.kill();
    }
    let status = child.wait();
    let (Ok(out), Ok(status)) = (out.map_err(|_| TooLong)?, status) else { return Ok(None) };
    Ok(Some((status.success(), String::from_utf8_lossy(&out).into_owned())))
}

pub fn run_json(command: &str, args: &[&str]) -> Option<Value> {
    serde_json::from_str(&run(command, args)?).ok()
}

/// A file's JSON, or null.
pub fn load(path: &Path) -> Value {
    fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

/// What tells a changed file from the same one, and None without the file.
pub type Stamp = Option<(i64, i64, u64, u64)>;

pub fn stamp(path: impl AsRef<Path>) -> Stamp {
    let info = fs::metadata(path).ok()?;
    Some((info.mtime(), info.mtime_nsec(), info.len(), info.ino()))
}

/// Write it to a file beside that one, which then takes its place at once.
pub fn save(path: &Path, data: &Value) -> io::Result<()> {
    let folder = path.parent().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(folder)?;
    let temp = folder.join(format!("tmp-{}", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)?
        .write_all(data.to_string().as_bytes())?;
    fs::rename(&temp, path)
}
