//! One at a time, across all processes on this computer: for a change that others may be making at that moment. Until January
//! 2027 Heel's scripts took the same lock: tests/lock-in-shell.sh.

use super::{git, run, Failed, Result, Why};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, process, thread};

/// That file, and whether this process has the system's own lock on it now, as long as the file is open. It's free as soon as that ends,
/// also if it's killed. But a command that it starts has it too, for the moment until that runs.
pub fn alone(path: &Path) -> io::Result<(fs::File, bool)> {
    let file = fs::OpenOptions::new().read(true).append(true).create(true).mode(0o600).open(path)?;
    // SAFETY: a file that stays open during the call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok((file, true));
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::WouldBlock {
        Ok((file, false))
    } else {
        Err(error)
    }
}

/// A folder that is only this process's to change, as long as this is kept. On a disk that knows no such locks, everyone gets one.
pub struct Alone {
    _locked: Option<fs::File>,
}

/// For what changes all of a folder. The lock is on the folder itself, so no file is left there. None if another process has it, for a whole
/// second: a command that one starts has it too until it runs, and that can be just after that one has let go of it.
pub fn folder_alone(folder: &Path) -> Option<Alone> {
    let Ok(file) = fs::File::open(folder) else { return Some(Alone { _locked: None }) };
    let is_taken = || {
        // SAFETY: a file that stays open during the call.
        let status = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        status != 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
    };
    is_soon(|| !is_taken()).then_some(Alone { _locked: Some(file) })
}

/// The same for a clone of Heel's, before anything changes in it. The git of an update that was killed goes on without that one's lock,
/// so git's own counts too. But not an old one, as a git that was killed itself leaves that for good.
pub fn clone_alone(clone: &Path) -> Option<Alone> {
    const MOVES: Duration = Duration::from_secs(120);
    let alone = folder_alone(clone)?;
    let is_moving = || {
        let at = clone.join(".git/index.lock").symlink_metadata().and_then(|lock| lock.modified());
        at.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < MOVES))
    };
    is_soon(|| !is_moving()).then_some(alone)
}

/// Within a second.
fn is_soon(is_so: impl Fn() -> bool) -> bool {
    (0..20).any(|tries| {
        if tries > 0 {
            thread::sleep(Duration::from_millis(50));
        }
        is_so()
    })
}

/// A tenth of a second apart.
const TRIES: u32 = 100;

/// Does that while no other process has the lock of that name. The lock is a link that names its process, so one that is left by a
/// process that was killed doesn't count.
pub fn locked<T>(name: &str, work: impl FnOnce() -> T) -> Result<T> {
    locked_within(TRIES, name, work)?.map_err(|lock| is_held(&lock))
}

fn is_held(lock: &Path) -> Failed {
    Failed::new("another process has been at this for 10 seconds. If none is", Why::Held(format!("rm {}", lock.display())))
}

/// The same, but it doesn't wait: None if another process is at it.
pub fn unless_locked<T>(name: &str, work: impl FnOnce() -> T) -> Result<Option<T>> {
    locked_within(2, name, work).map(std::result::Result::ok) // twice, as the first look can find the lock of one that was killed
}

