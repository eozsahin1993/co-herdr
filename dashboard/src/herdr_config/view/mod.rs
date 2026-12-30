//! What it says.

pub mod key;
pub mod sidebar;

use super::logic::Cant;

const RELOAD: &str = "herdr server reload-config";

pub fn cant(path: &str, cant: Cant) -> String {
    match cant {
        Cant::Read => format!("can't read {path}"),
        Cant::Write => format!("{path} is read-only"),
        Cant::WriteFolder => format!("the folder of {path} is read-only"),
    }
}
