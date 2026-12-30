//! What it asks herdr, and what it tells it.

use super::logic::Move;
use crate::ask::herdr;
use crate::shared::topic::Space;
use serde_json::json;

/// None without its socket, as outside of its panes: only there one can be moved.
pub fn spaces() -> Option<Vec<Space>> {
    herdr::socket()?;
    herdr::spaces().ok()
}

pub fn tell(moves: &Move) {
    let mut params = json!({"workspace_ids": moves.these});
    if let Some(before) = &moves.before {
        params["before_workspace_id"] = json!(before);
    }
    let _ = herdr::ask("workspace.move_block", params);
}
