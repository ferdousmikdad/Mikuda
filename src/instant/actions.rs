//! Things done to files directly, with no model and no clicking.
//!
//! The rules live here: nothing is ever overwritten, deleting only means the
//! Recycle Bin, and a risky plan says so, so that it waits for a real click.
//! A model cannot invent one: only a plan kept here, under a secret number,
//! can run, and only once.

use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use image::{DynamicImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};

use crate::{risk, system::Files};

const UNDO_FOR: Duration = Duration::from_secs(600);
const UNDO_AT_MOST: usize = 20;
const MAX_SIDE: u32 = 2560;
/// How much of a file is copied between two looks at whether to stop.
const PIECE: usize = 1 << 20;

/// Files that start a program, a script or an installer when opened.
const RUNS: &[&str] = &[
    "appinstaller",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bat",
    "cmd",
    "com",
    "cpl",
    "diagcab",
    "exe",
    "gadget",
    "hta",
    "inf",
    "jar",
    "js",
    "jse",
    "library-ms",
    "lnk",
    "msc",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "pif",
    "ps1",
    "psm1",
    "py",
    "pyw",
    "reg",
    "scr",
    "settingcontent-ms",
    "url",
    "vbe",
    "vbs",
    "website",
    "ws",
    "wsf",
    "wsh",
    "xbap",
    "xll",
];

#[derive(Debug, PartialEq)]
pub enum Op {
    Zip {
        files: Vec<PathBuf>,
        to: PathBuf,
    },
    Unzip {
        file: PathBuf,
        to: PathBuf,
    },
    /// Rename or move, as (from, to).
    Move(Vec<(PathBuf, PathBuf)>),
    Copy(Vec<(PathBuf, PathBuf)>),
    Trash(Vec<PathBuf>),
    /// Take these back out of the Recycle Bin.
    Restore(Vec<PathBuf>),
    Open(Vec<PathBuf>),
    Reveal(PathBuf),
    Compress(Vec<(PathBuf, PathBuf)>),
    Convert(Vec<(PathBuf, PathBuf)>),
    Pdf {
        images: Vec<PathBuf>,
        to: PathBuf,
    },
    /// Recycle these folders, outer ones first in the list, each only if it
    /// is empty by then.
    TrashEmpty(Vec<PathBuf>),
    /// Put changed files back as they were, from (the file, its old copy):
    /// the file goes to the Recycle Bin and the old copy is copied back.
    PutBack(Vec<(PathBuf, PathBuf)>),
    /// Several, one after the other. What is not there any more is skipped:
    /// an earlier step may have taken care of it.
    Steps(Vec<Op>),
}

#[derive(Debug)]
pub struct Plan {
    pub op: Op,
    /// Said when it has worked.
    pub done: String,
    /// The number of what it undoes.
    pub undoes: Option<u64>,
}

fn runs_something(file: &Path) -> bool {
    file.is_file()
        && file.extension().is_some_and(|ending| {
            let ending = ending.to_string_lossy().to_lowercase();
            RUNS.contains(&ending.as_str())
        })
}

impl Plan {
    pub fn new(op: Op, done: String) -> Self {
        Self {
            op,
            done,
            undoes: None,
        }
    }

    /// Whether this needs a real click on Confirm first.
    pub fn asks(&self) -> bool {
        asks(&self.op)
    }

    /// What the Confirm question says. Exactly this is what runs.
    pub fn question(&self) -> String {
        match &self.op {
            Op::Trash(files) => format!(
                "Move {} to the Recycle Bin: {}",
                count(files.len()),
                names(files.iter())
            ),
            Op::Move(pairs) => format!(
                "Move or rename {}: {}",
                count(pairs.len()),
                names(pairs.iter().map(|(from, _)| from))
            ),
            Op::Open(files) => format!("Open {}. It can start a program.", names(files.iter())),
            Op::PutBack(pairs) => format!(
                "Put back how {} was before. What is there now goes to the Recycle Bin",
                names(pairs.iter().map(|(file, _)| file))
            ),
            Op::Steps(_) => {
                let mut tally = Tally::default();
                tally.add(&self.op);
                let mut parts = Vec::new();
                if tally.moved > 0 {
                    parts.push(format!("put back {}", count(tally.moved)));
                }
                if tally.recycled > 0 {
                    parts.push(format!(
                        "move {} it made or changed to the Recycle Bin",
                        count(tally.recycled)
                    ));
                }
                if tally.restored > 0 {
                    parts.push(format!("bring back {}", count(tally.restored)));
                }
                format!("Undo the job: {}", parts.join(", "))
            }
            _ => self.done.clone(),
        }
    }

    /// Every file it reads or changes, to see that none changed meanwhile.
    pub fn touches(&self) -> Vec<PathBuf> {
        let mut all = Vec::new();
        touches(&self.op, &mut all);
        all
    }
}

fn asks(op: &Op) -> bool {
    match op {
        Op::Trash(files) => risk::risky_files(true, files.len()),
        Op::Move(pairs) => risk::risky_files(false, pairs.len()),
        Op::Open(files) => files.iter().any(|file| runs_something(file)),
        Op::PutBack(_) => true,
        Op::Steps(steps) => {
            let mut tally = Tally::default();
            tally.add(op);
            steps.iter().any(asks) || risk::risky_files(tally.recycled > 0, tally.moved)
        }
        _ => false,
    }
}

