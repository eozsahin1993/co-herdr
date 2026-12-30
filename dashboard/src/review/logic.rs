//! What the words mean, what an answer says, and which review of a branch counts.

use crate::shared::agent::Agent;
use crate::shared::review::{Kind, Review, Verdict};
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    /// Someone reviews that branch, or the one that is checked out here.
    Read(Kind, Option<&'a str>),
    /// It's over, with that verdict or none.
    Done(&'a str, Option<Verdict>),
}

/// None for any other words.
pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    let named = |branch: &&'a str| !branch.is_empty();
    match *words {
        ["done", id, verdict] => {
            let (process, number) = id.split_once('-')?;
            let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
            let verdict = match verdict {
                "ok" => Some(Verdict::Ok),
                "fix" => Some(Verdict::Fix),
                "none" => None,
                _ => return None,
            };
            (is_number(process) && is_number(number)).then_some(Call::Done(id, verdict))
        }
        ["diff"] => Some(Call::Read(Kind::Diff, None)),
        ["diff" | "check", branch] if branch.starts_with('-') => None,
        ["diff", branch] => Some(Call::Read(Kind::Diff, Some(branch).filter(named))),
        ["check", branch] => Some(Call::Read(Kind::Check, Some(branch).filter(named))),
        _ => None,
    }
}

/// How the text begins that its reviewer reads. The hook finds the reviewer by that, as its transcript has it.
pub fn begins(id: &str) -> String {
    format!("Review {id}:")
}

/// The pane of a topic's lead: the agent that kickoff named after the branch, or else one in its worktree.
pub fn lead_pane(agents: &[Agent], branch: &str, tree: Option<&str>) -> Option<String> {
    let name = branch.replace('/', "-");
    let named = agents.iter().find(|agent| agent.name.as_ref() == Some(&name));
    named.or_else(|| agents.iter().find(|agent| Some(agent.cwd.as_str()) == tree))?.pane.clone()
}

/// The worktree in git's list that has that branch checked out.
pub fn worktree_of<'a>(list: &'a str, branch: &str) -> Option<&'a str> {
    let on = format!("branch refs/heads/{branch}");
    list.split("\n\n").find(|one| one.lines().any(|line| line == on))?.lines().next()?.strip_prefix("worktree ")
}

/// The verdict of a message. The last line that begins with "verdict:" decides, whatever markdown or list dash is around it, and
/// anything in it but a plain ok is a fix. An ok also has to be the last line of all, and the only verdict: after another one it may be
/// a quote, so it's asked for again. Lines in a code block, also in one that is only indented, count as quotes. So what a reviewer quotes
/// from the change or the pull request never passes a check.
pub fn verdict(message: &str) -> Option<Verdict> {
    let is_blank = |c: char| c == ' ' || c == '\t';
    let (mut in_code, mut is_last, mut said, mut has_other) = (false, false, None, false);
    for line in message.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line).to_ascii_lowercase();
        let text = line.trim_start_matches(is_blank);
        if text.starts_with("```") || text.starts_with("~~~") {
            (in_code, is_last) = (!in_code, false);
            continue;
        }
        let before = &line[..line.len() - text.len()];
        let is_indented = before.starts_with("    ") || before.find('\t').is_some_and(|spaces| spaces <= 3);
        let plain = line.replace(['*', '_', '`'], "");
        let plain = plain.trim_start_matches(|c| is_blank(c) || c == '#' || c == '-').trim_end_matches(is_blank);
        if (if is_indented { text } else { plain }).is_empty() {
            continue;
        }
        is_last = false;
        let its = plain.strip_prefix("verdict").and_then(|rest| rest.trim_start_matches(is_blank).strip_prefix(':'));
        if let Some(its) = its.filter(|_| !is_indented && !in_code) {
            let is_ok = its.trim_start_matches(is_blank).trim_end_matches(['.', '!']) == "ok";
            (is_last, said) = (true, Some(if is_ok { Verdict::Ok } else { Verdict::Fix }));
            has_other |= !is_ok;
        }
    }
    said.filter(|said| *said == Verdict::Fix || is_last && !has_other)
}

/// Whether that commit is written down as reviewed, in place of the one that is. A review of an older commit can end after that of a
/// newer one: the newer one stays, if it's still on the branch.
pub fn replaces(
    commit: &str,
    has: Option<&str>,
    on_branch: impl Fn(&str) -> bool,
    is_older: impl Fn(&str, &str) -> bool,
) -> bool {
    has.is_none_or(|has| has == commit || !on_branch(has) || !is_older(commit, has) && on_branch(commit))
}

