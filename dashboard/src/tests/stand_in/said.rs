//! What a made-up command says, and how it ends.

use serde_json::Value;

pub struct Said {
    pub out: String,
    /// What it says on the side, where errors go.
    pub words: String,
    pub status: i32,
}

impl Said {
    pub fn nothing() -> Self {
        Said { out: String::new(), words: String::new(), status: 0 }
    }

    pub fn text(out: &str) -> Self {
        Said { out: out.to_owned(), ..Said::nothing() }
    }

    pub fn json(out: &Value) -> Self {
        Said::text(&format!("{out}\n"))
    }

    pub fn fails(status: i32, words: &str) -> Self {
        Said { words: if words.is_empty() { String::new() } else { format!("{words}\n") }, status, ..Said::nothing() }
    }
}
