//! The last tasks, kept in Mikuda's own folder on this PC so the window can
//! show them. Never sent anywhere. The Clear button and "forget everything"
//! delete the file. Each line carries a check made from itself and the line
//! before it (`safety.md` 12r).

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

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
    /// What went to an AI for it, in a few words. Empty in tasks kept before.
    pub sent: String,
    /// The check of this line, and that of the line before it.
    sum: String,
    before: String,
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
            sent: String::new(),
            sum: String::new(),
            before: String::new(),
        }
    }

    pub fn with_sent(mut self, sent: &str) -> Self {
        self.sent = cut(sent, 120);
        self
    }

    /// The check of this line. A field that is not there counts for nothing,
    /// so a field added later changes no old line. That it was undone is not
    /// in it: the undo has a line of its own.
    fn check(&self) -> String {
        let mut facts = self.to_json();
        if let Some(facts) = facts.as_object_mut() {
            for own in ["undone", "sum", "before"] {
                facts.remove(own);
            }
            facts.retain(|_, value| {
                !(value.is_null()
                    || value.as_str() == Some("")
                    || value.as_array().is_some_and(Vec::is_empty))
            });
        }
        Sha256::digest(format!("{}\n{facts}", self.before))
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Put it behind the line with this check.
    fn seal(&mut self, before: &str) {
        self.before = before.into();
        self.sum = self.check();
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
            "sent": self.sent,
            "sum": self.sum,
            "before": self.before,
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
                sent: cut(&text("sent").unwrap_or_default(), 120),
                sum: cut(&text("sum").unwrap_or_default(), 64),
                before: cut(&text("before").unwrap_or_default(), 64),
            }
            .with_steps(steps),
        )
    }
}

/// The kept tasks, and the checks at both ends of them.
#[derive(Default)]
struct Kept {
    list: Vec<Entry>,
    /// What the first line stands behind, and the check of the last one.
    first: String,
    last: String,
}

impl Kept {
    /// From the file. A line that cannot be read is left out, and the check
    /// of the next one shows it. A file from before there were checks gets
    /// them now, once.
    fn read(text: &str) -> Self {
        let mut kept = Self::default();
        let head = head(text);
        kept.list = text.lines().filter_map(entry).collect();
        if let Some((first, last)) = &head {
            kept.first.clone_from(first);
            kept.last.clone_from(last);
        } else if kept.list.iter().all(|entry| entry.sum.is_empty()) {
            for entry in &mut kept.list {
                entry.seal(&kept.last);
                kept.last.clone_from(&entry.sum);
            }
        }
        kept.trim();
        kept
    }

    fn trim(&mut self) {
        let extra = self.list.len().saturating_sub(KEPT_AT_MOST);
        if extra > 0 {
            self.list.drain(..extra);
            self.first.clone_from(&self.list[0].before);
        }
    }

    fn written(&self) -> String {
        let head = json!({"check": 1, "first": self.first, "last": self.last});
        std::iter::once(head)
            .chain(self.list.iter().map(Entry::to_json))
            .map(|line| line.to_string() + "\n")
            .collect()
    }
}

/// The first line of the file: the checks at both ends.
fn head(text: &str) -> Option<(String, String)> {
    let value: Value = serde_json::from_str(text.lines().next()?).ok()?;
    value.get("check")?;
    let text = |name: &str| value.get(name)?.as_str().map(str::to_owned);
    Some((text("first")?, text("last")?))
}

fn entry(line: &str) -> Option<Entry> {
    Entry::from_json(&serde_json::from_str(line).ok()?)
}

/// What a look at the checks found.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub count: usize,
    /// What is wrong, in plain words. Empty when every line fits.
    pub wrong: Vec<String>,
}

/// Most things told about one file.
const WRONG_AT_MOST: usize = 10;

fn checked(text: &str) -> Checked {
    let mut wrong = Vec::new();
    let head = head(text);
    let mut before = head.as_ref().map(|(first, _)| first.clone());
    if head.is_none() && !text.trim().is_empty() {
        wrong.push("The line at the top, which holds the check, is missing.".to_string());
    }
    let mut count = 0;
    for line in text.lines().skip(usize::from(head.is_some())) {
        let Some(entry) = entry(line) else {
            wrong.push("A line cannot be read.".into());
            continue;
        };
        count += 1;
        let name = format!("\"{}\"", cut(&entry.request, 60));
        if before.as_ref().is_some_and(|sum| *sum != entry.before) {
            wrong.push(format!(
                "Before {name}, something was taken out, put in or moved."
            ));
        }
        if entry.sum != entry.check() {
            wrong.push(format!("{name} was changed."));
        }
        before = Some(entry.sum);
    }
    if let (Some((_, last)), Some(before)) = (head, before)
        && last != before
    {
        wrong.push("The newest lines are missing.".into());
    }
    wrong.truncate(WRONG_AT_MOST);
    Checked { count, wrong }
}

impl Checked {
    /// For the bar and the window.
    pub fn in_words(&self) -> String {
        match (self.count, &*self.wrong) {
            (0, []) => "Your history is empty.".into(),
            (count, []) => format!("All {count} lines of your history are as I wrote them."),
            (_, wrong) => format!(
                "Your history was changed by something else. {}",
                wrong.join(" ")
            ),
        }
    }
}

