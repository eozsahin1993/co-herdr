//! What is written down about the turns of the agents: where each file is, what it says, and how it's changed while others may do
//! that too. The types are in shared/turn.rs. An older Heel had the same in shell, in the heel-watch skill's turn.sh.

use super::{git, lock, Failed, Result, Why};
use crate::shared::turn::{changed, Its, Notes, Record};
use crate::system::{save, Calm};
use crate::time::now;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, io, process, thread};

/// The file of an agent, given a folder of its worktree. Outside git it's in Heel's own folder.
pub fn file(agent: &str, folder: &str) -> PathBuf {
    in_place(&place(folder).unwrap_or_else(crate::state), agent)
}

/// The git folder of a worktree.
fn place(folder: &str) -> Option<PathBuf> {
    let git = git::run(&["-C", folder, "rev-parse", "--absolute-git-dir"]).ok()?;
    Some(PathBuf::from(git.trim_end_matches('\n')))
}

fn in_place(place: &Path, agent: &str) -> PathBuf {
    place.join("turns").join(format!("{agent}.json"))
}

/// The same without starting git, given the worktree itself, for one that looks at many of them again and again.
pub fn file_in(tree: &str, agent: &str) -> PathBuf {
    says_place(Path::new(tree)).map_or_else(|| file(agent, tree), |place| in_place(&place, agent))
}

/// The same place as the worktree says it: `.git` is a file there, with the path. Elsewhere it's a folder or isn't there, and git has to
/// be asked. So it has if nothing is at that path.
fn says_place(tree: &Path) -> Option<PathBuf> {
    let says = fs::read(tree.join(".git")).ok()?;
    let path = says.strip_prefix(b"gitdir: ")?;
    let end = path.iter().rposition(|byte| !b"\r\n".contains(byte))? + 1;
    let place = fs::canonicalize(tree.join(OsStr::from_bytes(&path[..end]))).ok()?;
    place.join("HEAD").exists().then_some(place)
}

/// The worktree that a file is about, if that is still there.
pub fn tree_of(file: &Path) -> Option<PathBuf> {
    let turns = file.parent().filter(|folder| folder.ends_with("turns"))?;
    tree(turns.parent()?)
}

/// What is in it, null if that can't be read, and None if there is no such file.
fn load(file: &Path) -> Option<Value> {
    match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        text => Some(text.ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()),
    }
}

/// The marks beside it, that a hook had to write something down there and couldn't, or not yet: `unknown` leaves them, and hook.sh. As long
/// as one is there, nobody knows what is so. To be asked for before the file is read: who changes it takes them away after that.
fn marks(file: &Path) -> Vec<Mark> {
    let mut start = file.file_name().unwrap_or_default().to_owned();
    start.push(MARK);
    let there = file.parent().and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten();
    there.filter(|one| one.file_name().as_bytes().starts_with(start.as_bytes())).filter_map(|one| Mark::at(one.path())).collect()
}

/// What their names have after the name of the file.
const MARK: &str = ".unknown.";

struct Mark {
    path: PathBuf,
    /// When it was left.
    at: f64,
}

impl Mark {
    /// None if there is none.
    fn at(path: PathBuf) -> Option<Self> {
        written(&path).map(|at| Mark { path, at })
    }

    /// Whether the hook that left it is still there, and will write it down itself: hook.sh names itself in it, and goes on as this program.
    /// Claude Code ends each after 20 seconds. Not one from a time to come, by more than `written` adds: the clock was set back, and nobody
    /// can tell what was first.
    fn waits(&self) -> bool {
        let name = self.path.as_os_str().to_string_lossy();
        let pid = name.rsplit_once(".unknown.waits-").and_then(|(_, by)| by.split('.').next()?.parse().ok());
        (-1.0..30.0).contains(&(now() - self.at)) && pid.and_then(number).is_some_and(runs)
    }
}

/// When an event happened, which is to be written down.
pub struct Since {
    /// By the clock of then, as the marks of the others have it. It lies ahead if that was set back since.
    pub at: f64,
    /// The mark that hook.sh left for it at that moment, as it had to wait for this program.
    mark: Option<PathBuf>,
}

impl Since {
    /// No event at all: all that waits comes after it.
    const NONE: Self = Since { at: f64::NEG_INFINITY, mark: None };

    pub fn now() -> Self {
        Since { at: now(), mark: None }
    }

    /// Given what the name of its mark ends with.
    pub fn mark(file: &Path, end: &str) -> Self {
        let mut mark = file.as_os_str().to_owned();
        mark.push(format!("{MARK}{end}"));
        let mark = PathBuf::from(mark);
        Since { at: written(&mark).unwrap_or_else(now), mark: Some(mark) }
    }

    fn is(&self, mark: &Mark) -> bool {
        self.mark.as_ref() == Some(&mark.path)
    }

