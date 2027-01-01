//! A command in a process group of its own that ends with this program all the same. In a terminal, Ctrl-C reaches only the group in
//! front, so what would end this program is passed on to the command first.
//!
//! With `Halts`, it doesn't end this program then: that still has to put things in order.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};

const ENDS: [libc::c_int; 4] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];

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

/// Whether there is a `Halts`, and whether a signal came since.
static HOLDS: AtomicBool = AtomicBool::new(false);
static HALTED: AtomicBool = AtomicBool::new(false);

/// That group first, and then this program, as if nobody had heard the signal here.
fn end(group: libc::pid_t, signal: libc::c_int) {
    // SAFETY: a group that was made for the command, and what the signal does anyway.
    unsafe {
        libc::kill(-group, signal);
        if HOLDS.load(SeqCst) {
            HALTED.store(true, SeqCst);
            return;
        }
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// While this is there, what would end this program only ends the command that it waits for, if that is tied to it, and is known here.
/// Whoever has this looks then, and ends by itself.
pub struct Halts(Vec<(libc::c_int, libc::sigaction)>);

impl Halts {
    pub fn new() -> Self {
        extern "C" fn halt(_: libc::c_int) {
            HALTED.store(true, SeqCst);
        }
        HALTED.store(false, SeqCst);
        HOLDS.store(true, SeqCst);
        // No restart: what waits for the user's answer has to end too.
        Halts(if cfg!(test) { vec![] } else { handle(halt, 0) })
    }

    pub fn halted() -> bool {
        HALTED.load(SeqCst)
    }
}

impl Drop for Halts {
    fn drop(&mut self) {
        HOLDS.store(false, SeqCst);
        restore(&self.0);
    }
}

/// From now on those signals go there. What was there before.
fn handle(to: extern "C" fn(libc::c_int), flags: libc::c_int) -> Vec<(libc::c_int, libc::sigaction)> {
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
            now.sa_sigaction = to as libc::sighandler_t;
            now.sa_flags = flags;
            if libc::sigaction(signal, &now, std::ptr::null_mut()) == 0 {
                before.push((signal, was));
            }
        }
    }
    before
}

fn restore(before: &[(libc::c_int, libc::sigaction)]) {
    for (signal, was) in before {
        // SAFETY: as it was before.
        unsafe { libc::sigaction(*signal, was, std::ptr::null_mut()) };
    }
}

/// While this is there, signals are passed on. There can be only one at a time: it's for a script, which does one thing after the other.
pub struct Tied(Vec<(libc::c_int, libc::sigaction)>);

impl Tied {
    /// From before the command starts, so that no signal is lost.
    pub fn new() -> Self {
        Tied(handle(pass_on, libc::SA_RESTART))
    }

    /// The command has started, and its group is that.
    pub fn to(&self, group: libc::pid_t) {
        GROUP.store(group, SeqCst);
        match EARLY.swap(0, SeqCst) {
            // It was to end before this one even started.
            0 if HOLDS.load(SeqCst) && HALTED.load(SeqCst) => end(group, libc::SIGTERM),
            0 => {}
            signal => end(group, signal),
        }
    }
}

impl Drop for Tied {
    fn drop(&mut self) {
        restore(&self.0);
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
