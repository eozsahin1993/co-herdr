//! The made-up herdr, gh and claude as commands, for the tests that run commands: tests/stand-in.sh builds this, and tests/fakes/ calls it. It's only for the
//! tests, and never a part of the program.
//!
//!     stand-in herdr|gh|claude <words>...   what that command does. It goes by the files in $FAKE
//!     stand-in socket <path>         herdr's socket there, until it's stopped. With `socket-says`, that's its answer to everything
//!     stand-in terminal …            runs a command in a terminal of its own, see terminal.rs
//!     stand-in api <file> <text>     Claude's API, see api.rs, until it's stopped. Its port is in that file

mod api;
mod claude;
mod files;
mod github;
mod herdr;
mod said;
mod terminal;

use files::Files;
use serde_json::{json, Value};
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::ExitCode;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // These two go by no files.
    match args[..] {
        ["terminal", ref words @ ..] => return ExitCode::from(terminal::run(words) as u8),
        ["api", port, text] => {
            return match api::serves(port, text) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("stand-in api: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {}
    }
    let Some(folder) = std::env::var_os("FAKE") else {
        eprintln!("the stand-ins only run inside the tests");
        return ExitCode::FAILURE;
    };
    let mut files = Files::of(folder);
    let said = match args[..] {
        ["herdr", ref words @ ..] => herdr::run(&mut files, words),
        ["gh", ref words @ ..] => github::run(&mut files, words),
        ["claude", ref words @ ..] => claude::run(&mut files, words),
        ["socket", path] => {
            serve(path, files);
            return ExitCode::SUCCESS;
        }
        _ => None,
    };
    let Some(said) = said else {
        files.add_line("unknown", &args.join(" "));
        return ExitCode::from(64);
    };
    // Whoever reads it may have gone, as `grep -q` does once it has found something.
    let _ = std::io::stdout().write_all(said.out.as_bytes());
    let _ = std::io::stderr().write_all(said.words.as_bytes());
    ExitCode::from(said.status as u8)
}

fn serve(path: &str, files: Files) {
    let server = UnixListener::bind(path).expect("can't make the socket");
    let files = Mutex::new(files);
    thread::scope(|scope| {
        for client in server.incoming().flatten() {
            let files = &files;
            scope.spawn(move || {
                let _ = talk(&client, files); // it may have gone
            });
        }
    });
}

fn talk(mut client: &UnixStream, files: &Mutex<Files>) -> std::io::Result<()> {
    let files = || files.lock().unwrap_or_else(PoisonError::into_inner);
    let mut line = String::new();
    if BufReader::new(client).read_line(&mut line)? == 0 {
        return Ok(());
    }
    let request: Value = serde_json::from_str(&line)?;
    let answer = herdr::answer(&mut files(), &request);
    if answer.is_none() {
        files().add_line("unknown", &format!("herdr's socket: {}", line.trim_end()));
    }
    let says = files().text("socket-says");
    let answer = says.clone().unwrap_or_else(|| answer.unwrap_or(json!({"error": {"code": "invalid_request"}})).to_string());
    client.write_all(format!("{}\n", answer.trim_end()).as_bytes())?;
    let mut hidden = files().has("hidden");
    while request["method"] == "events.subscribe" && says.is_none() {
        thread::sleep(Duration::from_millis(50));
        if files().has("hidden") != hidden {
            hidden = !hidden;
            client.write_all(b"{\"event\": \"tab_focused\"}\n")?;
        }
    }
    Ok(())
}
