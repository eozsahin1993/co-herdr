//! The terminal that this program was started in, also where it reads and prints elsewhere, as behind a pipe.

use super::Halts;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;

pub struct Terminal(File);

impl Terminal {
    /// None if there is none, as in CI.
    pub fn open() -> Option<Self> {
        #[cfg(test)]
        if let Some(is_there) = crate::world::is_in_terminal() {
            return is_there.then(|| File::open("/dev/null").map(Terminal).ok()).flatten();
        }
        OpenOptions::new().read(true).write(true).open("/dev/tty").map(Terminal).ok()
    }

    pub fn says(&mut self, text: &str) {
        let _ = self.0.write_all(text.as_bytes()).and_then(|()| self.0.flush());
    }

    /// What was typed before the question is no answer to it, as an impatient Enter.
    pub fn forgets(&mut self) {
        // SAFETY: a file that is open.
        unsafe { libc::tcflush(self.0.as_raw_fd(), libc::TCIFLUSH) };
    }

    /// The line that the user types then. None at the end of the input, and once they press Ctrl-C.
    pub fn asks(&mut self, question: &str) -> Option<String> {
        #[cfg(test)]
        if let Some(answer) = crate::world::types(question) {
            return answer;
        }
        self.says(question);
        let (mut line, mut byte) = (vec![], [0]);
        while !Halts::halted() {
            match self.0.read(&mut byte) {
                Ok(0) => return None,
                Ok(_) if byte[0] == b'\n' => return Some(String::from_utf8_lossy(&line).into_owned()),
                Ok(_) => line.push(byte[0]),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        None
    }
}