fn touches(op: &Op, all: &mut Vec<PathBuf>) {
    match op {
        Op::Zip { files, .. }
        | Op::Trash(files)
        | Op::Restore(files)
        | Op::Open(files)
        | Op::TrashEmpty(files) => all.extend(files.iter().cloned()),
        Op::Pdf { images, .. } => all.extend(images.iter().cloned()),
        Op::Unzip { file, .. } | Op::Reveal(file) => all.push(file.clone()),
        Op::Move(pairs) | Op::Copy(pairs) | Op::Compress(pairs) | Op::Convert(pairs) => {
            all.extend(pairs.iter().map(|(from, _)| from.clone()));
        }
        Op::PutBack(pairs) => {
            for (file, before) in pairs {
                all.push(file.clone());
                all.push(before.clone());
            }
        }
        Op::Steps(steps) => {
            for step in steps {
                touches(step, all);
            }
        }
    }
}

/// How many things a plan moves, recycles and brings back.
#[derive(Default)]
struct Tally {
    moved: usize,
    recycled: usize,
    restored: usize,
}

impl Tally {
    fn add(&mut self, op: &Op) {
        match op {
            Op::Move(pairs) => self.moved += pairs.len(),
            Op::Trash(files) => self.recycled += files.len(),
            Op::PutBack(pairs) => self.recycled += pairs.len(),
            Op::Restore(files) => self.restored += files.len(),
            Op::Steps(steps) => {
                for step in steps {
                    self.add(step);
                }
            }
            _ => {}
        }
    }
}

/// How a file looks from outside: whether it is there, its size and its time.
pub type Look = Vec<Option<(bool, u64, Option<std::time::SystemTime>)>>;

pub fn look(files: &[PathBuf]) -> Look {
    files
        .iter()
        .map(|file| {
            let meta = fs::symlink_metadata(file).ok()?;
            Some((meta.is_dir(), meta.len(), meta.modified().ok()))
        })
        .collect()
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 thing".into()
    } else {
        format!("{n} things")
    }
}

/// A name as it may be shown: no hidden marks that turn text around, and not
/// too long, keeping its ending.
fn shown(file: &Path) -> String {
    let name: String = file
        .file_name()
        .unwrap_or(file.as_os_str())
        .to_string_lossy()
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}')
                && !('\u{202a}'..='\u{202e}').contains(c)
                && !('\u{2066}'..='\u{2069}').contains(c)
        })
        .collect();
    let letters: Vec<char> = name.chars().collect();
    let name = if letters.len() > 40 {
        let start: String = letters[..26].iter().collect();
        let end: String = letters[letters.len() - 12..].iter().collect();
        format!("{start}...{end}")
    } else {
        name
    };
    if file.is_dir() {
        format!("{name} (folder)")
    } else {
        name
    }
}

/// A few file names, for reading.
pub fn names<'a>(files: impl Iterator<Item = &'a PathBuf>) -> String {
    let all: Vec<String> = files.map(|file| shown(file)).collect();
    match all.len() {
        0..=3 => all.join(", "),
        more => format!("{} and {} more", all[..3].join(", "), more - 3),
    }
}

/// `wanted`, or "name 2.ext" and so on if something is there or about to be.
pub fn free(wanted: PathBuf, taken: &[PathBuf]) -> PathBuf {
    let used = |path: &PathBuf| fs::symlink_metadata(path).is_ok() || taken.contains(path);
    if !used(&wanted) {
        return wanted;
    }
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let ending = wanted
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    (2..)
        .map(|n| wanted.with_file_name(format!("{stem} {n}{ending}")))
        .find(|path| !used(path))
        .unwrap_or_else(|| wanted.clone())
}

fn failed(what: &str, file: &Path, error: impl std::fmt::Display) -> String {
    format!("Could not {what} {} ({error}).", shown(file))
}

/// What one file looked like, as kept in the history: whether it is a
/// folder, its size, and its time in nanoseconds since 1970.
pub type Stamp = Option<(bool, u64, Option<u64>)>;

fn stamps(files: &[PathBuf]) -> Vec<Stamp> {
    look(files)
        .into_iter()
        .map(|one| {
            one.map(|(folder, size, time)| {
                let nanos = time
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|since| u64::try_from(since.as_nanos()).unwrap_or(u64::MAX));
                (folder, size, nanos)
            })
        })
        .collect()
}

/// Something done, kept in the history so that it can be undone from there,
/// even after Mikuda restarts.
#[derive(Clone, Debug, PartialEq)]
pub struct Undone {
    pub undo: Undo,
    /// How each made or changed file looked just after, in the order
    /// `made_of` gives. One changed since is left alone.
    made: Vec<Stamp>,
}

fn paths(value: &Value) -> Option<Vec<PathBuf>> {
    value
        .as_array()?
        .iter()
        .map(|one| one.as_str().map(PathBuf::from))
        .collect()
}

fn pairs(value: &Value) -> Option<Vec<(PathBuf, PathBuf)>> {
    value
        .as_array()?
        .iter()
        .map(|pair| {
            let both = paths(pair)?;
            match both.as_slice() {
                [one, two] => Some((one.clone(), two.clone())),
                _ => None,
            }
        })
        .collect()
}

fn path_text(path: &Path) -> Value {
    Value::from(path.to_string_lossy().into_owned())
}

fn pairs_text(pairs: &[(PathBuf, PathBuf)]) -> Vec<Value> {
    pairs
        .iter()
        .map(|(one, two)| json!([path_text(one), path_text(two)]))
        .collect()
}

