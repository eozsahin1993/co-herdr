//! Threads that look again and again, and small files.

use crate::shown::Shown;
use serde_json::Value;
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use std::{fs, thread};

/// None if it broke off, by something odd that nobody thought of. Whoever goes by what it finds has to say so then: what was
/// found before stays there, and looks as if it were so now.
pub fn whole<T>(work: impl FnOnce() -> T) -> Option<T> {
    #[cfg(test)]
    if !crate::world::may_break() {
        return Some(work()); // so that a test fails by it
    }
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// While it's there, Ctrl-C and the like wait: nothing may stop halfway.
pub struct Calm(libc::sigset_t);

impl Calm {
    pub fn new() -> Self {
        // SAFETY: sets of signals that are filled before they are read, and only this thread's are changed.
        unsafe {
            let (mut wait, mut before) = (std::mem::zeroed(), std::mem::zeroed());
            libc::sigemptyset(&mut wait);
            for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT] {
                libc::sigaddset(&mut wait, signal);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &wait, &mut before);
            Calm(before)
        }
    }
}

impl Drop for Calm {
    fn drop(&mut self) {
        // SAFETY: the set that new() was given.
        unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &self.0, std::ptr::null_mut()) };
    }
}

/// For work that is done again and again: whether it breaks off each time. Once can be by chance, and the next time it's fine.
#[derive(Default)]
pub struct Breaks(u32);

impl Breaks {
    /// What that gives, and None if it broke off, as `whole`.
    pub fn watch<T>(&mut self, work: impl FnOnce() -> T) -> Option<T> {
        let done = whole(work);
        self.0 = if done.is_some() { 0 } else { self.0.saturating_add(1) };
        done
    }

    /// Whether it did the last two times, so that somebody has to be told.
    pub fn again(&self) -> bool {
        self.0 >= 2
    }
}

/// A thread for what goes on by itself for as long as the program runs. If it breaks off, it begins again a moment later.
pub fn goes_on(mut work: impl FnMut() + Send + 'static) {
    thread::spawn(move || loop {
        let _ = catch_unwind(AssertUnwindSafe(&mut work));
        thread::sleep(Duration::from_secs(1));
    });
}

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
    let (folder, name) = path.parent().zip(path.file_name()).ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(folder)?;
    let temp = folder.join(format!("{}.tmp-{}", name.to_string_lossy(), std::process::id()));
    let written = || {
        let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temp)?;
        file.write_all(format!("{data}\n").as_bytes())?;
        fs::rename(&temp, path)
    };
    written().inspect_err(|_| drop(fs::remove_file(&temp)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn what_breaks_off_begins_again() {
        let ((told, heard), mut times) = (channel(), 0);
        goes_on(move || {
            times += 1;
            let _ = told.send(times);
            assert!(times > 1, "it breaks off here");
        });
        let next = || heard.recv_timeout(Duration::from_secs(20));
        assert_eq!((next(), next()), (Ok(1), Ok(2)));
    }
}
