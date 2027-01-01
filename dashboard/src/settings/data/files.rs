//! The files that the settings are in, and all that writes them. In ~/.config/heel, which bin/installed.sh knows:
//!
//!     settings.md                   for all projects: settings, and the user's rules
//!     projects/<project>.md         the settings of one project, where it differs
//!     projects/notes/<project>.md   its rules and its "Next up" list
//!     backup/                       files as they were before `tidy` or `carry` changed them
//!     state/said-color              the files with a color from before that can't be written, as `carry` last said it
//!     state/settings.lock           a link to the number of the process that writes, as older versions of Heel have it too
//!     <one of them>.new-<process>   it's just being written. Else its process was killed, or a message names it: see `clear_up`
//!
//! They are the user's: some are links into a repo of theirs, and an editor or another tool that knows no lock can write
//! in them at any time. So each is changed as a whole and only if it's still what was read, and a link stays one.

use crate::ask::{end_of, Group};
use crate::settings::logic::catalog::{Key, Role};
use crate::settings::logic::in_force::{File, Result};
use crate::settings::logic::lines::{bytes, text, In, Lines};
use crate::settings::logic::tidy::{with_moved, Untidy};
use crate::system::Calm;
use std::ffi::{CString, OsString};
use std::io::{Error, ErrorKind, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use std::{fs, thread};

/// How often something is tried again when someone else writes at the same moment.
pub const TRIES: usize = 20;

pub fn path(name: &str) -> PathBuf {
    PathBuf::from(OsString::from_vec(bytes(name)))
}

/// The folder that it's in.
fn folder(name: &str) -> &str {
    match name.rfind('/') {
        Some(0) => "/",
        Some(end) => &name[..end],
        None => ".",
    }
}

/// What is in that file, None without one.
pub fn read(name: &str) -> Result<Option<String>> {
    match fs::read(path(name)) {
        Ok(found) => Ok(Some(text(&found))),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(_) => Err(format!("couldn't read {name}")),
    }
}

fn may(name: &str, what: libc::c_int) -> bool {
    CString::new(bytes(name)).is_ok_and(|name| {
        // SAFETY: a string that ends with a zero, which access() only reads.
        unsafe { libc::access(name.as_ptr(), what) == 0 }
    })
}

pub fn readable(name: &str) -> bool {
    may(name, libc::R_OK)
}

fn writable(name: &str) -> bool {
    may(name, libc::W_OK)
}

/// The file itself, or what it leads to if it's a link.
fn target_of(name: &str) -> Result<String> {
    let mut to = name.to_owned();
    for _ in 0..40 {
        let Ok(link) = fs::read_link(path(&to)) else { return Ok(to) };
        let link = text(&link.into_os_string().into_vec());
        to = if link.starts_with('/') { link } else { format!("{}/{link}", folder(&to)) };
    }
    Err(format!("{name} is a link that leads nowhere"))
}

/// Only one session writes at a time.
struct Lock {
    path: PathBuf,
    owner: PathBuf,
    _calm: Calm,
}

impl Drop for Lock {
    fn drop(&mut self) {
        if fs::read_link(&self.path).is_ok_and(|owner| owner == self.owner) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Whether the process that a lock names is gone, as after a kill -9: then the lock doesn't count.
fn is_gone(owner: &std::path::Path) -> bool {
    let Some(process) = owner.to_str().and_then(|owner| owner.parse().ok()).filter(|&process: &i32| process > 0) else {
        return true;
    };
    // SAFETY: signal 0 only asks.
    let there = unsafe { libc::kill(process, 0) } == 0;
    !there && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// Take a lock away whose owner is gone. One at a time, and looking again: another may have done so, and have its own there now.
fn take_away(state: &str, lock: &std::path::Path) {
    let Ok(folder) = fs::File::open(path(state)) else { return };
    // SAFETY: an open file, whose own lock ends with it.
    unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&folder), libc::LOCK_EX) };
    if fs::read_link(lock).is_ok_and(|owner| is_gone(&owner)) {
        let _ = fs::remove_file(lock);
    }
}

#[cfg(test)]
pub type Meanwhile = Box<dyn FnMut(&str, bool)>;

/// What a tidy has done so far.
#[derive(Default)]
struct Moved {
    /// The notes as they were before.
    base: Option<String>,
    /// And as this left them, if it wrote any.
    mine: Option<String>,
    /// The project's file as it's about to be, and what to say once it is.
    done: Option<(String, String)>,
    /// Whether the project's file couldn't come back.
    is_gone: bool,
}

/// A name beside that file which nothing has yet. So what is left there, as a message says it, stays until someone takes it away.
fn beside(to: &str) -> String {
    let name =
        |number| format!("{to}.new-{}{}", std::process::id(), if number == 1 { String::new() } else { format!(".{number}") });
    (1..).map(name).find(|name| fs::symlink_metadata(path(name)).is_err()).expect("one of them is free")
}

#[cfg(test)]
thread_local! {
    /// What this thread finds beside a file has been there for long.
    pub static IS_LATER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Nothing has been done with that file for an hour. By the time of its last change, which nobody can set and `cp -p` doesn't copy. That
/// its process is gone says it for this computer only: another one, or a container, may have the same files and be writing just now.
fn is_old(found: &fs::Metadata) -> bool {
    #[cfg(test)]
    if IS_LATER.get() {
        return true;
    }
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |since| since.as_secs());
    i64::try_from(now).is_ok_and(|now| now - found.ctime() > 60 * 60)
}

/// The files with such a name beside that one whose process is surely gone.
fn left_beside(to: &str) -> Vec<String> {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|digit| digit.is_ascii_digit());
    let is_left = |name: &String| {
        let Some(rest) = name.strip_prefix(to).and_then(|rest| rest.strip_prefix(".new-")) else { return false };
        let (process, number) = rest.split_once('.').unwrap_or((rest, "1"));
        let is_file = || fs::symlink_metadata(path(name)).is_ok_and(|found| found.is_file() && is_old(&found));
        is_number(process) && is_number(number) && is_gone(std::path::Path::new(process)) && is_file()
    };
    let Ok(all) = fs::read_dir(path(folder(to))) else { return Vec::new() };
    all.flatten().map(|one| format!("{}/{}", folder(to), text(&one.file_name().into_vec()))).filter(is_left).collect()
}

