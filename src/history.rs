//! The last tasks, kept in Mikuda's own folder on this PC so the window can
//! show them. Never sent anywhere. The Clear button and "forget everything"
//! delete the file.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::{instant::actions::Undone, settings, system::System};

/// Sent by the window, in place of a request, when the user clicked Undo on
/// a task. It cannot be typed or said: the window takes such marks out of
/// typed text. It does something only while the window has asked for it.
pub const UNDO_MARK: &str = "\u{1}undo from history";

const FILE: &str = "history.jsonl";
/// Most tasks kept. The oldest goes first.
pub const KEPT_AT_MOST: usize = 200;
/// Longest text kept for a request or an answer.
const LONGEST: usize = 2000;
/// Most steps kept for one task.
const STEPS_AT_MOST: usize = 60;

/// One task, as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Seconds since 1970.
    pub at: u64,
    pub request: String,
    pub answer: String,
    /// The brain, or "instant", "direct" or "saved steps".
    pub brain: String,
    /// "finished", "stopped" and the like.
    pub how: String,
    pub took_ms: u64,
    /// How much AI it used, in a few words. Empty in tasks kept before.
    pub used: String,
    /// What was done on the screen, in order.
    pub steps: Vec<String>,
    /// Its own name, for the Undo button. Empty in tasks kept before.
    pub id: String,
    /// How to take back what it did to files.
    pub undo: Option<Undone>,
    /// It was undone from the history.
    pub undone: bool,
}

fn new_id() -> String {
    let mut bytes = [0_u8; 8];
    // With no random numbers the task simply cannot be found to undo.
    let _ = getrandom::fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

impl Entry {
    /// Now, with each text cut to a sane length.
    pub fn new(request: &str, answer: &str, brain: &str, how: &str, took_ms: u64) -> Self {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Self {
            at,
            request: cut(request, LONGEST),
            answer: cut(answer, LONGEST),
            brain: cut(brain, 60),
            how: cut(how, 60),
            took_ms,
            used: String::new(),
            steps: Vec::new(),
            id: new_id(),
            undo: None,
            undone: false,
        }
    }

    pub fn with_undo(mut self, undo: Option<Undone>) -> Self {
        self.undo = undo;
        self
    }

    pub fn with_used(mut self, used: String) -> Self {
        self.used = used;
        self
    }

    /// Whether the Undo button may show.
    pub fn can_undo(&self) -> bool {
        self.undo.is_some() && !self.undone && !self.id.is_empty()
    }

    pub fn with_steps(mut self, steps: Vec<String>) -> Self {
        self.steps = steps
            .iter()
            .take(STEPS_AT_MOST)
            .map(|step| cut(step, 300))
            .collect();
        self
    }

    pub fn to_json(&self) -> Value {
        json!({
            "at": self.at,
            "request": self.request,
            "answer": self.answer,
            "brain": self.brain,
            "how": self.how,
            "took_ms": self.took_ms,
            "used": self.used,
            "steps": self.steps,
            "id": self.id,
            "undo": self.undo.as_ref().map(Undone::to_json),
            "undone": self.undone,
        })
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value.get(name)?.as_str().map(str::to_owned);
        let steps = value
            .get("steps")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Some(
            Self {
                at: value.get("at")?.as_u64()?,
                request: cut(&text("request")?, LONGEST),
                answer: cut(&text("answer").unwrap_or_default(), LONGEST),
                brain: cut(&text("brain").unwrap_or_default(), 60),
                how: cut(&text("how").unwrap_or_default(), 60),
                took_ms: value.get("took_ms").and_then(Value::as_u64).unwrap_or(0),
                used: cut(&text("used").unwrap_or_default(), 60),
                steps: Vec::new(),
                id: cut(&text("id").unwrap_or_default(), 40),
                undo: value.get("undo").and_then(Undone::from_json),
                undone: value.get("undone").and_then(Value::as_bool) == Some(true),
            }
            .with_steps(steps),
        )
    }
}

/// The kept tasks, and their file.
pub struct History {
    file: Option<PathBuf>,
    list: Mutex<Vec<Entry>>,
    /// The task whose Undo the user clicked, until the worker takes it.
    wanted: Mutex<Option<String>>,
}

impl History {
    /// With the kept ones, if the system has a place for them. A line that
    /// cannot be read is left out.
    pub fn new(system: &dyn System) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let mut list: Vec<Entry> = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|value| Entry::from_json(&value))
            .collect();
        let extra = list.len().saturating_sub(KEPT_AT_MOST);
        list.drain(..extra);
        Self {
            file,
            list: Mutex::new(list),
            wanted: Mutex::default(),
        }
    }

    /// Kept nowhere, for a test.
    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            file: None,
            list: Mutex::default(),
            wanted: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &[Entry]) {
        let Some(file) = &self.file else { return };
        if list.is_empty() {
            // Cleared: no file is left behind.
            let _ = std::fs::remove_file(file);
            return;
        }
        let text: String = list
            .iter()
            .map(|entry| entry.to_json().to_string() + "\n")
            .collect();
        // Not saved only means it is not there next time.
        let _ = settings::write_safely(file, &text);
    }

    pub fn add(&self, entry: Entry) {
        let mut list = self.lock();
        list.push(entry);
        let extra = list.len().saturating_sub(KEPT_AT_MOST);
        list.drain(..extra);
        self.save(&list);
    }

    /// Newest first.
    pub fn all(&self) -> Vec<Entry> {
        self.lock().iter().rev().cloned().collect()
    }

    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Forget them all, and delete the file. Gives how many there were.
    pub fn clear(&self) -> usize {
        let mut list = self.lock();
        let count = list.len();
        list.clear();
        self.save(&list);
        count
    }

    /// The task with this name.
    pub fn find(&self, id: &str) -> Option<Entry> {
        if id.is_empty() {
            return None;
        }
        self.lock().iter().find(|entry| entry.id == id).cloned()
    }

    /// Whether undoing a task needs the copies in the folder of this name.
    pub fn undo_needs(&self, name: &str) -> bool {
        self.lock().iter().any(|entry| {
            let undo = entry.undo.as_ref().filter(|_| !entry.undone);
            undo.is_some_and(|undo| undo.to_json().to_string().contains(name))
        })
    }

    /// Mark a task as undone, so its Undo button goes.
    pub fn mark_undone(&self, id: &str) {
        let mut list = self.lock();
        if let Some(entry) = list.iter_mut().find(|entry| entry.id == id) {
            entry.undone = true;
            self.save(&list);
        }
    }

    fn wanted(&self) -> MutexGuard<'_, Option<String>> {
        self.wanted.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The user clicked Undo on this task.
    pub fn want_undo(&self, id: &str) {
        *self.wanted() = Some(id.to_owned());
    }

    /// The task to undo, once.
    pub fn take_wanted(&self) -> Option<String> {
        self.wanted().take()
    }
}

