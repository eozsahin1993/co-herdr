//! What a setting has to know about a kind of agent: whether there is a file for it in agents/, and what that says. Only
//! those files know what is special about an agent, so they are asked, with the bash that they are written for.

use crate::settings::files::{readable, Result};
use crate::settings::lines::{bytes, text};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

/// As in agents/load.sh: what leads and workers run on unless the setting `Agent` says otherwise, and what coordinators do.
pub const DEFAULT: &str = "claude";
pub const COORDINATOR: &str = "claude";

/// What the table offers for one.
#[derive(Clone, Default)]
pub struct Offers {
    pub models: Vec<String>,
    pub efforts: Vec<String>,
}

pub struct Agents {
    /// The folder agents/ of the clone.
    folder: String,
    /// The folder of the settings, as the files there may need it.
    data: String,
    /// For the pane: what is asked goes on when Ctrl-C is pressed there, and prints nothing into it.
    apart: bool,
    offers: Mutex<HashMap<String, Arc<Offers>>>,
}

impl Agents {
    pub fn new(folder: &str, data: &str, apart: bool) -> Self {
        Agents { folder: folder.to_owned(), data: data.to_owned(), apart, offers: Mutex::default() }
    }

    /// The tool's name as the user knows it.
    pub fn tool(kind: &str) -> &str {
        if kind == "claude" {
            "Claude Code"
        } else {
            kind
        }
    }

    /// Whether there is a file for it, as has_agent in agents/load.sh.
    pub fn has(&self, kind: &str) -> bool {
        let named = kind.starts_with(|first: char| first.is_ascii_lowercase())
            && kind.bytes().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-');
        named && kind != "load" && readable(&format!("{}/{kind}.sh", self.folder))
    }

    /// Run that with the agent's functions and variables there, and `args` from $1 on. Gives whether it passed and what it
    /// printed, without line breaks at the end. Fails if there is no file for the agent: load.sh says then which there are.
    fn ask(&self, kind: &str, script: &str, args: &[&str]) -> Result<(bool, String)> {
        let script = format!(
            "set -euo pipefail; data=$1; source \"$2/load.sh\"; use_agent \"$3\" || exit 9; shift 3
            if {{ {script}; }}; then exit 0; else exit 1; fi"
        );
        let word = |word: &str| OsString::from_vec(bytes(word));
        let mut command = Command::new("bash");
        command.arg("-c").arg(script).arg("settings.sh").args([&self.data, &self.folder, kind].map(word));
        command.args(args.iter().map(|arg| word(arg))).stdin(Stdio::null()).stderr(Stdio::inherit());
        if self.apart {
            command.process_group(0).stderr(Stdio::null());
        }
        let done = command.output().map_err(|error| format!("couldn't run bash: {error}"))?;
        if done.status.code() == Some(9) {
            return Err("nothing was set".to_owned());
        }
        Ok((done.status.success(), text(&done.stdout).trim_end_matches('\n').to_owned()))
    }

    /// The models and efforts to choose from. None for a kind that there is no file for.
    pub fn offers(&self, kind: &str) -> Arc<Offers> {
        let mut offers = self.offers.lock().unwrap_or_else(PoisonError::into_inner);
        let ask = || {
            let script = r#"printf '%s\n' "${agent_models:-}" "${agent_efforts:-}""#;
            let told = if self.has(kind) { self.ask(kind, script, &[]) } else { Err(String::new()) };
            let (_, told) = told.unwrap_or_default();
            let (models, efforts) = told.split_once('\n').unwrap_or((&told, ""));
            let [models, efforts] = [models, efforts].map(|line| line.split_whitespace().map(str::to_owned).collect());
            Arc::new(Offers { models, efforts })
        };
        Arc::clone(offers.entry(kind.to_owned()).or_insert_with(ask))
    }

    /// The least that it can compact at, in tokens.
    pub fn least_compact(&self, kind: &str) -> Result<u64> {
        let (_, told) = self.ask(kind, r#"echo "$agent_least_compact""#, &[])?;
        told.parse().map_err(|_| format!("agents/{kind}.sh doesn't say what it can compact at"))
    }

    /// Whether it can run with that model and that effort, each "" for none. What to know about them, and if it can't, why.
    pub fn check(&self, kind: &str, model: &str, effort: &str) -> Result<String> {
        match self.ask(kind, r#"agent_check_model "$@""#, &[model, effort])? {
            (true, note) => Ok(note),
            (false, why) => Err(why),
        }
    }

    /// What it would run as now with that model, or with "" for none: the model and the effort, with a tab between.
    pub fn runs_as(&self, kind: &str, model: &str) -> Result<String> {
        let script = r#"if [[ $(type -t agent_runs_as) == function ]]; then agent_runs_as "$1"; fi"#;
        Ok(self.ask(kind, script, &[model])?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_scripts() {
        let load = include_str!("../../../agents/load.sh");
        for line in [format!("\ndefault_agent={DEFAULT}\n"), format!("\ncoordinator_agent={COORDINATOR}\n")] {
            assert!(load.contains(&line), "{line}");
        }
    }

    #[test]
    fn an_agent_is_one_that_there_is_a_file_for() {
        let agents = Agents::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../agents"), "/nowhere", true);
        assert!(agents.has("claude"));
        for kind in ["", "load", "other", "Claude", "../agents/claude", "claude.sh", "9claude"] {
            assert!(!agents.has(kind), "{kind}");
        }
        assert!(agents.offers("claude").models.contains(&"opus".to_owned()));
        assert!(agents.offers("claude").efforts.contains(&"high".to_owned()));
        assert!(agents.offers("other").models.is_empty());
        assert_eq!(agents.least_compact("claude"), Ok(100_000));
        assert_eq!(agents.check("other", "big", ""), Err("nothing was set".to_owned()));
    }
}
