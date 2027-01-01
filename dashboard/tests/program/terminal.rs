//! A terminal with the program in it, what is on its screen, and what a person does there. Nothing waits for a fixed time, but for
//! what has to come: a busy computer takes longer.

use crate::home::{runs, soon_or, Home};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, mem, ptr, thread};

/// How a frame begins and ends.
const FRAME: &str = "\x1b[?2026h";
const DRAWN: &str = "\x1b[?2026l";
/// What takes the clicks back, and then what gives the screen back.
pub const NO_CLICKS: &str = "\x1b[?1006l\x1b[?1000l";
pub const BACK: &str = "\x1b[?2031l\x1b[0m\x1b[?25h\x1b[?1049l";

/// A shell has it, which runs the program and then says how that ended, as the one of a person does.
pub struct Terminal {
    ours: File,
    shell: Child,
    /// The file with the program's process id.
    process: PathBuf,
    /// All that it got so far.
    got: Vec<u8>,
    /// How much of that is in `rows`.
    read: usize,
    rows: BTreeMap<usize, String>,
    /// The settings of its input before the program began.
    before: libc::termios,
}

/// What the program left behind.
pub struct Left {
    /// The program's own exit status, as the shell says it: 128 and the signal's number if one ended it.
    pub status: i32,
    /// What the terminal got from when it was to end.
    pub out: String,
    /// Whether its input is as it was before.
    pub input: bool,
}

impl Terminal {
    /// The program with those words, in one of 113 columns and 22 rows.
    pub fn open(home: &Home, words: &[&str]) -> Self {
        Self::then(home, words, "")
    }

    /// The same, and then the shell goes on with that.
    pub fn then(home: &Home, words: &[&str], then: &str) -> Self {
        Self::runs(home, &home.heel(words), then)
    }

    /// The same with any command of that home.
    pub fn runs(home: &Home, command: &Command, then: &str) -> Self {
        let process = home.path("tmp/program");
        // Of one before.
        drop(fs::remove_file(&process));

        // The shell itself goes on after Ctrl-C. With jobs, as a person's: else nothing could be stopped with Ctrl-Z. And it stays until this
        // one is dropped: a Mac takes the terminal away with its shell, and what gives the screen back after a kill may come later.
        let script = r#"set -m; trap : INT
            sh -c 'echo $$ >"$0"; exec "$@"' "$0" "$@"
            echo "ended $?."
            "#;
        let mut shell = home.command("bash");
        shell
            .args(["-c", &format!("{script}{then}\nwhile :; do read -r; done")])
            .arg(&process)
            .arg(command.get_program())
            .args(command.get_args());
        Self::of(shell, process)
    }

    /// Only a shell, as in a pane where nothing runs.
    pub fn shell(home: &Home) -> Self {
        let mut shell = home.command("bash");
        shell.args(["--norc", "--noprofile", "-i"]);
        let mut terminal = Self::of(shell, home.path("tmp/none"));
        terminal.draws("$ ");
        terminal
    }

