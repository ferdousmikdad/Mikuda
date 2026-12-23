//! Learning: "watch me export this" and "learn this app" (`skills.md`,
//! section 4, and `safety.md` 12f, rules 5 to 7).
//!
//! **Watch me** notes the shortcuts and the names of what the user clicked
//! while they do a job once. It never learns what was typed. A job that needs
//! more than that (typed text, a drag, a place with no name) is not saved,
//! and Mikuda says why. **Learn an app** reads the names in its menus and runs
//! nothing. Nothing is kept without a click on Keep.

use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, sync_channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    guard::Guard,
    memory, routines,
    system::{Command, System, Thing, saw::Saw},
    trail,
};

/// "Watch me" ends by itself after this.
const LONGEST: Duration = Duration::from_secs(5 * 60);
/// How long after a click the window it brought up is in front.
const SETTLES: Duration = Duration::from_millis(150);
/// Two clicks this close in time and place are one double click.
const TWICE: Duration = Duration::from_millis(500);
const SAME_PLACE: i32 = 6;
/// The button came up this far away: it was a drag.
const DRAGGED: i32 = 14;
/// The guard refuses the same action a 4th time in a row.
const SAME_AT_MOST: usize = 3;
const NAME_AT_MOST: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// "Watch me export as png": the job's words, which may be empty.
    Watch(String),
    /// "Learn this app", or "learn Blender".
    App(Option<String>),
}

pub fn asked(request: &str) -> Option<Ask> {
    let words = routines::key(request);
    let words = words.strip_prefix("please ").unwrap_or(&words);
    if words == "watch me" || words == "learn from me" {
        return Some(Ask::Watch(String::new()));
    }
    if let Some(job) = words.strip_prefix("watch me ") {
        let job = ["while i ", "how i ", "do "]
            .iter()
            .find_map(|start| job.strip_prefix(start))
            .unwrap_or(job);
        let unnamed = ["it", "this", "that", "do it", "do this", "now"].contains(&job);
        return Some(Ask::Watch(if unnamed { "" } else { job }.into()));
    }
    let what = words.strip_prefix("learn ")?;
    let what = what.strip_prefix("how to use ").unwrap_or(what);
    if [
        "app",
        "this app",
        "the app",
        "this program",
        "this",
        "the app in front",
    ]
    .contains(&what)
    {
        return Some(Ask::App(None));
    }
    (what.split(' ').count() <= 4).then(|| Ask::App(Some(what.into())))
}

/// "Done", as the whole request while Mikuda watches.
pub fn done(request: &str) -> bool {
    let words = routines::key(request);
    matches!(
        words.as_str(),
        "done"
            | "im done"
            | "i am done"
            | "i m done"
            | "finished"
            | "im finished"
            | "i am finished"
            | "i m finished"
            | "thats it"
            | "that s it"
            | "that is it"
            | "stop watching"
            | "হয়ে গেছে"
            | "শেষ"
    )
}

/// Why what was seen cannot be done again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Typed,
    NoName,
    Dragged,
    Held,
    OtherApp,
    Private,
    TooMany,
    Same,
}

impl Why {
    fn words(self) -> &'static str {
        match self {
            Self::Typed => "you typed or pasted text, which I never keep",
            Self::NoName => "you clicked something that has no name",
            Self::Dragged => "you dragged something, and I never keep places",
            Self::Held => "you held a key while you clicked",
            Self::OtherApp => "you went to another app",
            Self::Private => "something you clicked looked private",
            Self::TooMany => "it took more than 30 steps",
            Self::Same => "you did the same thing more than 3 times in a row",
        }
    }
}

/// How the watching ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Done,
    /// The 5 minutes are over.
    TimeUp,
    /// Stop, or Esc twice: nothing is kept.
    Stopped,
}

/// What was seen, once it is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub request: String,
    pub app: String,
    pub steps: Vec<Value>,
    pub why_not: Vec<Why>,
    pub how: How,
}

impl Seen {
    /// Why it cannot be saved, in one sentence. `None` when it can.
    pub fn problem(&self) -> Option<String> {
        if self.why_not.is_empty() {
            return self
                .steps
                .is_empty()
                .then(|| "I saw no shortcut and no click, so there is nothing to save.".into());
        }
        let whys: Vec<&str> = self.why_not.iter().map(|why| why.words()).collect();
        Some(format!("I can't save this one: {}.", whys.join(", and ")))
    }
}