/// The steps one after the other, with none inside another.
fn leaves<'a>(undo: &'a Undo, out: &mut Vec<&'a Undo>) {
    match undo {
        Undo::Steps(steps) => {
            for step in steps {
                leaves(step, out);
            }
        }
        one => out.push(one),
    }
}

/// Where a file is after these later steps, which may have moved it, or a
/// folder it is in.
fn moved_on(file: &Path, later: &[&Undo]) -> PathBuf {
    let mut at = file.to_path_buf();
    for step in later {
        let Undo::Back(pairs) = step else { continue };
        if let Some(there) = pairs.iter().find_map(|(now, was)| {
            let rest = at.strip_prefix(was).ok()?;
            Some(if rest.as_os_str().is_empty() {
                now.clone()
            } else {
                now.join(rest)
            })
        }) {
            at = there;
        }
    }
    at
}

/// The files whose look is kept, what was made and what was changed, each
/// where it was when everything was done.
fn made_of(undo: &Undo, out: &mut Vec<PathBuf>) {
    let mut all = Vec::new();
    leaves(undo, &mut all);
    for (at, step) in all.iter().enumerate() {
        let later = &all[at + 1..];
        match step {
            Undo::Made(files) => out.extend(files.iter().map(|file| moved_on(file, later))),
            Undo::Changed(pairs) => {
                out.extend(pairs.iter().map(|(file, _)| moved_on(file, later)));
            }
            _ => {}
        }
    }
}

fn undo_json(undo: &Undo) -> Value {
    let list = |files: &[PathBuf]| files.iter().map(|f| path_text(f)).collect::<Vec<_>>();
    match undo {
        Undo::Back(pairs) => json!({"kind": "back", "pairs": pairs_text(pairs)}),
        Undo::Made(files) => json!({"kind": "made", "files": list(files)}),
        Undo::Trashed(files) => json!({"kind": "trashed", "files": list(files)}),
        Undo::Folders(files) => json!({"kind": "folders", "files": list(files)}),
        Undo::Changed(pairs) => json!({"kind": "changed", "pairs": pairs_text(pairs)}),
        Undo::Steps(steps) => {
            json!({"kind": "steps", "steps": steps.iter().map(undo_json).collect::<Vec<_>>()})
        }
    }
}

/// Steps inside steps are not needed, so a deep one is refused.
fn undo_from(value: &Value, deep: u8) -> Option<Undo> {
    Some(match value.get("kind")?.as_str()? {
        "back" => Undo::Back(pairs(value.get("pairs")?)?),
        "made" => Undo::Made(paths(value.get("files")?)?),
        "trashed" => Undo::Trashed(paths(value.get("files")?)?),
        "folders" => Undo::Folders(paths(value.get("files")?)?),
        "changed" => Undo::Changed(pairs(value.get("pairs")?)?),
        "steps" if deep < 2 => Undo::Steps(
            value
                .get("steps")?
                .as_array()?
                .iter()
                .map(|step| undo_from(step, deep + 1))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    })
}

/// Only what still looks as it did just after: the rest is left alone and
/// counted. `was` and `now` follow the order `made_of` gives.
fn keep_same(
    undo: &Undo,
    was: &[Stamp],
    now: &[Stamp],
    at: &mut usize,
    changed: &mut usize,
) -> Undo {
    // True if it looks the same, None if it is gone.
    let mut same = || {
        let (was, now) = (was.get(*at), now.get(*at).copied().flatten());
        *at += 1;
        now.map(|now| was == Some(&Some(now)))
    };
    match undo {
        Undo::Made(files) => {
            let mut left = files.clone();
            left.retain(|_| {
                let same = same();
                *changed += usize::from(same == Some(false));
                same == Some(true)
            });
            Undo::Made(left)
        }
        Undo::Changed(pairs) => {
            let mut left = pairs.clone();
            left.retain(|(file, _)| {
                // Gone since: the old one simply comes back, but never in
                // the place of something new.
                let keep = same().unwrap_or_else(|| fs::symlink_metadata(file).is_err());
                *changed += usize::from(!keep);
                keep
            });
            Undo::Changed(left)
        }
        Undo::Steps(steps) => Undo::Steps(
            steps
                .iter()
                .map(|step| keep_same(step, was, now, at, changed))
                .collect(),
        ),
        other => other.clone(),
    }
}

impl Undone {
    pub fn new(undo: Undo) -> Self {
        let mut files = Vec::new();
        made_of(&undo, &mut files);
        let made = stamps(&files);
        Self { undo, made }
    }

    /// The files that were made or changed, where they are now.
    pub fn files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        made_of(&self.undo, &mut files);
        files
    }

    pub fn to_json(&self) -> Value {
        let mut value = undo_json(&self.undo);
        let mut files = Vec::new();
        made_of(&self.undo, &mut files);
        if !files.is_empty() || matches!(self.undo, Undo::Made(_)) {
            value["looks"] = json!(self.made);
        }
        value
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let undo = undo_from(value, 0)?;
        let mut files = Vec::new();
        made_of(&undo, &mut files);
        let made: Vec<Stamp> = if files.is_empty() && !matches!(undo, Undo::Made(_)) {
            Vec::new()
        } else {
            serde_json::from_value(value.get("looks")?.clone()).ok()?
        };
        (made.len() == files.len()).then_some(Self { undo, made })
    }

    /// A plan that takes it back, judged by what is there now. A made or
    /// changed file that was changed since is left alone.
    pub fn plan(&self) -> Result<Plan, String> {
        let mut changed = 0;
        let mut files = Vec::new();
        made_of(&self.undo, &mut files);
        let undo = keep_same(
            &self.undo,
            &self.made,
            &stamps(&files),
            &mut 0,
            &mut changed,
        )
        .prune();
        let Some(undo) = undo else {
            return Err(if changed > 0 {
                "What I made was changed since, so I left it alone.".into()
            } else {
                "Nothing is left to undo: it was moved, changed or already put back.".into()
            });
        };
        let mut plan = undo.plan();
        if changed > 0 {
            plan.done += &format!(" I left {} that changed since.", count(changed));
        }
        Ok(plan)
    }
}

