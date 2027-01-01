//! The folder that a commit is checked in, and all that runs for it. Both are gone at the end, also when this is stopped. What is
//! ended and deleted goes by the folder's name, so there is none without it: with an empty one, all that has "//" in its command would
//! be taken for a part of this run, such as whatever has a web address there.

use crate::run::{asked, command, quietly, Done, Stop};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{env, fs, io, process, thread};

pub struct Place {
    path: PathBuf,
    /// What tells it from any other, whatever is at its path by then.
    file: (u64, u64),
    /// The process group of the run that is on.
    run: Cell<Option<u32>>,
}

impl Place {
    pub fn new() -> Done<Self> {
        let of = env::var_os("TMPDIR").filter(|of| !of.is_empty()).unwrap_or_else(|| "/tmp".into());
        Place::new_in(Path::new(&of)).map_err(|error| {
            let of = of.to_string_lossy();
            let of = of.trim_end_matches('/');
            println!("FAIL  before-push: no folder can be made in {of}, so nothing was checked: {error}. Is the disk full, or TMPDIR a folder that isn't there?");
            Stop::said()
        })
    }

    pub(super) fn new_in(of: &Path) -> io::Result<Self> {
        // By its whole path, as in the command of what runs there.
        let of = fs::canonicalize(of)?;
        let mut number = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
        number = number.wrapping_mul(u128::from(process::id()) | 1);
        loop {
            // It fails if there is one already, so it's never another one's.
            let path = of.join(name(number));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {
                    let about = fs::symlink_metadata(&path)?;
                    return Ok(Place { path, file: (about.dev(), about.ino()), run: Cell::new(None) });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number = number.wrapping_add(1),
                Err(error) => return Err(error),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// From now on that process group is a part of it.
    pub fn runs(&self, group: u32) {
        self.run.set(Some(group));
    }

    /// Whether the folder is still the one that was made here. Asked again each time before anything is ended or deleted.
    fn is_there(&self) -> bool {
        fs::symlink_metadata(&self.path).is_ok_and(|about| about.is_dir() && (about.dev(), about.ino()) == self.file)
    }

    /// First so that each check can still clear its folder away, and after a second for good.
    pub fn ends_all(&self) {
        let mut all = BTreeSet::new();
        for n in 0..30 {
            if !self.is_there() {
                break;
            }
            let Some(running) = asked(&mut command("ps", ["-axww", "-o", "pid=,ppid=,pgid=,stat=,command="])) else { break };
            all = ours(&running, &all, self.run.get(), &self.path);
            if all.is_empty() {
                break;
            }
            let ids = all.iter().map(u32::to_string);
            if n == 0 || n >= 10 {
                quietly(command("kill", [if n == 0 { "-TERM" } else { "-KILL" }]).args(ids));
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.run.set(None);
    }
}

impl Drop for Place {
    /// All that still runs goes first: in a folder that is gone, a check would find the real gh and herdr.
    fn drop(&mut self) {
        self.ends_all();
        if self.is_there() {
            let _ = env::set_current_dir("/");
            lets_in(&self.path);
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// A test that was ended can leave a folder there that lets nobody in, and so couldn't be deleted. Only folders are changed for that,
/// and none that a link leads to.
fn lets_in(folder: &Path) {
    let Ok(about) = fs::symlink_metadata(folder) else { return };
    if !about.is_dir() {
        return;
    }
    let mode = about.permissions().mode();
    if mode & 0o700 != 0o700 {
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(mode | 0o700));
    }
    for one in fs::read_dir(folder).into_iter().flatten().flatten() {
        if one.file_type().is_ok_and(|kind| kind.is_dir()) {
            lets_in(&one.path());
        }
    }
}

fn name(mut number: u128) -> String {
    let mut name = "before-push.".to_owned();
    for _ in 0..10 {
        name.push(char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(number % 36) as usize]));
        number /= 36;
    }
    name
}

/// Those of `known` that still run, and all others of the run: its process group, what else has the folder in its command, as
/// cleanup.sh --later and its like have a group of their own, and what any of these has started.
pub(super) fn ours(running: &str, known: &BTreeSet<u32>, run: Option<u32>, folder: &Path) -> BTreeSet<u32> {
    let Some(folder) = folder.file_name().filter(|name| !name.is_empty()) else { return BTreeSet::new() };
    let of = format!("/{}/", folder.to_string_lossy());
    let (mut parents, mut ours) = (BTreeMap::new(), BTreeSet::new());
    for line in running.lines() {
        let mut parts = line.split_whitespace();
        let mut number = || parts.next().and_then(|part| part.parse::<u32>().ok());
        let (Some(id), Some(parent), Some(group)) = (number(), number(), number()) else { continue };
        if parts.next().is_none_or(|state| state.starts_with('Z')) {
            continue;
        }
        parents.insert(id, parent);
        if known.contains(&id) || Some(group) == run || line.contains(&of) {
            ours.insert(id);
        }
    }
    loop {
        let more: Vec<u32> =
            parents.iter().filter(|(id, parent)| !ours.contains(id) && ours.contains(parent)).map(|(id, _)| *id).collect();
        if more.is_empty() {
            break;
        }
        ours.extend(more);
    }
    ours.remove(&process::id()); // in no case itself
    ours
}