    /// Waits until what happened before it is written down too, where that waited for this program as well. Not for long: what takes longer
    /// counts as something that nobody knows.
    pub fn comes_next(&self, file: &Path) {
        let until = Instant::now() + at_most(BEFORE);
        while marks(file).iter().any(|mark| !self.is(mark) && mark.at <= self.at && mark.waits()) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Its mark goes as soon as it's written down, or nothing has to be.
    pub fn is_through(&self) {
        self.mark.iter().for_each(|mark| drop(fs::remove_file(mark)));
    }
}

pub fn notes(file: &Path) -> Notes {
    notes_at(file, &Since::NONE)
}

/// The same for that event, which is about to be written down: its own mark says nothing.
pub fn notes_at(file: &Path, since: &Since) -> Notes {
    if marks(file).iter().any(|mark| !since.is(mark)) {
        return Notes::Broken;
    }
    load(file).map_or(Notes::None, |file| Notes::of(&file))
}

/// What it said last, also if there are marks. Only its process and its conversation are still so then. With nothing but marks nobody
/// ever knew those either.
pub fn last_known(file: &Path) -> Notes {
    let nothing = if marks(file).is_empty() { Notes::None } else { Notes::Broken };
    load(file).map_or(nothing, |file| Notes::of(&file))
}

/// The file of an agent of the repository that this runs in, for one that herdr doesn't know any more.
pub fn of(agent: &str) -> Option<PathBuf> {
    let common = PathBuf::from(OsStr::from_bytes(&git::common().ok()?));
    let trees = in_folder(&common.join("worktrees"), "").unwrap_or_default();
    let file = |place: &PathBuf| in_place(place, agent);
    [common].iter().chain(&trees).map(file).find(|file| file.exists() || !marks(file).is_empty())
}

/// The conversation that it was last in.
pub fn session(file: &Path) -> Option<String> {
    last_known(file).record()?.session.clone().filter(|session| !session.is_empty())
}

/// The files of all agents of the repository with that git folder, whether they are still there or not, given its branches.
pub fn all(common: &Path, here: &HashSet<&str>) -> Vec<Its> {
    in_places(places(common), here)
}

/// The same, but for what a hook wrote in the place of a worktree that was gone by then.
pub fn all_there(common: &Path) -> Vec<Its> {
    in_places(places(common).into_iter().filter(|place| place.join("HEAD").exists()).collect(), &HashSet::new())
}

fn places(common: &Path) -> Vec<PathBuf> {
    let mut places = vec![common.to_owned()];
    places.extend(in_folder(&common.join("worktrees"), "").unwrap_or_default());
    places
}

fn in_places(places: Vec<PathBuf>, here: &HashSet<&str>) -> Vec<Its> {
    let mut found = vec![];
    for place in places {
        let files = files(&place).unwrap_or_default();
        if files.is_empty() {
            continue;
        }
        let tree = tree(&place);
        let lead = tree.as_ref().unwrap_or(&place).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let branches = branches(tree.as_deref(), &lead, here);
        found.extend(files.into_iter().map(|file| its(file, &lead, &branches)));
    }
    found
}

/// The branches that the worktree in that folder is about, given its lead and those that are there, and the files of the agents that are
/// or were in it. Fails if one of that can't be told, where `all` leaves it out.
pub fn in_tree(folder: &str, lead: &str, here: &HashSet<&str>) -> Result<(Vec<String>, Vec<Its>)> {
    let ask = |args: &[&str]| git::run(&[&["-C", folder], args].concat());
    let place = ask(&["rev-parse", "--absolute-git-dir"])?;
    let had = had(lead, here, ask)?;
    let files = files(Path::new(place.trim_end_matches('\n')));
    let files =
        files.map_err(|error| Failed::new(format!("the files about the turns of {lead}"), Why::Broken(error.to_string())))?;
    let all = files.into_iter().map(|file| its(file, lead, &had)).collect();
    Ok((had, all))
}

/// What is in a folder whose name ends like that. Nothing if there is no such folder.
fn in_folder(folder: &Path, end: &str) -> io::Result<Vec<PathBuf>> {
    let there = match fs::read_dir(folder) {
        Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => return Ok(vec![]),
        there => there?,
    };
    let mut files = there.map(|file| Ok(file?.path())).collect::<io::Result<Vec<_>>>()?;
    files.retain(|file| file.to_string_lossy().ends_with(end));
    files.sort();
    Ok(files)
}

/// Those of the agents of one worktree, given its git folder. One of which there are only marks yet has its file here too.
fn files(place: &Path) -> io::Result<Vec<PathBuf>> {
    let turns = place.join("turns");
    let mut files = in_folder(&turns, "")?;
    for file in &mut files {
        let name = file.file_name().unwrap_or_default().as_bytes();
        if let Some(at) = name.windows(MARK.len()).position(|part| part == MARK.as_bytes()) {
            *file = turns.join(OsStr::from_bytes(&name[..at]));
        }
    }
    files.retain(|file| {
        let file = file.to_string_lossy();
        file.ends_with(".json") && !file.ends_with(".settings.json")
    });
    files.sort();
    files.dedup();
    Ok(files)
}

fn its(file: PathBuf, lead: &str, branches: &[String]) -> Its {
    Its {
        lead: lead.to_owned(),
        branches: branches.to_owned(),
        agent: file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        notes: notes(&file),
        changed: newest(&file, &marks(&file)),
        file: file.to_string_lossy().into_owned(),
    }
}

/// What a change begins anew from if there are marks: as if the user had written when the newest of them and the file was written. What
/// is in it can be newer, if someone was killed before the mark was gone. Only its process is still so, which conversations it had, and what
/// it was told and may not have read. It can get that twice then, which is better than never.
fn unsure(old: Option<Value>, marked: f64) -> Value {
    let mut new = json!({"version": 1, "user_wrote": marked});
    let old = old.unwrap_or_default();
    if Notes::of(&old).record().is_some() {
        for still in ["session", "sessions_before", "pid", "pid_began", "orders"] {
            if !old[still].is_null() {
                new[still] = old[still].clone();
            }
        }
    }
    new
}

/// When the newest of a file and its marks was written, in seconds since 1970, or now if nothing says it.
fn newest(file: &Path, marks: &[Mark]) -> f64 {
    marks.iter().map(|mark| mark.at).chain(written(file)).max_by(f64::total_cmp).unwrap_or_else(now)
}

/// When it was written, in seconds since 1970. Where only whole seconds are known, it's the end of that one, so that nothing looks earlier
/// than it was.
fn written(file: &Path) -> Option<f64> {
    let at = fs::metadata(file).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
    Some(if at.fract() == 0.0 { at + 0.999 } else { at })
}

/// The worktree with that git folder: a linked one's says where it is. None if it's gone, or its git folder is, but for what a hook
/// wrote there after that. git isn't asked there then: from such a folder it would answer for the main checkout.
fn tree(git: &Path) -> Option<PathBuf> {
    let tree = match fs::read_to_string(git.join("gitdir")) {
        // It can be written as seen from there.
        Ok(link) => match Path::new(link.trim_end_matches('\n')).parent()? {
            tree if tree.is_absolute() => tree.to_owned(),
            tree => git.join(tree).canonicalize().ok()?,
        },
        Err(_) => git.parent()?.to_owned(),
    };
    (git.join("HEAD").exists() && tree.is_dir()).then_some(tree)
}

/// The branches that a worktree is about. If there are none, the lead's name. If git can't say, it can be any of them.
fn branches(tree: Option<&Path>, lead: &str, here: &HashSet<&str>) -> Vec<String> {
    let ask = |args: &[&str]| tree.map_or(Ok(String::new()), |tree| git::run(&[&["-C", &tree.to_string_lossy()], args].concat()));
    let all =
        had(lead, here, ask).unwrap_or_else(|_| BTreeSet::from_iter(here).into_iter().map(|one| (*one).to_owned()).collect());
    if all.is_empty() {
        vec![lead.to_owned()]
    } else {
        all
    }
}

/// The same of the one in that folder, and none if there are none. What git doesn't say of them is left out.
pub fn had_by(tree: &Path, lead: &str, here: &HashSet<&str>) -> Vec<String> {
    let tree = tree.to_string_lossy();
    had(lead, here, |args| Ok(git::run(&[&["-C", &tree], args].concat()).unwrap_or_default())).unwrap_or_default()
}

/// The branches that a worktree is about: the one that its lead is named after, the one that is checked out, and all that were, also
/// under an earlier name, as git's log of it has them. `ask` asks git there.
fn had(lead: &str, here: &HashSet<&str>, ask: impl Fn(&[&str]) -> Result<String>) -> Result<Vec<String>> {
    let mut named: Vec<&str> = here.iter().copied().filter(|branch| branch.replace('/', "-") == lead).collect();
    named.sort_unstable();
    let now = ask(&["branch", "--show-current"])?;
    // There can be a file of that name too.
    let log = ask(&["reflog", "show", "--format=%gs", "HEAD", "--"])?;
    let mut seen = HashSet::new();
    let all = named
        .into_iter()
        .chain(now.lines())
        .chain(log.lines().flat_map(in_log))
        .filter(|branch| !branch.is_empty() && *branch != "HEAD");
    Ok(all.filter(|branch| seen.insert(*branch)).map(str::to_owned).collect())
}

/// The branches in a line of that log. The end of a rebase names one with refs/. Without that it's the text of a commit, or a commit.
fn in_log(line: &str) -> Vec<&str> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let found = match words[..] {
        ["checkout:", "moving", "from", from, _, to, ..] => vec![from, to],
        ["Branch:", "renamed", from, _, to, ..] => vec![from, to],
        [.., "returning", "to", to] if to.starts_with("refs/") => vec![to],
        _ => vec![],
    };
    found.into_iter().map(|branch| branch.strip_prefix("refs/heads/").unwrap_or(branch)).collect()
}