/// A step in plain words, to be read before Keep.
pub fn in_words(step: &Value) -> String {
    let text = |name: &str| step.get(name).and_then(Value::as_str).unwrap_or_default();
    match text("action") {
        "keys" => format!("Press {}", text("keys")),
        "click" => {
            let how = match (text("button"), step.get("times").and_then(Value::as_u64)) {
                ("right", _) => "Right-click",
                ("middle", _) => "Middle-click",
                (_, Some(2)) => "Double-click",
                (_, Some(3)) => "Triple-click",
                _ => "Click",
            };
            format!("{how} \"{}\"", text("name"))
        }
        "website" | "app" => format!("Open {}", text("target")),
        "type" | "paste" => format!("Type {}", text("text")),
        "wait" => "Wait a little".into(),
        other => other.into(),
    }
}

/// The steps as a numbered list.
pub fn listed(steps: &[Value]) -> String {
    let lines: Vec<String> = steps
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{}. {}", i + 1, in_words(step)))
        .collect();
    lines.join("\n")
}

/// Turns what the hands did into steps.
struct Notes {
    app: String,
    /// The talk key and the key that switches apps are no part of the job.
    talk: Option<String>,
    steps: Vec<Value>,
    why_not: Vec<Why>,
    /// The last click, until it is known which app it went to.
    waiting: Option<Value>,
    last_click: Option<(Duration, (i32, i32))>,
    /// Where the main button went down.
    down: Option<(i32, i32)>,
}

impl Notes {
    fn new(app: &str, talk: Option<String>) -> Self {
        Self {
            app: app.into(),
            talk,
            steps: Vec::new(),
            why_not: Vec::new(),
            waiting: None,
            last_click: None,
            down: None,
        }
    }

    fn not(&mut self, why: Why) {
        if !self.why_not.contains(&why) {
            self.why_not.push(why);
        }
    }

    /// Whether what happens now is in the app that is learned. Mikuda's own
    /// windows are passed over; another app ends the hope of saving it.
    fn here(&mut self, system: &dyn System) -> bool {
        match system.front() {
            Some(front) if system.is_ours(&front) => false,
            Some(front) if front.app == self.app => true,
            Some(_) => {
                self.not(Why::OtherApp);
                false
            }
            None => false,
        }
    }

    fn keep(&mut self, step: Value) {
        let same = self.steps.iter().rev().take_while(|old| **old == step);
        if same.count() >= SAME_AT_MOST {
            self.not(Why::Same);
        } else if self.steps.len() >= routines::STEPS_AT_MOST {
            self.not(Why::TooMany);
        } else {
            self.steps.push(step);
        }
    }

    /// The last click has had time to bring its window up.
    fn settle(&mut self, system: &dyn System) {
        if let Some(step) = self.waiting.take()
            && self.here(system)
        {
            if step["name"].as_str().is_none_or(str::is_empty) {
                self.not(Why::NoName);
            } else {
                self.keep(step);
            }
        }
    }

