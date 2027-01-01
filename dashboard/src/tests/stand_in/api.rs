//! A stand-in for Claude's API, for from_nothing, which runs the real Claude Code: it answers every message with one text.

use serde_json::{json, Value};
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

/// Until it's stopped. Its port is in that file as soon as it listens.
pub fn serves(port: &str, text: &str) -> io::Result<()> {
    let server = TcpListener::bind(("127.0.0.1", 0))?;
    std::fs::write(port, server.local_addr()?.port().to_string())?;
    thread::scope(|scope| {
        for client in server.incoming().flatten() {
            scope.spawn(move || {
                let _ = talks(&client, text); // a Claude that ends breaks its connections off
            });
        }
    });
    Ok(())
}

/// One request after the other, as long as the connection is there.
fn talks(client: &TcpStream, text: &str) -> io::Result<()> {
    let mut from = BufReader::new(client);
    loop {
        let mut first = String::new();
        if from.read_line(&mut first)? == 0 {
            return Ok(());
        }
        let mut length = 0;
        loop {
            let mut line = String::new();
            if from.read_line(&mut line)? == 0 || line.trim_end().is_empty() {
                break;
            }
            if let Some((_, value)) = line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body)?;
        let mut words = first.split(' ');
        let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        if !matches!(method, "GET" | "POST") {
            // HEAD above all, whose answer has no text: one would be taken for the start of the next answer.
            let mut to = client;
            return to.write_all(b"HTTP/1.1 501 Not Implemented\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        }
        let (status, kind, answer) = answer(method, path, &serde_json::from_slice(&body).unwrap_or(Value::Null), text);
        if kind == EVENTS {
            thread::sleep(Duration::from_secs(2)); // herdr has to see it at work
        }
        let head = format!("HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\r\n", answer.len());
        let mut to = client;
        to.write_all([head, answer].concat().as_bytes())?;
    }
}

const JSON: &str = "application/json";
const EVENTS: &str = "text/event-stream";

/// The status, what kind of text it is, and the text.
fn answer(method: &str, path: &str, asked: &Value, text: &str) -> (&'static str, &'static str, String) {
    if method != "POST" {
        return ("404 Not Found", JSON, "{}".to_owned());
    }
    if !path.starts_with("/v1/messages") || path.contains("count_tokens") {
        return ("200 OK", JSON, json!({"input_tokens": 1}).to_string());
    }
    let mut message = json!({"id": "msg_1", "type": "message", "role": "assistant", "model": asked.get("model").unwrap_or(&json!("x")),
        "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 1, "output_tokens": 1}});
    if asked["stream"] != true {
        message["content"] = json!([{"type": "text", "text": text}]);
        message["stop_reason"] = json!("end_turn");
        return ("200 OK", JSON, message.to_string());
    }
    let events = [
        json!({"type": "message_start", "message": message}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null}, "usage": {"output_tokens": 9}}),
        json!({"type": "message_stop"}),
    ];
    let event = |event: &Value| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap_or_default());
    ("200 OK", EVENTS, events.iter().map(event).collect())
}
