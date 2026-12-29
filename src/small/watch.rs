//! "Only watching" (`safety.md` 12v): beside each request a note of what the
//! small brain would have done, and what Mikuda really did. Nothing reads the
//! notes but the page in Settings. They stay on this computer.
//!
//! With "Let it act" on too (12v, second part), a sure answer from a short
//! fixed list becomes a fixed sentence such as "scroll down". That goes the
//! way of every instant command, through the same checks. Nothing else can
//! come out of here.

use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::{Named, SmallBrain, Would, letters};
use crate::{guard::Guard, memory, settings, system::System};

/// "on" when the user switched it on.
pub const ON: &str = "small_brain";
/// "on" when it may also do the small jobs of `sentence` alone.
pub const ACTS: &str = "small_brain_acts";
/// A request waits this long for the small brain, and no longer.
const WAITS: Duration = Duration::from_millis(400);
/// "Wrong" is about what it did this short time ago.
const TAKEN_BACK_FOR: Duration = Duration::from_secs(60);
const FOLDER: &str = "small-brain";
const FILE: &str = "small-brain.bin";
const NOTES: &str = "small-brain.jsonl";
const TRAINING: &str = "for-training.jsonl";
const KEPT_AT_MOST: usize = 500;
/// As many as the page shows.
const SHOWN: usize = 40;
const LONGEST: usize = 300;
/// Most names of the window in front that are looked at.
const NAMES_AT_MOST: usize = 60;
/// Meanings of names that are kept in memory.
const KNOWN_AT_MOST: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
struct Note {
    id: String,
    at: u64,
    said: String,
    would: String,
    sure: f32,
    /// It would have done it alone.
    alone: bool,
    did: String,
    /// Whether the user said it was right.
    right: Option<bool>,
    round: u64,
}

impl Note {
    fn to_json(&self) -> Value {
        json!({"id": self.id, "at": self.at, "said": self.said, "would": self.would,
               "sure": (f64::from(self.sure) * 1000.0).round() / 1000.0, "alone": self.alone,
               "did": self.did, "right": self.right, "round": self.round})
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().map(str::to_owned);
        Some(Self {
            id: text("id")?,
            at: value["at"].as_u64()?,
            said: text("said")?,
            would: text("would")?,
            sure: value["sure"].as_f64()? as f32,
            alone: value["alone"].as_bool()?,
            did: text("did")?,
            right: value["right"].as_bool(),
            round: value["round"].as_u64()?,
        })
    }
}

/// What it thought about one request.
#[derive(Clone, Debug, PartialEq)]
struct Thought {
    words: String,
    sure: f32,
    alone: bool,
    round: u64,
    /// Only for the jobs it may do alone.
    sentence: Option<String>,
}

/// The only jobs it may ever do alone, as the fixed sentence that does them.
/// All can be seen at once and lose no work.
fn sentence(action: &str, app: Option<&str>) -> Option<String> {
    let fixed = match (action, app) {
        ("open", Some(app)) => return Some(format!("open {app}")),
        ("louder", _) => "volume up",
        ("quieter", _) => "volume down",
        ("mute", _) => "mute",
        ("next_song", _) => "next song",
        ("scroll_down", _) => "scroll down",
        ("scroll_up", _) => "scroll up",
        ("zoom_in", _) => "zoom in",
        ("zoom_out", _) => "zoom out",
        ("new_tab", _) => "new tab",
        _ => return None,
    };
    Some(fixed.to_owned())
}

/// What takes it back. An app or a tab stays open: closing could lose work.
fn back(sentence: &str) -> Option<&'static str> {
    Some(match sentence {
        "volume up" => "volume down",
        "volume down" => "volume up",
        "mute" => "unmute",
        "next song" => "previous song",
        "scroll down" => "scroll up",
        "scroll up" => "scroll down",
        "zoom in" => "zoom out",
        "zoom out" => "zoom in",
        _ => return None,
    })
}

/// Only these whole sentences, however they are spelled.
fn is_wrong(request: &str) -> bool {
    let said = letters::plain(request);
    [
        "wrong",
        "that is wrong",
        "that's wrong",
        "that was wrong",
        "no, wrong",
        "no, that's wrong",
        "not that",
        "no, not that",
        "bhul",
        "eta bhul",
        "ভুল",
        "এটা ভুল",
    ]
    .iter()
    .any(|one| letters::plain(one) == said)
}

/// It did this alone, and "wrong" may follow.
struct Done {
    said: String,
    sentence: String,
    at: Duration,
}

/// The request being done now. Both sides fill in their half.
struct Open {
    number: u64,
    said: String,
    would: Option<Thought>,
    did: Option<String>,
}

#[derive(Default)]
struct Inner {
    notes: Option<VecDeque<Note>>,
    open: Option<Open>,
    number: u64,
    thinking: bool,
    done: Option<Done>,
}