/// If others have it all that time, which lock it is.
fn locked_within<T>(most: u32, name: &str, work: impl FnOnce() -> T) -> Result<std::result::Result<T, PathBuf>> {
    let state = crate::state();
    let lock = state.join(format!("{name}.lock"));
    let failed = |error: io::Error| Failed::new(lock.to_string_lossy(), Why::Broken(error.to_string()));
    fs::create_dir_all(&state).map_err(failed)?;
    let me = me();
    for tries in 1..=most {
        if take(&lock, &me).map_err(failed)? {
            let held = Held(lock);
            let done = work();
            drop(held);
            return Ok(Ok(done));
        }
        clear_dead(&lock, &me);
        if tries < most {
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(Err(lock))
}

/// For so many of them others may still have a lock that this process is to keep: they can be just ending.
const KEEPS: u32 = 50;

/// Takes the lock of that name for as long as this process runs, also as another program. False if another one has it that still runs
/// after a few seconds, and that `counts`, by its number. Those that begin like `like` and were left by others go. Fails if it can't be
/// taken at all.
pub fn keep(like: &str, name: &str, counts: impl Fn(i64) -> bool) -> Result<bool> {
    let state = crate::state();
    let lock = state.join(format!("{like}{name}.lock"));
    let failed = |error: io::Error| Failed::new(lock.to_string_lossy(), Why::Broken(error.to_string()));
    fs::create_dir_all(&state).map_err(failed)?;
    let me = me();
    for other in fs::read_dir(&state).map_err(failed)?.flatten() {
        if other.file_name().to_string_lossy().starts_with(like) {
            clear_dead(&other.path(), &me);
        }
    }
    for tries in 1.. {
        if take(&lock, &me).map_err(failed)? {
            return Ok(true);
        }
        let its = owner(&lock);
        if its.as_ref() == Some(&me) {
            return Ok(true);
        }
        // Something that is no lock can be there, which nobody ever gives back.
        if fs::symlink_metadata(&lock).is_ok_and(|there| !there.is_symlink()) {
            return Err(failed(io::ErrorKind::AlreadyExists.into()));
        }
        // Who takes one away tries again after that. So where two do, one of them gets it.
        if tries == KEEPS {
            break;
        }
        if let Some(its) = its.filter(|its| is_gone(its) || !number(its).is_some_and(&counts)) {
            take_away(&lock, &its, &me);
        }
        super::pause(Duration::from_millis(100));
    }
    Ok(false)
}

/// This process, by its number and when it started.
pub fn me() -> String {
    let me = libc::pid_t::try_from(process::id()).unwrap_or_default();
    format!("{me} {}", started(me).unwrap_or_default())
}

/// One for this repository, for the name of a lock: as scripts had it of cksum.
pub fn repo_number() -> Result<u32> {
    let mut path = git::common()?;
    path.push(b'\n');
    Ok(checksum(&path))
}

/// As POSIX says it for cksum.
pub fn checksum(text: &[u8]) -> u32 {
    let length =
        std::iter::successors(Some(text.len()), |left| Some(left >> 8)).take_while(|left| *left > 0).map(|left| left as u8);
    let add = |sum: u32, byte: u8| {
        (0..8).fold(sum ^ u32::from(byte) << 24, |sum, _| if sum >> 31 == 1 { sum << 1 ^ 0x04c1_1db7 } else { sum << 1 })
    };
    !text.iter().copied().chain(length).fold(0, add)
}

/// It goes with this, also when what is done under it breaks off.
struct Held(PathBuf);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// False if someone has it.
fn take(lock: &Path, me: &str) -> io::Result<bool> {
    match std::os::unix::fs::symlink(me, lock) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        made => made.map(|()| true),
    }
}

fn owner(lock: &Path) -> Option<String> {
    Some(fs::read_link(lock).ok()?.to_string_lossy().into_owned())
}

/// Takes it away if its process is gone. Several can see that. One of them alone does it, with a lock of its own for that, and only if
/// it's still that one's: by now it can be a live one's. It can be killed right there too, so that second lock is cleared in the same
/// way.
fn clear_dead(lock: &Path, me: &str) {
    if let Some(its) = owner(lock) {
        clear(lock, &its, me);
    }
}

/// The same, once it was seen whose it is.
fn clear(lock: &Path, its: &str, me: &str) {
    if is_gone(its) {
        take_away(lock, its, me);
    }
}

fn take_away(lock: &Path, its: &str, me: &str) {
    let pid = its.split(' ').next().unwrap_or(its);
    let mut clearing = lock.as_os_str().to_owned();
    clearing.push(format!(".{pid}"));
    let clearing = PathBuf::from(clearing);
    match take(&clearing, me) {
        Ok(true) => {
            let held = Held(clearing);
            if owner(lock).as_deref() == Some(its) {
                let _ = fs::remove_file(lock);
            }
            drop(held);
        }
        Ok(false) => clear_dead(&clearing, me),
        Err(_) => {}
    }
}

/// When that process started, as a number alone is used again later. In the words of `ps`, as scripts had it. None if it's gone.
pub fn started(pid: libc::pid_t) -> Option<String> {
    #[cfg(target_os = "macos")]
    if let Some(began) = began(pid) {
        return Some(began);
    }
    let pid = pid.to_string();
    if let Ok(stat) = fs::read(format!("/proc/{pid}/stat")) {
        let stat = String::from_utf8_lossy(&stat).into_owned();
        return stat.trim_end().rsplit_once(") ")?.1.split(' ').nth(19).map(str::to_owned);
    }
    let began = run("env", &["TZ=UTC", "LC_ALL=C", "ps", "-o", "lstart=", "-p", &pid]).ok()?;
    Some(began.trim_end().to_owned())
}

/// The same as `ps -o lstart=` says it, without starting that: a hook asks at each turn. None for a process of someone else.
#[cfg(target_os = "macos")]
fn began(pid: libc::pid_t) -> Option<String> {
    let mut about = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: it has room for as much as it says, and is only read if all of it was written. Zeros are fine in it as well.
    let about = unsafe {
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, about.as_mut_ptr().cast(), size);
        (got == size).then(|| about.assume_init())?
    };
    crate::time::in_utc(about.pbi_start_tvsec)
}