/// How to take something back.
#[derive(Clone, Debug, PartialEq)]
pub enum Undo {
    /// Put these back, as (where it is, where it was).
    Back(Vec<(PathBuf, PathBuf)>),
    /// Recycle what was made.
    Made(Vec<PathBuf>),
    /// Take back what was recycled.
    Trashed(Vec<PathBuf>),
    /// Folders that were made: recycled only if they are empty by then.
    Folders(Vec<PathBuf>),
    /// Files that were changed, as (the file, a copy of how it was before).
    /// Taken back by recycling the file and copying the old one back.
    Changed(Vec<(PathBuf, PathBuf)>),
    /// Several, in the order they were done. Taken back last first, each
    /// judged when its turn comes, as an earlier one may make it possible.
    Steps(Vec<Undo>),
}

impl Undo {
    /// What is left to take back, judged by what is there now.
    fn prune(self) -> Option<Self> {
        let there = |file: &PathBuf| fs::symlink_metadata(file).is_ok();
        match self {
            Self::Back(mut pairs) => {
                pairs.retain(|(now, _)| there(now));
                (!pairs.is_empty()).then_some(Self::Back(pairs))
            }
            Self::Made(mut files) => {
                files.retain(there);
                (!files.is_empty()).then_some(Self::Made(files))
            }
            Self::Trashed(mut files) => {
                files.retain(|file| !there(file));
                (!files.is_empty()).then_some(Self::Trashed(files))
            }
            Self::Folders(mut files) => {
                files.retain(there);
                (!files.is_empty()).then_some(Self::Folders(files))
            }
            Self::Changed(mut pairs) => {
                pairs.retain(|(_, before)| there(before));
                (!pairs.is_empty()).then_some(Self::Changed(pairs))
            }
            // A later step may put a file where an earlier one needs it, so
            // the steps are kept whole while any of them has work left.
            Self::Steps(steps) => {
                let left = steps.iter().any(|step| step.clone().prune().is_some());
                left.then_some(Self::Steps(steps))
            }
        }
    }

    fn op(&self) -> Op {
        match self {
            Self::Back(pairs) => Op::Move(pairs.clone()),
            Self::Trashed(files) => Op::Restore(files.clone()),
            Self::Made(files) => Op::Trash(files.clone()),
            Self::Folders(files) => Op::TrashEmpty(files.clone()),
            Self::Changed(pairs) => Op::PutBack(pairs.clone()),
            Self::Steps(steps) => Op::Steps(steps.iter().rev().map(Self::op).collect()),
        }
    }

    fn plan(&self) -> Plan {
        let done = match self {
            Self::Back(pairs) => format!("Put back {}.", names(pairs.iter().map(|(_, was)| was))),
            Self::Trashed(_) => "Put it back from the Recycle Bin.".into(),
            Self::Made(_) | Self::Folders(_) => "Moved what I made to the Recycle Bin.".into(),
            Self::Changed(pairs) => format!(
                "Put back how {} was before.",
                names(pairs.iter().map(|(file, _)| file))
            ),
            Self::Steps(_) => "Took back what the job did.".into(),
        };
        Plan::new(self.op(), done)
    }
}

/// What came of an action. Whatever was done can be undone, even when it
/// failed or was stopped half way.
pub struct Outcome {
    pub undo: Option<Undo>,
    /// Ok with a note to add, or why it failed.
    pub result: Result<String, String>,
}

struct Done {
    number: u64,
    at: Duration,
    undo: Undo,
}

/// The plans waiting to run and what can be undone. Both are lost when Mikuda
/// closes.
#[derive(Default)]
pub struct Kept {
    plans: HashMap<String, Plan>,
    done: Vec<Done>,
    count: u64,
}

