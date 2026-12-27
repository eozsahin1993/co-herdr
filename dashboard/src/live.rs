//! The loop that keeps a pane drawn, and the terminal it draws in.

use crate::draw::{changes, Line};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::thread;

/// The end to write to of a pipe: a byte in it has the pane drawn.
static BELL: AtomicI32 = AtomicI32::new(-1);
static ENDED: AtomicBool = AtomicBool::new(false);

/// How long one step of the animations is, in milliseconds.
const STEP: libc::c_int = 125;

/// Where the animations are. A frame drawn without one stands still.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    /// The steps so far.
    pub step: u64,
    /// Whether they go on: they pause while the pane is hidden.
    pub runs: bool,
}

impl Beat {
    /// The brighter half of each second, for what blinks.
    pub fn bright(self) -> bool {
        self.step % 8 < 4
    }
}

/// Have the pane drawn now, hidden or not.
pub fn ring() {
    let bell = BELL.load(Relaxed);
    if bell >= 0 {
        // SAFETY: one byte from a buffer of one. A full pipe refuses it, and rings already.
        unsafe { libc::write(bell, [0u8].as_ptr().cast(), 1) };
    }
}

/// Only what is allowed in a signal handler: atomics and write().
extern "C" fn on_signal(signal: libc::c_int) {
    // SAFETY: errno belongs to what the signal interrupted, so it's put back as it was.
    unsafe {
        let errno = errno();
        let before = *errno;
        if signal != libc::SIGWINCH {
            ENDED.store(true, Relaxed);
        }
        ring();
        *errno = before;
    }
}

unsafe fn errno() -> *mut libc::c_int {
    #[cfg(target_os = "macos")]
    return libc::__error();
    #[cfg(not(target_os = "macos"))]
    return libc::__errno_location();
}

/// The columns and rows of the terminal on stdout.
pub fn size() -> Option<(i64, i64)> {
    // SAFETY: a winsize is plain numbers, and ioctl fills the one it's given.
    unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        (libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0).then_some((size.ws_col.into(), size.ws_row.into()))
    }
}

/// Write it all, straight to the terminal. False if it can't be, or the pane ends meanwhile.
fn write(text: &str) -> bool {
    let mut rest = text.as_bytes();
    while !rest.is_empty() {
        // SAFETY: the pointer and the length are those of a live slice.
        let done = unsafe { libc::write(libc::STDOUT_FILENO, rest.as_ptr().cast(), rest.len()) };
        if done >= 0 {
            rest = &rest[done as usize..];
        } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted || ENDED.load(Relaxed) {
            return false;
        }
    }
    true
}

/// Set up what ends the waiting: the pipe, and the signals that write to it. Returns the end to read.
fn listen() -> Option<libc::c_int> {
    // SAFETY: plain system calls on descriptors made right here. The handler does only what one may.
    unsafe {
        let mut ends = [0; 2];
        if libc::pipe(ends.as_mut_ptr()) != 0 {
            return None;
        }
        for end in ends {
            libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC); // not for the commands this starts
            libc::fcntl(end, libc::F_SETFL, libc::O_NONBLOCK);
        }
        BELL.store(ends[1], Relaxed);
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::sigemptyset(&mut action.sa_mask);
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGWINCH] {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
        Some(ends[0])
    }
}

/// Wait for the bell, at most that many milliseconds, or -1 for as long as it takes. Whether it rang.
fn wait(bell: libc::c_int, most: libc::c_int) -> bool {
    let mut poll = libc::pollfd { fd: bell, events: libc::POLLIN, revents: 0 };
    let mut bytes = [0u8; 512];
    // SAFETY: one pollfd, and a read into a buffer of that size. The pipe doesn't block.
    unsafe {
        let rang = libc::poll(&mut poll, 1, most) > 0;
        if rang {
            libc::read(bell, bytes.as_mut_ptr().cast(), bytes.len());
        }
        rang
    }
}

/// Draw frame(cols, rows, beat) until the pane closes or Ctrl-C: once a second, or while it's shown
/// and animated, at each step. While it's hidden nothing moves, and one that `rests` is drawn only
/// when ring() says so. Each change on the screen costs herdr and the terminal more than it costs this.
/// However it ends, the terminal is given back: if drawing panicked, that's returned.
pub fn live(
    frame: impl Fn(i64, i64, Option<Beat>) -> Vec<Line>,
    animated: impl Fn() -> bool,
    shown: impl Fn() -> bool,
    rests: bool,
) -> thread::Result<()> {
    let Some(bell) = listen() else { return Ok(()) };
    let end = catch_unwind(AssertUnwindSafe(|| draw(bell, frame, animated, shown, rests)));
    write("\x1b[0m\x1b[?25h\x1b[?1049l");
    end
}

fn draw(
    bell: libc::c_int,
    frame: impl Fn(i64, i64, Option<Beat>) -> Vec<Line>,
    animated: impl Fn() -> bool,
    shown: impl Fn() -> bool,
    rests: bool,
) {
    let mut last: Option<((i64, i64), Vec<Line>)> = None;
    let mut step = 0;
    if write("\x1b[?1049h\x1b[?25l") {
        while !ENDED.load(Relaxed) {
            let Some((cols, rows)) = size() else { break };
            let (animated, shown) = (animated(), shown());
            let mut lines = frame(cols, rows, animated.then_some(Beat { step, runs: shown }));
            lines.truncate(rows as usize);
            let before = last.as_ref().filter(|(size, _)| *size == (cols, rows)).map(|(_, lines)| lines.as_slice());
            if !write(&changes(&lines, before, cols, rows)) {
                break;
            }
            last = Some(((cols, rows), lines));
            let most = match (shown, animated) {
                (true, true) => STEP,
                (false, _) if rests => -1,
                _ => 1000,
            };
            if !wait(bell, most) && most == STEP {
                step += 1;
            }
        }
    }
}