/// Whether hooks write to its file, for the agent that runs now: they do as long as that process runs.
pub fn has_hooks(record: &Record) -> bool {
    record.pid.is_some_and(|pid| still_runs(pid, record.pid_began.as_deref().unwrap_or_default()))
}

/// Whether that process runs, and is the one that started then, if that is known.
pub fn still_runs(pid: i64, began: &str) -> bool {
    number(pid).is_some_and(runs) && (began.is_empty() || started(pid).as_deref() == Some(began))
}

fn runs(pid: libc::pid_t) -> bool {
    // SAFETY: with the signal 0 it only says whether it could be sent.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// As a number that a process can have.
fn number(pid: i64) -> Option<libc::pid_t> {
    libc::pid_t::try_from(pid).ok().filter(|pid| *pid > 0)
}

/// When that process started, as it's written down for `has_hooks`.
pub fn started(pid: i64) -> Option<String> {
    lock::started(number(pid)?)
}

/// With HEEL_ONLY_IN, as in the tests: never the file of the agent that runs them.
fn is_outside(file: &Path) -> bool {
    env::var_os("HEEL_ONLY_IN").filter(|only| !only.is_empty()).is_some_and(|only| !file.starts_with(only))
}

/// For one that had to write something down there and couldn't, so that it isn't dropped in silence. It leaves a mark beside the file, for
/// which it needs no lock. As long as that is there, nobody knows what is so.
pub fn unknown(file: &Path) {
    let Some(folder) = file.parent().filter(|_| !is_outside(file)) else { return };
    let open = |how: &mut fs::OpenOptions, path: &Path| how.create(true).mode(0o600).open(path).map(drop);
    let mut mark = file.as_os_str().to_owned();
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    mark.push(format!("{MARK}{}-{nanos}", process::id()));
    let marked =
        fs::create_dir_all(folder).and_then(|()| open(fs::OpenOptions::new().append(true).create_new(true), Path::new(&mark)));
    if marked.is_err() {
        // Nor can it leave a mark, as in a sandbox or on a full disk. An empty file says the same.
        let _ = open(fs::OpenOptions::new().write(true).truncate(true), file);
    }
}

/// How long one waits for the others at most, unless $TURN_LOCK says how many seconds, and then for a script from before there was this
/// lock. A hook has 20 seconds for all that it does.
const LIMIT: Duration = Duration::from_secs(8);
const OLDER: Duration = Duration::from_secs(5);
/// And for the events before its own, in the same way as for the others.
const BEFORE: Duration = Duration::from_secs(2);

fn at_most(limit: Duration) -> Duration {
    env::var("TURN_LOCK").ok().and_then(|limit| limit.parse().ok()).map_or(limit, Duration::from_secs)
}

/// One change at a time, and never half a file: others read it at any moment, and nobody else on this computer may.
pub fn change(file: &Path, change: impl FnOnce(&mut Record)) -> Result<()> {
    Since::now().comes_next(file);
    change_at(file, &Since::NONE, change)
}

/// The same for that event, once it `comes_next`. Fails if its mark is gone: then someone who couldn't wait for it any longer went on as if
/// nobody knew of it, and it can't come after that.
pub fn change_at(file: &Path, since: &Since, change: impl FnOnce(&mut Record)) -> Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let failed = |why: String| Failed::new(format!("turns/{name}"), Why::Broken(why));
    if is_outside(file) {
        return Err(failed("it's outside HEEL_ONLY_IN".to_owned()));
    }
    let said = |error: io::Error| failed(error.to_string());
    let (_lock, mut marks) = Lock::take(file, at_most(LIMIT)).map_err(said)?;
    if since.mark.as_ref().is_some_and(|mark| !mark.exists()) {
        return Err(failed("its mark is gone".to_owned()));
    }
    // What came after it, and waits, is left to its own hook.
    marks.retain(|mark| !since.is(mark) && (mark.at <= since.at || !mark.waits()));
    let old = if marks.is_empty() { load(file) } else { Some(unsure(load(file), newest(file, &marks))) };
    save(file, &changed(old, now(), change)).map_err(said)?;
    for mark in marks {
        let _ = fs::remove_file(mark.path);
    }
    since.is_through();
    Ok(())
}

/// Held by one that changes a file: a wait-agent.sh that began before an update takes the same one. It's the system's own, on a file in that folder: it's free again as soon
/// as nobody has that open any more, also if who had it is killed. So nobody has to guess whether a lock still counts.
struct Lock {
    /// A script that began before there was this lock goes by a folder at that place: it makes one, and takes away one that has been
    /// there for two seconds, whoever has it by then. It can do neither with a link.
    link: PathBuf,
    _lock: fs::File,
    /// From when it has the lock: ended in the middle of it, what it was called for would be lost, or half of it written.
    _calm: Calm,
}

