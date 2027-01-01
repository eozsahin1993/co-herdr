//! Runs a command as if someone typed it in a terminal of its own, and prints what it shows.
//!
//!     terminal [<text> <keys>]... -- <command>...    once the text is there, type the keys
//!     terminal --none -- <command>...                without any terminal, as in CI
//!
//! A text that starts with "$ " is a command instead: the keys are typed once it succeeds. They come a moment after the text, as what
//! asks may still be setting the terminal up, and then they would be lost: 0.2 seconds, or $TERMINAL_PAUSE. Keys can have \r, \x03 and
//! the like. "close" in their place closes the window. Texts are waited for in order, each after the last one. It ends with the
//! command's exit status, or 124 after 60 seconds ($TERMINAL_SECONDS).

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SIZE: (u16, u16) = (40, 160);

pub fn run(words: &[&str]) -> i32 {
    let Some(cut) = words.iter().position(|word| *word == "--").filter(|cut| cut + 1 < words.len()) else {
        eprintln!("terminal: say what to run, after --");
        return 2;
    };
    let (steps, command) = (&words[..cut], &words[cut + 1..]);
    let limit = Instant::now() + seconds("TERMINAL_SECONDS", 60.0);
    if steps == ["--none"] {
        return without_one(command, limit);
    }
    in_one(steps, command, limit)
}

fn seconds(name: &str, usual: f64) -> Duration {
    Duration::from_secs_f64(std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(usual))
}

fn status_of(ended: ExitStatus) -> i32 {
    ended.code().unwrap_or_else(|| 128 + ended.signal().unwrap_or(0))
}

