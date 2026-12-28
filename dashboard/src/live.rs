//! The loop that keeps a pane drawn, and the terminal it draws in.

use crate::draw::{changes, hit, length, plain, pressed, Line};
use crate::keys::{Keyboard, Press, Then};
use crate::mouse::{Mouse, Target, OFF, ON};
use crate::terminal::{self, Answers, QUIET};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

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

/// Have the pane end, as with Ctrl-C.
pub fn end() {
    ENDED.store(true, Relaxed);
    ring();
}

/// The address that was copied last, and when.
static COPIED: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// How long the pane says so.
const NOTE: Duration = Duration::from_secs(15);

/// Copy an address to the clipboard of whoever clicked, and say so in the pane.
pub fn copied(url: &str) {
    *COPIED.lock().unwrap_or_else(PoisonError::into_inner) = Some((url.to_owned(), Instant::now()));
    ring();
}

/// What says so in that many columns. The address is whole or not there: many terminals, and herdr, open one
/// that they show, and a part of it would be another page.
fn note(url: &str, cols: i64) -> Line {
    let whole = format!("copied: {url}");
    vec![plain(if length(&whole) < cols { whole } else { "copied the address".to_owned() })]
}

/// Has the terminal copy it (OSC 52). herdr passes that on to the computer of the one who clicked.
fn copy(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let bits = (0..3).fold(0, |bits, i| bits << 8 | usize::from(*three.get(i).unwrap_or(&0)));
        for i in 0..4 {
            out.push(if i <= three.len() { DIGITS[bits >> (18 - 6 * i) & 63].into() } else { '=' });
        }
    }
    out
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

/// Gives the screen back as it was.
const LEAVE: [&str; 2] = [QUIET, "\x1b[0m\x1b[?25h\x1b[?1049l"];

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
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGWINCH] {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
        Some(ends[0])
    }
}

/// Wait for the bell, at most that many milliseconds, or -1 for as long as it takes. Whether it rang.
/// What is typed or clicked meanwhile goes to `read`, until the input ends: then it's -1.
fn wait(bell: libc::c_int, input: &mut libc::c_int, most: libc::c_int, mut read: impl FnMut(&[u8])) -> bool {
    let end = Instant::now() + Duration::from_millis(most.max(0) as u64);
    let mut bytes = [0u8; 512];
    loop {
        let left = if most < 0 { -1 } else { end.saturating_duration_since(Instant::now()).as_millis() as libc::c_int };
        // A descriptor of -1 is left out.
        let mut polls = [bell, *input].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: two pollfds, and reads into a buffer of that size. Neither blocks: there's something.
        unsafe {
            if libc::poll(polls.as_mut_ptr(), 2, left) <= 0 {
                return false; // the time is up, or a signal came
            }
            if polls[0].revents != 0 {
                libc::read(bell, bytes.as_mut_ptr().cast(), bytes.len());
                return true;
            }
            match libc::read(*input, bytes.as_mut_ptr().cast(), bytes.len()) {
                0 => *input = -1,
                some if some > 0 => read(&bytes[..some as usize]),
                _ if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
                _ => *input = -1,
            }
        }
    }
}

/// The terminal's input while the pane is drawn. Without this the codes of each click, and what the
/// terminal says of its colors, would be echoed into the pane. Dropped, it's as before.
struct Keys {
    before: libc::termios,
    guard: libc::c_int,
}

impl Keys {
    fn take(guard: libc::c_int) -> Option<Keys> {
        // SAFETY: a termios is plain numbers, and tcgetattr fills the one it's given.
        unsafe {
            let mut before: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut before) != 0 {
                return None; // no terminal, no clicks and no answers
            }
            let mut keys = before;
            keys.c_lflag &= !(libc::ICANON | libc::ECHO); // Ctrl-C still ends it
            keys.c_cc[libc::VMIN] = 1;
            keys.c_cc[libc::VTIME] = 0;
            // Stopped with Ctrl-Z, it would leave the shell with the mouse on.
            keys.c_cc[libc::VSUSP] = libc::_POSIX_VDISABLE;
            #[cfg(target_os = "macos")]
            {
                keys.c_cc[libc::VDSUSP] = libc::_POSIX_VDISABLE;
            }
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &keys);
            Some(Keys { before, guard })
        }
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        // SAFETY: the terminal's own settings from before, and one byte from a buffer of one. What was
        // clicked and not read yet is dropped, or the shell would get it.
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &self.before);
            libc::write(self.guard, [0u8].as_ptr().cast(), 1);
        }
    }
}

