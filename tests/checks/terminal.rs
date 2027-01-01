//! The made-up terminal that the checks type in, and Claude's API for `tools/run.sh from-nothing`. Both are in
//! dashboard/src/tests/stand_in/.

use crate::check::{until, Check};
use std::io::{Read as _, Write as _};
use std::net::TcpStream;

/// That script in a terminal, with these texts and keys.
fn typed(c: &Check, steps: &[&str], script: &str) -> i32 {
    let words = [&[c.stand_in(), "terminal"], steps, &["--", "bash", "-c", script]].concat();
    c.run(&words[..])
}

#[test]
fn it_types_once_the_text_is_there_and_says_how_it_ended() {
    let c = Check::new();
    let status = typed(
        &c,
        &["Name?", r"me\r"],
        "[[ -t 0 && -t 1 && -t 2 ]]; echo $?; read -rp 'Name? ' name; echo \"hello $name\"; exit 7",
    );
    assert_eq!(status, 7, "{}", c.out());
    assert_eq!(c.out(), "0\nName? me\nhello me");
    // Each text after the last one, though it was there before. A command in place of a text is waited for.
    let script = "echo again; read -r one; touch here; echo again; read -r two; echo \"$one $two\"";
    assert_eq!(typed(&c, &["again", r"a\r", "$ [ -e here ]", "", "again", r"\x62\r"], script), 0, "{}", c.out());
    c.has("a b");
    assert_eq!(typed(&c, &["?", r"\x03"], "echo '?'; sleep 30"), 130, "{}", c.out());
}

#[test]
fn what_never_comes_is_said() {
    let c = Check::new();
    assert_eq!(typed(&c, &["nowhere", "x"], "echo here"), 125);
    c.has("never saw \"nowhere\"");
    c.set("TERMINAL_SECONDS", "1");
    assert_eq!(typed(&c, &["nowhere", "x"], "echo here; sleep 30"), 124);
    c.has("here\n");
    c.has("gave up, waiting for \"nowhere\"");
    assert_eq!(typed(&c, &["--none"], "sleep 30"), 124);
}

#[test]
fn a_window_can_be_closed_and_there_can_be_none() {
    let c = Check::new();
    assert_eq!(typed(&c, &["here", "close"], "trap 'echo >closed; exit 3' HUP; echo here; while :; do sleep 0.1; done"), 3);
    assert!(c.has_file("code/app/closed"));
    assert_eq!(typed(&c, &["--none"], "[[ ! -t 0 ]] && ! (: </dev/tty) 2>/dev/null && ! read -r some"), 0, "{}", c.out());
}

#[test]
fn claudes_api_says_one_text_to_each_message() {
    let c = Check::new();
    let port = c.at("port");
    let _api = c.starts([c.stand_in(), "api", &port, "Hello you"]);
    until("the port", || !c.text("port").is_empty());
    let mut api = TcpStream::connect(format!("127.0.0.1:{}", c.text("port"))).expect("it listens");
    // One after the other on the same connection, as Claude Code does it.
    let mut asks = |first: &str, body: &str, end: &str| {
        write!(api, "{first} HTTP/1.1\r\nHost: here\r\nContent-Length: {}\r\n\r\n{body}", body.len()).expect("it reads");
        let (mut said, mut some) = (Vec::new(), [0; 4096]);
        while !String::from_utf8_lossy(&said).ends_with(end) {
            let many = api.read(&mut some).expect("it answers");
            assert!(many > 0, "it hung up: {}", String::from_utf8_lossy(&said));
            said.extend(&some[..many]);
        }
        String::from_utf8_lossy(&said).into_owned()
    };
    assert!(asks("GET /v1/models", "", "{}").starts_with("HTTP/1.1 404 "));
    assert!(asks("POST /v1/messages/count_tokens", "{}", "}").ends_with("{\"input_tokens\":1}"));
    let whole = asks("POST /v1/messages", r#"{"model": "m"}"#, "}}");
    assert!(whole.contains(r#""text":"Hello you""#) && whole.contains(r#""model":"m""#), "{whole}");
    let events = asks("POST /v1/messages?beta=true", r#"{"stream": true}"#, "\"message_stop\"}\n\n");
    assert!(events.contains("text/event-stream") && events.contains(r#""text_delta","text":"Hello you""#), "{events}");
    // An answer to HEAD has no text, which would be taken for the start of the next answer.
    write!(api, "HEAD / HTTP/1.1\r\nHost: here\r\n\r\n").expect("it reads");
    let mut last = String::new();
    api.read_to_string(&mut last).expect("it answers and hangs up");
    assert!(last.starts_with("HTTP/1.1 501 ") && last.ends_with("\r\n\r\n"), "{last}");
}