/// The kept tasks, and their file.
pub struct History {
    file: Option<PathBuf>,
    list: Mutex<Kept>,
    /// The task whose Undo the user clicked, until the worker takes it.
    wanted: Mutex<Option<String>>,
}

impl History {
    /// With the kept ones, if the system has a place for them. A line that
    /// cannot be read is left out.
    pub fn new(system: &dyn System) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let text = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default();
        let old = !text.trim().is_empty() && head(&text).is_none();
        let kept = Kept::read(&text);
        // Only a file with no checks at all gets them.
        if old
            && kept.list.last().is_some_and(|entry| entry.sum == kept.last)
            && let Some(file) = &file
        {
            let _ = settings::write_safely(file, &kept.written());
        }
        Self {
            file,
            list: Mutex::new(kept),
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

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, kept: &Kept) {
        let Some(file) = &self.file else { return };
        if kept.list.is_empty() {
            // Cleared: no file is left behind.
            let _ = std::fs::remove_file(file);
            return;
        }
        // Not saved only means it is not there next time.
        let _ = settings::write_safely(file, &kept.written());
    }

    pub fn add(&self, mut entry: Entry) {
        let mut kept = self.lock();
        entry.seal(&kept.last);
        kept.last.clone_from(&entry.sum);
        kept.list.push(entry);
        kept.trim();
        self.save(&kept);
    }

    /// Whether every line is as Mikuda wrote it. Reads the file itself.
    pub fn check(&self) -> Checked {
        let _kept = self.lock();
        let text = self
            .file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default();
        checked(&text)
    }

    /// Newest first.
    pub fn all(&self) -> Vec<Entry> {
        self.lock().list.iter().rev().cloned().collect()
    }

    pub fn count(&self) -> usize {
        self.lock().list.len()
    }

    /// Forget them all, and delete the file. Gives how many there were.
    pub fn clear(&self) -> usize {
        let mut kept = self.lock();
        let count = kept.list.len();
        *kept = Kept::default();
        self.save(&kept);
        count
    }

    /// The task with this name.
    pub fn find(&self, id: &str) -> Option<Entry> {
        if id.is_empty() {
            return None;
        }
        let kept = self.lock();
        kept.list.iter().find(|entry| entry.id == id).cloned()
    }

    /// Whether undoing a task needs the copies in the folder of this name.
    pub fn undo_needs(&self, name: &str) -> bool {
        self.lock().list.iter().any(|entry| {
            let undo = entry.undo.as_ref().filter(|_| !entry.undone);
            undo.is_some_and(|undo| undo.to_json().to_string().contains(name))
        })
    }

    /// Mark a task as undone, so its Undo button goes.
    pub fn mark_undone(&self, id: &str) {
        let mut kept = self.lock();
        if let Some(entry) = kept.list.iter_mut().find(|entry| entry.id == id) {
            entry.undone = true;
            self.save(&kept);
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

/// "Check my history", as the whole request.
pub fn check_asked(request: &str) -> bool {
    let words = crate::instant::words::words(request);
    matches!(
        &*words,
        "check my history" | "check the history" | "check history" | "is my history right"
    )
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
    fn a_changed_or_missing_line_is_found() {
        let (dir, desk) = folder();
        let file = dir.path().join(FILE);
        let history = History::new(&desk);
        assert_eq!(history.check().in_words(), "Your history is empty.");
        for name in ["one", "two", "three", "four"] {
            history.add(
                Entry::new(name, "done", "claude", "finished", 1)
                    .with_steps(vec!["Clicked Next".into()])
                    .with_sent("Words, to Claude"),
            );
        }
        let id = history.all()[0].id.clone();
        history.mark_undone(&id);
        assert!(history.check().wrong.is_empty());
        let good = std::fs::read_to_string(&file).unwrap();
        let without = |gone: usize| -> String {
            let kept = good.lines().enumerate().filter(|(at, _)| *at != gone);
            kept.map(|(_, line)| format!("{line}\n")).collect()
        };
        for (text, says) in [
            (
                good.replacen("Clicked Next", "Clicked Buy", 1),
                "\"one\" was changed",
            ),
            (without(2), "Before \"three\""),
            (without(1), "Before \"two\""),
            (without(4), "newest lines are missing"),
            (without(0), "at the top"),
        ] {
            std::fs::write(&file, &text).unwrap();
            let told = History::new(&desk).check().in_words();
            assert!(told.contains(says), "{told}");
            // Going on does not hide it.
            let again = History::new(&desk);
            again.add(Entry::new("five", "", "instant", "finished", 1));
            let told = again.check();
            assert!(!told.wrong.is_empty(), "{says}: {told:?}");
        }
    }

    #[test]
    fn a_history_from_before_the_checks_gets_them_once() {
        let (dir, desk) = folder();
        let old = "{\"at\": 1, \"request\": \"a\"}\n{\"at\": 2, \"request\": \"b\"}\n";
        std::fs::write(dir.path().join(FILE), old).unwrap();
        let told = History::new(&desk).check();
        assert_eq!((told.count, told.wrong.len()), (2, 0));
    }

    #[test]
    fn only_forget_everything_deletes_it() {
        assert!(forget_everything("Mikuda, forget everything!"));
        assert!(!forget_everything("forget that"));
        assert!(!forget_everything("forget everything in this file"));
    }
}