    fn hear(&mut self, system: &dyn System, saw: Saw) {
        match saw {
            Saw::Click { button, at, held } => {
                let now = system.now();
                let near = |(x, y): (i32, i32)| {
                    (x - at.0).abs() <= SAME_PLACE && (y - at.1).abs() <= SAME_PLACE
                };
                let again = self
                    .last_click
                    .is_some_and(|(when, place)| now.saturating_sub(when) <= TWICE && near(place));
                self.last_click = Some((now, at));
                self.down = (button == "left").then_some(at);
                if again
                    && let Some(step) = &mut self.waiting
                    && step.get("button").is_none()
                    && button == "left"
                {
                    let times = step["times"].as_u64().unwrap_or(1);
                    step["times"] = json!((times + 1).min(3));
                    return;
                }
                // Its name first: the click may already change the screen.
                let name = system.name_at(at.0, at.1).unwrap_or_default();
                self.settle(system);
                let name: String = name
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(NAME_AT_MOST)
                    .collect();
                if held {
                    self.not(Why::Held);
                }
                if memory::private(&name) {
                    // Its name goes nowhere.
                    self.not(Why::Private);
                    return;
                }
                let mut step = json!({"action": "click", "name": name});
                if button != "left" {
                    step["button"] = json!(button);
                }
                self.waiting = Some(step);
            }
            Saw::Release { at } => {
                if let Some((x, y)) = self.down.take()
                    && ((x - at.0).abs() > DRAGGED || (y - at.1).abs() > DRAGGED)
                    && self.here(system)
                {
                    self.not(Why::Dragged);
                }
            }
            Saw::Typed => {
                self.settle(system);
                if self.here(system) {
                    self.not(Why::Typed);
                }
            }
            Saw::Keys(keys) => {
                self.settle(system);
                let plain = keys.to_lowercase().replace("option", "alt");
                let passed_over = self.talk.as_deref() == Some(plain.as_str())
                    || ["cmd+tab", "shift+cmd+tab", "alt+tab", "alt+shift+tab"]
                        .contains(&plain.as_str());
                if !passed_over && self.here(system) {
                    self.keep(json!({"action": "keys", "keys": keys}));
                }
            }
        }
    }
}

struct Session {
    finish: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// "Watch me", while it runs.
#[derive(Default)]
pub struct Watching(Mutex<Option<Session>>);

impl Watching {
    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn on(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|session| !session.thread.is_finished())
    }

    /// Watch the user do `request` in `app`. `over` gets what was seen, once.
    pub fn start(
        &self,
        system: Arc<dyn System>,
        guard: Arc<Guard>,
        request: &str,
        app: &str,
        over: impl FnOnce(Seen) + Send + 'static,
    ) -> Result<(), String> {
        let mut session = self.lock();
        if session.as_ref().is_some_and(|s| !s.thread.is_finished()) {
            return Err("I am watching you already. Say \"done\" first.".into());
        }
        let (out, hands) = sync_channel(1024);
        if !system.watch_me(Some(out)) {
            system.watch_me(None);
            return Err("Watching you is not built on this system yet.".into());
        }
        // Counted now, so a stop from this moment on is never missed.
        let stops = guard.stops();
        let until = system.now() + LONGEST;
        guard.set_learning(true);
        let finish = Arc::new(AtomicBool::new(false));
        let asked = finish.clone();
        let talk = crate::settings::get(&*system, "talk_key")
            .unwrap_or_else(|| crate::voice::settings::Settings::default().key)
            .to_lowercase();
        let notes = Notes::new(app, Some(talk));
        let request = request.to_owned();
        let thread = thread::spawn(move || {
            let (notes, how) = watch(&*system, &guard, &hands, notes, (stops, until), &asked);
            guard.set_learning(false);
            over(Seen {
                request,
                app: notes.app,
                steps: if how == How::Stopped {
                    Vec::new()
                } else {
                    notes.steps
                },
                why_not: notes.why_not,
                how,
            });
        });
        *session = Some(Session { finish, thread });
        Ok(())
    }

    /// The user is done: wait until what was seen was told.
    pub fn finish(&self) {
        let Some(session) = self.lock().take() else {
            return;
        };
        session.finish.store(true, Ordering::Relaxed);
        let _ = session.thread.join();
    }
}

/// Until the user is done, stops, or the time is up.
fn watch(
    system: &dyn System,
    guard: &Guard,
    hands: &Receiver<Saw>,
    mut notes: Notes,
    (stops, until): (u64, Duration),
    finish: &AtomicBool,
) -> (Notes, How) {
    let how = loop {
        if guard.stops() != stops {
            break How::Stopped;
        }
        if finish.load(Ordering::Relaxed) {
            break How::Done;
        }
        if system.now() >= until {
            break How::TimeUp;
        }
        match hands.recv_timeout(SETTLES) {
            Ok(saw) => notes.hear(system, saw),
            Err(RecvTimeoutError::Timeout) => notes.settle(system),
            Err(RecvTimeoutError::Disconnected) => break How::Done,
        }
    };
    // No more comes after this; what came before is still read.
    system.watch_me(None);
    if how != How::Stopped {
        while let Ok(saw) = hands.try_recv() {
            notes.hear(system, saw);
        }
        notes.settle(system);
    }
    (notes, how)
}