/// What a final check has said of a commit, and since when that counts, in milliseconds since 1970.
#[derive(Debug, PartialEq)]
pub struct Told {
    pub said: Verdict,
    pub since: Option<f64>,
}

impl Told {
    /// Of one that waited for git, a no counts from when it was given, and an ok from when its review began: so it counts over a no only
    /// if that was there before its reviewer looked. None for a review of another kind, or one that has said nothing yet.
    pub fn of(review: &Review) -> Option<Self> {
        let said = review.said.clone().filter(|_| review.kind == Some(Kind::Check))?;
        let since = if said == Verdict::Ok { review.at } else { review.said_at.or(review.at) };
        Some(Told { said, since })
    }

    /// Of one that is given right now, the last answer counts. Only another one can have come meanwhile, as they are kept one by one.
    pub fn given(review: &Review) -> Option<Self> {
        Some(Told { since: review.said_at, ..Told::of(review)? })
    }

    /// What git has of that commit, given the verdict that its marks stand for, and the line about the last one. That can be about
    /// another one, as an older Heel doesn't write it: then nobody knows since when.
    pub fn kept(said: Verdict, commit: &str, last: Option<&str>) -> Self {
        let since = last.and_then(|last| last.strip_prefix(&format!("{commit} {} ", said.word()))?.parse::<f64>().ok());
        Told { said, since: since.filter(|since| since.is_finite()) }
    }

    /// The clock can have been set back since. A time that lies ahead tells nothing then.
    pub fn known_at(self, now: f64) -> Self {
        Told { since: self.since.filter(|since| *since <= now), ..self }
    }

    /// That line.
    pub fn line(&self, commit: &str) -> String {
        let since = self.since.map(|since| since.to_string()).unwrap_or_default();
        format!("{commit} {} {since}", self.said.word())
    }

    /// Whether the other one counts in its place, as it's later. If both are `within` so many milliseconds, or nobody knows which is later,
    /// a no does.
    pub fn is_outdone_by(&self, other: &Told, within: f64) -> bool {
        let when = |told: &Told| {
            let is_no = told.said != Verdict::Ok;
            let unknown = if is_no { f64::INFINITY } else { f64::NEG_INFINITY };
            (told.since.map_or(unknown, |since| (since / within).floor()), is_no)
        };
        when(self) < when(other)
    }
}

/// What Claude Code gives its hook.
pub struct Event<'a>(pub &'a Value);

impl<'a> Event<'a> {
    fn text(&self, name: &str) -> &'a str {
        self.0[name].as_str().unwrap_or_default()
    }

    pub fn name(&self) -> &'a str {
        self.text("hook_event_name")
    }

    /// The last thing that the reviewer has said.
    pub fn verdict(&self) -> Option<Verdict> {
        verdict(self.text("last_assistant_message"))
    }

    /// It was sent back already, and has ended again.
    pub fn is_again(&self) -> bool {
        self.0["stop_hook_active"] == true
    }

    /// The transcript of the session, and of the subagent that has ended.
    pub fn transcript(&self) -> &'a str {
        self.text("transcript_path")
    }

    pub fn subagents_transcript(&self) -> &'a str {
        self.text("agent_transcript_path")
    }

    /// Where that subagent of the session has its own.
    pub fn transcript_of(&self, agent: &str) -> String {
        let main = self.transcript();
        format!("{}/subagents/agent-{agent}.jsonl", main.strip_suffix(".jsonl").unwrap_or(main))
    }

    /// The one that was stopped.
    pub fn stopped(&self) -> &'a str {
        self.0["tool_input"]["task_id"].as_str().unwrap_or_default()
    }

    /// Those that run in the background now. None if it doesn't say so.
    pub fn running(&self) -> Option<Vec<&'a str>> {
        let tasks = self.0.get("background_tasks")?.as_array().into_iter().flatten();
        Some(tasks.filter(|task| task["status"] == "running").filter_map(|task| task["id"].as_str()).collect())
    }
}

/// Claude Code takes only one answer of a hook.
pub fn in_one(answers: Vec<Value>) -> Option<Value> {
    answers.into_iter().reduce(|mut all, answer| {
        for (key, new) in answer.as_object().into_iter().flatten() {
            all[key] = match (all[key].as_str(), new.as_str()) {
                (Some(old), Some(new)) if old != new => json!(format!("{old}\n{new}")),
                _ => new.clone(),
            };
        }
        all
    })
}
