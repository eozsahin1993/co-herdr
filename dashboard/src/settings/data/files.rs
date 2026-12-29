//! The files that the settings are in, and all that writes them. In ~/.config/heel, which bin/installed.sh knows:
//!
//!     settings.md                   for all projects: settings, and the user's rules
//!     projects/<project>.md         the settings of one project, where it differs
//!     projects/notes/<project>.md   its rules and its "Next up" list
//!     backup/                       files as they were before `tidy` or `carry` changed them
//!     state/said-color              the files with a color from before that can't be written, as `carry` last said it
//!     state/settings.lock           a link to the number of the process that writes, as older versions of Heel have it too
//!
//! They are the user's: some are links into a repo of theirs, and an editor or another tool that knows no lock can write
//! in them at any time. So each is changed as a whole and only if it's still what was read, and a link stays one.

use crate::settings::logic::catalog::{Key, Role};
use crate::settings::logic::lines::{bytes, new_file, own_words, text, Lines, Sorted, To, NOTES_WORDS, SHARED_WORDS};
use std::cell::OnceCell;
use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{fs, thread};

pub type Result<T, E = String> = std::result::Result<T, E>;

/// How often something is tried again when someone else writes at the same moment.
const TRIES: usize = 20;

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
    std::ffi::CString::new(bytes(name)).is_ok_and(|name| {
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

/// While it's there, Ctrl-C and the like wait: nothing may stop halfway.
struct Calm(libc::sigset_t);

impl Calm {
    fn new() -> Self {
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

/// Which of the files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    Shared,
    Own,
    Notes,
}

/// What `tidy` would do with a project's file.
struct Untidy {
    before: String,
    after: Sorted,
    /// How many of its settings the file for all projects has too.
    same: usize,
}

#[cfg(test)]
pub type Meanwhile = Box<dyn FnMut(&str, bool)>;

/// The files of one project.
pub struct Files {
    pub data: String,
    /// Whether the folder was there at the start.
    was_there: bool,
    pub project: String,
    pub shared: String,
    pub own: String,
    pub notes: String,
    /// What they say, once it was read.
    said: [OnceCell<Lines>; 3],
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
            said: Default::default(),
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

    pub fn is_there(&self, file: In) -> bool {
        path(self.path(file)).exists()
    }

    /// Whether it's there but can't be read.
    pub fn is_shut(&self, file: In) -> bool {
        self.is_there(file) && !readable(self.path(file))
    }

    /// What that file says. One that isn't there says nothing. It fails if it can't be read: nothing may go on then as if it
    /// said nothing.
    pub fn said(&self, file: In) -> Result<&Lines> {
        let said = &self.said[file as usize];
        if said.get().is_none() {
            let text = read(self.path(file))?;
            let _ = said.set(Lines::of(&text.unwrap_or_default()));
        }
        Ok(said.get_or_init(Lines::default))
    }

    /// From here on, go by that instead of what the file says.
    pub fn take_as(&mut self, file: In, lines: Lines) {
        self.said[file as usize] = OnceCell::from(lines);
    }

    fn forget(&mut self) {
        self.said = Default::default();
    }

    // --- Writing ---

    /// Two sessions may write at once, so this one waits for its turn. What was read before is read again after it.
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
            // Gone for a moment, bin/move.sh is moving it and leaves a link: made here, it would be a second one.
            let there = !self.was_there || path(&data).is_dir();
            if there && fs::create_dir_all(path(&state)).is_ok() && symlink(&owner, &lock).is_ok() {
                self.lock = Some(Lock { path: lock, owner, _calm: calm });
                self.forget();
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
        self.forget();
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
    fn put(&self, name: &str, content: &str, before: Option<&str>) -> Result<bool> {
        let to = target_of(name)?;
        let _calm = Calm::new();
        fs::create_dir_all(path(folder(&to))).map_err(|_| format!("can't write in {}, so nothing was changed", folder(&to)))?;
        let half = format!("{to}.new-{}", std::process::id()); // bin/move.sh knows such names
        let old = format!("{half}.old");
        let clear = |done: Result<bool>| {
            let _ = (fs::remove_file(path(&half)), fs::remove_file(path(&old)));
            done
        };
        let failed = || clear(Err(format!("couldn't write beside {to}, so it stays as it is")));
        let is = |name: &str, content: &str| fs::read(path(name)).is_ok_and(|now| text(&now) == content);
        let _ = clear(Ok(true)); // of a process that had the same number
                                 // Checked, as a full disk must not leave half a file.
        if self.fill(&to, &half, content, before.is_some()).is_err() || !is(&half, content) {
            return failed();
        }
        let Some(before) = before else {
            self.others(name, true);
            // Not over one that someone has just made. Some disks know no second names: there it's moved.
            return match fs::hard_link(path(&half), path(&to)) {
                Ok(()) => clear(Ok(true)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => clear(Ok(false)),
                Err(_) if fs::rename(path(&half), path(&to)).is_ok() => Ok(true),
                Err(_) => clear(Err(format!("couldn't write {to}, so it stays as it is"))),
            };
        };
        // The old one keeps a second name for a moment, so that what someone writes in it right between the look and the move
        // is seen too, and then the old one comes back.
        if fs::hard_link(path(&to), path(&old)).is_err() && fs::copy(path(&to), path(&old)).is_err() {
            return failed();
        }
        self.others(name, true);
        if !is(&to, before) {
            return clear(Ok(false));
        }
        self.others(name, false);
        if fs::rename(path(&half), path(&to)).is_err() {
            return clear(Err(format!("couldn't write {to}, so it stays as it is")));
        }
        if !is(&old, before) {
            return match fs::rename(path(&old), path(&to)) {
                Ok(()) => Ok(false),
                Err(_) => Err(format!("couldn't put {to} back as it was: that is in {old}")),
            };
        }
        clear(Ok(true))
    }

    /// Write it to `half`, a new file that anyone may read or write who may do so with `to`.
    fn fill(&self, to: &str, half: &str, content: &str, is_there: bool) -> std::io::Result<()> {
        if is_there {
            // With who owns it and who may do what, also where that's a list (an ACL), which fs::copy leaves out on Linux.
            if !Command::new("cp").arg("-p").args([path(to), path(half)]).stderr(Stdio::null()).status()?.success() {
                return Err(ErrorKind::Other.into());
            }
        }
        let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).open(path(half))?;
        file.write_all(&bytes(content))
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

    /// The lines of a file, or of a new one with its title if it's empty.
    fn started(&self, file: In, text: &str) -> Lines {
        let project = &self.project;
        match file {
            _ if !text.is_empty() => Lines::of(text),
            In::Shared => Lines::of(&new_file("All projects", SHARED_WORDS)),
            In::Own => Lines::of(&new_file(project, &own_words(project))),
            In::Notes => Lines::of(&new_file(project, NOTES_WORDS)),
        }
    }

    /// Change one of the three, once it's this session's turn. It's made if it isn't there.
    pub fn change(&mut self, file: In, change: impl Fn(&Lines) -> String) -> Result<()> {
        self.lock()?;
        let name = self.path(file).to_owned();
        let changed = self.rewrite(&name, |text| change(&self.started(file, text)));
        self.forget();
        changed
    }

    /// Keep a copy of a file with that content, never over an earlier one that differs. Gives its name.
    fn back_up(&self, name: &str, content: &str) -> Result<String> {
        let to = if name == self.shared {
            format!("{}/backup/settings", self.data)
        } else {
            let file = name.rsplit('/').next().unwrap_or(name);
            format!("{}/backup/projects/{}", self.data, file.strip_suffix(".md").unwrap_or(file))
        };
        let failed = |_| format!("couldn't keep a copy of {name} in {}, so it stays as it is", folder(&to));
        for number in 1.. {
            let backup = if number == 1 { format!("{to}.md") } else { format!("{to}.{number}.md") };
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

    // --- From older versions ---
    // Until January 2027 all of a project's was in projects/<project>.md. A coordinator from before may still write there. So
    // `tidy` runs again before each command that needs the rules or the list.

    /// Whether the project's file has more than settings, or settings that the one for all projects says the same of.
    fn untidy(&self) -> Result<Option<Untidy>> {
        let before = read(&self.own)?.unwrap_or_default();
        if before.is_empty() || self.project.is_empty() {
            return Ok(None);
        }
        let shared = read(&self.shared).ok().flatten().unwrap_or_default();
        let lines = Lines::of(&before);
        let after = lines.sorted(&self.project, &Lines::of(&shared));
        let same = lines.count().saturating_sub(Lines::of(&after.own).count());
        let is_tidy = after.rules.is_empty() && after.list.is_empty() && same == 0;
        Ok((!is_tidy).then_some(Untidy { before, after, same }))
    }

    /// The notes with what is moved there in them.
    fn with_moved(&self, notes: &str, moved: &Sorted) -> String {
        let mut notes = self.started(In::Notes, notes);
        for (block, to) in [(&moved.rules, To::Rules), (&moved.list, To::List)] {
            if !block.is_empty() {
                notes = Lines::of(&notes.with(block, to, true));
            }
        }
        notes.text()
    }

    /// What `tidy` would do, in words.
    pub fn would_tidy(&self) -> Result<Option<String>> {
        let words = || format!("would tidy up {}, and keep a copy in {}/backup/projects", self.own, self.data);
        Ok(self.untidy()?.map(|_| words()))
    }

    /// Leave only settings in the project's file, without those that the one for all projects says the same of. In an order
    /// that loses nothing wherever it stops, and that can be done again: first a copy, then the notes, and last the file
    /// itself, if it's still what was read. Gives what it did, None if there was nothing to do.
    pub fn tidy(&mut self) -> Result<Option<String>> {
        if self.lock.is_none() {
            if self.untidy()?.is_none() {
                return Ok(None);
            }
            self.lock()?; // and look again, now that nobody else writes
        }
        self.forget();
        let own = self.own.clone();
        // The notes as they were before, and as this left them. If the project's file changes right after that, it starts again
        // from the first. So they end up as after one move of the last file: nothing doubled, all in order.
        let (mut base, mut mine) = (None, None);
        for _ in 0..TRIES {
            let found = match self.untidy()? {
                Some(found) => found,
                None if mine.is_none() => return Ok(None),
                None => {
                    let before = read(&own)?.unwrap_or_default();
                    Untidy { after: Lines::of(&before).sorted(&self.project, &Lines::default()), before, same: 0 }
                }
            };
            let Untidy { before, after, same } = &found;
            // A file that has to stay as it is keeps its rules too: in both places, they would drift apart.
            let to = target_of(&own)?;
            if !writable(&to) || !writable(folder(&to)) {
                return Err(format!("can't write {to}, so it stays as it is"));
            }
            let backup = self.back_up(&own, before)?;
            let moves = !after.rules.is_empty() || !after.list.is_empty();
            if moves || mine.is_some() {
                let now = read(&self.notes)?;
                if mine.is_none() || now != mine {
                    base.clone_from(&now);
                }
                let next = self.with_moved(base.as_deref().unwrap_or_default(), after);
                if now.as_ref() != Some(&next) && !self.put(&self.notes, &next, now.as_deref())? {
                    continue; // someone else is writing there
                }
                mine = Some(next);
            }
            let there = [Some(after.own.clone()), read(&self.notes)?, read(&self.shared)?];
            let there: Vec<Lines> = there.iter().flatten().map(|text| Lines::of(text)).collect();
            if !Lines::of(before).is_kept_in(&there.iter().collect::<Vec<_>>()) {
                return Err(format!("something of {own} would be lost, so it stays as it is. Please report this"));
            }
            if !self.put(&own, &after.own, Some(before))? {
                continue;
            }
            let mut did = format!("tidied up {own}");
            if moves {
                did += &format!(": its rules and \"Next up\" are in {} now", self.notes);
            }
            if *same > 0 {
                did += &format!("; {same} of its settings are the same for all projects, and only there now");
            }
            return Ok(Some(format!("{did}. As it was: {backup}")));
        }
        Err(format!("{own} keeps changing, so it wasn't tidied up"))
    }

    /// For what may not write at all: the notes have the rules and the list of an older file too.
    pub fn read_untidied(&mut self) -> Result<()> {
        if let Some(found) = self.untidy()? {
            let notes = read(&self.notes)?.unwrap_or_default();
            self.take_as(In::Notes, Lines::of(&self.with_moved(&notes, &found.after)));
        }
        Ok(())
    }

    /// For what only reads. Gives why, if the file can't be tidied up, as with a read-only one: then all of it counts all the same.
    pub fn tidy_to_read(&mut self) -> Result<Option<String>> {
        let tidied = self.tidy();
        self.unlock();
        let why = tidied.err();
        if why.is_some() {
            self.read_untidied()?;
        }
        Ok(why)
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
        self.forget();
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
        self.forget();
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