/// Whether the process that names itself so, by its number and when it started, still runs. In doubt it does.
pub fn runs(who: &str) -> bool {
    who.contains(' ') && !is_gone(who)
}

/// The number of a process that names itself so.
fn number<T: std::str::FromStr>(who: &str) -> Option<T> {
    who.split(' ').next()?.parse().ok()
}

/// If only its number can be told, as when ps fails, that decides: what a live one has is never taken from it.
fn is_gone(who: &str) -> bool {
    let began = who.split_once(' ').map_or("", |(_, began)| began);
    let Some(pid) = number(who).filter(|pid| *pid > 0) else { return true };
    // SAFETY: signal 0 only asks whether there is such a process.
    let is_there = unsafe { libc::kill(pid, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    !is_there || (!began.is_empty() && started(pid).is_some_and(|now| now != began))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{shell, World};

    /// The lock of a script from before, sourced as they did it.
    fn in_shell(script: &str, args: &[&str]) -> String {
        let lock = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/lock-in-shell.sh");
        let script = format!("die() {{ echo \"$*\"; exit 1; }}; source '{lock}'; data=$1; shift; {script}");
        let args: Vec<&str> = [crate::data()].into_iter().chain(args.iter().copied()).collect();
        shell(&script, &args, "").1
    }

    /// A process that has ended.
    fn gone() -> String {
        let mut gone = process::Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        gone.id().to_string()
    }

    fn left() -> Vec<String> {
        let all = fs::read_dir(crate::state()).unwrap().map(|file| file.unwrap().file_name().to_string_lossy().into_owned());
        all.filter(|name| name.contains(".lock")).collect()
    }

    #[test]
    fn both_say_the_same_of_a_process() {
        let _w = World::new();
        assert_eq!(
            in_shell(r#"started "$1""#, &[&process::id().to_string()]),
            started(process::id().try_into().unwrap()).unwrap()
        );
        let gone = gone();
        assert_eq!(in_shell(r#"started "$1" || true"#, &[&gone]), "");
        assert_eq!(started(gone.parse().unwrap()), None);
        assert!(runs(&me()));
        for other in
            [format!("{gone} then"), format!("{gone} "), format!("{} then", process::id()), String::new(), "x".to_owned()]
        {
            assert!(!runs(&other), "{other}");
        }
    }

    /// Else a repository would have two locks of one name.
    #[test]
    fn both_have_the_same_number_for_a_repository() {
        let w = World::new();
        let git = format!("git() {{ echo '{}'; }}", w.common());
        assert_eq!(in_shell(&format!("{git}; repo_number"), &[]), repo_number().unwrap().to_string());
        for text in ["", "a", "/home/ä b/.git\n", &"long".repeat(100)] {
            let theirs = in_shell(r#"printf %s "$1" | cksum | cut -d' ' -f1"#, &[text]);
            assert_eq!(theirs, checksum(text.as_bytes()).to_string(), "{text:?}");
        }
    }

    /// Who has it is found to be alive from the other side, and one that is gone counts for nothing.
    #[test]
    fn each_keeps_to_the_other_ones_lock() {
        let _w = World::new();
        let lock = crate::state().join("a.lock");
        let path = lock.to_string_lossy().into_owned();
        locked("a", || {
            assert_eq!(owner(&lock).unwrap(), me());
            in_shell(r#"holder="$$ $(started "$$")"; clear_dead "$1"; clear_dead "$1""#, &[&path]);
            assert_eq!(owner(&lock).unwrap(), me());
        })
        .unwrap();
        assert!(left().is_empty());
        let mut there = process::Command::new("sleep").arg("60").spawn().unwrap();
        let its = format!("{} {}", there.id(), in_shell(r#"started "$1""#, &[&there.id().to_string()]));
        assert!(take(&lock, &its).unwrap());
        clear_dead(&lock, &me());
        assert_eq!(owner(&lock).unwrap(), its);
        there.kill().unwrap();
        there.wait().unwrap();
        assert_eq!(locked("a", || 1).unwrap(), 1);
        assert!(left().is_empty());
        assert!(take(&lock, &its).unwrap());
        assert_eq!(in_shell("locked a echo done", &[]), "done");
        assert!(left().is_empty());
    }

    /// It counted as gone then, and its lock went while it was at work. On Linux the program needs no ps.
    #[test]
    fn a_live_one_keeps_it_when_ps_fails() {
        let w = World::new();
        fs::create_dir_all(crate::state()).unwrap();
        let lock = crate::state().join("a.lock");
        let me = me();
        assert!(take(&lock, &me).unwrap());
        w.with("no-ps");
        clear_dead(&lock, "1 then");
        assert!(runs(&me) && !runs(&format!("{} then", gone())));
        let path = lock.to_string_lossy().into_owned();
        let shell_clears = |ps: &str| in_shell(&format!(r#"{ps}holder="1 then"; clear_dead "$1""#), &[&path]);
        let ps_fails = "started() { return 1; }; ";
        shell_clears(ps_fails);
        assert_eq!(owner(&lock), Some(me));
        fs::remove_file(&lock).unwrap();
        assert_eq!(in_shell(&format!("set -euo pipefail; {ps_fails}locked a echo done"), &[]), "done");
        // It failed for the one that has it, too, so that nothing says when that one started.
        let me = format!("{} ", process::id());
        assert!(take(&lock, &me).unwrap());
        for ps in ["", ps_fails] {
            shell_clears(ps);
        }
        clear_dead(&lock, "1 then");
        w.without("no-ps");
        clear_dead(&lock, "1 then");
        assert_eq!(owner(&lock), Some(me));
        fs::remove_file(&lock).unwrap();
        for its in [format!("{} then", gone()), format!("{} ", gone())] {
            assert!(take(&lock, &its).unwrap());
            shell_clears(ps_fails);
            assert!(left().is_empty(), "{its:?}");
            assert!(take(&lock, &its).unwrap());
            clear_dead(&lock, "1 then");
            assert!(left().is_empty(), "{its:?}");
        }
    }

    /// Such as another user's, or any in a sandbox: kill fails for it as for one that is gone. The first process of all is one, but for
    /// root.
    #[test]
    fn one_that_may_not_be_signalled_keeps_it() {
        let w = World::new();
        fs::create_dir_all(crate::state()).unwrap();
        let lock = crate::state().join("a.lock");
        let me = me();
        let path = lock.to_string_lossy().into_owned();
        let shell_clears = |ps: &str| in_shell(&format!(r#"{ps}holder="1 then"; clear_dead "$1""#), &[&path]);
        for its in [format!("1 {}", started(1).unwrap()), "1 ".to_owned()] {
            assert!(take(&lock, &its).unwrap());
            shell_clears("");
            shell_clears("started() { return 1; }; ");
            clear_dead(&lock, &me);
            w.with("no-ps");
            clear_dead(&lock, &me);
            w.without("no-ps");
            assert_eq!(owner(&lock), Some(its));
            fs::remove_file(&lock).unwrap();
        }
        assert!(take(&lock, "1 then").unwrap());
        shell_clears("");
        assert!(left().is_empty(), "its number is another one's by now");
    }

    /// One was killed while it took a dead one's lock away, and another one while it did that for this one's.
    #[test]
    fn what_is_left_of_the_clearing_is_cleared_too() {
        let _w = World::new();
        fs::create_dir_all(crate::state()).unwrap();
        let lock = crate::state().join("a.lock");
        let (one, two) = (gone(), gone());
        let link = |end: &str, whose: &str| {
            assert!(take(Path::new(&format!("{}{end}", lock.display())), &format!("{whose} then")).unwrap());
        };
        link("", &one);
        link(&format!(".{one}"), &two);
        link(&format!(".{one}.{two}"), &one);
        assert_eq!(locked("a", || 1).unwrap(), 1);
        assert!(left().is_empty(), "{:?}", left());
    }

    /// Two see the lock of a dead process, and by the time that this one would remove it, it's the other one's.
    #[test]
    fn a_live_lock_is_not_taken_for_the_dead_one() {
        let _w = World::new();
        fs::create_dir_all(crate::state()).unwrap();
        let lock = crate::state().join("a.lock");
        assert!(take(&lock, &me()).unwrap());
        clear(&lock, &format!("{} then", gone()), &me());
        assert_eq!((owner(&lock).unwrap(), left().len()), (me(), 1));
    }

    /// Whether this process gets to keep it, where any other one counts that isn't in there.
    fn keeps(but: &[&process::Child]) -> Result<bool> {
        keep("back-", "a", |other| !but.iter().any(|one| i64::from(one.id()) == other))
    }

    /// The lock that it keeps, one that takes that away, and two others that live, with what each calls itself.
    fn kept() -> (PathBuf, impl Fn(&str) -> PathBuf, [(process::Child, String); 2]) {
        fs::create_dir_all(crate::state()).unwrap();
        let lock = crate::state().join("back-a.lock");
        let clearing = |its: &str| crate::state().join(format!("back-a.lock.{}", its.split(' ').next().unwrap()));
        let others = [(); 2].map(|()| {
            let one = process::Command::new("sleep").arg("60").spawn().unwrap();
            let its = format!("{} {}", one.id(), started(one.id().try_into().unwrap()).unwrap());
            (one, its)
        });
        (lock, clearing, others)
    }

    fn ends(mut one: process::Child) {
        one.kill().unwrap();
        one.wait().unwrap();
    }

    #[test]
    fn only_one_keeps_it() {
        let w = World::new();
        let (lock, clearing, [(one, its), (next, next_ones)]) = kept();
        assert!(take(&lock, &its).unwrap());
        assert!(!keeps(&[]).unwrap());
        assert_eq!(owner(&lock).as_ref(), Some(&its));
        // That one doesn't count any more, but the next one is just taking it away, and has it then.
        assert!(take(&clearing(&its), &next_ones).unwrap());
        let (at, by) = (lock.clone(), next_ones.clone());
        w.meanwhile(move |_| {
            if owner(&at) != Some(by.clone()) {
                fs::remove_file(&at).unwrap();
                assert!(take(&at, &by).unwrap());
            }
        });
        assert!(!keeps(&[&one]).unwrap());
        assert_eq!(owner(&lock), Some(next_ones));
        // Where neither counts, it's this one's, and stays that.
        w.meanwhile(|_| ());
        for _ in 0..2 {
            assert!(keeps(&[&one, &next]).unwrap());
            assert_eq!(owner(&lock), Some(me()));
        }
        ends(one);
        ends(next);
    }

    /// Also while another one is taking it away, or was killed right there.
    #[test]
    fn one_of_a_dead_process_never_counts() {
        let w = World::new();
        let (lock, clearing, [(one, its), (next, next_ones)]) = kept();
        ends(one);
        for by in [next_ones, format!("{} then", gone())] {
            assert!(take(&lock, &its).unwrap());
            assert!(take(&clearing(&its), &by).unwrap());
            let (at, is_done) = (clearing(&its), runs(&by));
            w.meanwhile(move |_| {
                if is_done {
                    let _ = fs::remove_file(&at);
                }
            });
            assert!(keeps(&[]).unwrap(), "{by}");
            fs::remove_file(&lock).unwrap();
            assert!(left().is_empty(), "{by}: {:?}", left());
        }
        ends(next);
    }

    /// As the Claude of before a restart of herdr can be.
    #[test]
    fn one_that_is_just_ending_is_waited_for() {
        let w = World::new();
        let (lock, _, [(one, its), (next, _)]) = kept();
        assert!(take(&lock, &its).unwrap());
        let (mut one, mut moments) = (Some(one), 0);
        w.meanwhile(move |_| {
            moments += 1;
            if moments == 20 {
                one.take().into_iter().for_each(ends);
            }
        });
        assert!(keeps(&[]).unwrap());
        ends(next);
    }

    /// What is done under it breaks off, or the folder can't be written.
    #[test]
    fn it_never_stays_and_says_what_is_wrong() {
        let w = World::new();
        assert!(std::panic::catch_unwind(|| locked("a", || panic!("it breaks off here"))).is_err());
        assert!(left().is_empty());
        fs::remove_dir(crate::state()).unwrap();
        w.write("heel/state", "a file");
        let failed = locked("a", || ()).unwrap_err().to_string();
        assert!(failed.contains("heel/state/a.lock: "), "{failed}");
    }

    /// In the words of the shell, which tell what to do.
    #[test]
    fn one_that_is_held_for_long_is_said() {
        let _w = World::new();
        let lock = locked("a", || locked_within(3, "a", || ()).unwrap()).unwrap().unwrap_err();
        assert_eq!(lock, crate::state().join("a.lock"));
        let failed = is_held(&lock);
        assert!(matches!(failed.why, Why::Held(_)), "{failed:?}");
        assert_eq!(
            failed.to_string(),
            format!("another process has been at this for 10 seconds. If none is: rm {}", lock.display())
        );
    }

    /// Each time it's opened, it counts as another one's.
    #[test]
    fn a_folder_is_only_one_ones_at_a_time() {
        let w = World::new();
        let folder = w.folder().join("a clone");
        assert!(folder_alone(&folder).is_some(), "what isn't there is nobody's");
        fs::create_dir(&folder).unwrap();
        let ours = folder_alone(&folder);
        assert!(ours.is_some() && folder_alone(&folder).is_none() && folder_alone(w.folder()).is_some());
        drop(ours);
        assert!(folder_alone(&folder).is_some());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn a_git_that_goes_on_by_itself_has_the_clone_too() {
        let w = World::new();
        let clone = w.folder().join("clone");
        fs::create_dir_all(clone.join(".git")).unwrap();
        let lock = fs::File::create(clone.join(".git/index.lock")).unwrap();
        assert!(clone_alone(&clone).is_none() && folder_alone(&clone).is_some());
        // Of one that was killed, and from before the clock was set back.
        let now = std::time::SystemTime::now();
        for at in [now - Duration::from_secs(180), now + Duration::from_secs(3600)] {
            lock.set_modified(at).unwrap();
            assert!(clone_alone(&clone).is_some());
        }
        fs::remove_file(clone.join(".git/index.lock")).unwrap();
        let ours = clone_alone(&clone);
        assert!(ours.is_some() && clone_alone(&clone).is_none());
    }

    /// One that doesn't wait. A lock that was left behind doesn't count.
    #[test]
    fn it_can_do_without() {
        let _w = World::new();
        assert_eq!(locked("a", || unless_locked("a", || 1).unwrap()).unwrap(), None);
        assert_eq!(unless_locked("a", || 1).unwrap(), Some(1));
        std::os::unix::fs::symlink(gone(), crate::state().join("a.lock")).unwrap();
        assert_eq!(unless_locked("a", || 1).unwrap(), Some(1));
        assert!(left().is_empty());
    }
}
