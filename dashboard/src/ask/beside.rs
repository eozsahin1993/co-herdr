//! Commands that run beside this program, each in a session of its own: one that it looks after, and one that outlives it. And what
//! would end this program, for one that has to put something in order first.

use super::{apart, broken, named, Failed, Result, Why};
use std::fs::{create_dir_all, File};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How long one that was told to end may take for it.
const ENDING: Duration = Duration::from_secs(10);

pub struct Beside(Child);

impl Beside {
    /// What it says goes where that of this program goes. It gets nothing to read, and nobody can be asked for a password.
    pub fn start(command: &str, args: &[&str]) -> Result<Self> {
        starts(Command::new(command).args(args), named(command, args))
    }

    pub fn is_over(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }

    /// Ends it, with all that it has started. What doesn't hear that is killed, so this never takes for ever.
    pub fn stop(&mut self) {
        let until = Instant::now() + ENDING;
        self.tell(libc::SIGTERM);
        while !self.is_over() {
            if Instant::now() > until {
                self.tell(libc::SIGKILL);
                let _ = self.0.wait();
                return;
            }
            super::pause(Duration::from_millis(20));
        }
    }

    fn tell(&mut self, signal: libc::c_int) {
        // Its number is still its own then: it isn't waited for yet.
        if !self.is_over() {
            // SAFETY: a group that was made for it.
            unsafe { libc::kill(-(self.0.id() as libc::pid_t), signal) };
        }
    }

    /// Whether it did what it should. For one that is over.
    pub fn did_well(&mut self) -> bool {
        self.0.wait().is_ok_and(|status: ExitStatus| status.success())
    }
}

/// Starts one that goes on when this program and whoever started that are gone. What it says is added to that file.
pub fn outlives(log: &Path, command: &str, args: &[&str]) -> Result<Beside> {
    outlives_in(None, log, command, args)
}

/// The same in another folder than this one.
pub fn outlives_in(folder: Option<&Path>, log: &Path, command: &str, args: &[&str]) -> Result<Beside> {
    let what = named(command, args);
    let open = || -> io::Result<(File, File)> {
        create_dir_all(log.parent().unwrap_or(log))?;
        let log = File::options().append(true).create(true).open(log)?;
        Ok((log.try_clone()?, log))
    };
    let (out, words) = open().map_err(|error| Failed::new(log.to_string_lossy(), Why::Broken(error.to_string())))?;
    let mut command = Command::new(command);
    command.args(args).stdout(out).stderr(words);
    folder.map(|folder| command.current_dir(folder));
    // As nohup does it: a terminal that is closed ends all in it that hears it.
    let deaf = || {
        if unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) } == libc::SIG_ERR {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    };
    // SAFETY: signal is allowed between fork and exec, and nothing else is done there.
    unsafe { command.pre_exec(deaf) };
    starts(&mut command, what)
}

/// Does that with each of them, all at the same time, and waits until it's done with the last one.
pub fn side_by_side<T: Send>(all: Vec<T>, work: impl Fn(T) + Sync) {
    // The made-up world of a test is that of its own thread, so there it's one after the other.
    if cfg!(test) {
        return all.into_iter().for_each(work);
    }
    std::thread::scope(|scope| {
        for one in all {
            scope.spawn(|| work(one));
        }
    });
}

fn starts(command: &mut Command, what: String) -> Result<Beside> {
    // One of this checkout would go on with the real herdr, also after the test.
    #[cfg(test)]
    crate::world::is_in(&command.get_program().to_string_lossy());
    apart(command.stdin(Stdio::null()));
    command.spawn().map(Beside).map_err(|error| Failed::new(what, broken(&error)))
}

/// Whether this program was told to end.
static ENDS: AtomicBool = AtomicBool::new(false);
/// The end to write to of a pipe: a byte in it ends the waiting.
static BELL: AtomicI32 = AtomicI32::new(-1);

/// Only what is allowed in a signal handler: atomics and write(). Nothing here goes by errno after a wait that it breaks off.
extern "C" fn on_signal(_: libc::c_int) {
    ENDS.store(true, Relaxed);
    // SAFETY: one byte from a buffer of one. A full pipe refuses it, and rings already.
    unsafe { libc::write(BELL.load(Relaxed), [0u8].as_ptr().cast(), 1) };
}

/// From when this is there, what would end this program only ends its waiting.
pub struct Ends(libc::c_int);

impl Ends {
    pub fn listen() -> Result<Self> {
        let mut ends = [0; 2];
        // SAFETY: plain system calls on descriptors made right here. The handler does only what one may.
        unsafe {
            if libc::pipe(ends.as_mut_ptr()) != 0 {
                return Err(Failed::new("pipe", Why::Broken(io::Error::last_os_error().to_string())));
            }
            for end in ends {
                libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC);
                libc::fcntl(end, libc::F_SETFL, libc::O_NONBLOCK);
            }
            BELL.store(ends[1], Relaxed);
            for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
                let mut was: libc::sigaction = std::mem::zeroed();
                let mut now: libc::sigaction = std::mem::zeroed();
                now.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
                now.sa_flags = libc::SA_RESTART;
                // One that is ignored stays so, as under nohup.
                if libc::sigaction(signal, std::ptr::null(), &mut was) == 0 && was.sa_sigaction != libc::SIG_IGN {
                    libc::sigaction(signal, &now, std::ptr::null_mut());
                }
            }
        }
        Ok(Ends(ends[0]))
    }

    /// Waits that long. True, and at once, if this program is to end.
    pub fn within(&self, moment: Duration) -> bool {
        let until = Instant::now() + moment;
        loop {
            let rest = until.saturating_duration_since(Instant::now());
            if ENDS.load(Relaxed) || rest.is_zero() {
                return ENDS.load(Relaxed);
            }
            let mut bell = libc::pollfd { fd: self.0, events: libc::POLLIN, revents: 0 };
            let rest = libc::c_int::try_from(rest.as_millis() + 1).unwrap_or(libc::c_int::MAX);
            // SAFETY: one pollfd, which stays where it is during the call.
            unsafe { libc::poll(&mut bell, 1, rest) };
        }
    }
}
