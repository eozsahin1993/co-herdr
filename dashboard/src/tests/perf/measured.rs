//! What a run came to, by all that the pane wrote and called, and when.

use crate::limits::Mode;
use std::collections::BTreeMap;

/// All that one run gave.
#[derive(Default)]
pub struct Ran {
    /// What it wrote, and when, in seconds from the start.
    pub writes: Vec<(f64, Vec<u8>)>,
    /// The commands that it called, each with its words.
    pub calls: Vec<(f64, String)>,
    /// How often it asked herdr's socket.
    pub requests: u64,
    /// Without its commands: its seconds, and its memory.
    pub own: Option<(f64, u64)>,
    pub usage: Option<libc::rusage>,
}

/// The numbers of the table, by their names in limits.rs.
pub struct Measured {
    found: BTreeMap<String, u64>,
    /// What came first while nothing should.
    first: Option<String>,
    /// The commands of the biggest round, and all of them, by their kind.
    kinds: [(&'static str, String); 2],
    pub own_time: Option<f64>,
    /// With its commands.
    pub time: f64,
    pub memory: u64,
}

impl Measured {
    pub fn of(&self, key: &str) -> u64 {
        self.found.get(key).copied().unwrap_or(0)
    }

    /// What explains that number, if it's too high.
    pub fn more_on(&self, key: &str) -> String {
        if let ("quiet redraws" | "hidden redraws", Some(first)) = (key, &self.first) {
            return format!(". The first, {first}");
        }
        self.kinds.iter().find(|(name, _)| *name == key).map(|(_, kinds)| format!(": {kinds}")).unwrap_or_default()
    }
}

impl Ran {
    /// Or why it can't be.
    pub fn measured(&self, mode: Mode) -> Result<Measured, String> {
        // Everything written at once is one redraw, however many writes it took.
        let mut redraws: Vec<(f64, Vec<u8>)> = Vec::new();
        let mut last = f64::NEG_INFINITY;
        for (at, some) in &self.writes {
            match redraws.last_mut().filter(|_| at - last <= 0.05) {
                Some((_, all)) => all.extend(some),
                None => redraws.push((*at, some.clone())),
            }
            last = *at;
        }
        let mut found: BTreeMap<String, u64> = BTreeMap::new();
        let mut adds = |name: String, many: u64| *found.entry(name).or_default() += many;
        let mut first = None;
        for (at, some) in &redraws {
            let Some(part) = mode.part(*at) else { continue };
            adds(format!("{part} redraws"), 1);
            adds(format!("{part} bytes"), some.len() as u64);
            if matches!(part, "quiet" | "hidden") && first.is_none() {
                let words: Vec<String> = plain_with(some, " ").split_whitespace().map(str::to_owned).collect();
                first = Some(format!("{at:.0} s in: {}", words.join(" ").chars().take(200).collect::<String>()));
            }
        }
        if !redraws.iter().any(|(at, _)| *at >= mode.changes()) {
            return Err("never showed the change".to_owned());
        }
        // Commands with less than a second between them are one round.
        let mut rounds: Vec<Vec<&(f64, String)>> = Vec::new();
        for call in &self.calls {
            match rounds.last_mut().filter(|round| round.last().is_some_and(|last| call.0 - last.0 <= 1.0)) {
                Some(round) => round.push(call),
                None => rounds.push(vec![call]),
            }
        }
        let later = rounds.iter().filter(|round| round[0].0 >= mode.has_started());
        // The first of those with the most.
        let biggest = later.fold(&[][..], |most, round| if round.len() > most.len() { round } else { most });
        for (name, many) in [
            ("commands", self.calls.len()),
            ("first round", rounds.first().map_or(0, Vec::len)),
            ("round", biggest.len()),
            ("rounds", rounds.len()),
            ("gh", self.calls.iter().filter(|(_, call)| call.starts_with("gh ")).count()),
        ] {
            adds(name.to_owned(), many as u64);
        }
        adds("requests".to_owned(), self.requests);
        let of = |name: &str| found.get(name).copied().unwrap_or(0);
        if mode.moves && of("moving redraws") + of("back redraws") < 100 {
            return Err("never moved, though its animations are on".to_owned());
        }
        let kinds = [("round", kinds(biggest.iter().copied())), ("commands", kinds(self.calls.iter()))];
        let seconds = |time: libc::timeval| time.tv_sec as f64 + time.tv_usec as f64 / 1e6;
        let usage = self.usage.as_ref().ok_or("has no cost")?;
        // macOS says it in bytes.
        let most = usage.ru_maxrss as u64 * if cfg!(target_os = "macos") { 1 } else { 1024 };
        Ok(Measured {
            found,
            first,
            kinds,
            own_time: self.own.map(|(time, _)| time),
            time: seconds(usage.ru_utime) + seconds(usage.ru_stime),
            memory: self.own.map_or(most, |(_, memory)| memory),
        })
    }
}

/// How often which, the most first: a command and its first word, without the folder that git works in.
fn kinds<'a>(calls: impl Iterator<Item = &'a (f64, String)>) -> String {
    let mut all: Vec<(String, usize)> = Vec::new();
    for (_, call) in calls {
        let mut words = call.split_whitespace();
        let mut kind = vec![words.next().unwrap_or_default()];
        while kind.len() < 2 {
            match words.next() {
                Some("-C") => drop(words.next()),
                Some(word) => kind.push(word),
                None => break,
            }
        }
        let kind = kind.join(" ");
        match all.iter_mut().find(|(its, _)| *its == kind) {
            Some((_, many)) => *many += 1,
            None => all.push((kind, 1)),
        }
    }
    all.sort_by_key(|(_, many)| std::cmp::Reverse(*many));
    all.iter().map(|(kind, many)| format!("{many}x {kind}")).collect::<Vec<_>>().join(", ")
}

/// What it says, without the words to the terminal.
pub fn plain(written: &[u8]) -> String {
    plain_with(written, "")
}

/// The same with that in place of each.
fn plain_with(written: &[u8], between: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), written);
    while let Some((one, after)) = rest.split_first() {
        let word = after.strip_prefix(b"[").filter(|_| *one == 0x1b).and_then(|word| {
            let length = word.iter().take_while(|one| matches!(one, b'0'..=b'9' | b';' | b'?')).count();
            word.get(length).is_some_and(u8::is_ascii_alphabetic).then(|| &word[length + 1..])
        });
        match word {
            Some(after) => {
                out.extend(between.bytes());
                rest = after;
            }
            None => {
                out.push(*one);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