/// A process that outlives this one, should it be killed with no chance to clean up: it gives
/// the mouse and the screen back, or each click would type codes into the shell, and the wheel press its
/// arrow keys. Returns the pipe to tell it that all is well, or
/// None without a terminal. It has to be called before there are threads: it would keep the pipes open of
/// a command that one just starts, whose output then never ends.
pub fn guard() -> Option<libc::c_int> {
    let off = [OFF, &LEAVE.concat()].concat();
    // SAFETY: plain system calls on descriptors made right here. The child only makes ones that are
    // allowed after a fork, and never returns.
    unsafe {
        if libc::isatty(libc::STDIN_FILENO) == 0 || libc::isatty(libc::STDOUT_FILENO) == 0 {
            return None;
        }
        let mut ends = [0; 2];
        if libc::pipe(ends.as_mut_ptr()) != 0 {
            return None;
        }
        for end in ends {
            libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        match libc::fork() {
            -1 => {
                libc::close(ends[0]);
                libc::close(ends[1]);
                None
            }
            0 => {
                libc::setsid(); // Ctrl-C and the pane's other signals aren't for it
                libc::close(ends[1]);
                let mut byte = [0u8];
                // Nothing to read, only the end: nobody said that all is well.
                let mut read = -1;
                while read < 0 {
                    read = libc::read(ends[0], byte.as_mut_ptr().cast(), 1);
                }
                if read == 0 {
                    libc::write(libc::STDOUT_FILENO, off.as_ptr().cast(), off.len());
                }
                libc::_exit(0)
            }
            _ => {
                libc::close(ends[0]);
                Some(ends[1])
            }
        }
    }
}

/// Draw frame(cols, rows, beat) until the pane closes or Ctrl-C: once a second, or while it's shown
/// and animated, at each step. While it's hidden nothing moves, and one that `rests` is drawn only
/// when ring() says so. Each change on the screen costs herdr and the terminal more than it costs this.
/// With a guard(), the terminal is asked for its colors, `recolor` is called when they're news, what is typed goes to
/// `press`, and if it `clicks`, what is clicked in it is followed. However it ends, the terminal is given back: if drawing
/// panicked, that's returned.
pub fn live(
    frame: impl Fn(i64, i64, Option<Beat>) -> Vec<Line>,
    animated: impl Fn() -> bool,
    shown: impl Fn() -> bool,
    recolor: impl Fn(),
    press: impl Fn(Press) -> Then,
    (rests, clicks): (bool, bool),
    guard: Option<libc::c_int>,
) -> thread::Result<()> {
    let Some(bell) = listen() else { return Ok(()) };
    let keys = guard.and_then(Keys::take);
    let end =
        catch_unwind(AssertUnwindSafe(|| draw(bell, frame, animated, shown, recolor, press, (rests, clicks, keys.is_some()))));
    write(&[if keys.is_some() { OFF } else { "" }, &LEAVE.concat()].concat());
    drop(keys);
    end
}

fn draw(
    bell: libc::c_int,
    frame: impl Fn(i64, i64, Option<Beat>) -> Vec<Line>,
    animated: impl Fn() -> bool,
    shown: impl Fn() -> bool,
    recolor: impl Fn(),
    press: impl Fn(Press) -> Then,
    (rests, clicks, hears): (bool, bool, bool),
) {
    let (mut mouse, mut keys) = (Mouse::<Target>::default(), Mouse::twice());
    let (mut keyboard, mut answers) = (Keyboard::default(), Answers::default());
    let mut input = if hears { libc::STDIN_FILENO } else { -1 };
    let mut last: Option<((i64, i64), Vec<Line>)> = None;
    let (mut step, mut sent) = (0, None);
    if write(&format!("\x1b[?1049h\x1b[?25l{}", if clicks && hears { ON } else { "" })) {
        while !ENDED.load(Relaxed) {
            if hears && terminal::asked() && !write(&terminal::questions(&mut answers)) {
                break;
            }
            let Some((cols, rows)) = size() else { break };
            let news = COPIED.lock().unwrap_or_else(PoisonError::into_inner).clone().filter(|(_, at)| at.elapsed() < NOTE);
            // herdr ignores a click on an address if the pane changed meanwhile: so it stands still for the note.
            let (animated, shown) = (animated(), shown() && news.is_none());
            let mut lines = frame(cols, rows, animated.then_some(Beat { step, runs: shown }));
            lines.truncate(rows as usize);
            if let Some((url, at)) = news.filter(|_| rows > 0) {
                // On the empty line under the title. The last row is the other free one, but herdr's own words
                // about what is copied can cover that.
                let row = if lines.get(1).is_some_and(Vec::is_empty) { 1 } else { rows as usize - 1 };
                lines.resize(lines.len().max(row + 1), Vec::new());
                lines[row] = note(&url, cols);
                if sent.replace(at) != Some(at) && !write(&copy(&url)) {
                    break;
                }
            }
            let before = last.as_ref().filter(|(size, _)| *size == (cols, rows)).map(|(_, lines)| lines.as_slice());
            if !write(&changes(&lines, before, cols, rows)) {
                break;
            }
            if before.is_none() {
                mouse.forget();
                keys.forget();
            }
            last = Some(((cols, rows), lines));
            let most = match (shown, animated) {
                (true, true) => STEP,
                (false, _) if rests => -1,
                _ => 1000,
            };
            // A click is on what was drawn last, unless the pane has another size by now.
            let read = |bytes: &[u8]| {
                if terminal::hear(&mut answers, bytes) {
                    recolor();
                    ring();
                }
                let there = last.as_ref().filter(|_| size() == Some((cols, rows)));
                let line = |row| there?.1.get(usize::try_from(row).ok()?);
                mouse.read(bytes, |col, row| hit(line(row)?, col).cloned()).into_iter().for_each(Target::go);
                let clicked = keys.read(bytes, |col, row| pressed(line(row)?, col));
                for one in keyboard.read(bytes).into_iter().chain(clicked) {
                    match press(one) {
                        Then::Nothing => {}
                        Then::Draw => ring(),
                        Then::End => end(),
                    }
                }
            };
            if !wait(bell, &mut input, most, read) && most == STEP {
                step += 1;
            }
        }
        // Ended before a slow terminal said it all: the shell would get the rest as typed.
        while input >= 0 && answers.due() {
            wait(bell, &mut input, 50, |bytes| {
                terminal::hear(&mut answers, bytes);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_copied_and_shown_whole_or_not_at_all() {
        assert_eq!(["", "a", "ab", "abc", "a?>~"].map(|text| base64(text.as_bytes())), ["", "YQ==", "YWI=", "YWJj", "YT8+fg=="]);
        assert_eq!(copy("hello"), "\x1b]52;c;aGVsbG8=\x07");
        let url = "https://example.com/pull/42";
        assert_eq!(note(url, 36), vec![plain(format!("copied: {url}"))]);
        assert_eq!(note(url, 35), vec![plain("copied the address")]);
    }
}