fn secret() -> String {
    let mut bytes = [0_u8; 16];
    // With no random numbers the plan is simply not found again.
    let _ = getrandom::fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Kept {
    /// Keep a plan until it runs. Returns its secret number.
    pub fn keep(&mut self, plan: Plan) -> String {
        // Cancelled ones are never taken, so do not let them pile up.
        if self.plans.len() >= 16 {
            self.plans.clear();
        }
        let number = secret();
        self.plans.insert(number.clone(), plan);
        number
    }

    /// The plan with this number, once.
    pub fn take(&mut self, number: &str) -> Option<Plan> {
        self.plans.remove(number)
    }

    fn last(&self, now: Duration) -> Option<&Done> {
        self.done
            .last()
            .filter(|done| now.saturating_sub(done.at) < UNDO_FOR)
    }

    pub fn can_undo(&self, now: Duration) -> bool {
        self.last(now).is_some()
    }

    /// A plan that takes back the last action. It is forgotten only once
    /// the plan has worked.
    pub fn undo(&self, now: Duration) -> Option<Plan> {
        let done = self.last(now)?;
        let mut plan = done.undo.plan();
        plan.undoes = Some(done.number);
        Some(plan)
    }

    /// The number of the action this takes back, if it is still kept, so
    /// that undoing it from the history also forgets it here.
    pub fn number_of(&self, undo: &Undo) -> Option<u64> {
        self.done
            .iter()
            .rev()
            .find(|done| done.undo == *undo)
            .map(|done| done.number)
    }

    /// Write down what a plan did. Gives how to undo it, for the history.
    pub fn record(
        &mut self,
        now: Duration,
        undoes: Option<u64>,
        outcome: &mut Outcome,
    ) -> Option<Undone> {
        if let Some(number) = undoes
            && let Some(at) = self.done.iter().position(|d| d.number == number)
        {
            let done = self.done.remove(at);
            // What could not be taken back stays, for another try.
            if outcome.result.is_err()
                && let Some(undo) = done.undo.prune()
            {
                self.done.insert(at, Done { undo, ..done });
            }
        }
        let undo = outcome.undo.take().and_then(Undo::prune)?;
        let undone = Undone::new(undo.clone());
        self.count += 1;
        self.done.push(Done {
            number: self.count,
            at: now,
            undo,
        });
        if self.done.len() > UNDO_AT_MOST {
            self.done.remove(0);
        }
        Some(undone)
    }
}

const STOPPED: &str = "Stopped. What was done until then can be undone.";

/// Do it. `stop` is asked between files.
pub fn perform(op: Op, files: &dyn Files, stop: &dyn Fn() -> bool) -> Outcome {
    let mut undo = None;
    let result = run(op, files, stop, &mut undo);
    Outcome { undo, result }
}

fn run(
    op: Op,
    files: &dyn Files,
    stop: &dyn Fn() -> bool,
    undo: &mut Option<Undo>,
) -> Result<String, String> {
    let note = String::new();
    match op {
        Op::Zip { files: from, to } => {
            new_path(&to)?;
            *undo = Some(Undo::Made(vec![to.clone()]));
            files.zip(&from, &to, stop)?;
        }
        Op::Unzip { file, to } => {
            new_path(&to)?;
            // Even half unzipped, what is there can be recycled.
            *undo = Some(Undo::Made(vec![to.clone()]));
            files.unzip(&file, &to, stop)?;
        }
        Op::Move(pairs) => {
            let mut back = Vec::new();
            let mut result = Ok(());
            for (from, to) in pairs {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                if let Err(e) = files.move_one(&from, &to) {
                    result = Err(failed("move", &from, e));
                    break;
                }
                back.push((to, from));
            }
            *undo = Some(Undo::Back(back));
            result?;
        }
        Op::Copy(pairs) => {
            let mut made = Vec::new();
            let mut result = Ok(());
            for (from, to) in pairs {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                if to.starts_with(&from) {
                    result = Err("A folder cannot be copied into itself.".to_owned());
                    break;
                }
                let copied = copy_one(&from, &to, stop, &mut made);
                if let Err(why) = copied {
                    result = Err(why);
                    break;
                }
            }
            *undo = Some(Undo::Made(made));
            result?;
        }
        Op::Trash(list) => {
            let result = files.recycle(&list);
            // Whatever is gone is in the bin.
            *undo = Some(Undo::Trashed(list));
            result?;
        }
        Op::Restore(list) => {
            let mut back = Vec::new();
            let mut result = Ok(());
            for file in list {
                if let Err(why) = files.restore(&file) {
                    result = Err(why);
                    break;
                }
                back.push(file);
            }
            *undo = Some(Undo::Made(back));
            result?;
        }
        Op::Open(list) => {
            for file in list {
                files.open(&file)?;
            }
        }
        Op::Reveal(file) => files.show(&file)?,
        Op::Compress(pairs) => {
            let mut made = Vec::new();
            let mut big = 0;
            let mut result = Ok(());
            for (from, to) in pairs {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                match compress(&from, &to) {
                    Ok(true) => made.push(to),
                    Ok(false) => big += 1,
                    Err(why) => {
                        result = Err(why);
                        break;
                    }
                }
            }
            let none = made.is_empty();
            *undo = Some(Undo::Made(made));
            result?;
            if none {
                return Err("They are already as small as I can make them.".into());
            }
            if big > 0 {
                return Ok(format!(" {big} were already as small as I can make them."));
            }
        }
        Op::Convert(pairs) => {
            let mut made = Vec::new();
            let mut result = Ok(());
            for (from, to) in pairs {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                if let Err(why) = convert(&from, &to) {
                    result = Err(why);
                    break;
                }
                made.push(to);
            }
            *undo = Some(Undo::Made(made));
            result?;
        }
        Op::Pdf { images, to } => {
            new_path(&to)?;
            let mut pages = Vec::new();
            for file in images {
                if stop() {
                    return Err(STOPPED.into());
                }
                let picture = load(&file)?;
                pages.push((picture.width(), picture.height(), jpeg(&picture, 90)?));
            }
            write_new(&to, &pdf(&pages))?;
            *undo = Some(Undo::Made(vec![to]));
        }
        Op::TrashEmpty(list) => {
            let empty = |folder: &PathBuf| {
                fs::symlink_metadata(folder).is_ok_and(|meta| meta.is_dir())
                    && fs::read_dir(folder).is_ok_and(|mut inside| inside.next().is_none())
            };
            // The inner ones first: that may empty the outer ones.
            let mut gone = Vec::new();
            let mut result = Ok(());
            for folder in list.into_iter().rev().filter(empty) {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                result = files.recycle(std::slice::from_ref(&folder));
                if result.is_err() {
                    break;
                }
                gone.push(folder);
            }
            // Taken back from the outer one in.
            gone.reverse();
            if !gone.is_empty() {
                *undo = Some(Undo::Trashed(gone));
            }
            result?;
        }
        Op::PutBack(pairs) => {
            let mut back = Vec::new();
            let mut result = Ok(());
            for (file, before) in pairs {
                if stop() {
                    result = Err(STOPPED.to_owned());
                    break;
                }
                let mut made = Vec::new();
                if fs::symlink_metadata(&file).is_ok() {
                    // Kept beside the old copy too, to undo this: the bin
                    // gives back only the newest of one path.
                    let after = free(before.clone(), &[]);
                    result = copy_one(&file, &after, stop, &mut Vec::new())
                        .and_then(|()| files.recycle(std::slice::from_ref(&file)));
                    if result.is_err() {
                        break;
                    }
                    back.push(Undo::Changed(vec![(file.clone(), after)]));
                    result = copy_one(&before, &file, stop, &mut made);
                } else {
                    result = copy_one(&before, &file, stop, &mut made);
                    back.push(Undo::Made(made));
                }
                if result.is_err() {
                    break;
                }
            }
            *undo = Some(Undo::Steps(back));
            result?;
        }
        Op::Steps(steps) => {
            let mut done = Vec::new();
            let mut result = Ok(());
            for step in steps {
                let Some(step) = still_there(step) else {
                    continue;
                };
                let mut one = None;
                let ran = run(step, files, stop, &mut one);
                done.extend(one);
                if let Err(why) = ran {
                    result = Err(why);
                    break;
                }
            }
            *undo = Some(Undo::Steps(done));
            result?;
        }
    }
    Ok(note)
}

/// The part of a step that can still be done. An earlier step may have
/// moved, recycled or brought back what a later one names.
fn still_there(op: Op) -> Option<Op> {
    let there = |file: &PathBuf| fs::symlink_metadata(file).is_ok();
    let op = match op {
        Op::Move(mut pairs) => {
            pairs.retain(|(from, _)| there(from));
            Op::Move(pairs)
        }
        Op::Trash(mut list) => {
            list.retain(there);
            Op::Trash(list)
        }
        Op::Restore(mut list) => {
            list.retain(|file| !there(file));
            Op::Restore(list)
        }
        Op::PutBack(mut pairs) => {
            pairs.retain(|(_, before)| there(before));
            Op::PutBack(pairs)
        }
        other => other,
    };
    let empty = match &op {
        Op::Move(pairs) | Op::PutBack(pairs) => pairs.is_empty(),
        Op::Trash(list) | Op::Restore(list) | Op::TrashEmpty(list) => list.is_empty(),
        Op::Steps(steps) => steps.is_empty(),
        _ => false,
    };
    (!empty).then_some(op)
}

fn new_path(to: &Path) -> Result<(), String> {
    if fs::symlink_metadata(to).is_ok() {
        Err(format!("{} is already there.", shown(to)))
    } else {
        Ok(())
    }
}

fn write_new(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::File::create_new(to).map_err(|e| failed("write", to, e))?;
    if let Err(e) = file.write_all(bytes) {
        drop(file);
        // Our own half file, made a moment ago.
        let _ = fs::remove_file(to);
        return Err(failed("write", to, e));
    }
    Ok(())
}

/// Copy a file or a folder. What was made is added to `made` as soon as it
/// exists, so it can be undone even if copying stops.
fn copy_one(
    from: &Path,
    to: &Path,
    stop: &dyn Fn() -> bool,
    made: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| failed("copy", from, e))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{} is a link, so I did not copy it.", shown(from)));
    }
    if meta.is_dir() {
        fs::create_dir(to).map_err(|e| failed("copy", from, e))?;
        made.push(to.to_owned());
        let mut inside = Vec::new();
        for entry in fs::read_dir(from).map_err(|e| failed("copy", from, e))? {
            let entry = entry.map_err(|e| failed("copy", from, e))?;
            copy_one(
                &entry.path(),
                &to.join(entry.file_name()),
                stop,
                &mut inside,
            )?;
        }
        return Ok(());
    }
    // Fails rather than replaces.
    let mut new = fs::File::create_new(to).map_err(|e| failed("copy", from, e))?;
    made.push(to.to_owned());
    let copied = (|| {
        let mut old = fs::File::open(from).map_err(|e| failed("copy", from, e))?;
        let mut piece = vec![0; PIECE];
        loop {
            if stop() {
                return Err(STOPPED.to_owned());
            }
            let count = old.read(&mut piece).map_err(|e| failed("copy", from, e))?;
            if count == 0 {
                break;
            }
            new.write_all(&piece[..count])
                .map_err(|e| failed("copy", from, e))?;
        }
        if let Ok(time) = meta.modified() {
            let _ = new.set_modified(time);
        }
        Ok(())
    })();
    if copied.is_err() {
        drop(new);
        // A half copy is no use to anyone, and it is our own.
        let _ = fs::remove_file(to);
        made.pop();
    }
    copied
}

