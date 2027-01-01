//! herdr's socket. It answers from the lists of the made-up herdr, in the shapes of herdr 0.9.5, counts what it is asked, and says so when
//! another workspace is in front. Not the one of stand_in/: what that says can be asked of it at any time, and this one has to be quick.

use crate::Done;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

pub struct Herdr {
    lists: PathBuf,
    pub asked: AtomicU64,
    /// What it was asked and doesn't know.
    unknown: Mutex<BTreeSet<String>>,
    /// The shell of every pane: a process that is there as long as this runs.
    pub shell: AtomicU32,
}

impl Herdr {
    /// It answers until the end of the whole program.
    pub fn listens(socket: &Path, lists: PathBuf) -> Done<Arc<Self>> {
        let herdr = Arc::new(Herdr { lists, asked: 0.into(), unknown: Mutex::default(), shell: 0.into() });
        let (server, answers) = (UnixListener::bind(socket)?, herdr.clone());
        thread::spawn(move || {
            for client in server.incoming().flatten() {
                let answers = answers.clone();
                thread::spawn(move || answers.serves(&client)); // that ends with an error once it hung up
            }
        });
        Ok(herdr)
    }

    pub fn unknown(&self) -> String {
        let all = self.unknown.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().cloned().collect::<Vec<_>>().join(", ")
    }

    fn rows(&self, kind: &str) -> io::Result<Vec<Value>> {
        let text = fs::read_to_string(self.lists.join(format!("{kind}s")))?;
        Ok(text.lines().map(serde_json::from_str).collect::<Result<_, _>>()?)
    }

    fn in_front(&self) -> io::Result<Value> {
        let front = self.rows("workspace")?.into_iter().find(|one| one["focused"] == true);
        Ok(front.map(|one| one["workspace_id"].clone()).unwrap_or_default())
    }

    fn answer(&self, method: &str, params: &Value) -> io::Result<Option<Value>> {
        let (kind, what) = method.split_once('.').unwrap_or((method, ""));
        Ok(Some(match (kind, what) {
            (_, "report_metadata") | ("agent", "view.set") => json!({}),
            ("events", "subscribe") => json!({"type": "subscription_started"}),
            ("pane", "process_info") => {
                let info = json!({"pane_id": params["pane_id"], "shell_pid": self.shell.load(Ordering::Relaxed)});
                json!({"type": "pane_process_info", "process_info": info})
            }
            // Only the panes that run here ask.
            ("pane", "get" | "current") => {
                json!({"pane": {"pane_id": params["pane_id"], "workspace_id": "wMain", "tab_id": "wMain:t1"}})
            }
            ("workspace" | "tab" | "agent", "list") => json!({format!("{kind}s"): self.rows(kind)?}),
            ("workspace" | "tab", "get") => {
                let id = format!("{kind}_id");
                let one = self.rows(kind)?.into_iter().find(|one| one[&id] == params[&id]);
                json!({kind: one})
            }
            _ => {
                self.unknown.lock().unwrap_or_else(PoisonError::into_inner).insert(method.to_owned());
                return Ok(None);
            }
        }))
    }

    fn serves(&self, mut client: &UnixStream) -> io::Result<()> {
        for line in BufReader::new(client).lines() {
            self.asked.fetch_add(1, Ordering::Relaxed);
            let ask: Value = serde_json::from_str(&line?)?;
            let method = ask["method"].as_str().unwrap_or_default();
            let mut front = self.in_front()?;
            let says = match self.answer(method, &ask["params"])? {
                Some(result) => json!({"id": ask["id"], "result": result}),
                None => json!({"id": ask["id"], "error": {"code": "invalid_request"}}),
            };
            client.write_all(format!("{says}\n").as_bytes())?;
            if method != "events.subscribe" {
                continue;
            }
            loop {
                thread::sleep(Duration::from_millis(100));
                let now = self.in_front()?;
                if now != front {
                    let data = json!({"type": "workspace_focused", "workspace_id": now});
                    client.write_all(format!("{}\n", json!({"event": "workspace_focused", "data": data})).as_bytes())?;
                    front = now;
                }
            }
        }
        Ok(())
    }
}