    fn of(mut shell: Command, process: PathBuf) -> Self {
        let (ours, its) = pair();
        let before = input(&ours);
        if !shell.get_envs().any(|(name, _)| name == "TERM") {
            shell.env("TERM", "xterm-256color"); // as each terminal says what it is
        }
        shell.stdin(Stdio::from(its.try_clone().unwrap())).stdout(Stdio::from(its.try_clone().unwrap())).stderr(Stdio::from(its));
        // SAFETY: only what is allowed between fork and exec. Whoever runs the tests may have these ignored, as in the background, and a shell
        // can't change that for what it runs.
        unsafe {
            shell.pre_exec(|| {
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                libc::signal(libc::SIGHUP, libc::SIG_DFL);
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Terminal { ours, shell: shell.spawn().unwrap(), process, got: vec![], read: 0, rows: BTreeMap::new(), before }
    }

    /// Takes what there is, and waits a moment for it.
    fn hear(&mut self) {
        let mut poll = libc::pollfd { fd: self.ours.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd.
        if unsafe { libc::poll(&mut poll, 1, 20) } <= 0 {
            return;
        }
        let mut bytes = [0; 65536];
        match self.ours.read(&mut bytes) {
            Ok(some) if some > 0 => self.got.extend(&bytes[..some]),
            _ => thread::sleep(Duration::from_millis(20)), // the other side is gone
        }
        // A frame can come in two parts.
        while let Some(end) = find(&self.got[self.read..], DRAWN) {
            let frame = String::from_utf8_lossy(&self.got[self.read..self.read + end]).into_owned();
            self.read += end + DRAWN.len();
            self.rows.extend(rows(&frame));
        }
    }

    /// Waits until that gives something.
    #[track_caller]
    pub fn until<T>(&mut self, what: &str, mut look: impl FnMut(&mut Self) -> Option<T>) -> T {
        let found = soon_or(|| {
            self.hear();
            look(self)
        });
        found.unwrap_or_else(|| panic!("never {what}. On the screen:\n{}\nIt got: {:?}", self.screen(), self.all()))
    }

    /// All that it got so far.
    pub fn all(&self) -> String {
        String::from_utf8_lossy(&self.got).into_owned()
    }

    pub fn screen(&self) -> String {
        self.rows.values().map(String::as_str).collect::<Vec<_>>().join("\n")
    }

    /// How many frames it got.
    pub fn frames(&self) -> usize {
        self.all().matches(FRAME).count()
    }

    /// Waits until that is on the screen. Its row, from 1, and that row's text.
    #[track_caller]
    pub fn shows(&mut self, text: &str) -> (usize, String) {
        let row = |it: &mut Self| it.rows.iter().find(|(_, line)| line.contains(text)).map(|(&row, line)| (row, line.clone()));
        self.until(&format!("shown: {text}"), row)
    }

    /// Waits until that was there, also if it was for a moment only.
    #[track_caller]
    pub fn draws(&mut self, text: &str) {
        self.until(&format!("drawn: {text}"), |it| it.all().contains(text).then_some(()));
    }

    /// Waits until it hasn't drawn for a second.
    #[track_caller]
    pub fn stands_still(&mut self) {
        let (mut frames, mut since) = (self.frames(), Instant::now());
        self.until("still", |it| {
            if it.frames() != frames {
                (frames, since) = (it.frames(), Instant::now());
            }
            (since.elapsed() > Duration::from_secs(1)).then_some(())
        });
    }

    pub fn types(&mut self, keys: &str) {
        self.ours.write_all(keys.as_bytes()).unwrap();
    }

    /// The left button goes down at that column and row, and up again that many columns further on.
    fn presses(&mut self, col: usize, row: usize, further: usize) {
        self.types(&format!("\x1b[<0;{col};{row}M\x1b[<0;{};{row}m", col + further));
    }

    /// A click near the begin of the row with that text. A second one at once would be a double click, so what comes of this one has to be
    /// waited for.
    #[track_caller]
    pub fn clicks_row(&mut self, text: &str) {
        let (row, _) = self.shows(text);
        self.presses(3, row, 0);
    }

    /// A click on that text itself, on its second character.
    #[track_caller]
    pub fn clicks(&mut self, text: &str) {
        self.clicks_in(text, text);
    }

    /// The same in the row with that other text, as it can be in several.
    #[track_caller]
    pub fn clicks_in(&mut self, row: &str, text: &str) {
        let (row, line) = self.shows(row);
        let before = line.split_once(text).unwrap().0.chars().count();
        self.presses(before + 2, row, 0);
    }

    #[track_caller]
    pub fn drags(&mut self, text: &str) {
        let (row, _) = self.shows(text);
        self.presses(3, row, 20);
    }

    #[track_caller]
    pub fn turns_the_wheel(&mut self, text: &str) {
        let (row, _) = self.shows(text);
        self.types(&format!("\x1b[<64;3;{row}M"));
    }

    /// It's that large from now on.
    pub fn resizes(&mut self, cols: u16, rows: u16) {
        self.rows.clear();
        let size = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
        // SAFETY: ioctl only reads the size.
        assert_eq!(unsafe { libc::ioctl(self.ours.as_raw_fd(), libc::TIOCSWINSZ, &size) }, 0);
    }

    /// What it was told to copy, one after the other.
    pub fn copied(&self) -> Vec<String> {
        let all = self.all();
        all.split("\x1b]52;c;").skip(1).filter_map(|rest| Some(decoded(rest.split_once('\x07')?.0))).collect()
    }

    /// The shell's process, and not the one of what it runs.
    pub fn shells(&self) -> u32 {
        self.shell.id()
    }

    /// The process, or the first of several, that gets what is typed.
    pub fn in_front(&self) -> u32 {
        // SAFETY: it only asks.
        unsafe { libc::tcgetpgrp(self.ours.as_raw_fd()) }.try_into().expect("nothing is in front")
    }

    /// The program's process.
    #[track_caller]
    pub fn process(&mut self) -> i32 {
        let file = self.process.clone();
        self.until("started", |_| fs::read_to_string(&file).ok()?.strip_suffix('\n')?.parse().ok())
    }

    /// The program's exit status, once its shell has said it.
    pub fn status(&self) -> Option<i32> {
        self.all().rsplit_once("ended ")?.1.split_once('.')?.0.parse().ok()
    }

    /// Ends it with that signal.
    #[track_caller]
    pub fn ends_by(self, signal: libc::c_int) -> Left {
        self.ends(|it| {
            let process = it.process();
            assert_eq!(it.status(), None, "it has ended by itself:\n{}", it.all());
            // SAFETY: this test started it, and it runs until its shell has waited for it.
            unsafe { libc::kill(process, signal) };
        })
    }

    /// Waits until it has ended by itself. Its status, and all that the terminal got.
    #[track_caller]
    pub fn ends_by_itself(mut self) -> (i32, String) {
        let status = self.until("ended", |it| it.status());
        (status, self.all())
    }

    /// Waits until it has ended, after that was done.
    #[track_caller]
    pub fn ends(mut self, last: impl FnOnce(&mut Self)) -> Left {
        let since = self.got.len();
        last(&mut self);
        // Killed, it's another process that gives the screen back, perhaps after the shell goes on.
        let ended = |it: &mut Self| {
            let all = it.all();
            let back = !all.contains("\x1b[?1049h") || all.contains("\x1b[?1049l");
            it.status().filter(|_| back)
        };
        let status = self.until("ended", ended);
        let now = input(&self.ours);
        let same = |of: fn(&libc::termios) -> libc::tcflag_t| of(&now) == of(&self.before);
        Left {
            status,
            out: String::from_utf8_lossy(&self.got[since..]).into_owned(),
            input: same(|its| its.c_iflag) && same(|its| its.c_oflag) && same(|its| its.c_cflag) && same(|its| its.c_lflag),
        }
    }
}

impl Drop for Terminal {
    /// Its window is closed, and without a terminal the program ends too, as do the jobs of a shell. All is read until then: on a Mac a
    /// shell isn't gone before. And as long as it runs, the program may write in the test's folder.
    fn drop(&mut self) {
        // SAFETY: this test started it, and nobody has waited for it yet.
        unsafe { libc::kill(self.shell.id() as i32, libc::SIGHUP) };
        let process = fs::read_to_string(&self.process).ok().and_then(|text| text.trim_end().parse().ok());
        let end = Instant::now() + Duration::from_secs(20);
        let mut is_there = true;
        while is_there && Instant::now() < end {
            self.hear();
            is_there = matches!(self.shell.try_wait(), Ok(None)) || process.is_some_and(runs);
        }
        drop(self.shell.kill());
        assert!(!is_there || thread::panicking(), "it goes on without its terminal");
    }
}

/// The two ends of a new terminal: ours, and the one of what runs in it.
fn pair() -> (File, OwnedFd) {
    let (mut ours, mut its) = (0, 0);
    let mut size = libc::winsize { ws_row: 22, ws_col: 113, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: it fills the two numbers, which are open files then, and nobody else's.
    unsafe {
        assert_eq!(libc::openpty(&mut ours, &mut its, ptr::null_mut(), ptr::null_mut(), &raw mut size), 0, "no terminal");
        for end in [ours, its] {
            libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC); // not for what other tests start
        }
        (File::from_raw_fd(ours), OwnedFd::from_raw_fd(its))
    }
}

fn input(terminal: &File) -> libc::termios {
    // SAFETY: a termios is plain numbers, and tcgetattr fills the one it's given.
    unsafe {
        let mut input: libc::termios = mem::zeroed();
        assert_eq!(libc::tcgetattr(terminal.as_raw_fd(), &mut input), 0);
        input
    }
}

/// What base64 stands for.
fn decoded(text: &str) -> String {
    const DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digits: Vec<usize> = text.trim_end_matches('=').chars().map(|digit| DIGITS.find(digit).unwrap()).collect();
    let bytes = digits.chunks(4).flat_map(|four| {
        let bits = (0..4).fold(0, |bits, at| bits << 6 | four.get(at).unwrap_or(&0));
        [bits >> 16, bits >> 8, bits].map(|bits| bits as u8).into_iter().take(four.len() - 1)
    });
    String::from_utf8(bytes.collect()).unwrap()
}

fn find(bytes: &[u8], text: &str) -> Option<usize> {
    bytes.windows(text.len()).position(|part| part == text.as_bytes())
}

/// The rows that a frame draws, each after "\x1b[<row>;1H", without their colors and links.
fn rows(frame: &str) -> Vec<(usize, String)> {
    let (mut rows, mut rest): (Vec<(usize, String)>, _) = (vec![], frame);
    while let Some(first) = rest.chars().next() {
        if let Some(code) = rest.strip_prefix("\x1b[") {
            let end = code.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(code.len() - 1);
            if let Some(row) = code[..end].strip_suffix(";1").filter(|_| code[end..].starts_with('H')) {
                rows.push((row.parse().unwrap(), String::new()));
            }
            rest = &code[end + 1..];
        } else if let Some(code) = rest.strip_prefix("\x1b]") {
            let ends = [("\x07", 1), ("\x1b\\", 2)].map(|(end, long)| code.find(end).map(|at| at + long));
            rest = &code[ends.into_iter().flatten().min().unwrap_or(code.len())..];
        } else {
            if let Some((_, row)) = rows.last_mut() {
                row.push(first);
            }
            rest = &rest[first.len_utf8()..];
        }
    }
    rows
}