impl Lock {
    /// With the marks that are done with after the change. One that comes meanwhile stays, also while this waits for an older script: what
    /// is written down then has a later time than the mark, so what the user said would count as answered.
    fn take(file: &Path, limit: Duration) -> io::Result<(Self, Vec<Mark>)> {
        let folder = file.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(folder)?;
        let lock = fs::OpenOptions::new().append(true).create(true).mode(0o600).open(folder.join(".lock"))?;
        let (lock, calm) = (held(lock, limit)?, Calm::new());
        let marks = marks(file);
        let mut link = file.as_os_str().to_owned();
        link.push(".lock");
        let link = PathBuf::from(link);
        let began = Instant::now();
        loop {
            match symlink("held", &link) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                _ => return Ok((Lock { link, _lock: lock, _calm: calm }, marks)), // some disks have no links: then it goes without
            }
            // A link there is from somebody who was killed. A folder is from such a script, and is gone within a moment, unless that was
            // killed.
            if fs::remove_file(&link).is_err() {
                let _ = fs::remove_file(link.join("held")); // turn.sh made it in the folder of one that had just begun
                if began.elapsed() >= OLDER {
                    let _ = fs::remove_dir(&link);
                }
                if began.elapsed() >= OLDER + Duration::from_secs(2) {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.link);
    }
}

/// That file, once nobody else has the lock on it. The system lets those who wait have it one after the other.
fn held(file: fs::File, limit: Duration) -> io::Result<fs::File> {
    let (tell, hear) = channel();
    thread::spawn(move || {
        // The one that waits for this hears them, also in the moment in which this isn't over yet and that goes on.
        std::mem::forget(Calm::new());
        // SAFETY: a file that stays open during the call.
        while unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                let _ = tell.send(Err(error));
                return;
            }
        }
        // If nobody waits for it any more, this closes it.
        let _ = tell.send(Ok(file));
    });
    hear.recv_timeout(limit).map_err(|_| io::ErrorKind::TimedOut)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::turn::{answers, talks, Answer, By, Handover, How, State, Talk, Turn, Wait};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// A folder for one test, which is gone after it.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let name = format!("heel-turns-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
            let folder = env::temp_dir().canonicalize().unwrap().join(name);
            fs::create_dir_all(folder.join("turns")).unwrap();
            Folder(folder)
        }

        fn file(&self) -> PathBuf {
            self.0.join("turns/feat-x.json")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    /// As git itself says it, with a whole path in it and with one from there.
    #[test]
    fn a_worktree_says_where_its_file_is() {
        let folder = Folder::new();
        let git = |args: &str| {
            let mut git = Command::new("git");
            for (name, _) in env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_")) {
                git.env_remove(name);
            }
            git.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").current_dir(&folder.0);
            git.args(["-c", "user.name=Test", "-c", "user.email=test@example.com"]);
            let said = git.args(args.split(' ')).stdin(Stdio::null()).output().unwrap();
            assert!(said.status.success(), "git {args}: {}", String::from_utf8_lossy(&said.stderr));
            String::from_utf8(said.stdout).unwrap().trim_end().to_owned()
        };
        git("init -q app");
        git("-C app commit -q --allow-empty -m first");
        git("-C app worktree add -q ../feat-x");
        let (tree, its) = (folder.0.join("feat-x"), folder.0.join("app/.git/worktrees/feat-x"));
        assert_eq!(git("-C feat-x rev-parse --absolute-git-dir"), its.to_string_lossy());
        for says in [None, Some("gitdir: ../app/.git/worktrees/feat-x\n")] {
            if let Some(says) = says {
                fs::write(tree.join(".git"), says).unwrap();
            }
            assert_eq!(says_place(&tree), Some(its.clone()), "{says:?}");
        }
        assert_eq!(file_in(&tree.to_string_lossy(), "feat-x"), its.join("turns/feat-x.json"));
        // Git has to say it, or that there is none.
        for says in ["gitdir: ../app/.git/worktrees/gone\n", "gitdir: ../app\n", "gitdir: \n", ""] {
            fs::write(tree.join(".git"), says).unwrap();
            assert_eq!(says_place(&tree), None, "{says:?}");
        }
        assert_eq!((says_place(&folder.0.join("app")), says_place(&folder.0.join("gone"))), (None, None));
    }

    /// A script with that file, which is $1.
    fn shell(file: &Path, script: &str) -> Child {
        let mut bash = Command::new("bash");
        bash.args(["-c", &format!("set -euo pipefail; file=$1; {script}"), "bash"]).arg(file).stdin(Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut bash, 0);
        bash.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
    }

    fn says(file: &Path, script: &str) -> String {
        let end = shell(file, script).wait_with_output().unwrap();
        assert!(end.status.success(), "{script}: {}", String::from_utf8_lossy(&end.stderr));
        String::from_utf8(end.stdout).unwrap().trim_end().to_owned()
    }

    /// How turn.sh changed a file: a wait-agent.sh that began before an update still does.
    const TURN_SH: &str = r#"
        turn_change() (
            umask 077; exec 9>>"${file%/*}/.lock"
            env LC_ALL=C perl -e 'open(my $file, ">>&=", 9) or exit 1; $SIG{ALRM} = sub { exit 1 }; alarm 8; flock($file, 2) or exit 1' || exit 1
            [[ ! -L $file.lock ]] || rm -f "$file.lock"
            until ln -s held "$file.lock" 2>/dev/null; do sleep 0.05; done
            jq -c "$1" "$file" >"$file.new" && mv -f "$file.new" "$file"
            rm -f "$file.lock"
        )
    "#;

    /// Records as hook.sh and handover.sh write them, and odd ones: whether its next turn comes by itself, what it handed over, if that
    /// counts, and when the user wrote.
    #[test]
    fn it_reads_what_is_so() {
        let folder = Folder::new();
        let (file, now) = (folder.file(), now());
        let turn = |how: &str, waits: Value| json!({"n": 3, "by": "coordinator", "began": now - 90.0, "ended": now - 9.5, "how": how, "waits": waits});
        let coordinator = "after the coordinator last did";
        for (mut sample, holds, given, word) in [
            (json!({}), false, None, None),
            (
                json!({"role": "lead", "turn": null, "handover": null, "ordered": null, "user_wrote": null, "asked": false}),
                false,
                None,
                None,
            ),
            (
                json!({"role": "lead", "user_wrote": now - 50.25, "ordered": now - 60.0, "turn": turn("done", json!([]))}),
                false,
                None,
                Some(coordinator),
            ),
            (json!({"role": "lead", "user_wrote": now - 60.0, "ordered": now - 60.0}), false, None, None),
            (
                json!({"role": "worker", "user_wrote": now - 90_000.0}),
                false,
                None,
                Some("after its lead last did. Or its lead did, without beginning with \"From your lead:\""),
            ),
            (
                json!({"user_wrote": now - 50.0, "handover": {"state": "ready", "at": now - 70.0, "turn": 3}, "turn": turn("done", json!([]))}),
                false,
                Some("ready"),
                Some("after it handed over"),
            ),
            (
                json!({"user_wrote": now - 50.0, "handover": {"state": "stuck", "at": now - 40.0, "turn": 3}, "turn": turn("cut", json!([]))}),
                false,
                None,
                Some("before it handed over"),
            ),
            (
                json!({"handover": {"state": "ready", "turn": 2}, "turn": turn("done", json!([{"type": "shell", "what": "make"}]))}),
                true,
                None,
                None,
            ),
            (
                json!({"handover": {"state": "ready", "turn": 3, "commit": "abc"}, "turn": turn("done", json!([{"type": "cron"}]))}),
                false,
                Some("ready"),
                None,
            ),
            (
                json!({"handover": {"state": "ready", "turn": 3, "commit": ""}, "turn": turn("done", json!([{"type": "cron", "once": true}]))}),
                true,
                Some("ready"),
                None,
            ),
            (json!({"handover": {"state": "ready"}, "turn": null}), false, Some("ready"), None),
            (json!({"handover": {"state": "ready", "turn": 1}, "turn": null}), false, None, None),
            (
                json!({"turn": turn("paused", json!([{"type": "rocket"}, {"new": 1}])), "handover": {"state": "half", "turn": 3}}),
                true,
                None,
                None,
            ),
            (json!({"turn": {"n": 3, "ended": null}, "handover": {"state": "ready", "turn": 3}}), false, None, None),
        ] {
            sample["version"] = json!(1);
            fs::write(&file, sample.to_string()).unwrap();
            let Notes::Some(record) = notes(&file) else { panic!("{sample}") };
            assert_eq!(record.turn.as_ref().is_some_and(Turn::holds), holds, "{sample}");
            assert_eq!(record.given("").and_then(|handover| handover.state.as_ref()).map(State::word), given, "{sample}");
            let said = record.word(now);
            assert_eq!(said.is_some(), word.is_some(), "{sample}");
            assert!(word.is_none_or(|word| said.unwrap().ends_with(&format!(", {word}"))), "{sample}");
        }
        let given = |commit: &str, head: &str| {
            let handover = Handover { commit: Some(commit.to_owned()), ..Handover::default() };
            Record { handover: Some(handover), ..Record::default() }.given(head).is_some()
        };
        assert_eq!([given("a", "a"), given("a", "b"), given("a", ""), given("", "b")], [true, false, true, true]);
    }

    #[test]
    fn its_hooks_are_there_as_long_as_its_process() {
        let folder = Folder::new();
        let file = folder.file();
        let me = i64::from(std::process::id());
        let began = started(me).unwrap();
        // The last one has ended, and is waited for.
        let mut gone = Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        for (pid, began, runs) in [
            (json!(me), json!(began), true),
            (json!(me), json!(null), true),
            (json!(me), json!(""), true),
            (json!(me), json!("another time"), false),
            (json!(gone.id()), json!(null), false),
            (json!(0), json!(null), false),
            (json!(-1), json!(null), false),
            (json!(null), json!(null), false),
        ] {
            let sample = json!({"version": 1, "pid": pid, "pid_began": began}).to_string();
            fs::write(&file, &sample).unwrap();
            assert_eq!(notes(&file).record().is_some_and(has_hooks), runs, "{sample}");
        }
    }

    /// The real git, and files of each kind.
    #[test]
    fn it_finds_what_the_user_wrote_and_what_that_is_about() {
        let folder = Folder::new();
        let root = folder.0.to_string_lossy().into_owned();
        let script = format!(
            r#"
            export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
            git() {{ command git -c user.name=Test -c user.email=test@example.com "$@"; }}
            mkdir -p '{root}/app' && cd '{root}/app' && git init -q -b main && git commit -q --allow-empty -m first
            git worktree add -q -b feat/x ../feat-x; git worktree add -q -b fix/y ../fix-y; git worktree add -q -b old ../old
            git worktree add -q -b other ../in/feat-x; git worktree add -q -b away ../in/old; git worktree add -q -b based ../based
            git -C ../feat-x checkout -q -b feat/two; git -C ../feat-x branch -m feat/two feat/three
            git -C ../feat-x commit -q --allow-empty -m 'fix: keep the filter when returning to main'
            git -C ../fix-y checkout -q --detach
            # One that ends in the middle is on its branch again, and one from a commit is at that.
            for on in based --detach; do
                git -C ../based checkout -q $on; echo $on >../based/a; git -C ../based add a; git -C ../based commit -q -m $on
                echo main >a; git add a; git commit -q --allow-empty -m $on
                if git -C ../based rebase -q main >/dev/null 2>&1; then exit 1; fi
                git -C ../based rebase --abort
            done
            # A worktree that was removed while its session went on, whose hook then wrote again, and one whose folder is gone.
            git worktree add -q -b left ../left; git worktree remove ../left; rm -r ../in/old
            mkdir -p .git/turns; for one in feat-x fix-y old feat-x1 old1 based left; do mkdir -p .git/worktrees/$one/turns; done
            for one in feat-x1 based left; do echo '{{"version": 1, "user_wrote": 5}}' >.git/worktrees/$one/turns/$one.json; done
            echo '{{"version": 1, "user_wrote": 5}}' >.git/worktrees/old1/turns/old.json
            at=$(date +%s)
            note() {{ echo "{{\"version\": 1, $2}}" >".git/$1.json"; }}
            note turns/app "\"user_wrote\": $((at - 5)).25"
            asked="[{{\"at\": $((at - 30)).5, \"question\": \"Which \\\"blue\\\"?\", \"answer\": \"dark\"}}, {{\"question\": \"When?\", \"answer\": \"now\"}}]"
            note worktrees/feat-x/turns/feat-x "\"ordered\": $((at - 60)), \"user_wrote\": $((at - 50)).5, \"answers\": $asked"
            note worktrees/feat-x/turns/feat-x-docs "\"role\": \"worker\", \"user_wrote\": $((at - 40))"
            note worktrees/feat-x/turns/feat-x-tests "\"role\": \"worker\", \"user_wrote\": $((at - 70))"
            echo '{{' >.git/worktrees/fix-y/turns/fix-y.json; : >.git/worktrees/fix-y/turns/fix-y-one.json
            echo '{{"hooks": 1}}' >.git/worktrees/fix-y/turns/fix-y.settings.json
            note worktrees/old/turns/old "\"ordered\": $((at + 60)), \"user_wrote\": $at"; echo '{{}}' >.git/worktrees/old/turns/old-one.json
            # What no version of either writes.
            note turns/odd-a '"handover": "x"'; note turns/odd-b '"handover": []'; note turns/odd-c '"ordered": "today"'
            echo '{{"version": 1.0, "user_wrote": 5, "asked": true, "cut": "odd"}}' >.git/turns/odd-d.json
            echo '{{"version": 1}} x' >.git/turns/odd-e.json; echo '{{"version": 1}} {{"version": 1}}' >.git/turns/odd-f.json
            # In the same second in which the coordinator wrote to its lead, nobody knows which came first.
            : >.git/worktrees/feat-x/turns/feat-x-same.json; : >.git/worktrees/feat-x/turns/feat-x-then.json
            perl -e 'utime $ARGV[0], $ARGV[0], $ARGV[1]' $((at - 60)) .git/worktrees/feat-x/turns/feat-x-same.json
            perl -e 'utime $ARGV[0], $ARGV[0], $ARGV[1]' $((at - 61)) .git/worktrees/feat-x/turns/feat-x-then.json
            # git can't say anything there.
            git worktree add -q -b torn ../torn; mkdir -p .git/worktrees/torn/turns; note worktrees/torn/turns/torn '"user_wrote": 5'
            echo odd >.git/worktrees/torn/HEAD
            echo "$at""#
        );
        let at: f64 = says(&folder.file(), &script).parse().unwrap();
        // As `git::run` asks in the folder that the program runs in, the branches are given, and each worktree is asked itself.
        let here = ["main", "feat/x", "feat/three", "fix/y", "old", "other", "away", "based", "left"].into();
        let git = folder.0.join("app/.git");
        let (all, now) = (all(&git, &here), now());
        let of = |talk: &Talk| (talk.branches.join(" "), talk.lead.clone(), talk.agent.clone(), talk.when, talk.line.clone());
        let clock = |when: f64| crate::time::clock(when, now);
        let line = |branches: &str, lead: &str, agent: &str, when: f64, line: String| {
            (branches.to_owned(), lead.to_owned(), agent.to_owned(), when, line)
        };
        let wrote = |branches: &str, lead: &str, when: f64| {
            let said = format!("the user wrote to it at {}, after the coordinator last did", clock(when));
            line(branches, lead, lead, when, said)
        };
        let to_worker = |branches: &str, lead: &str, agent: &str, when: f64| {
            let at = clock(when);
            let said =
                format!("the user wrote to {agent}, a worker of {lead}, at {at}, after the coordinator last wrote to {lead}. ");
            line(branches, lead, agent, when, format!("{said}Or {lead} did, without beginning with \"From your lead:\""))
        };
        let unknown = |branches: &str, lead: &str, agent: &str, file: &str| {
            let file = git.join(file).join(format!("turns/{agent}.json"));
            let when = fs::metadata(&file).unwrap().modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_secs() as f64;
            let said = format!("nobody knows whether the user wrote to {agent}, as what its hook had to write down is missing or can't be read: ");
            line(branches, lead, agent, when, said + &file.to_string_lossy())
        };
        let (feat, there) = ("feat/x feat/three feat/two", "worktrees/feat-x");
        let expected = vec![
            wrote("main", "app", at - 5.0),
            unknown("main", "app", "odd-a", ""),
            unknown("main", "app", "odd-b", ""),
            unknown("main", "app", "odd-c", ""),
            to_worker("main", "app", "odd-d", 5.0),
            unknown("main", "app", "odd-e", ""),
            unknown("main", "app", "odd-f", ""),
            wrote("based", "based", 5.0),
            // Nothing that was written before the coordinator wrote to its lead, as to feat-x-tests, nor feat-x-then, which can't be read.
            to_worker(feat, "feat-x", "feat-x-docs", at - 40.0),
            unknown(feat, "feat-x", "feat-x-same", there),
            wrote(feat, "feat-x", at - 50.0),
            to_worker("feat/x other", "feat-x", "feat-x1", 5.0),
            unknown("fix/y", "fix-y", "fix-y-one", "worktrees/fix-y"),
            unknown("fix/y", "fix-y", "fix-y", "worktrees/fix-y"),
            wrote("left", "left", 5.0),
            to_worker("old1", "old1", "old", 5.0),
            wrote("away based feat/three feat/x fix/y left main old other", "torn", 5.0),
        ];
        assert_eq!(talks(&all, now).iter().map(of).collect::<Vec<_>>(), expected);
        let said = format!(r#"at {} the user answered its question "Which \"blue\"?" with "dark""#, clock(at - 30.0));
        assert_eq!(answers(&all, now).iter().map(of).collect::<Vec<_>>(), [line(feat, "feat-x", "feat-x", at - 30.0, said)]);
    }

    /// Whether one of those that would end this program waits.
    fn is_calm() -> bool {
        // SAFETY: a set that is filled before it's read. Nothing is changed.
        unsafe {
            let mut now = std::mem::zeroed();
            libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut now);
            [libc::SIGHUP, libc::SIGINT, libc::SIGTERM].iter().all(|signal| libc::sigismember(&now, *signal) == 1)
        }
    }

    /// Also a handover, which has no hook to see to that.
    #[test]
    fn nothing_ends_a_change_halfway() {
        let folder = Folder::new();
        let mut calm = false;
        change(&folder.file(), |_| calm = is_calm()).unwrap();
        assert!(calm && !is_calm());
    }

    /// What one writes the other reads, and keeps what it doesn't know of.
    #[test]
    fn a_change_keeps_what_a_newer_one_wrote() {
        let folder = Folder::new();
        let file = folder.file();
        let old = r#"{"version":1,"agent":"feat-x","turn":{"n":1,"ended":1773100800.1234567,"waits":[{"type":"shell","id":7}],"new":[1]},"mood":"good","told":1773100800.1234567}"#;
        fs::write(&file, old).unwrap();
        change(&file, |_| ()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), format!("{old}\n"));
        change(&file, |record| {
            assert_eq!(record.told, record.turn.as_ref().unwrap().ended);
            let turn = record.turn.as_mut().unwrap();
            (turn.n, turn.how) = (Some(2), Some(How::Done));
            turn.waits.push(Wait { r#type: Some("cron".to_owned()), once: true, ..Wait::default() });
            record.told = None;
            let (question, answer) = (Some("a?".to_owned()), Some("b".to_owned()));
            record.answers.push(Answer { at: Some(2.5), question, answer, ..Answer::default() });
        })
        .unwrap();
        let new = r#"{"version":1,"agent":"feat-x","turn":{"n":2,"ended":1773100800.1234567,"waits":[{"type":"shell","id":7},{"type":"cron","once":true}],"new":[1],"how":"done"},"mood":"good","told":null,"answers":[{"at":2.5,"question":"a?","answer":"b"}]}"#;
        assert_eq!(fs::read_to_string(&file).unwrap(), format!("{new}\n"));
        let by_a_script = r#"turn_change '.turn.by = "itself" | .handover = {"state": "stuck", "at": 5, "turn": 2}'"#;
        says(&file, &format!("{TURN_SH} {by_a_script}"));
        let Notes::Some(record) = notes(&file) else { panic!("{}", fs::read_to_string(&file).unwrap()) };
        assert_eq!(record.turn.as_ref().unwrap().by, Some(By::Itself));
        assert_eq!(record.given("").unwrap().state, Some(State::Stuck));
        assert_eq!(load(&file).unwrap()["mood"], "good");
        // The next turn has nothing of this one, and a record in place of this one is still of this version.
        change(&file, |record| record.turn = Some(Turn { n: Some(3), ..Turn::default() })).unwrap();
        assert_eq!(load(&file).unwrap()["turn"], json!({"n": 3}));
        change(&file, |record| *record = Record { owed: true, ..Record::default() }).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "{\"owed\":true,\"version\":1}\n");
    }

    #[test]
    fn what_cant_be_read_begins_anew_as_if_the_user_had_just_written() {
        let folder = Folder::new();
        let file = folder.file();
        let two = r#"{"version": 1, "told": 5} {"version": 1}"#;
        // One of this version with something else for a time is none of them.
        let odd = r#"{"version": 1, "agent": "a", "user_wrote": "today"}"#;
        for (old, wrote) in [
            (None, false),
            (Some("{}"), false),
            (Some(""), true),
            (Some("{"), true),
            (Some(r#"{"version": 2, "agent": "a"}"#), true),
            (Some("[1]"), true),
            (Some(two), true),
            (Some(odd), true),
        ] {
            let _ = fs::remove_file(&file);
            if let Some(old) = old {
                fs::write(&file, old).unwrap();
            }
            change(&file, |record| record.agent = Some("feat-x".to_owned())).unwrap();
            let new = load(&file).unwrap();
            assert_eq!((&new["version"], &new["agent"]), (&json!(1), &json!("feat-x")), "{old:?}");
            assert_eq!(new["user_wrote"].as_f64().is_some_and(|at| (now() - at).abs() < 60.0), wrote, "{old:?}");
            assert_eq!(new.as_object().unwrap().len(), if wrote { 3 } else { 2 }, "{old:?}: {new}");
        }
    }

    /// With a mark there, its process and its conversations are all that is still so.
    #[test]
    fn a_change_beside_a_mark_keeps_its_conversation() {
        let folder = Folder::new();
        let file = folder.file();
        let whole = r#"{"version": 1, "session": "abc-1", "sessions_before": ["abc-0"], "pid": 7, "pid_began": "then", "owed": true, "turn": {"n": 4}, "ordered": 5}"#;
        for (old, kept) in [
            (whole, json!({"session": "abc-1", "sessions_before": ["abc-0"], "pid": 7, "pid_began": "then"})),
            (r#"{"version": 1, "pid": 7, "session": null}"#, json!({"pid": 7})),
            (r#"{"version": 2, "pid": 7}"#, json!({})),
            ("", json!({})),
        ] {
            fs::write(&file, old).unwrap();
            unknown(&file);
            change(&file, |record| record.agent = Some("feat-x".to_owned())).unwrap();
            let mut new = load(&file).unwrap();
            assert!((now() - new["user_wrote"].as_f64().unwrap()).abs() < 60.0);
            for known in ["version", "agent", "user_wrote"] {
                new.as_object_mut().unwrap().remove(known);
            }
            assert_eq!(new, kept, "{old}");
        }
    }

    /// Several sessions, of which some have an older Heel, in shell.
    #[test]
    fn all_can_write_at_once() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new();
        let file = folder.file();
        change(&file, |record| record.owed = true).unwrap();
        let there = format!("{TURN_SH} for _ in 1 2 3 4 5 6 7 8 9 10; do turn_change '.turn.n = (.turn.n // 0) + 1'; done");
        let mut shells: Vec<_> = (0..3).map(|_| shell(&file, &there)).collect();
        let writes = || {
            for _ in 0..40 {
                let more = |record: &mut Record| {
                    let turn = record.turn.get_or_insert_with(Turn::default);
                    turn.n = Some(turn.n.unwrap_or(0) + 1);
                };
                change(&file, more).unwrap();
                assert!(notes(&file).record().is_some(), "half a file");
            }
        };
        thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(writes);
            }
        });
        assert!(shells.iter_mut().all(|shell| shell.wait().unwrap().success()));
        assert_eq!(notes(&file).record().unwrap().turn.as_ref().unwrap().n, Some(150));
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(left(&folder), [".lock", "feat-x.json"]);
    }

    /// What is in the folder after all of it.
    fn left(folder: &Folder) -> Vec<String> {
        let files = fs::read_dir(folder.0.join("turns")).unwrap();
        let mut names: Vec<_> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// Waits until that is there.
    fn comes(path: &Path) {
        let began = Instant::now();
        while fs::symlink_metadata(path).is_err() {
            assert!(began.elapsed() < Duration::from_secs(60), "{} never came", path.display());
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Who had waited for two seconds took the lock from whoever had it by then, and one of the two changes was lost.
    #[test]
    fn nobody_takes_the_lock_from_a_slow_one() {
        let folder = Folder::new();
        let file = folder.file();
        change(&file, |_| ()).unwrap();
        // It has the lock for more than two seconds, and until the older one has tried it often enough.
        let slowly = |record: &mut Record| {
            fs::write(folder.0.join("turns/feat-x.json.began"), "").unwrap();
            thread::sleep(Duration::from_secs(3));
            comes(&folder.0.join("turns/feat-x.json.tried"));
            record.owed = true;
        };
        thread::scope(|scope| {
            scope.spawn(|| change(&file, slowly).unwrap());
            comes(&folder.0.join("turns/feat-x.json.began"));
            scope.spawn(|| says(&file, &format!("{TURN_SH} turn_change '.told = 5'")));
            scope.spawn(|| change(&file, |record| record.ordered = Some(6.0)).unwrap());
            // One that began before there was this lock, as in turn.sh then.
            let older = r#"for i in {1..45}; do ! mkdir "$file.lock" 2>/dev/null || echo in; (( i % 40 )) || rmdir "$file.lock" 2>/dev/null || true; sleep 0.01; done; : >"$file.tried""#;
            scope.spawn(|| assert_eq!(says(&file, older), ""));
        });
        let its = notes(&file);
        let its = its.record().unwrap();
        assert_eq!((its.owed, its.told, its.ordered), (true, Some(5.0), Some(6.0)));
    }

    /// The system frees the lock, and nobody waits for one that is dead.
    #[test]
    fn one_that_was_killed_as_it_wrote_stops_nobody() {
        let folder = Folder::new();
        let file = folder.file();
        change(&file, |_| ()).unwrap();
        // It gets no further than the link, and is one process then, but for that which waits for the lock.
        let slow = r#"ln() { command ln "$@"; exec sleep 100; }"#;
        let mut slow = shell(&file, &format!("{TURN_SH} {slow}; turn_change '.owed = true'"));
        comes(&folder.0.join("turns/feat-x.json.lock"));
        // SAFETY: the group of the process that was just started.
        unsafe { libc::killpg(slow.id() as libc::pid_t, libc::SIGKILL) };
        slow.wait().unwrap();
        assert!(fs::symlink_metadata(folder.0.join("turns/feat-x.json.lock")).is_ok(), "its link is left there");
        // It would give up on one that still had the lock.
        change(&file, |record| record.told = Some(6.0)).unwrap();
        let its = notes(&file);
        assert_eq!((its.record().unwrap().owed, its.record().unwrap().told), (false, Some(6.0)));
        assert_eq!(left(&folder), [".lock", "feat-x.json"]);
    }

    /// Who can't write leaves a mark, which nobody who writes at that moment may lose: it may have come after they read the file.
    #[test]
    fn nobody_knows_what_couldnt_be_written_down() {
        let folder = Folder::new();
        let file = folder.file();
        let its = || (load(&file).unwrap_or_default()["told"].as_f64(), notes(&file) == Notes::Broken);
        let tell = |told: f64| change(&file, |record| record.told = Some(told)).unwrap();
        change(&file, |record| record.session = Some("abc-1".to_owned())).unwrap();
        tell(5.0);
        let before = now();
        assert_eq!(its(), (Some(5.0), false));
        unknown(&file);
        assert_eq!(its(), (Some(5.0), true), "a mark");
        // The next change begins anew, as if the user had just written. But not for a mark that came after it began.
        let meanwhile = |record: &mut Record| {
            unknown(&file);
            record.told = Some(6.0);
        };
        change(&file, meanwhile).unwrap();
        let after = now();
        thread::sleep(Duration::from_millis(2100));
        assert_eq!(its(), (Some(6.0), true), "another");
        tell(7.0);
        assert_eq!(its(), (Some(7.0), false), "after it");
        // Not later than that, or a word of theirs that came since then wouldn't count. And its conversation is still known.
        let record = notes(&file);
        let record = record.record().unwrap();
        let wrote = record.user_wrote.unwrap();
        assert!(before - 0.1 < wrote && wrote <= after, "{before} {wrote} {after}");
        assert_eq!(record.session.as_deref(), Some("abc-1"));
        assert_eq!(left(&folder), [".lock", "feat-x.json"]);
        // What came into the file after the mark isn't older for that.
        unknown(&file);
        thread::sleep(Duration::from_millis(200));
        let later = now() - 0.1;
        for there in [r#"{"version": 1, "user_wrote": 5}"#, ""] {
            fs::write(&file, there).unwrap();
            tell(8.0);
            assert!(notes(&file).record().unwrap().user_wrote.unwrap() > later, "{there}");
            unknown(&file);
        }
        // Also without a file.
        fs::remove_file(&file).unwrap();
        unknown(&file);
        assert_eq!(its(), (None, true), "no file");
    }

    /// The coordinator's prompt waits for a script from before there was this lock, and the user's comes and can't be written down.
    #[test]
    fn a_mark_that_comes_while_it_waits_for_an_older_script_stays() {
        let folder = Folder::new();
        let (file, older) = (folder.file(), folder.0.join("turns/feat-x.json.lock"));
        fs::create_dir(&older).unwrap();
        thread::scope(|scope| {
            scope.spawn(|| change(&file, |record| record.ordered = Some(now())).unwrap());
            let lock = folder.0.join("turns/.lock");
            comes(&lock);
            let is_free = || held(fs::File::open(&lock).unwrap(), Duration::from_millis(20)).is_ok();
            while is_free() {
                thread::sleep(Duration::from_millis(5));
            }
            // It looks for marks right after it has the lock.
            thread::sleep(Duration::from_millis(500));
            unknown(&file);
            fs::remove_dir(&older).unwrap();
        });
        assert!(load(&file).unwrap()["ordered"].is_number());
        assert_eq!(notes(&file), Notes::Broken);
    }

    /// As on a disk that knows no more of a time.
    #[test]
    fn a_mark_of_a_whole_second_counts_until_its_end() {
        let folder = Folder::new();
        let mark = folder.0.join("turns/feat-x.json.unknown.a");
        for (nanos, counts) in [(0, 1_700_000_000.999), (250_000_000, 1_700_000_000.25)] {
            fs::File::create(&mark).unwrap().set_modified(UNIX_EPOCH + Duration::new(1_700_000_000, nanos)).unwrap();
            let at = newest(&folder.file(), &marks(&folder.file()));
            assert!((at - counts).abs() < 0.0001, "{at} {counts}");
        }
    }

    /// It's the hook's own to write that down, as long as it's there to do so.
    #[test]
    fn what_still_waits_is_left_to_its_hook() {
        let folder = Folder::new();
        let file = folder.file();
        let mut gone = Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        let (here, gone) = (process::id(), gone.id());
        for (by, ago, stays) in [(here, 0, true), (here, 40, false), (here, -10, false), (gone, 0, false), (0, 0, false)] {
            change(&file, |record| record.ordered = Some(5.0)).unwrap();
            let mark = folder.0.join(format!("turns/feat-x.json.unknown.waits-{by}.a"));
            let at = UNIX_EPOCH + Duration::from_secs_f64(now() - f64::from(ago));
            fs::File::create(&mark).unwrap().set_modified(at).unwrap();
            // What is changed meanwhile comes before it, and counts.
            let before = now() - 1.0;
            let waits = |at: f64| {
                let began = Instant::now();
                Since { at, mark: None }.comes_next(&file);
                began.elapsed() >= BEFORE
            };
            assert_eq!((waits(before), waits(now())), (false, stays), "{by} {ago}");
            change_at(&file, &Since { at: before, mark: None }, |record| record.told = Some(6.0)).unwrap();
            assert_eq!((notes(&file) == Notes::Broken, mark.exists()), (stays, stays), "{by} {ago}");
            let its = last_known(&file);
            let its = its.record().unwrap();
            assert_eq!((its.ordered, its.user_wrote.is_none(), its.told), (stays.then_some(5.0), stays, Some(6.0)), "{by} {ago}");
            // Nor does anything else that is changed there, such as a handover, whenever it was.
            change(&file, |record| record.told = Some(7.0)).unwrap();
            assert_eq!((last_known(&file).record().unwrap().told, mark.exists()), (Some(7.0), stays), "{by} {ago}");
            let _ = fs::remove_file(mark);
        }
    }

    /// There is no file before something is written down.
    #[test]
    fn one_of_whom_nothing_is_known_is_still_found() {
        let folder = Folder::new();
        for name in
            ["feat-x.json.unknown.1", "feat-x.json.unknown.waits-7.a", "b.json.unknown.1", "a.json", "a.settings.json", ".lock"]
        {
            fs::write(folder.0.join("turns").join(name), r#"{"version": 1}"#).unwrap();
        }
        let all = all(&folder.0, &HashSet::new());
        let found: Vec<_> = all.iter().map(|its| (its.agent.as_str(), its.notes == Notes::Broken)).collect();
        assert_eq!(found, [("a", false), ("b", true), ("feat-x", true)]);
        // Nor is its conversation known, which isn't the same as that it has none.
        let known = |agent: &str| last_known(&folder.0.join("turns").join(format!("{agent}.json")));
        assert!(known("b") == Notes::Broken && known("c") == Notes::None && known("a").record().is_some());
        fs::write(folder.0.join("turns/a.json.unknown.1"), "").unwrap();
        assert!(known("a").record().is_some());
    }

    /// Nobody has to have the lock for it, and what is in the file stays, unless there can be no mark.
    #[test]
    fn a_mark_needs_no_lock() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new();
        let file = folder.0.join("turns/new/feat-x.json");
        unknown(&file);
        assert!(!file.exists() && notes(&file) == Notes::Broken);
        change(&file, |record| record.told = Some(5.0)).unwrap();
        let (_lock, _) = Lock::take(&file, LIMIT).unwrap();
        let before = fs::read(&file).unwrap();
        unknown(&file);
        assert_eq!((fs::read(&file).unwrap(), marks(&file).len()), (before.clone(), 1));
        assert_eq!(fs::metadata(&marks(&file)[0].path).unwrap().permissions().mode() & 0o777, 0o600);
        fs::remove_file(&marks(&file)[0].path).unwrap();
        let turns = file.parent().unwrap();
        fs::set_permissions(turns, fs::Permissions::from_mode(0o500)).unwrap();
        // Root may write anywhere.
        if fs::write(turns.join("a"), "").is_err() {
            assert_eq!(fs::read(&file).unwrap(), before);
            unknown(&file);
            assert_eq!((notes(&file), fs::read(&file).unwrap()), (Notes::Broken, vec![]));
        }
        fs::set_permissions(turns, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn a_folder_that_an_older_one_left_there_goes_and_a_lock_that_cant_be_taken_fails() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new();
        let (file, lock) = (folder.file(), folder.0.join("turns/feat-x.json.lock"));
        fs::create_dir(&lock).unwrap();
        // turn.sh was killed as it had just made its link in there.
        symlink("held", lock.join("held")).unwrap();
        change(&file, |record| record.owed = true).unwrap();
        assert!(notes(&file).record().unwrap().owed && !lock.exists());
        // While someone else has it.
        let has = Lock::take(&file, LIMIT).unwrap();
        assert_eq!(Lock::take(&file, Duration::from_millis(50)).err().map(|error| error.kind()), Some(io::ErrorKind::TimedOut));
        drop(has);
        assert!(notes(&file).record().unwrap().owed);
        let turns = folder.0.join("turns");
        fs::set_permissions(&turns, fs::Permissions::from_mode(0o500)).unwrap();
        // Root may write anywhere.
        if fs::write(turns.join("a"), "").is_err() {
            let failed = change(&file, |record| record.owed = false).unwrap_err().to_string();
            assert!(failed.starts_with("turns/feat-x.json: ") && failed.contains("denied"), "{failed}");
        }
        fs::set_permissions(&turns, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(notes(&file).record().unwrap().owed);
    }
}