/// The start of the heading of every part that was read from an app.
pub const MENU: &str = "## Menu: ";
/// Most of one part, so that a few fit in one request.
const PART_AT_MOST: usize = 1_400;
/// Most of a guide that menus may fill. The rest is for the user.
const MENUS_AT_MOST: usize = 9_000;

/// Menus that list the user's own things: files, pages, windows, people.
fn personal(name: &str) -> bool {
    let name = name.to_lowercase();
    ["recent", "history", "bookmark", "favorite", "favourite"]
        .iter()
        .any(|word| name.contains(word))
        || ["window", "windows", "services", "profiles", "people", "tab"].contains(&name.as_str())
}

/// A name that looks like a file or a place, not a command.
fn a_file(name: &str) -> bool {
    name.contains(['/', '\\', '@'])
        || name
            .trim_end_matches('…')
            .rsplit_once('.')
            .is_some_and(|(before, end)| {
                !before.is_empty()
                    && (2..=5).contains(&end.len())
                    && end.chars().all(|c| c.is_ascii_alphanumeric())
                    && end.chars().any(|c| c.is_ascii_alphabetic())
            })
}

fn tidy(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect()
}

/// The commands as parts of a guide, one for each menu, and how many there
/// are. Names are content: each stays on one line of its own.
pub fn guide_of(commands: &[Command]) -> (String, usize) {
    // (menu, line, has keys)
    let mut lines: Vec<(String, String, bool)> = Vec::new();
    for command in commands {
        let path: Vec<String> = command.path.iter().map(|name| tidy(name)).collect();
        let Some((menu, inside)) = path.split_first() else {
            continue;
        };
        if menu.is_empty()
            || inside.is_empty()
            || path
                .iter()
                .any(|name| personal(name) || a_file(name) || memory::private(name))
        {
            continue;
        }
        let mut line = format!("- {}", inside.join(" > "));
        if let Some(keys) = &command.keys {
            line += &format!(": {keys}");
        }
        let line = (menu.clone(), line, command.keys.is_some());
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    // Too many: what has no shortcut goes first, from the end.
    let size = |line: &(String, String, bool)| line.1.chars().count() + 1;
    let mut all: usize = lines.iter().map(size).sum();
    for keys in [false, true] {
        let mut at = lines.len();
        while all > MENUS_AT_MOST && at > 0 {
            at -= 1;
            if lines[at].2 == keys {
                all -= size(&lines.remove(at));
            }
        }
    }
    let (mut text, mut menu, mut used, mut part) = (String::new(), None, 0, 1);
    for line in &lines {
        let new = menu != Some(&line.0);
        if new || used + size(line) > PART_AT_MOST {
            part = if new { 1 } else { part + 1 };
            menu = Some(&line.0);
            used = 0;
            text += &match part {
                1 => format!("\n{MENU}{}\n", line.0),
                n => format!("\n{MENU}{} ({n})\n", line.0),
            };
        }
        used += size(line);
        text += &line.1;
        text.push('\n');
    }
    (text.trim().to_string(), lines.len())
}

/// Where menus cannot be read: the buttons and menus that show now. Never in
/// a browser, where a page's own names would come with them.
pub fn from_things(app: &str, things: &[Thing]) -> Vec<Command> {
    if trail::BROWSERS.contains(&app.to_lowercase().as_str()) {
        return Vec::new();
    }
    things
        .iter()
        .filter(|thing| matches!(thing.kind, "button" | "menu item"))
        .filter(|thing| !thing.name.trim().is_empty())
        .map(|thing| Command {
            path: vec!["On screen".into(), thing.name.clone()],
            keys: thing.keys.clone(),
        })
        .collect()
}

/// Whether a program or window is the one the user named.
pub fn is_named(app: &str, name: &str) -> bool {
    let app = crate::skills::plain_app(app);
    let name = crate::skills::plain_app(name);
    app == name || app.strip_suffix(".exe") == Some(&name) || {
        // "chrome" for "google chrome", but never a part of a word.
        name.len() >= 3 && app.split([' ', '-', '_']).any(|word| word == name)
    }
}

#[cfg(test)]
mod tests;