#[derive(Default)]
struct Mind {
    brain: Option<SmallBrain>,
    known: HashMap<(&'static str, String), Named>,
    apps: Vec<String>,
}

#[derive(Default)]
pub struct Watch {
    inner: Mutex<Inner>,
    mind: Mutex<Mind>,
    thought: Condvar,
    /// What it thinks of the next requests, for tests.
    #[cfg(test)]
    pub next: Mutex<Vec<(&'static str, f32)>>,
}

#[cfg(test)]
fn pretended(would: &str, sure: f32) -> Thought {
    let (action, app) = would
        .split_once(": ")
        .map_or((would, None), |(action, app)| (action, Some(app)));
    Thought {
        words: would.into(),
        sure,
        alone: sure > 0.95,
        round: 4,
        sentence: sentence(&action.replace(' ', "_"), app).filter(|_| sure > 0.95),
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn model(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join(FOLDER).join(FILE))
}

pub fn on(system: &dyn System) -> bool {
    settings::get(system, ON).as_deref() == Some("on")
}

/// Whether it may do its small jobs alone. Never when it does not watch.
pub fn acts(system: &dyn System) -> bool {
    on(system) && settings::get(system, ACTS).as_deref() == Some("on")
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST).collect()
}

/// "open Figma", "volume" and so on, for the page.
fn in_words(would: &Would, names: &[&Named]) -> String {
    if would.action == "main_brain" {
        return "give it to the main brain".into();
    }
    let action = would.action.replace('_', " ");
    match would.name.and_then(|at| names.get(at)) {
        Some(named) => format!("{action}: {}", named.name),
        None => action,
    }
}

impl Mind {
    fn look(
        &mut self,
        system: &dyn System,
        said: &str,
        things: &[(&'static str, String)],
    ) -> Option<Thought> {
        if self.brain.is_none() {
            self.brain = SmallBrain::read(fs::read(model(system)?).ok()?);
            self.apps = system.apps().into_iter().map(|(name, _)| name).collect();
        }
        let brain = self.brain.as_ref()?;
        let apps = self.apps.iter().map(|name| ("app", name.clone()));
        let mut all: Vec<(&'static str, String)> = apps.chain(things.iter().cloned()).collect();
        all.sort();
        all.dedup();
        if self.known.len() > KNOWN_AT_MOST {
            self.known.clear();
        }
        for one in &all {
            self.known
                .entry(one.clone())
                .or_insert_with(|| brain.name(one.0, &one.1));
        }
        let names: Vec<&Named> = all.iter().filter_map(|one| self.known.get(one)).collect();
        let would = brain.look(said, &names);
        let alone = would.action != "main_brain" && would.sure >= brain.limit;
        // Only a name of an installed app is opened, never a button or a file.
        let app = would
            .name
            .and_then(|at| all.get(at))
            .filter(|(kind, _)| *kind == "app")
            .map(|(_, name)| name.as_str());
        would.sure.is_finite().then(|| Thought {
            words: in_words(&would, &names),
            sure: would.sure,
            alone,
            round: brain.round,
            sentence: sentence(&would.action, app).filter(|_| alone),
        })
    }
}

impl Watch {
    /// A request of the user begins. The small brain thinks beside it, and
    /// nothing waits for it.
    pub fn begin(self: &Arc<Self>, system: &Arc<dyn System>, guard: &Arc<Guard>, said: &str) {
        let number = {
            let mut inner = lock(&self.inner);
            inner.open = None;
            if !on(&**system)
                || settings::private(&**system)
                || said.starts_with('\u{1}')
                || memory::private(said)
                || inner.thinking
                || !model(&**system).is_some_and(|file| file.is_file())
            {
                return;
            }
            inner.number += 1;
            inner.thinking = true;
            inner.open = Some(Open {
                number: inner.number,
                said: said.to_owned(),
                would: None,
                did: None,
            });
            inner.number
        };
        let (me, system, guard, said) =
            (self.clone(), system.clone(), guard.clone(), said.to_owned());
        thread::spawn(move || {
            let found = me.think(&*system, &guard, &said);
            let mut inner = lock(&me.inner);
            inner.thinking = false;
            if inner
                .open
                .as_ref()
                .is_some_and(|open| open.number == number)
            {
                match (found, &mut inner.open) {
                    (Some(found), Some(open)) => open.would = Some(found),
                    _ => inner.open = None,
                }
            }
            me.settle(&*system, &mut inner);
            drop(inner);
            me.thought.notify_all();
        });
    }

    /// The fixed sentence to do in place of the open request, when the user
    /// let it act and it is sure. Waits a moment for it, never long.
    pub fn instead(&self, system: &dyn System) -> Option<String> {
        if !acts(system) || settings::private(system) {
            return None;
        }
        let (mut inner, _) = self
            .thought
            .wait_timeout_while(lock(&self.inner), WAITS, |inner| {
                inner.thinking && inner.open.as_ref().is_some_and(|o| o.would.is_none())
            })
            .unwrap_or_else(PoisonError::into_inner);
        let open = inner.open.as_ref()?;
        let sentence = open.would.as_ref()?.sentence.clone()?;
        let said = open.said.clone();
        // The user said once that this was wrong: never alone again.
        let same = letters::plain(&said);
        if Self::notes(system, &mut inner)
            .iter()
            .any(|note| note.right == Some(false) && letters::plain(&note.said) == same)
        {
            return None;
        }
        Some(sentence)
    }

    /// It was done, so "wrong" may take it back.
    pub fn acted(&self, system: &dyn System, said: &str, sentence: &str) {
        lock(&self.inner).done = Some(Done {
            said: short(said),
            sentence: sentence.to_owned(),
            at: system.now(),
        });
    }

    /// "Wrong", soon after it did something alone: the note is marked, and
    /// the sentence that takes it back is given, if there is one. `None`
    /// when the request is about something else.
    pub fn taken_back(&self, system: &dyn System, request: &str) -> Option<Option<&'static str>> {
        let mut inner = lock(&self.inner);
        let done = inner.done.take()?;
        if !is_wrong(request) || system.now().saturating_sub(done.at) > TAKEN_BACK_FOR {
            return None;
        }
        // "Wrong" itself is no request to learn from.
        inner.open = None;
        let notes = Self::notes(system, &mut inner);
        if let Some(note) = notes.iter_mut().rev().find(|n| n.said == done.said) {
            note.right = Some(false);
            let _ = Self::write(system, notes.iter(), NOTES);
        }
        Some(back(&done.sentence))
    }

    fn think(&self, system: &dyn System, guard: &Guard, said: &str) -> Option<Thought> {
        #[cfg(test)]
        if let Some((would, sure)) = lock(&self.next).pop() {
            return Some(pretended(would, sure));
        }
        let mut things = Vec::new();
        if let Some(front) = system.front() {
            // A private window in front: no note at all.
            if guard.eyes.private(system, &front).is_some() {
                return None;
            }
            if front.app != "Mikuda" && front.app != "mikuda" {
                things.extend(
                    system
                        .things(&front)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|thing| matches!(thing.kind, "button" | "link" | "tab" | "menu"))
                        .map(|thing| thing.name.trim().to_owned())
                        .filter(|name| (1..=60).contains(&name.chars().count()))
                        .take(NAMES_AT_MOST)
                        .map(|name| ("button", name)),
                );
            }
        }
        lock(&self.mind).look(system, said, &things)
    }

    /// What Mikuda really did for the request that is open.
    pub fn did(&self, system: &dyn System, brain: &str, answer: &str, steps: &[String]) {
        let mut inner = lock(&self.inner);
        let Some(open) = inner.open.as_mut().filter(|open| open.did.is_none()) else {
            return;
        };
        let what = if steps.is_empty() {
            // The answer of an AI may be long and about anything: only that
            // there was one.
            if matches!(brain, "instant" | "direct" | "saved steps") {
                answer.to_owned()
            } else {
                "answered in words".to_owned()
            }
        } else {
            steps.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
        };
        open.did = Some(if memory::private(&what) {
            "(not written down)".into()
        } else {
            short(&format!("{what} ({brain})"))
        });
        self.settle(system, &mut inner);
    }

    /// Both halves are there: write the note.
    fn settle(&self, system: &dyn System, inner: &mut Inner) {
        if !inner
            .open
            .as_ref()
            .is_some_and(|open| open.would.is_some() && open.did.is_some())
        {
            return;
        }
        let Some(Open {
            said,
            would:
                Some(Thought {
                    words: would,
                    sure,
                    alone,
                    round,
                    ..
                }),
            did: Some(did),
            ..
        }) = inner.open.take()
        else {
            return;
        };
        // It may have been switched off while it was thinking.
        if !on(system) || settings::private(system) {
            return;
        }
        let mut id = [0_u8; 8];
        let _ = getrandom::fill(&mut id);
        let note = Note {
            id: id.iter().map(|byte| format!("{byte:02x}")).collect(),
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_secs()),
            said: short(&said),
            would,
            sure,
            alone,
            did,
            right: None,
            round,
        };
        let notes = Self::notes(system, inner);
        notes.push_back(note);
        while notes.len() > KEPT_AT_MOST {
            notes.pop_front();
        }
        let _ = Self::write(system, notes.iter(), NOTES);
    }