/// The picture the right way up.
fn load(file: &Path) -> Result<DynamicImage, String> {
    let mut decoder = ImageReader::open(file)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| failed("open", file, e))?
        .into_decoder()
        .map_err(|e| failed("read", file, e))?;
    let turn = decoder.orientation().map_err(|e| failed("read", file, e))?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|e| failed("read", file, e))?;
    picture.apply_orientation(turn);
    Ok(picture)
}

/// As JPEG, with see-through parts on white.
fn jpeg(picture: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut flat = picture.to_rgba8();
    for pixel in flat.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in 0..3 {
            pixel[channel] =
                ((u16::from(pixel[channel]) * alpha + 255 * (255 - alpha)) / 255) as u8;
        }
    }
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&DynamicImage::ImageRgba8(flat).into_rgb8())
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// False when the new picture would not be smaller, and then none is made.
fn compress(from: &Path, to: &Path) -> Result<bool, String> {
    new_path(to)?;
    let picture = load(from)?;
    let picture = if picture.width().max(picture.height()) > MAX_SIDE {
        picture.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3)
    } else {
        picture
    };
    let bytes = jpeg(&picture, 75)?;
    let old = fs::metadata(from).map_or(0, |m| m.len());
    if bytes.len() as u64 >= old {
        return Ok(false);
    }
    write_new(to, &bytes)?;
    Ok(true)
}

