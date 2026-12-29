//! The bell that has the pane drawn. What finds something new rings it, and knows nothing of the drawing: ui/live.rs hears it.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

/// The end to write to of a pipe: a byte in it has the pane drawn.
static BELL: AtomicI32 = AtomicI32::new(-1);
static ENDED: AtomicBool = AtomicBool::new(false);

/// From now on it rings in the pipe with that end to write to.
pub fn hang(end: libc::c_int) {
    BELL.store(end, Relaxed);
}

/// Have the pane drawn now, hidden or not. Only what is allowed in a signal handler: atomics and write().
pub fn ring() {
    let bell = BELL.load(Relaxed);
    if bell >= 0 {
        // SAFETY: one byte from a buffer of one. A full pipe refuses it, and rings already.
        unsafe { libc::write(bell, [0u8].as_ptr().cast(), 1) };
    }
}

/// Have the pane end, as with Ctrl-C.
pub fn end() {
    ENDED.store(true, Relaxed);
    ring();
}

pub fn has_ended() -> bool {
    ENDED.load(Relaxed)
}
