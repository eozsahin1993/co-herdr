//! Threads that look again and again, and small files.

use crate::shown::Shown;
use serde_json::Value;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};
use std::{fs, thread};

/// Makes a folder there that only this user can open, with a name that begins like that and that nothing has yet.
pub fn new_folder(beside: &Path, begins: &str) -> io::Result<PathBuf> {
    let mut last = 0;
    loop {
        let folder = beside.join(format!("{begins}{}-{last}", std::process::id()));
        match fs::DirBuilder::new().mode(0o700).create(&folder) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && last < 100 => last += 1,
            made => return made.map(|()| folder),
        }
    }
}

/// Whether it's a folder, and no link to one, in which nothing has come or gone for a day: of a run that was killed, if it's one that a run
/// takes away again.
pub fn is_old_folder(path: &Path) -> bool {
    const DAY: Duration = Duration::from_secs(24 * 3600);
    path.symlink_metadata()
        .is_ok_and(|one| one.is_dir() && one.modified().is_ok_and(|at| at.elapsed().is_ok_and(|age| age > DAY)))
}

/// None if it broke off, by something odd that nobody thought of. Whoever goes by what it finds has to say so then: what was
/// found before stays there, and looks as if it were so now.
pub fn whole<T>(work: impl FnOnce() -> T) -> Option<T> {
    #[cfg(test)]
    if !crate::world::may_break() {
        return Some(work()); // so that a test fails by it
    }
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// Whether both are there, and are one and the same: also by another path, as through a link.
pub fn are_same(one: &Path, other: &Path) -> bool {
    let its = |path| fs::metadata(path).map(|file| (file.dev(), file.ino())).ok();
    its(one).is_some_and(|one| its(other) == Some(one))
}

/// Whether that says only that there is no such file.
pub fn is_nothing(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

/// Whether it's a link to what isn't there now, as on a disk that is away.
pub fn leads_nowhere(link: &Path) -> bool {
    link.is_symlink() && link.metadata().is_err_and(|error| is_nothing(&error))
}

/// The folder on the way to that file, or the file itself, that does.
pub fn lost_on_the_way(file: &Path) -> Option<&Path> {
    file.ancestors().find(|part| leads_nowhere(part))
}

/// Where to keep a file of the user's that is in the way or is about to be changed: `<name>.before-heel` beside it, or with the
/// time behind that, but never where something is, such as an earlier one.
pub fn place_to_keep(file: &Path) -> PathBuf {
    let named = |more: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(".before-heel");
        name.push(more);
        PathBuf::from(name)
    };
    let dated = format!(".{}", crate::time::in_a_name(crate::time::now()));
    let more = (2..).map(|n| format!("{dated}-{n}"));
    let is_free = |place: &PathBuf| place.symlink_metadata().is_err();
    [String::new(), dated.clone()].into_iter().chain(more).map(|more| named(&more)).find(is_free).unwrap_or_else(|| named(&dated))
}

/// Whether that, behind a file's name, is from there. Until 0.4.0 Heel was called co-herdr.
fn is_from_heel(behind: &str) -> bool {
    let Some(more) = [".before-heel", ".before-co-herdr"].iter().find_map(|one| behind.strip_prefix(one)) else { return false };
    let is_number = |text: &&str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    let is_dated = |time: &str| {
        let parts: Vec<&str> = time.split('-').collect();
        parts.iter().all(is_number) && matches!(parts[..], [day, time] | [day, time, _] if day.len() == 8 && time.len() == 6)
    };
    more.is_empty() || more.strip_prefix('.').is_some_and(is_dated)
}

/// What is kept of that file in such places, in order.
pub fn all_kept(file: &Path) -> io::Result<Vec<PathBuf>> {
    let its = file.file_name().unwrap_or_default().to_string_lossy();
    // For a name alone it's the folder that this runs in.
    let folder = file.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let all = match fs::read_dir(folder) {
        Err(error) if is_nothing(&error) => return Ok(vec![]),
        all => all?.map(|one| one.map(|one| one.file_name())).collect::<io::Result<Vec<_>>>()?,
    };
    let mut kept: Vec<_> =
        all.iter().filter(|name| name.to_string_lossy().strip_prefix(&*its).is_some_and(is_from_heel)).collect();
    kept.sort();
    Ok(kept.into_iter().map(|name| file.with_file_name(name)).collect())
}

/// The oldest of them: the file as it was when Heel first changed it.
pub fn first_kept(file: &Path) -> Option<PathBuf> {
    all_kept(file).ok()?.into_iter().next()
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

/// While it's there, Ctrl-C ends this program with these last words, and not just so.
pub struct Stops(Option<libc::sigaction>);

/// The words, and whether something may stand in their line of the terminal, as from Busy.
static LAST_WORDS: OnceLock<(String, bool)> = OnceLock::new();

/// Only what is allowed in a signal handler: write() and _exit().
extern "C" fn stops(_: libc::c_int) {
    let Some((words, in_terminal)) = LAST_WORDS.get() else { return };
    let line = if *in_terminal { "\r\x1b[K" } else { "" };
    for (to, text) in [(1, line), (2, words.as_str())] {
        // SAFETY: a text that stays as it is until the program ends.
        unsafe { libc::write(to, text.as_ptr().cast(), text.len()) };
    }
    // SAFETY: nothing of this program has to be put in order.
    unsafe { libc::_exit(128 + libc::SIGINT) }
}

impl Stops {
    /// The first words count, if there are others later.
    pub fn with(words: &str) -> Self {
        if cfg!(test) {
            return Stops(None); // Ctrl-C is for whoever runs the tests
        }
        let _ = LAST_WORDS.set((words.to_owned(), crate::ask::is_in_terminal()));
        // SAFETY: structures that are filled before they are read, and a handler that does only what one may.
        unsafe {
            let (mut now, mut was): (libc::sigaction, libc::sigaction) = (std::mem::zeroed(), std::mem::zeroed());
            now.sa_sigaction = stops as extern "C" fn(libc::c_int) as libc::sighandler_t;
            now.sa_flags = libc::SA_RESTART;
            // One that is ignored stays so, as under nohup.
            if libc::sigaction(libc::SIGINT, std::ptr::null(), &mut was) == 0 && was.sa_sigaction != libc::SIG_IGN {
                libc::sigaction(libc::SIGINT, &now, std::ptr::null_mut());
            }
            Stops(Some(was))
        }
    }
}

impl Drop for Stops {
    fn drop(&mut self) {
        if let Some(was) = &self.0 {
            // SAFETY: what was there before.
            unsafe { libc::sigaction(libc::SIGINT, was, std::ptr::null_mut()) };
        }
    }
}

/// Shows in a terminal that this is at work, for as long as it's there.
pub struct Busy(Option<(mpsc::Sender<()>, thread::JoinHandle<()>)>);

impl Busy {
    pub fn new(what: &str) -> Self {
        Busy::shows(what, false)
    }

    /// For what can take long: with the seconds since then.
    pub fn timed(what: &str) -> Self {
        Busy::shows(what, true)
    }

    fn shows(what: &str, timed: bool) -> Self {
        if cfg!(test) || !crate::ask::prints_to_terminal() {
            return Busy(None);
        }
        let (what, since) = (what.to_owned(), Instant::now());
        let (ends, ended) = mpsc::channel();
        let shows = move || {
            let say = |text: &str| {
                let _ = io::stdout().write_all(text.as_bytes()).and_then(|()| io::stdout().flush());
            };
            for sign in ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'].into_iter().cycle() {
                let passed = if timed { format!(" · {} s", since.elapsed().as_secs()) } else { String::new() };
                say(&format!("\r\x1b[K{sign} {what}{passed}"));
                if ended.recv_timeout(Duration::from_millis(100)) != Err(mpsc::RecvTimeoutError::Timeout) {
                    return say("\r\x1b[K");
                }
            }
        };
        // Signals go to the thread that does the work: where that is calm, they wait.
        let _calm = Calm::new();
        Busy(Some((ends, thread::spawn(shows))))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        if let Some((ends, shows)) = self.0.take() {
            drop(ends);
            let _ = shows.join();
        }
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
    fs::read(path).ok().and_then(|text| json(&text)).unwrap_or_default()
}

/// The JSON in that, also if there is half a character in it, as where a name was cut within an emoji: as with jq, a � takes its
/// place.
pub fn json(text: &[u8]) -> Option<Value> {
    serde_json::from_slice(text).or_else(|_| serde_json::from_str(&mended(text))).ok()
}

fn mended(text: &[u8]) -> String {
    // Of a \u1234 at the beginning. Some characters are written as two of those, a first and a second half.
    let number = |text: &str| u16::from_str_radix(text.strip_prefix("\\u")?.get(..4)?, 16).ok();
    let is = |half: std::ops::Range<u16>, text: Option<&str>| text.and_then(number).is_some_and(|number| half.contains(&number));
    let text = String::from_utf8_lossy(text);
    let mut rest = text.trim_start_matches('\u{feff}');
    let mut mended = String::with_capacity(rest.len());
    while let Some(at) = rest.find('\\') {
        let (before, escape) = rest.split_at(at);
        mended += before;
        let whole = if is(0xd800..0xdc00, Some(escape)) && is(0xdc00..0xe000, escape.get(6..)) {
            12
        } else if is(0xd800..0xe000, Some(escape)) {
            mended.push('\u{fffd}');
            rest = &escape[6..];
            continue;
        } else {
            1 + escape[1..].chars().next().map_or(0, char::len_utf8)
        };
        mended += &escape[..whole];
        rest = &escape[whole..];
    }
    mended + rest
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

    #[test]
    fn half_a_character_doesnt_make_json_unreadable() {
        let read = |text: &[u8]| json(text).map(|json| json["a"].as_str().unwrap_or_default().to_owned());
        for (text, a) in [
            (&br#"{"a": "b\u00e9\ud83d\ude00"}"#[..], "b\u{e9}\u{1f600}"),
            (br#"{"a": "b\ud83d"}"#, "b\u{fffd}"),
            (br#"{"a": "\ude00b\\ud83d\"\ud83d\ude00"}"#, "\u{fffd}b\\ud83d\"\u{1f600}"),
            (br#"{"a": "\ud83d\ud83d\ude00\ud83d\n"}"#, "\u{fffd}\u{1f600}\u{fffd}\n"),
            (b"{\"a\": \"b\xff\"}", "b\u{fffd}"),
            (b"\xef\xbb\xbf{\"a\": \"b\"}", "b"),
        ] {
            assert_eq!(read(text).as_deref(), Some(a), "{}", String::from_utf8_lossy(text));
        }
        for none in [&b""[..], b"{", br#"{"a": "\ud83d"#, br#"{"a": "\"#, br#"{"a": "\ud8"}"#] {
            assert_eq!(read(none), None);
        }
    }
}