    fn notes<'a>(system: &dyn System, inner: &'a mut Inner) -> &'a mut VecDeque<Note> {
        inner.notes.get_or_insert_with(|| {
            system
                .data_folder()
                .and_then(|folder| fs::read_to_string(folder.join(FOLDER).join(NOTES)).ok())
                .unwrap_or_default()
                .lines()
                .filter_map(|line| Note::from_json(&serde_json::from_str(line).ok()?))
                .collect()
        })
    }

    fn write<'a>(
        system: &dyn System,
        notes: impl IntoIterator<Item = &'a Note>,
        file: &str,
    ) -> Result<PathBuf, String> {
        const WHY: &str = "The file could not be written.";
        let folder = system.data_folder().ok_or(WHY)?.join(FOLDER);
        fs::create_dir_all(&folder).map_err(|_| WHY)?;
        let text: String = notes
            .into_iter()
            .map(|note| format!("{}\n", note.to_json()))
            .collect();
        let file = folder.join(file);
        settings::write_safely(&file, &text).map_err(|_| WHY)?;
        Ok(file)
    }

    /// The user's click on the switch.
    pub fn switch(&self, system: &dyn System, to: bool) -> Result<(), String> {
        if to && !model(system).is_some_and(|file| file.is_file()) {
            return Err("The small brain's file is not on this computer.".into());
        }
        if !to {
            // Its memory is given back, unless it is thinking just now.
            lock(&self.inner).open = None;
            if let Ok(mut mind) = self.mind.try_lock() {
                *mind = Mind::default();
            }
        }
        let word = Some(if to { "on" } else { "off" }.to_owned());
        // Without watching it never acts, and watching again is not a yes
        // to acting.
        let mut all = vec![(ON, word)];
        if !to {
            all.push((ACTS, None));
        }
        settings::set(system, &all)
    }

    /// The user's click on "Let it act".
    pub fn let_act(&self, system: &dyn System, to: bool) -> Result<(), String> {
        if to && !on(system) {
            return Err("Let the small brain watch first.".into());
        }
        lock(&self.inner).done = None;
        settings::set(system, &[(ACTS, to.then(|| "on".to_owned()))])
    }

    /// Right or Wrong; the same click again takes it back.
    pub fn mark(&self, system: &dyn System, id: &str, right: bool) -> Result<(), String> {
        let mut inner = lock(&self.inner);
        let notes = Self::notes(system, &mut inner);
        let note = notes
            .iter_mut()
            .find(|note| note.id == id)
            .ok_or("That note is gone.")?;
        note.right = (note.right != Some(right)).then_some(right);
        Self::write(system, notes.iter(), NOTES).map(drop)
    }

    /// Only the notes the user marked, in a file beside the model.
    pub fn save_for_training(&self, system: &dyn System) -> Result<PathBuf, String> {
        let mut inner = lock(&self.inner);
        let marked: Vec<Note> = Self::notes(system, &mut inner)
            .iter()
            .filter(|note| note.right.is_some())
            .cloned()
            .collect();
        if marked.is_empty() {
            return Err("Mark some notes as Right or Wrong first.".into());
        }
        Self::write(system, &marked, TRAINING)
    }

    /// Deletes the notes, also the ones saved for training.
    pub fn clear(&self, system: &dyn System) -> usize {
        let mut inner = lock(&self.inner);
        inner.open = None;
        let count = Self::notes(system, &mut inner).len();
        inner.notes = Some(VecDeque::new());
        if let Some(folder) = system.data_folder() {
            for file in [NOTES, TRAINING] {
                let _ = fs::remove_file(folder.join(FOLDER).join(file));
            }
        }
        count
    }

    #[cfg(test)]
    pub fn is_thinking(&self) -> bool {
        lock(&self.inner).thinking
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        lock(&self.inner).open.is_some()
    }

    /// As if the small brain had thought this.
    #[cfg(test)]
    pub fn pretend(&self, system: &dyn System, said: &str, would: &str, sure: f32) {
        let mut inner = lock(&self.inner);
        inner.open = Some(Open {
            number: 0,
            said: said.into(),
            would: Some(pretended(would, sure)),
            did: None,
        });
        self.settle(system, &mut inner);
    }

    pub fn view(&self, system: &dyn System) -> Value {
        let mut inner = lock(&self.inner);
        let notes = Self::notes(system, &mut inner);
        let marked = |right: bool| notes.iter().filter(|n| n.right == Some(right)).count();
        json!({
            "here": model(system).is_some_and(|file| file.is_file()),
            "on": on(system),
            "acts": acts(system),
            "count": notes.len(),
            "right": marked(true),
            "wrong": marked(false),
            "alone": notes.iter().filter(|note| note.alone).count(),
            "notes": notes.iter().rev().take(SHOWN).map(Note::to_json).collect::<Vec<_>>(),
        })
    }
}
