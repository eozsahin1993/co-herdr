//! Runs one pane in a terminal and keeps what it writes and calls, and when. The pane is only its command: what it's written in makes no
//! difference here.

use crate::herdr::Herdr;
use crate::limits::{Mode, END};
use crate::measured::{plain, Measured, Ran};
use crate::{home, terminal, Done};
use std::ffi::CString;
use std::fs::File;
use std::io::Read as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

/// Room for 20 topics with a line under each.
const SIZE: (u16, u16) = (60, 120);

/// Something that happens once, on the way.
pub type Step<'a> = Box<dyn FnOnce() -> Done<()> + Send + 'a>;

/// `files`: the lists that herdr answers from, and how the names of its own begin. `begun`: when the data was made, which the run counts
/// from. Else a slow start would move the minutes into a quiet part.
pub fn runs(
    mode: Mode,
    mut command: Command,
    (lists, own): (PathBuf, PathBuf),
    begun: Instant,
    steps: Vec<(f64, Step)>,
) -> Done<Measured> {
    let (calls_at, socket) = (own.with_extension("calls"), own.with_extension("sock"));
    let mut calls = pipe(&calls_at)?;
    let herdr = Herdr::listens(&socket, lists)?;
    let (mut window, inside) = terminal::opens(SIZE)?;
    command.envs([("TERM", "xterm-256color"), ("COLORTERM", "truecolor")]);
    command.env("PERF_CALLS", &calls_at).env("HERDR_SOCKET_PATH", &socket);
    let name = format!("heel {}", mode.command());
    let child = terminal::starts(&mut command, inside)?;
    herdr.shell.store(child.id(), Ordering::Relaxed);
    let pid = child.id() as libc::pid_t;

    let mut ran = Ran::default();
    let (mut steps, mut rest, mut has_ended) = (steps.into_iter().peekable(), Vec::new(), false);
    let at = || begun.elapsed().as_secs_f64();
    while at() < END && !has_ended {
        if let Some((_, step)) = steps.next_if(|(when, _)| at() >= *when) {
            step()?;
        }
        // For a moment, and then a look at the calls too, which wait in their pipe meanwhile with the time that they are read at.
        if terminal::has_more(&window, Duration::from_millis(20)) {
            match terminal::reads(&mut window) {
                Some(some) => ran.writes.push((at(), some)),
                None => has_ended = true,
            }
        }
        let mut some = [0; 65_536];
        if let Ok(many) = calls.read(&mut some) {
            rest.extend_from_slice(&some[..many]);
            while let Some(end) = rest.iter().position(|one| *one == 0) {
                let call: Vec<u8> = rest.drain(..=end).collect();
                ran.calls.push((at(), String::from_utf8_lossy(&call[..end]).into_owned()));
            }
        }
    }
    ran.own = own_cost(pid);
    let (usage, is_stuck) = ends(pid, &mut window, !has_ended)?;
    let text = plain(&ran.writes.iter().flat_map(|(_, some)| some.clone()).collect::<Vec<_>>());
    if has_ended {
        let last: Vec<char> = text.chars().rev().take(500).collect();
        return Err(format!("{name} ended by itself: {}", last.iter().rev().collect::<String>()).into());
    }
    if is_stuck {
        return Err(format!("{name} did not end within 5 s of SIGTERM").into());
    }
    // A pane that shows nothing costs nothing.
    let missing: Vec<String> = home::topics().filter(|topic| !text.contains(topic)).collect();
    if !missing.is_empty() {
        return Err(format!("{name} never showed {}", missing.join(", ")).into());
    }
    if !herdr.unknown().is_empty() {
        return Err(format!("the made-up herdr's socket got a request that it doesn't know: {}", herdr.unknown()).into());
    }
    ran.requests = herdr.asked.load(Ordering::Relaxed);
    ran.usage = Some(usage);
    ran.measured(mode).map_err(|why| format!("{name} {why}").into())
}

/// A pipe with a name. It's open both ways, so it never ends, and reading it never waits.
fn pipe(file: &Path) -> Done<File> {
    let name = CString::new(file.as_os_str().as_bytes())?;
    // SAFETY: a name that ends as C has it.
    if unsafe { libc::mkfifo(name.as_ptr(), 0o600) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(File::options().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(file)?)
}

/// What it cost in all, with its commands, and whether it had to be killed.
fn ends(pid: libc::pid_t, window: &mut File, is_told: bool) -> Done<(libc::rusage, bool)> {
    if is_told {
        // SAFETY: it's ours, and nobody has waited for it yet.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    let (give_up, mut is_stuck) = (Instant::now() + Duration::from_secs(5), false);
    loop {
        // What it still writes is read, or it could wait for room forever.
        if terminal::has_more(window, Duration::from_millis(100)) && terminal::reads(window).is_none() {
            thread::sleep(Duration::from_millis(100));
        }
        let mut status = 0;
        // SAFETY: plain numbers, for which zeros are fine, and both are there as long as it runs.
        let (gone, usage) = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            (libc::wait4(pid, &mut status, libc::WNOHANG, &mut usage), usage)
        };
        match gone {
            0 => {}
            -1 => return Err(std::io::Error::last_os_error().into()),
            _ => return Ok((usage, is_stuck)),
        }
        if !is_stuck && Instant::now() > give_up {
            // SAFETY: as above.
            unsafe { libc::kill(pid, libc::SIGKILL) };
            is_stuck = true;
        }
    }
}

/// The seconds of the pane without its commands, and the most memory that it had, in bytes. Only Linux says them.
fn own_cost(pid: libc::pid_t) -> Option<(f64, u64)> {
    let of = |name: &str| std::fs::read_to_string(format!("/proc/{pid}/{name}")).ok();
    let stat = of("stat")?;
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ticks = fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
    let status = of("status")?;
    let most = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    let most: u64 = most.split_whitespace().next()?.parse().ok()?;
    // SAFETY: it only asks for a number.
    Some((ticks / unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64, most * 1024))
}
