//! One at a time, for what several processes change: the same lock as in bin/lock.sh, for the scripts that haven't moved. Each is held
//! to the other here. And when a process started, as its number alone is used again later.

use super::{run, Failed, Result, Why};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, process, thread};

/// Does that while no other process has the lock of that name in state/, or says why it can't be had. The lock names this process,
/// so one left by a process that was killed doesn't count.
#[expect(dead_code, reason = "queue.sh and topic.sh are the ones that need it, once they have moved")]
pub fn locked<T>(name: &str, work: impl FnOnce() -> T) -> std::result::Result<T, String> {
    let _lock = Lock::take(crate::state().join(format!("{name}.lock")))?;
    Ok(work())
}

struct Lock(PathBuf);

impl Lock {
    fn take(lock: PathBuf) -> std::result::Result<Self, String> {
        let failed = |error: io::Error| format!("{}: {error}", lock.display());
        fs::create_dir_all(lock.parent().unwrap_or(&lock)).map_err(failed)?;
        // Without the time, others would take it for one that is gone.
        let began =
            started(process::id()).map_err(|failed| failed.to_string())?.ok_or("nobody can tell when this process started")?;
        let holder = format!("{} {began}", process::id());
        for _ in 0..100 {
            match symlink(&holder, &lock) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => clear_dead(&lock, &holder),
                made => return made.map_err(failed).map(|()| Lock(lock)),
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!("another process has been at this for 10 seconds. If none is: rm {}", lock.display()))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Takes it away if its process is gone. Several can see that. One of them alone does it, with a lock of its own for that, and only
/// if it's still that one's: by now it can be a live one's. It can be killed right there too, so that second lock is cleared in the
/// same way.
fn clear_dead(lock: &Path, holder: &str) {
    let Ok(owner) = fs::read_link(lock) else { return };
    let name = owner.to_string_lossy();
    let (pid, began) = name.split_once(' ').unwrap_or((&name, &name));
    match pid.parse().map(started) {
        Ok(Ok(Some(now))) if now == began => return,
        Ok(Err(_)) => return, // in doubt it runs
        Ok(Ok(_)) | Err(_) => {}
    }
    let mut clearing = lock.as_os_str().to_owned();
    clearing.push(format!(".{pid}"));
    let clearing = PathBuf::from(clearing);
    if symlink(holder, &clearing).is_ok() {
        if fs::read_link(lock).is_ok_and(|now| now == owner) {
            let _ = fs::remove_file(lock);
        }
        let _ = fs::remove_file(clearing);
    } else {
        clear_dead(&clearing, holder);
    }
}

/// When that process started, in the words of `started` in bin/lock.sh. None if there is none, and it fails if that can't be told.
pub fn started(pid: u32) -> Result<Option<String>> {
    if Path::new("/proc/self/stat").exists() {
        let file = format!("/proc/{pid}/stat");
        let stat = match fs::read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(libc::ESRCH) => {
                return Ok(None)
            }
            stat => stat.map_err(|error| Failed::new(file, Why::Broken(error.to_string())))?,
        };
        let stat = String::from_utf8_lossy(&stat).into_owned();
        // Its name comes before, and can have anything in it.
        return Ok(stat.trim_end().rsplit_once(") ").and_then(|(_, rest)| rest.split(' ').nth(19)).map(str::to_owned));
    }
    match run("env", &["TZ=UTC", "LC_ALL=C", "ps", "-o", "lstart=", "-p", &pid.to_string()]) {
        Ok(began) => Ok(Some(began.trim_end().to_owned())),
        Err(Failed { why: Why::Ended(Some(1), _), .. }) => Ok(None),
        Err(failed) => Err(failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// A folder as Heel's own, for one test.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let name = format!("heel-lock-{}-{}", process::id(), COUNT.fetch_add(1, Relaxed));
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(folder.join("state")).unwrap();
            Folder(folder)
        }

        fn lock(&self) -> PathBuf {
            self.0.join("state/count.lock")
        }

        /// A script that has the functions of bin/lock.sh, and that folder in $data.
        fn shell(&self, script: &str) -> Command {
            let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bin/lock.sh");
            let mut bash = Command::new("bash");
            let script = format!("set -euo pipefail; die() {{ echo \"$*\" >&2; exit 1; }}; source \"$0\"; data=$1; {script}");
            bash.args(["-c", &script]).arg(lock).arg(&self.0);
            bash
        }

        fn says(&self, script: &str) -> String {
            let end = self.shell(script).output().unwrap();
            assert!(end.status.success(), "{script}: {}", String::from_utf8_lossy(&end.stderr));
            String::from_utf8(end.stdout).unwrap().trim_end().to_owned()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn both_say_the_same_of_when_a_process_started() {
        let folder = Folder::new();
        for pid in [process::id(), 1] {
            let began = started(pid).unwrap().unwrap();
            assert!(began.len() > 1 && began == folder.says(&format!("started {pid}")), "{pid}: {began}");
        }
        assert_eq!((started(9_999_999), folder.says("started 9999999 || true")), (Ok(None), String::new()));
    }

    #[test]
    fn scripts_and_the_program_wait_for_each_other() {
        let folder = Folder::new();
        let count = folder.0.join("count");
        fs::write(&count, "0").unwrap();
        // Two at once would both read the same number.
        let add = r#"add() { n=$(cat "$data/count"); sleep 0.02; echo $((n + 1)) >"$data/count"; }; for _ in 1 2 3 4; do locked count add; done"#;
        let mut scripts: Vec<_> = (0..3).map(|_| folder.shell(add).spawn().unwrap()).collect();
        thread::scope(|threads| {
            for _ in 0..3 {
                threads.spawn(|| {
                    for _ in 0..4 {
                        let _lock = Lock::take(folder.lock()).unwrap();
                        let n: u32 = fs::read_to_string(&count).unwrap().trim().parse().unwrap();
                        thread::sleep(Duration::from_millis(20));
                        fs::write(&count, (n + 1).to_string()).unwrap();
                    }
                });
            }
        });
        assert!(scripts.iter_mut().all(|script| script.wait().unwrap().success()));
        assert_eq!(fs::read_to_string(&count).unwrap().trim(), "24");
        assert_eq!(fs::read_dir(folder.0.join("state")).unwrap().count(), 0);
    }

    #[test]
    fn one_whose_process_is_gone_doesnt_count_and_any_other_does() {
        let folder = Folder::new();
        let lock = folder.lock();
        let me = format!("{} {}", process::id(), started(process::id()).unwrap().unwrap());
        let gone = [
            format!("{} Thu Jan  1 00:00:00 1970", process::id()),
            "9999999 Mon Jan  1 00:00:00 2024".to_owned(),
            "9999999 ".to_owned(),
            "odd".to_owned(),
        ];
        for owner in &gone {
            symlink(owner, &lock).unwrap();
            // Who was clearing it was killed too.
            let clearing = format!("{}.{}", lock.display(), owner.split(' ').next().unwrap());
            symlink("9999998 Mon Jan  1 00:00:00 2024", clearing).unwrap();
            drop(Lock::take(lock.clone()).unwrap());
            assert_eq!(fs::read_dir(folder.0.join("state")).unwrap().count(), 0, "{owner}");
            symlink(owner, &lock).unwrap();
            assert_eq!(folder.says("locked count echo done"), "done", "{owner}");
        }
        // One that a script left there as it was killed.
        let mut killed = folder.shell("die_there() { kill -9 $(exec sh -c 'echo $PPID'); }; locked count die_there");
        assert!(!killed.stderr(process::Stdio::null()).status().unwrap().success());
        assert!(lock.is_symlink());
        drop(Lock::take(lock.clone()).unwrap());
        // And one that runs, for both.
        let kept = Lock::take(lock.clone()).unwrap();
        clear_dead(&lock, "9999998 x");
        folder.says(r#"holder="1 x"; clear_dead "$data/state/count.lock""#);
        assert_eq!(fs::read_link(&lock).unwrap().to_string_lossy(), me);
        drop(kept);
        assert!(!lock.is_symlink());
    }

    #[test]
    fn a_script_that_cant_tell_when_it_started_says_so() {
        let folder = Folder::new();
        let end = folder.shell("started() { return 1; }; locked count echo done").output().unwrap();
        assert!(!end.status.success() && end.stdout.is_empty());
        assert!(String::from_utf8_lossy(&end.stderr).contains("nobody can tell when"), "{end:?}");
    }

    #[test]
    fn a_folder_that_cant_be_written_is_said_at_once() {
        let folder = Folder::new();
        fs::write(folder.0.join("file"), "").unwrap();
        assert!(Lock::take(folder.0.join("file/state/count.lock")).err().unwrap().contains("file/state"));
    }
}