/// "Forget everything", as the whole request: it deletes the history too.
pub fn forget_everything(request: &str) -> bool {
    let words: String = request
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.strip_prefix("mikuda ").unwrap_or(&words);
    words == "forget everything"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn folder() -> (tempfile::TempDir, Pretend) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_path_buf());
        (dir, desk)
    }

    #[test]
    fn kept_newest_first_and_there_after_a_restart() {
        let (_dir, desk) = folder();
        let history = History::new(&desk);
        history.add(Entry::new(
            "open notepad",
            "Opened.",
            "instant",
            "finished",
            300,
        ));
        history.add(
            Entry::new("save it", "Saved.", "claude", "finished", 4200)
                .with_steps(vec!["Pressed Ctrl+S".into()]),
        );
        let again = History::new(&desk);
        let all = again.all();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].request, "save it");
        assert_eq!(all[0].steps, ["Pressed Ctrl+S"]);
        assert_eq!(all[1].brain, "instant");
    }

    #[test]
    fn only_the_last_200_are_kept() {
        let (_dir, desk) = folder();
        let history = History::new(&desk);
        for n in 0..KEPT_AT_MOST + 5 {
            history.add(Entry::new(&format!("task {n}"), "", "local", "finished", 1));
        }
        let again = History::new(&desk);
        assert_eq!(again.count(), KEPT_AT_MOST);
        assert_eq!(again.all()[0].request, format!("task {}", KEPT_AT_MOST + 4));
        assert_eq!(again.all().last().unwrap().request, "task 5");
    }

    #[test]
    fn clear_deletes_the_file() {
        let (dir, desk) = folder();
        let history = History::new(&desk);
        history.add(Entry::new("a", "b", "claude", "finished", 1));
        assert!(dir.path().join(FILE).exists());
        assert_eq!(history.clear(), 1);
        assert!(!dir.path().join(FILE).exists());
        assert_eq!(History::new(&desk).count(), 0);
    }

    #[test]
    fn broken_lines_and_long_text_are_handled() {
        let (dir, desk) = folder();
        let long = "x".repeat(5000);
        std::fs::write(
            dir.path().join(FILE),
            format!(
                "nonsense\n{}\n{{\"request\":\"no time\"}}\n",
                json!({"at": 1, "request": long, "steps": ["a", 3]})
            ),
        )
        .unwrap();
        let all = History::new(&desk).all();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].request.chars().count(), LONGEST);
        assert_eq!(all[0].steps, ["a"]);
    }

    #[test]
    fn only_forget_everything_deletes_it() {
        assert!(forget_everything("Mikuda, forget everything!"));
        assert!(!forget_everything("forget that"));
        assert!(!forget_everything("forget everything in this file"));
    }
}
