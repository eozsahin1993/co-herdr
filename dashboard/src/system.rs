//! Threads that look again and again, and small files.

use crate::shown::Shown;
use serde_json::Value;
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;
use std::{fs, thread};

/// Call work again and again, on a thread of its own, so a slow answer never stops the drawing.
/// `hidden` is the seconds between while nobody sees the pane.
pub fn every(shown: &Arc<Shown>, seconds: u64, hidden: u64, mut work: impl FnMut() + Send + 'static) {
    again(shown, (seconds, hidden), move || {
        work();
        (seconds, hidden)
    });
}

/// The same for work that says itself how long to wait until the next time, or `else_wait` if it broke.
pub fn again(shown: &Arc<Shown>, else_wait: (u64, u64), work: impl FnMut() -> (u64, u64) + Send + 'static) {
    #[cfg(test)]
    let Some(work) = crate::world::again(shown, work) else {
        return;
    };
    let (shown, mut work) = (Arc::clone(shown), work);
    thread::spawn(move || loop {
        // Odd data must not end the thread: the next look may be fine.
        let (seconds, hidden) = catch_unwind(AssertUnwindSafe(&mut work)).unwrap_or(else_wait);
        shown.rest(seconds, hidden);
    });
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