fn convert(from: &Path, to: &Path) -> Result<(), String> {
    new_path(to)?;
    let picture = load(from)?;
    let bytes = if to.extension().is_some_and(|e| e == "png") {
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(|e| failed("convert", from, e))?;
        bytes.into_inner()
    } else {
        jpeg(&picture, 92)?
    };
    write_new(to, &bytes)
}

/// A PDF with one picture to a page, from (width, height, JPEG).
fn pdf(pages: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut starts = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n", starts.len()).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect();
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    let tree = format!(
        "<< /Type /Pages /Count {} /Kids [{}] >>",
        pages.len(),
        kids.join(" ")
    );
    object(&mut out, tree.as_bytes());
    for (i, (width, height, jpeg)) in pages.iter().enumerate() {
        let (content, picture) = (4 + i * 3, 5 + i * 3);
        // 150 dots to the inch.
        let (w, h) = (*width as f32 * 0.48, *height as f32 * 0.48);
        let body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {content} 0 R \
             /Resources << /XObject << /I {picture} 0 R >> >> >>"
        );
        object(&mut out, body.as_bytes());
        let draw = format!("q {w} 0 0 {h} 0 0 cm /I Do Q");
        let body = format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len());
        object(&mut out, body.as_bytes());
        let mut body = format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        )
        .into_bytes();
        body.extend(jpeg);
        body.extend(b"\nendstream");
        object(&mut out, &body);
    }
    let table = out.len();
    let count = starts.len() + 1;
    out.extend(format!("xref\n0 {count}\n0000000000 65535 f \n").bytes());
    for start in &starts {
        out.extend(format!("{start:010} 00000 n \n").bytes());
    }
    out.extend(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Drawer;

    fn plan(op: Op) -> Plan {
        Plan::new(op, "Done.".into())
    }

    #[test]
    fn risky_plans_ask_and_kept_ones_run_once() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("setup.EXE");
        fs::write(&program, "x").unwrap();
        let note = dir.path().join("note.txt");
        fs::write(&note, "x").unwrap();
        assert!(plan(Op::Trash(vec![note.clone()])).asks());
        let many = |n| (0..n).map(|_| (PathBuf::new(), PathBuf::new())).collect();
        assert!(plan(Op::Move(many(11))).asks());
        assert!(!plan(Op::Move(many(10))).asks());
        assert!(!plan(Op::Open(vec![note.clone()])).asks());
        assert!(plan(Op::Open(vec![note, program])).asks());
        assert!(!plan(Op::Copy(many(50))).asks());

        let mut kept = Kept::default();
        assert!(kept.take("made up").is_none());
        let number = kept.keep(plan(Op::Open(Vec::new())));
        assert_eq!(number.len(), 32);
        assert!(kept.take(&number).is_some());
        assert!(kept.take(&number).is_none());
    }

    #[test]
    fn names_cannot_hide_what_they_are() {
        let tricky = PathBuf::from("invoice\u{202e}fdp.exe");
        assert_eq!(names([tricky].iter()), "invoicefdp.exe");
        let long = PathBuf::from(format!("{}.docx", "a".repeat(60)));
        let name = names([long].iter());
        assert!(name.ends_with("aaaaaaa.docx") && name.len() < 45, "{name}");
        let five: Vec<PathBuf> = (1..=5).map(|n| format!("{n}.txt").into()).collect();
        assert_eq!(names(five.iter()), "1.txt, 2.txt, 3.txt and 2 more");
        assert!(
            plan(Op::Trash(five))
                .question()
                .starts_with("Move 5 things to the Recycle Bin: 1.txt")
        );
    }

    #[test]
    fn nothing_is_overwritten_and_moves_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let drawer = Drawer::new(dir.path());
        let go = &|| false;
        fs::write(file("a.txt"), "a").unwrap();
        fs::write(file("b.txt"), "b").unwrap();
        assert_eq!(free(file("a.txt"), &[]), file("a 2.txt"));
        assert_eq!(free(file("c.txt"), &[file("c.txt")]), file("c 2.txt"));
        for op in [
            Op::Move(vec![(file("a.txt"), file("b.txt"))]),
            Op::Copy(vec![(file("a.txt"), file("b.txt"))]),
        ] {
            assert!(perform(op, &drawer, go).result.is_err());
        }
        assert_eq!(fs::read_to_string(file("b.txt")).unwrap(), "b");

        let mut kept = Kept::default();
        let now = Duration::from_secs(100);
        let mut outcome = perform(Op::Move(vec![(file("a.txt"), file("c.txt"))]), &drawer, go);
        kept.record(now, None, &mut outcome);
        assert!(kept.can_undo(now) && !file("a.txt").exists());
        let back = kept.undo(now).unwrap();
        assert!(!back.asks());
        let mut outcome = perform(back.op, &drawer, go);
        kept.record(now, back.undoes, &mut outcome);
        assert!(file("a.txt").exists() && !file("c.txt").exists());
        // Undoing it again moves it once more: a redo.
        assert!(kept.can_undo(now));
        assert!(!kept.can_undo(now + UNDO_FOR));
    }

    #[test]
    fn a_stopped_move_can_still_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let drawer = Drawer::new(dir.path());
        fs::create_dir(file("to")).unwrap();
        let pairs: Vec<(PathBuf, PathBuf)> = (0..4)
            .map(|n| {
                fs::write(file(&format!("{n}.txt")), "x").unwrap();
                (
                    file(&format!("{n}.txt")),
                    file("to").join(format!("{n}.txt")),
                )
            })
            .collect();
        let asked = std::cell::Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            asked.get() > 2
        };
        let mut outcome = perform(Op::Move(pairs), &drawer, &stop);
        assert!(outcome.result.is_err());
        let mut kept = Kept::default();
        let now = Duration::ZERO;
        kept.record(now, None, &mut outcome);
        let back = kept.undo(now).unwrap();
        assert_eq!(back.touches().len(), 2, "only the part that was done");
        let mut outcome = perform(back.op, &drawer, &|| false);
        kept.record(now, back.undoes, &mut outcome);
        assert!((0..4).all(|n| file(&format!("{n}.txt")).exists()));
    }

    #[test]
    fn deleting_only_recycles_and_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("keep me.txt");
        fs::write(&file, "safe").unwrap();
        let drawer = Drawer::new(dir.path());
        let mut kept = Kept::default();
        let now = Duration::ZERO;
        let mut outcome = perform(Op::Trash(vec![file.clone()]), &drawer, &|| false);
        kept.record(now, None, &mut outcome);
        assert!(!file.exists());
        let back = kept.undo(now).unwrap();
        assert!(matches!(back.op, Op::Restore(_)));
        let mut outcome = perform(back.op, &drawer, &|| false);
        kept.record(now, back.undoes, &mut outcome);
        assert_eq!(fs::read_to_string(&file).unwrap(), "safe");
        // Undoing that recycles again, so it asks.
        assert!(kept.undo(now).unwrap().asks());
    }

    #[test]
    fn copies_stop_cleanly_and_skip_links() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let drawer = Drawer::new(dir.path());
        fs::create_dir_all(file("folder/inner")).unwrap();
        fs::write(file("folder/inner/a.txt"), "a").unwrap();
        let outcome = perform(
            Op::Copy(vec![(file("folder"), file("copy"))]),
            &drawer,
            &|| false,
        );
        assert!(outcome.result.is_ok());
        assert_eq!(fs::read_to_string(file("copy/inner/a.txt")).unwrap(), "a");
        assert_eq!(outcome.undo, Some(Undo::Made(vec![file("copy")])));
        let into_itself = Op::Copy(vec![(file("folder"), file("folder/again"))]);
        assert!(perform(into_itself, &drawer, &|| false).result.is_err());
        fs::write(file("big.bin"), vec![7_u8; PIECE * 3]).unwrap();
        let asked = std::cell::Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            asked.get() > 2
        };
        let outcome = perform(
            Op::Copy(vec![(file("big.bin"), file("big 2.bin"))]),
            &drawer,
            &stop,
        );
        assert!(outcome.result.is_err());
        assert!(!file("big 2.bin").exists(), "no half copy is left");
    }

    #[test]
    fn pictures_convert_compress_and_become_a_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        let drawer = Drawer::new(dir.path());
        let go = &|| false;
        // Noise, so the PNG is large and JPEG is smaller.
        let noisy = image::RgbaImage::from_fn(200, 100, |x, y| {
            let v = (x * 7919 + y * 104_729).wrapping_mul(2_654_435_761) >> 13;
            image::Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
        });
        noisy.save(file("p.png")).unwrap();
        let one = |to: &str| vec![(file("p.png"), file(to))];
        assert!(
            perform(Op::Convert(one("p.jpg")), &drawer, go)
                .result
                .is_ok()
        );
        assert!(
            perform(Op::Compress(one("p-compressed.jpg")), &drawer, go)
                .result
                .is_ok()
        );
        let pdf = Op::Pdf {
            images: vec![file("p.png"), file("p.jpg")],
            to: file("p.pdf"),
        };
        assert!(perform(pdf, &drawer, go).result.is_ok());
        let pdf = fs::read(file("p.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF") && pdf.ends_with(b"%%EOF\n"));
        assert!(
            perform(Op::Convert(one("p.jpg")), &drawer, go)
                .result
                .is_err()
        );
        // A plain picture is already small: nothing is made.
        image::RgbaImage::new(50, 50).save(file("s.png")).unwrap();
        let small = Op::Compress(vec![(file("s.png"), file("s-compressed.jpg"))]);
        assert!(perform(small, &drawer, go).result.is_err());
        assert!(!file("s-compressed.jpg").exists());
    }
}