/// Why a file didn't get its new content.
struct Failed {
    why: String,
    /// What was there before isn't at its place any more, but in the file that `why` names.
    is_gone: bool,
    /// Someone has taken the file away or changed it, so it may be only that.
    is_changed: bool,
}

impl From<String> for Failed {
    fn from(why: String) -> Self {
        Failed { why, is_gone: false, is_changed: false }
    }
}

/// These two files change places, all at once: there is one at any moment, and whatever someone else has just put there or written in it
/// is in one of them.
fn swap(one: &str, other: &str) -> std::io::Result<()> {
    let (one, other) = (CString::new(bytes(one))?, CString::new(bytes(other))?);
    // SAFETY: two strings that end with a zero, which are only read.
    #[cfg(target_os = "macos")]
    let failed = unsafe { libc::renamex_np(one.as_ptr(), other.as_ptr(), libc::RENAME_SWAP) } != 0;
    // SAFETY: the same. Not every C library has a function for it.
    #[cfg(not(target_os = "macos"))]
    let failed = unsafe {
        let here = libc::AT_FDCWD;
        libc::syscall(libc::SYS_renameat2, here, one.as_ptr(), here, other.as_ptr(), libc::RENAME_EXCHANGE) != 0
    };
    if failed {
        Err(Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Puts `new` in the place of `to`. The name that the file has now which was there.
pub fn change_places(new: &str, to: &str) -> std::io::Result<String> {
    #[cfg(test)]
    if IN_STEPS.get() {
        return change_in_steps(new, to);
    }
    swap(new, to).map(|()| new.to_owned()).or_else(|_| change_in_steps(new, to))
}

/// For a disk that can't do it at once. What an editor puts there right between the two steps is lost, and on one that knows no second
/// names either, what anyone writes there.
fn change_in_steps(new: &str, to: &str) -> std::io::Result<String> {
    fs::symlink_metadata(path(new))?;
    let (old, is_there) = (beside(to), |name: &str| fs::symlink_metadata(path(name)).is_ok());
    // A disk over the network can have done what it says it hasn't, here and below.
    if fs::hard_link(path(to), path(&old)).is_err() && !is_there(&old) {
        fs::copy(path(to), path(&old)).inspect_err(|_| drop(fs::remove_file(path(&old))))?;
    }
    if let Err(error) = fs::rename(path(new), path(to)) {
        if is_there(new) {
            let _ = fs::remove_file(path(&old));
            return Err(error);
        }
    }
    Ok(old)
}

#[cfg(test)]
thread_local! {
    /// As on such a disk, for what this thread writes.
    pub static IN_STEPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The files of one project.
pub struct Files {
    pub data: String,
    /// Whether the folder was there at the start.
    was_there: bool,
    pub project: String,
    pub shared: String,
    pub own: String,
    pub notes: String,
    lock: Option<Lock>,
    /// What someone else does right before a file is looked at the last time (true), or right after.
    #[cfg(test)]
    pub meanwhile: std::cell::RefCell<Option<Meanwhile>>,
}

impl Files {
    pub fn new(data: &str, project: &str) -> Self {
        Files {
            data: data.to_owned(),
            was_there: path(data).is_dir(),
            project: project.to_owned(),
            shared: format!("{data}/settings.md"),
            own: format!("{data}/projects/{project}.md"),
            notes: format!("{data}/projects/notes/{project}.md"),
            lock: None,
            #[cfg(test)]
            meanwhile: Default::default(),
        }
    }

    pub fn path(&self, file: In) -> &str {
        match file {
            In::Shared => &self.shared,
            In::Own => &self.own,
            In::Notes => &self.notes,
        }
    }

    /// All three, as they are now.
    pub fn read(&self) -> [File; 3] {
        [In::Shared, In::Own, In::Notes].map(|file| {
            let name = self.path(file);
            let text = read(name);
            File {
                path: name.to_owned(),
                is_there: path(name).exists(),
                said: text.clone().map(|text| Lines::of(&text.unwrap_or_default())),
                text: text.unwrap_or_default(),
            }
        })
    }

    // --- Writing ---

    /// Two sessions may write at once, so this one waits for its turn. What was read before has to be read again after it.
    pub fn lock(&mut self) -> Result<()> {
        if self.lock.is_some() {
            return Ok(());
        }
        let (data, state) = (self.data.clone(), format!("{}/state", self.data));
        let lock = path(&format!("{state}/settings.lock"));
        let owner = PathBuf::from(std::process::id().to_string());
        let mut tries = 0;
        loop {
            let calm = Calm::new();
            // Gone since it was read, someone is moving it: made here, it would be a second one.
            let there = !self.was_there || path(&data).is_dir();
            if there && fs::create_dir_all(path(&state)).is_ok() && symlink(&owner, &lock).is_ok() {
                self.lock = Some(Lock { path: lock, owner, _calm: calm });
                return Ok(());
            }
            drop(calm);
            if path(&state).is_dir() {
                if !writable(&state) {
                    return Err(format!("can't write in {state}, so nothing was changed"));
                }
            } else if !self.was_there || (path(&data).is_dir() && !writable(&data)) {
                return Err(format!("can't write in {data}, so nothing was changed"));
            }
            if fs::read_link(&lock).is_ok_and(|owner| is_gone(&owner)) {
                take_away(&state, &lock);
            }
            tries += 1;
            if tries == 100 {
                return Err(if path(&state).is_dir() {
                    format!(
                        "another session has been changing the settings for 10 seconds, so nothing was changed. If none is: rm {}",
                        lock.display()
                    )
                } else {
                    format!("{state} isn't there and can't be made, so nothing was changed")
                });
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn unlock(&mut self) {
        self.lock = None;
    }

    /// For the tests: what someone else does at that moment.
    fn others(&self, _name: &str, _first: bool) {
        #[cfg(test)]
        if let Some(work) = self.meanwhile.borrow_mut().as_mut() {
            work(_name, _first);
        }
    }

    /// Give the file that content, all at once, so that nobody reads half of one. If it's a link, what it leads to changes and
    /// the link stays. False if it's no longer what `before` says, None for no file: someone else, who knows no lock, has just
    /// written there, and it stays as they left it.
    pub fn put(&self, name: &str, content: &str, before: Option<&str>) -> Result<bool> {
        self.try_to_put(name, content, before).map_err(|failed| failed.why)
    }

    fn try_to_put(&self, name: &str, content: &str, before: Option<&str>) -> std::result::Result<bool, Failed> {
        let to = target_of(name)?;
        let _calm = Calm::new();
        fs::create_dir_all(path(folder(&to))).map_err(|_| format!("can't write in {}, so nothing was changed", folder(&to)))?;
        let new = beside(&to);
        let clear = |name: &str| drop(fs::remove_file(path(name)));
        let stays = || {
            clear(&new);
            Failed::from(format!("couldn't write {to}, so it stays as it is"))
        };
        let is = |name: &str, content: &str| fs::read(path(name)).is_ok_and(|now| text(&now) == content);
        // Checked, as a full disk must not leave half a file.
        let is_filled = || {
            #[cfg(test)]
            self.others(&format!("copies {to}"), true);
            let is_it = self.fill(&to, &new, content, before.is_some()).is_ok() && is(&new, content);
            if !is_it {
                clear(&new);
            }
            is_it
        };
        // Twice, as the file may have been away only then.
        if !is_filled() && !is_filled() {
            let why = format!("couldn't write beside {to}, so it stays as it is");
            return Err(Failed { why, is_gone: false, is_changed: before.is_some_and(|before| !is(&to, before)) });
        }
        let Some(before) = before else {
            self.others(name, true);
            // Not over one that someone has just made. Some disks know no second names: there it's moved.
            let is_made = match fs::hard_link(path(&new), path(&to)) {
                Ok(()) => true,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
                Err(_) => fs::rename(path(&new), path(&to)).map(|()| true).map_err(|_| stays())?,
            };
            clear(&new);
            return Ok(is_made);
        };
        self.others(name, true);
        if !is(&to, before) {
            clear(&new);
            return Ok(false);
        }
        self.others(name, false);
        let old = match change_places(&new, &to) {
            Ok(old) => old,
            // Some editors take the old one away first.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                clear(&new);
                return Ok(false);
            }
            Err(_) => return Err(stays()),
        };
        if is(&old, before) {
            clear(&old);
            return Ok(true);
        }
        // Someone has written there right between the look and the move, so theirs comes back.
        self.others(&old, false);
        let gone =
            |_| Failed { why: format!("couldn't put {to} back as it was: that is in {old}"), is_gone: true, is_changed: false };
        let ours = change_places(&old, &to).map_err(gone)?;
        // And if someone has written in the new one before that, it isn't for this one to say how the two belong together.
        if !is(&ours, content) {
            return Err(format!("{to} was written twice at once: what came second is in {ours}").into());
        }
        clear(&ours);
        Ok(false)
    }

    /// Take a file away that this one has made. False if it's no longer what `before` says: then it stays. A link to it stays too.
    fn take_back(&self, name: &str, before: &str) -> Result<bool> {
        let to = target_of(name)?;
        let _calm = Calm::new();
        let is = |name: &str| fs::read(path(name)).is_ok_and(|now| text(&now) == before);
        self.others(name, true);
        if !is(&to) {
            return Ok(!path(&to).exists());
        }
        self.others(name, false);
        // First it's only moved: someone may have written there since the look, or have put another file there.
        let old = beside(&to);
        fs::rename(path(&to), path(&old)).map_err(|_| format!("couldn't take {to} away"))?;
        let is_ours = is(&old);
        if !is_ours {
            // Never over one that is there again. Some disks know no second names: there it's moved.
            let back = fs::hard_link(path(&old), path(&to));
            let is_moved = || fs::rename(path(&old), path(&to)).is_ok();
            if back.is_err_and(|error| error.kind() == ErrorKind::AlreadyExists || !is_moved()) {
                return Err(format!("couldn't put {to} back as it was: that is in {old}"));
            }
        }
        let _ = fs::remove_file(path(&old));
        Ok(is_ours)
    }

    /// Write it to `half`, a new file that anyone may read or write who may do so with `to`.
    fn fill(&self, to: &str, half: &str, content: &str, is_there: bool) -> std::io::Result<()> {
        if is_there {
            // With who owns it and who may do what, also where that's a list (an ACL), which fs::copy leaves out on Linux.
            let mut copy = Command::new("cp");
            copy.arg("-p").args([path(to), path(half)]);
            if !end_of(copy, Duration::from_secs(10), Group::Ours).is_ok_and(|end| end.status == Some(0)) {
                return Err(ErrorKind::Other.into());
            }
        }
        // If the copy is gone by now, it fails: a new one would have other rights.
        let mut file = fs::OpenOptions::new().write(true).create(!is_there).truncate(true).open(path(half))?;
        file.write_all(&bytes(content))?;
        // Else, after a power cut, the file could be there without its content, and the old one be gone. Not every disk can do that. But
        // some say only here that they're full.
        let isnt_there = |error: &Error| [libc::EIO, libc::ENOSPC, libc::EDQUOT].map(Some).contains(&error.raw_os_error());
        file.sync_all().or_else(|error| if isnt_there(&error) { Err(error) } else { Ok(()) })
    }

    /// Change a file, whatever others do with it meanwhile.
    fn rewrite(&self, name: &str, change: impl Fn(&str) -> String) -> Result<()> {
        for _ in 0..TRIES {
            let before = read(name).map_err(|error| format!("{error}, so it stays as it is"))?;
            if self.put(name, &change(before.as_deref().unwrap_or_default()), before.as_deref())? {
                return Ok(());
            }
        }
        Err(format!("{name} keeps changing, so it wasn't written"))
    }

    /// Keep a copy of a file with that content, never over an earlier one that differs. Gives its name.
    fn back_up(&self, name: &str, content: &str) -> Result<String> {
        for number in 1.. {
            let backup = self.backup(name, number);
            let failed = |_| format!("couldn't keep a copy of {name} in {}, so it stays as it is", folder(&backup));
            match read(&backup) {
                Ok(Some(before)) if before == content => return Ok(backup),
                Ok(None) if self.put(&backup, content, None).map_err(failed)? => return Ok(backup),
                // Nobody can look into that folder, so no number would be free.
                Err(_) if fs::symlink_metadata(path(&backup)).is_err() => return Err(failed(String::new())),
                _ => {}
            }
        }
        unreachable!("one of them is free")
    }

    /// The name of its first copy, its second one and so on.
    fn backup(&self, name: &str, number: usize) -> String {
        let to = if name == self.shared {
            format!("{}/backup/settings", self.data)
        } else {
            let file = name.rsplit('/').next().unwrap_or(name);
            format!("{}/backup/projects/{}", self.data, file.strip_suffix(".md").unwrap_or(file))
        };
        if number == 1 {
            format!("{to}.md")
        } else {
            format!("{to}.{number}.md")
        }
    }

    /// Takes away what is left beside these files and their copies of one that was killed while it wrote, as by a kill -9. Only if the same
    /// is in the file itself, or in a copy of it. Any other can have someone's words that are nowhere else, or is named in a message.
    fn clear_up(&self) {
        let clear = |name: &str, copies: &[String]| {
            let Ok(to) = target_of(name) else { return };
            for left in left_beside(&to) {
                let Ok(content) = fs::read(path(&left)) else { continue };
                let is_in = |name: &String| fs::read(path(name)).is_ok_and(|there| there == content);
                if content.is_empty() || is_in(&to) || copies.iter().any(is_in) {
                    let _ = fs::remove_file(path(&left));
                }
            }
        };
        for name in [&self.own, &self.shared] {
            let copies = (1..).map(|number| self.backup(name, number)).take_while(|copy| path(copy).exists());
            let copies: Vec<String> = copies.collect();
            clear(name, &copies);
            copies.iter().for_each(|copy| clear(copy, &[]));
        }
        clear(&self.notes, &[]);
    }

    // --- From older versions ---
    // Until January 2027 all of a project's was in projects/<project>.md. A coordinator from before may still write there. So
    // `tidy` runs again before each command that needs the rules or the list.

    /// What is in the project's file and in the one for all projects, and what would become of the first, None if it has only settings
    /// already.
    fn untidy(&self) -> Result<(String, String, Option<Untidy>)> {
        let own = read(&self.own)?.unwrap_or_default();
        let shared = read(&self.shared).ok().flatten().unwrap_or_default();
        let found = Untidy::of(&self.project, &Lines::of(&own), &Lines::of(&shared));
        Ok((own, shared, found))
    }

    /// What is in the project's file. None if it isn't there or empty: an editor may be about to write it.
    fn written(&self) -> Option<String> {
        read(&self.own).ok().flatten().filter(|text| !text.is_empty())
    }

    /// Until it has.
    fn waits_for(&self, name: &str) {
        self.others(name, true);
        thread::sleep(Duration::from_millis(50));
    }

    /// What `tidy` would do, in words.
    pub fn would_tidy(&self) -> Result<Option<String>> {
        let words = || format!("would tidy up {}, and keep a copy in {}/backup/projects", self.own, self.data);
        Ok(self.untidy()?.2.map(|_| words()))
    }

    /// Leave only settings in the project's file, without those that the one for all projects says the same of. In an order
    /// that loses nothing wherever it stops, and that can be done again: first a copy, then the notes, and last the file
    /// itself, if it's still what was read. Gives what it did, None if there was nothing to do.
    pub fn tidy(&mut self) -> Result<Option<String>> {
        self.clear_up();
        if self.lock.is_none() {
            if self.untidy()?.2.is_none() {
                return Ok(None);
            }
            self.lock()?; // and look again, now that nobody else writes
        }
        let mut moved = Moved::default();
        self.move_out(&mut moved).map_err(|why| {
            // All of it is still in that file, and would be in the notes twice after the next time. But only the notes have it if the old
            // file couldn't come back, if someone took it away, or if it's done already.
            let mut now = self.written();
            for _ in 0..TRIES {
                if now.is_some() || moved.mine.is_none() || moved.is_gone {
                    break;
                }
                self.waits_for(&self.own);
                now = self.written();
            }
            let is_done = now.as_ref().zip(moved.done.as_ref()).is_some_and(|(now, (then, _))| now == then);
            let is_there = now.is_some() && !moved.is_gone && !is_done;
            let back = match (&moved.mine, &moved.base) {
                (Some(mine), Some(base)) if is_there => self.put(&self.notes, base, Some(mine)),
                (Some(mine), None) if is_there => self.take_back(&self.notes, mine),
                _ => Ok(true),
            };
            match back {
                Ok(true) => why,
                Ok(false) => format!("{why}. And someone has just written in {}, so what was moved there is in both", self.notes),
                Err(error) => format!("{why}. And {error}. What was moved there is in both"),
            }
        })
    }

    fn move_out(&self, moved: &mut Moved) -> Result<Option<String>> {
        let own = &self.own;
        // If the project's file changes right after the notes did, it starts again from the first ones. So they end up as after one
        // move of the last file: nothing doubled, all in order.
        let Moved { base, mine, done, is_gone } = moved;
        let has_notes = path(&self.notes).exists();
        let mut last = own;
        for round in 0..TRIES {
            last = own;
            let (before, shared, found) = self.untidy()?;
            if before.is_empty() && round > 0 {
                self.waits_for(own); // and if someone took it away, what has moved stays there
                continue;
            }
            // By someone who knows no lock of this computer. The rules are only in the notes then.
            if let Some((_, did)) = done.take_if(|(then, _)| *then == before) {
                return Ok(Some(did));
            }
            let Untidy { after, same } = match found {
                Some(found) => found,
                None if mine.is_none() => return Ok(None),
                None => Untidy { after: Lines::of(&before).sorted(&self.project, &Lines::default()), same: 0 },
            };
            // A file that has to stay as it is keeps its rules too: in both places, they would drift apart.
            let to = target_of(own)?;
            if !writable(&to) || !writable(folder(&to)) {
                if !path(&to).exists() {
                    continue; // as above, and not for good either
                }
                return Err(format!("can't write {to}, so it stays as it is"));
            }
            let backup = self.back_up(own, &before)?;
            let moves = !after.rules.is_empty() || !after.list.is_empty();
            if moves || mine.is_some() {
                last = &self.notes;
                let now = read(&self.notes)?;
                if now.is_none() && (has_notes || mine.is_some()) {
                    self.waits_for(&self.notes); // the same there: its text would come over what is moved there now
                    continue;
                }
                if mine.is_none() || now != *mine {
                    base.clone_from(&now);
                }
                let next = with_moved(&self.project, &Lines::of(base.as_deref().unwrap_or_default()), &after).text();
                if now.as_ref() != Some(&next) {
                    match self.try_to_put(&self.notes, &next, now.as_deref()) {
                        Ok(true) => {}
                        Ok(false) => continue, // someone else is writing there
                        Err(failed) if failed.is_changed => continue,
                        Err(failed) => return Err(failed.why),
                    }
                }
                *mine = Some(next);
            }
            #[cfg(test)]
            self.others(&format!("checks {}", self.notes), true);
            let there = [Some(after.own.clone()), read(&self.notes)?, read(&self.shared)?];
            let are_taken_away = mine.is_some() && there[1] != *mine;
            let has_changed = there[2].as_deref().unwrap_or_default() != shared;
            let there: Vec<Lines> = there.iter().flatten().map(|text| Lines::of(text)).collect();
            if !Lines::of(&before).is_kept_in(&there.iter().collect::<Vec<_>>()) {
                if are_taken_away {
                    continue;
                }
                // The one for all projects has just changed, or an editor has it away. So what was the same there maybe isn't any more.
                if has_changed {
                    last = &self.shared;
                    self.waits_for(last);
                    continue;
                }
                return Err(format!("something of {own} would be lost, so it stays as it is. Please report this"));
            }
            last = own;
            let mut did = format!("tidied up {own}");
            if moves {
                did += &format!(": its rules and \"Next up\" are in {} now", self.notes);
            }
            if same > 0 {
                did += &format!("; {same} of its settings are the same for all projects, and only there now");
            }
            did += &format!(". As it was: {backup}");
            *done = Some((after.own.clone(), did.clone()));
            match self.try_to_put(own, &after.own, Some(&before)) {
                Ok(true) => return Ok(Some(did)),
                Ok(false) => {}
                // Else the rules would be in the notes, and in what an editor is about to write.
                Err(failed) if failed.is_changed => {}
                Err(failed) => {
                    *is_gone = failed.is_gone;
                    return Err(failed.why);
                }
            }
        }
        let what = if last == own { "it" } else { own };
        Err(format!("{last} keeps changing, so {what} wasn't tidied up"))
    }

    /// Where a Worker model is from before, and so for leads too, write that down as Lead model. Nobody's leads change with
    /// that, and each can then be changed without the other. A file that isn't there, or can't be read or written, stays as
    /// it is: it means the same, and its turn comes the next time. Gives what it did, Ok, and what it couldn't, Err.
    pub fn carry(&mut self, name: &str, dry: bool) -> Result<Option<Result<String>>> {
        if !path(name).exists() {
            return Ok(None);
        }
        if !readable(name) {
            return Ok(Some(Err(format!("can't read {name}, so it stays as it is for now"))));
        }
        if Lines::of(&read(name)?.unwrap_or_default()).carried().is_none() {
            return Ok(None);
        }
        if dry {
            let to = "to what Worker model says there, which is for workers only now";
            return Ok(Some(Ok(format!("would set Lead model in {name} {to}"))));
        }
        let to = target_of(name)?;
        if !writable(&to) || !writable(folder(&to)) {
            return Ok(Some(Err(format!("can't write {to}, so there Worker model stays for leads too for now"))));
        }
        self.lock()?;
        let backup = self.back_up(name, &read(name)?.unwrap_or_default())?;
        // Another session may have been here first.
        self.rewrite(name, |text| Lines::of(text).carried().unwrap_or_else(|| text.to_owned()))?;
        let now = Lines::of(&read(name)?.unwrap_or_default());
        let lead = now.value(Key::Model(Role::Lead));
        let words = "Worker model is for workers only now, so";
        Ok(Some(Ok(format!("{words} {name} has a line for leads too: - Lead model: {lead}. As it was: {backup}"))))
    }

    /// Write what a value from before counts as in its place: `theme` for a fixed Message color. Gives the files that have one,
    /// and of those the ones that can't be written: they stay as they are, and count the same.
    pub fn renew(&mut self, dry: bool) -> Result<(Vec<String>, Vec<String>)> {
        let (mut old, mut kept) = (Vec::new(), Vec::new());
        let is_old = |text: &String| Lines::of(text).renewed().is_some();
        for name in self.all() {
            if !read(&name).ok().flatten().is_some_and(|text| is_old(&text)) {
                continue;
            }
            let to = target_of(&name)?;
            if !writable(&to) || !writable(folder(&to)) {
                kept.push(name);
                continue;
            }
            if !dry {
                self.lock()?;
                self.back_up(&name, &read(&name)?.unwrap_or_default())?;
                // Another session may have been here first.
                self.rewrite(&name, |text| Lines::of(text).renewed().unwrap_or_else(|| text.to_owned()))?;
            }
            old.push(name);
        }
        Ok((old, kept))
    }

    /// Whether `what` wasn't said the last time that it was asked by that name. It's kept as said, unless it's only a look.
    /// If that can't be written, it's news each time.
    pub fn is_news(&self, name: &str, what: &str, look: bool) -> bool {
        let state = format!("{}/state", self.data);
        let said = format!("{state}/{name}");
        let is_news = !read(&said).is_ok_and(|said| said.as_deref() == Some(what));
        if is_news && !look {
            let _ = fs::create_dir_all(path(&state)).and_then(|()| fs::write(path(&said), bytes(what)));
        }
        is_news
    }

    /// The files of all projects, and the one for all of them first.
    pub fn all(&self) -> Vec<String> {
        let folder = format!("{}/projects", self.data);
        let entries = fs::read_dir(path(&folder)).into_iter().flatten().flatten();
        let names = entries.map(|entry| text(&entry.file_name().into_vec()));
        let mut names: Vec<_> = names.filter(|name| name.ends_with(".md") && !name.starts_with('.')).collect();
        names.sort();
        let projects = names.iter().map(|name| format!("{folder}/{name}"));
        std::iter::once(self.shared.clone()).chain(projects).collect()
    }
}