/// Once it's over. None if that takes until then: it's ended now.
fn ends(child: &mut Child, limit: Instant) -> Option<i32> {
    loop {
        if let Some(ended) = child.try_wait().expect("it's ours") {
            return Some(status_of(ended));
        }
        if Instant::now() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn without_one(command: &[&str], limit: Instant) -> i32 {
    let mut runs = Command::new(command[0]);
    runs.args(&command[1..]).stdin(Stdio::null());
    // SAFETY: setsid is one of the few that may be called between fork and exec.
    unsafe {
        runs.pre_exec(|| if libc::setsid() < 0 { Err(io::Error::last_os_error()) } else { Ok(()) });
    }
    let mut child = match runs.spawn() {
        Ok(child) => child,
        Err(error) => return cant_run(command, &error),
    };
    ends(&mut child, limit).unwrap_or_else(|| {
        println!("\nterminal: gave up");
        124
    })
}

fn cant_run(command: &[&str], error: &io::Error) -> i32 {
    eprintln!("terminal: {} can't be run: {error}", command[0]);
    127
}

/// Both ends of a new terminal: the window's and the one for what runs in it.
pub fn opens((rows, columns): (u16, u16)) -> io::Result<(File, OwnedFd)> {
    let (mut window, mut inside) = (-1, -1);
    let mut size = libc::winsize { ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: both numbers and the size are there as long as it runs, and the rest may be null.
    let opened = unsafe {
        libc::openpty(&mut window, &mut inside, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::addr_of_mut!(size).cast())
    };
    if opened != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both are open now, and nobody else's. What is run there must not get the window's end.
    unsafe {
        libc::fcntl(window, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(inside, libc::F_SETFD, libc::FD_CLOEXEC);
        Ok((File::from_raw_fd(window), OwnedFd::from_raw_fd(inside)))
    }
}

/// Starts it in there, as the one that its keys and its end go to.
pub fn starts(command: &mut Command, inside: OwnedFd) -> io::Result<Child> {
    command.stdin(inside.try_clone()?).stdout(inside.try_clone()?).stderr(inside);
    // SAFETY: all of these may be called between fork and exec.
    unsafe {
        command.pre_exec(|| {
            for one in [libc::SIGINT, libc::SIGQUIT, libc::SIGHUP] {
                libc::signal(one, libc::SIG_DFL); // a test in the background has them ignored
            }
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn();
    // The command holds its streams until it's gone, and then nobody would hear that all in there has ended.
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    child
}

/// Whether there is something to read within that time, or the end of it.
pub fn has_more(window: &File, within: Duration) -> bool {
    let mut one = libc::pollfd { fd: window.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: it's one, and there as long as this runs.
    unsafe { libc::poll(&mut one, 1, within.as_millis() as i32) > 0 }
}

/// What is there to read. None once nothing runs in there any more, which Linux says by an error.
pub fn reads(window: &mut File) -> Option<Vec<u8>> {
    let mut some = vec![0; 65536];
    let many = window.read(&mut some).unwrap_or(0);
    some.truncate(many);
    (many > 0).then_some(some)
}

fn in_one(steps: &[&str], command: &[&str], limit: Instant) -> i32 {
    let (mut window, inside) = opens(SIZE).expect("can't open a terminal");
    let mut runs = Command::new(command[0]);
    runs.args(&command[1..]).env("TERM", "xterm-256color"); // there is none in CI
    let mut child = match starts(&mut runs, inside) {
        Ok(child) => child,
        Err(error) => return cant_run(command, &error),
    };
    let mut waits: VecDeque<(&str, Vec<u8>)> = steps.chunks(2).map(|step| (step[0], keys(step.get(1).unwrap_or(&"")))).collect();
    let (mut out, mut seen) = (Vec::new(), 0);
    loop {
        if has_more(&window, Duration::from_millis(50)) {
            let Some(some) = reads(&mut window) else { break };
            out.extend(some);
        }
        let is_there = waits.front().and_then(|(text, _)| match text.strip_prefix("$ ") {
            Some(command) => succeeds(command).then_some(out.len()),
            None => find(&out[seen..], text.as_bytes()).map(|at| seen + at + text.len()),
        });
        if let Some(at) = is_there {
            seen = at;
            let (_, keys) = waits.pop_front().expect("it's the one that was there");
            thread::sleep(seconds("TERMINAL_PAUSE", 0.2));
            if keys == b"close" {
                drop(window);
                shows(&out);
                return ends(&mut child, limit).unwrap_or(124);
            }
            let _ = window.write_all(&keys); // it may have ended meanwhile, which the next look says
        }
        if Instant::now() > limit {
            let _ = child.kill();
            let _ = child.wait();
            shows(&out);
            println!(
                "\nterminal: gave up{}",
                waits.front().map(|(text, _)| format!(", waiting for {text:?}")).unwrap_or_default()
            );
            return 124;
        }
    }
    shows(&out);
    let status = ends(&mut child, limit);
    if let Some((text, _)) = waits.front() {
        println!("\nterminal: never saw {text:?}");
        return 125;
    }
    status.unwrap_or(124)
}

/// With the ends of its lines as in a file.
fn shows(out: &[u8]) {
    let mut plain = Vec::with_capacity(out.len());
    for (at, one) in out.iter().enumerate() {
        if *one != b'\r' || out.get(at + 1) != Some(&b'\n') {
            plain.push(*one);
        }
    }
    let mut to = io::stdout();
    let _ = to.write_all(&plain).and_then(|()| to.flush()); // whoever reads it may have gone
}

fn succeeds(command: &str) -> bool {
    thread::sleep(Duration::from_millis(200));
    let mut runs = Command::new("bash");
    runs.args(["-c", command]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    runs.status().is_ok_and(|status| status.success())
}

pub fn find(text: &[u8], part: &[u8]) -> Option<usize> {
    if part.is_empty() {
        return Some(0);
    }
    text.windows(part.len()).position(|some| some == part)
}

fn keys(written: &str) -> Vec<u8> {
    let (mut keys, mut rest) = (Vec::new(), written);
    while let Some((before, after)) = rest.split_once('\\') {
        keys.extend(before.bytes());
        let hex = after.strip_prefix('x').and_then(|hex| hex.get(..2)).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        let (key, length) = match (after.bytes().next(), hex) {
            (_, Some(key)) => (key, 3),
            (Some(b'r'), _) => (b'\r', 1),
            (Some(b'n'), _) => (b'\n', 1),
            (Some(b't'), _) => (b'\t', 1),
            (Some(b'\\'), _) => (b'\\', 1),
            _ => panic!("terminal: there is no such key: \\{after}"),
        };
        keys.push(key);
        rest = &after[length..];
    }
    keys.extend(rest.bytes());
    keys
}
