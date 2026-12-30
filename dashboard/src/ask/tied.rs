//! A command in a process group of its own that ends with this program all the same. In a terminal, Ctrl-C reaches only the group in
//! front, so what would end this program is passed on to the command first.

use std::sync::atomic::{AtomicI32, Ordering::SeqCst};

const ENDS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

/// The group of the command, and 0 while there is none.
static GROUP: AtomicI32 = AtomicI32::new(0);
/// A signal that came before the group was known.
static EARLY: AtomicI32 = AtomicI32::new(0);

/// Only what is allowed in a signal handler: atomics, kill(), signal() and raise().
extern "C" fn pass_on(signal: libc::c_int) {
    match GROUP.load(SeqCst) {
        0 => EARLY.store(signal, SeqCst),
        group => end(group, signal),
    }
}

/// That group first, and then this program, as if nobody had heard the signal here.
fn end(group: libc::pid_t, signal: libc::c_int) {
    // SAFETY: a group that was made for the command, and what the signal does anyway.
    unsafe {
        libc::kill(-group, signal);
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// While this is there, signals are passed on. There can be only one at a time: it's for a script, which does one thing after the other.
pub struct Tied(Vec<(libc::c_int, libc::sigaction)>);

impl Tied {
    /// From before the command starts, so that no signal is lost.
    pub fn new() -> Self {
        let mut before = Vec::new();
        for signal in ENDS {
            // SAFETY: plain data, for which zeros are fine, and which stays where it is during the calls.
            unsafe {
                let mut was: libc::sigaction = std::mem::zeroed();
                let mut now: libc::sigaction = std::mem::zeroed();
                // One that is ignored stays so, for the command too, as under nohup.
                if libc::sigaction(signal, std::ptr::null(), &mut was) != 0 || was.sa_sigaction == libc::SIG_IGN {
                    continue;
                }
                now.sa_sigaction = pass_on as extern "C" fn(libc::c_int) as libc::sighandler_t;
                now.sa_flags = libc::SA_RESTART;
                if libc::sigaction(signal, &now, std::ptr::null_mut()) == 0 {
                    before.push((signal, was));
                }
            }
        }
        Tied(before)
    }

    /// The command has started, and its group is that.
    pub fn to(&self, group: libc::pid_t) {
        GROUP.store(group, SeqCst);
        match EARLY.swap(0, SeqCst) {
            0 => {}
            signal => end(group, signal),
        }
    }
}

impl Drop for Tied {
    fn drop(&mut self) {
        for (signal, was) in &self.0 {
            // SAFETY: as it was before.
            unsafe { libc::sigaction(*signal, was, std::ptr::null_mut()) };
        }
        GROUP.store(0, SeqCst);
        match EARLY.swap(0, SeqCst) {
            0 => {}
            // SAFETY: the command never started, so this program is all that is to end.
            signal => unsafe {
                libc::raise(signal);
            },
        }
    }
}
