//! Saved steps: after a brain did a request well in an app, the steps that
//! worked are kept, so the same request in the same app is done next time with
//! no brain. A readable file the user may read, change or delete.
//!
//! Only keys, clicks by name, opening a website or an app, and waiting are
//! kept. Typed or pasted text never is: when it was a piece of the request, a
//! blank stands in its place (see `blanks`); any other request that typed is
//! not saved.
//! Each step is kept as the brain's own `steps` tool takes it, so a replay is
//! read and checked exactly like a brain's request, and every safety rule
//! runs again.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

use serde_json::{Value, json};

use crate::{blanks, instant::direct, settings, system::System};

const FILE: &str = "saved-steps.json";
/// Most routines kept. The oldest goes first.
const KEPT_AT_MOST: usize = 100;
/// It is forgotten after this many failures in a row.
const FAILS_AT_MOST: u32 = 2;
/// Most steps in one routine.
pub const STEPS_AT_MOST: usize = 30;
/// What a saved step may do.
const ALLOWED: [&str; 5] = ["keys", "click", "website", "app", "wait"];

/// The steps that did one request in one app.
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    /// The app in front when it began, in small letters.
    pub app: String,
    /// The request's words, in small letters. With blanks, such as "make a
    /// frame {1 number} by {2 number}", when its values may change.
    pub request: String,
    /// Each as the `steps` tool takes it.
    pub steps: Vec<Value>,
    /// How often it worked.
    pub worked: u32,
    /// How often it failed since it last worked.
    pub failed: u32,
    /// The skill whose file it came with. It works only while that one is
    /// on. `None` for the user's own.
    pub skill: Option<String>,
}

/// The request's words, as a routine is found by them.
pub fn key(request: &str) -> String {
    let words = direct::plain_words(request);
    let start = usize::from(words.first().is_some_and(|w| w == "mikuda"));
    words[start..].join(" ")
}

/// Whether a step that types nothing may be saved and replayed.
pub fn allowed(step: &Value) -> bool {
    let Some(object) = step.as_object() else {
        return false;
    };
    let what = object.get("action").and_then(Value::as_str);
    what.is_some_and(|what| ALLOWED.contains(&what))
        // A click is found by its name, never at a place.
        && !object.contains_key("x")
        && !object.contains_key("y")
        && !object.contains_key("text")
}

/// The same, or a step that types one blank of this request.
fn fits(request: &str, step: &Value) -> bool {
    if !blanks::types(step) {
        return allowed(step);
    }
    let known = |object: &serde_json::Map<String, Value>| {
        object
            .keys()
            .all(|key| matches!(key.as_str(), "action" | "text" | "expect"))
    };
    step.as_object().is_some_and(known)
        && step["text"]
            .as_str()
            .is_some_and(|text| blanks::typed_fine(request, text))
}

impl Routine {
    /// Made only if it keeps the rules. What came from the request becomes a
    /// blank.
    fn checked(app: &str, request: &str, steps: Vec<Value>) -> Option<Self> {
        let (pattern, steps) = match blanks::cut(request, &steps) {
            Some(cut) => cut,
            // Nothing typed: the very same request can still have them.
            None if !steps.iter().any(blanks::types) => (None, steps),
            None => return None,
        };
        let routine = Self {
            app: app.to_lowercase(),
            request: pattern.unwrap_or_else(|| key(request)),
            steps,
            worked: 0,
            failed: 0,
            skill: None,
        };
        let fine = !routine.request.is_empty()
            && !routine.steps.is_empty()
            && routine.steps.len() <= STEPS_AT_MOST
            && routine
                .steps
                .iter()
                .all(|step| fits(&routine.request, step));
        fine.then_some(routine)
    }

    /// Whether it is the one stored under this request.
    fn is(&self, app: &str, request: &str, skill: Option<&str>) -> bool {
        self.skill.as_deref() == skill
            && self.app == app.to_lowercase()
            && (self.request == request
                || !blanks::has(&self.request) && self.request == key(request))
    }

    fn to_json(&self) -> Value {
        let mut all = json!({
            "app": self.app,
            "request": self.request,
            "steps": self.steps,
            "worked": self.worked,
            "failed": self.failed,
        });
        if let Some(skill) = &self.skill {
            all["skill"] = json!(skill);
        }
        all
    }

    /// Steps that were only shown, to do them once. Never stored.
    pub fn shown(request: &str, steps: Vec<Value>) -> Self {
        Self {
            app: String::new(),
            request: request.into(),
            steps,
            worked: 0,
            failed: 0,
            skill: None,
        }
    }

    /// As one that was never used, of no skill.
    pub fn fresh(self) -> Self {
        Self {
            worked: 0,
            failed: 0,
            skill: None,
            ..self
        }
    }

    /// Read one, if it keeps the rules.
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value.get(name)?.as_str().map(str::to_lowercase);
        let count = |name: &str| {
            let count = value.get(name).and_then(Value::as_u64).unwrap_or(0);
            u32::try_from(count).unwrap_or(u32::MAX)
        };
        let steps = value.get("steps")?.as_array()?.clone();
        let request = text("request")?;
        let request = if blanks::has(&request) {
            request
        } else {
            key(&request)
        };
        let fine = !steps.is_empty()
            && steps.len() <= STEPS_AT_MOST
            && steps.iter().all(|step| fits(&request, step));
        if !fine {
            return None;
        }
        Some(Self {
            app: text("app")?,
            request,
            steps,
            worked: count("worked"),
            failed: count("failed"),
            skill: value.get("skill").and_then(Value::as_str).map(Into::into),
        })
    }
}

/// All saved routines, and their file.
pub struct Routines {
    file: Option<PathBuf>,
    list: Mutex<Vec<Routine>>,
    /// The last steps that worked, kept only after a click on Keep
    /// (`safety.md` 12f). Never written to disk while they wait.
    waiting: Mutex<Option<Routine>>,
}

impl Routines {
    /// With the saved ones, if the system has a place for them. A file that
    /// cannot be read counts as empty; a routine that breaks the rules is left
    /// out.
    pub fn new(system: &dyn System) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let list = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Routine::from_json)
            .collect();
        Self {
            file,
            list: Mutex::new(list),
            waiting: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Routine>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &[Routine]) {
        let Some(file) = &self.file else { return };
        let all: Vec<Value> = list.iter().map(Routine::to_json).collect();
        let text = serde_json::to_string_pretty(&all).unwrap_or_default();
        // Not saved only means it is not there next time.
        let _ = settings::write_safely(file, &text);
    }

    /// The routine for this request in this app, of the user's own.
    #[cfg(test)]
    pub fn find(&self, app: &str, request: &str) -> Option<Routine> {
        self.find_with(app, request, |_| false)
    }

    /// The routine for this request in this app, its blanks filled from the
    /// request. The user's own come before those of the skills that are on.
    pub fn find_with(
        &self,
        app: &str,
        request: &str,
        on: impl Fn(&str) -> bool,
    ) -> Option<Routine> {
        self.of(app, request, |skill| skill.is_none())
            .or_else(|| self.of(app, request, |skill| skill.is_some_and(&on)))
    }

    /// The very same words come first, then the one with most words in
    /// common.
    fn of(
        &self,
        app: &str,
        request: &str,
        whose: impl Fn(Option<&str>) -> bool,
    ) -> Option<Routine> {
        let (app, words) = (app.to_lowercase(), key(request));
        let list = self.lock();
        let here = || {
            list.iter()
                .filter(|routine| routine.app == app && whose(routine.skill.as_deref()))
        };
        if let Some(same) = here().find(|routine| routine.request == words) {
            return Some(same.clone());
        }
        here()
            .filter_map(|routine| {
                let steps = blanks::filled(&routine.request, &routine.steps, request)?;
                Some(Routine {
                    steps,
                    ..routine.clone()
                })
            })
            .max_by_key(|routine| blanks::plain_count(&routine.request))
    }

    /// Keep it, in place of an older one for the same request and app. False
    /// if it breaks the rules. Only tests keep without Keep.
    #[cfg(test)]
    pub fn keep(&self, app: &str, request: &str, steps: Vec<Value>) -> bool {
        match Routine::checked(app, request, steps) {
            Some(routine) => {
                self.store(routine);
                true
            }
            None => false,
        }
    }

    /// Offer the steps that just worked: they wait for a click on Keep, in
    /// place of any older offer. False if they break the rules.
    pub fn offer(&self, app: &str, request: &str, steps: Vec<Value>) -> bool {
        let Some(routine) = Routine::checked(app, request, steps) else {
            return false;
        };
        *self.waiting_lock() = Some(routine);
        true
    }

    /// The user clicked Keep: the waiting steps are kept. None if nothing
    /// waits.
    pub fn keep_waiting(&self) -> Option<Routine> {
        let routine = self.waiting_lock().take()?;
        self.store(routine.clone());
        Some(routine)
    }

    /// The user said no, or the offer is old. True if one was waiting.
    pub fn drop_waiting(&self) -> bool {
        self.waiting_lock().take().is_some()
    }

    /// The steps waiting for Keep.
    pub fn waiting(&self) -> Option<Routine> {
        self.waiting_lock().clone()
    }

    fn waiting_lock(&self) -> MutexGuard<'_, Option<Routine>> {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn store(&self, routine: Routine) {
        let mut list = self.lock();
        list.retain(|old| !old.is(&routine.app, &routine.request, None));
        list.push(routine);
        if list.len() > KEPT_AT_MOST {
            list.remove(0);
        }
        self.save(&list);
    }

    /// Whether so many more can be kept without losing one.
    pub fn room_for(&self, more: usize) -> bool {
        self.count() + more <= KEPT_AT_MOST
    }

    /// Keep the steps that came with a skill's file.
    pub fn add_for(&self, skill: &str, theirs: Vec<Routine>) {
        let mut list = self.lock();
        list.extend(theirs.into_iter().map(|routine| Routine {
            skill: Some(skill.into()),
            ..routine
        }));
        self.save(&list);
    }

    /// That skill was deleted: what came with it goes too.
    pub fn drop_skill(&self, skill: &str) {
        let mut list = self.lock();
        list.retain(|old| old.skill.as_deref() != Some(skill));
        self.save(&list);
    }

    /// Note how a replay went. One that fails twice in a row is forgotten:
    /// the app has changed, and nobody kept a better way.
    pub fn went(&self, routine: &Routine, well: bool) {
        let mut list = self.lock();
        for old in list.iter_mut() {
            if old.is(&routine.app, &routine.request, routine.skill.as_deref()) {
                if well {
                    old.worked = old.worked.saturating_add(1);
                    old.failed = 0;
                } else {
                    old.failed += 1;
                }
            }
        }
        list.retain(|old| old.failed < FAILS_AT_MOST);
        self.save(&list);
    }

    /// The user forgets it, or it is of no use any more.
    pub fn drop_one(&self, app: &str, request: &str, skill: Option<&str>) {
        let mut list = self.lock();
        list.retain(|old| !old.is(app, request, skill));
        self.save(&list);
    }

    /// None kept, for a test.
    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            file: None,
            list: Mutex::default(),
            waiting: Mutex::default(),
        }
    }

    /// All of them, oldest first.
    pub fn all(&self) -> Vec<Routine> {
        self.lock().clone()
    }

    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Forget them all. Gives how many there were.
    pub fn clear(&self) -> usize {
        self.drop_waiting();
        let mut list = self.lock();
        let count = list.len();
        list.clear();
        self.save(&list);
        count
    }
}

/// "Forget the saved steps" and the like, as the whole request.
pub fn forget_all(request: &str) -> bool {
    matches!(
        key(request).as_str(),
        "forget saved steps"
            | "forget the saved steps"
            | "forget all saved steps"
            | "delete saved steps"
            | "delete the saved steps"
            | "delete all saved steps"
            | "forget routines"
            | "forget the routines"
            | "delete routines"
            | "delete the routines"
    )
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

    fn steps() -> Vec<Value> {
        vec![
            json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
            json!({"action": "click", "name": "Export", "expect": "Export As"}),
        ]
    }

    #[test]
    fn kept_found_by_app_and_words_and_there_after_a_restart() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        assert!(routines.keep("Photoshop", "Mikuda, export this as PNG!", steps()));
        let found = routines.find("photoshop", "export this as png").unwrap();
        assert_eq!(found.steps, steps());
        assert!(routines.find("figma", "export this as png").is_none());
        assert!(routines.find("photoshop", "export this as jpg").is_none());
        // Read again, as after a restart.
        let again = Routines::new(&desk);
        assert_eq!(again.find("photoshop", "export this as png"), Some(found));
        // The same request again replaces it.
        assert!(again.keep("photoshop", "export this as png", steps()[..1].to_vec()));
        assert_eq!(
            again
                .find("photoshop", "export this as png")
                .unwrap()
                .steps
                .len(),
            1
        );
        again.drop_one("photoshop", "export this as png", None);
        assert!(again.find("photoshop", "export this as png").is_none());
    }

    #[test]
    fn it_counts_what_worked_and_forgets_after_two_failures_in_a_row() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        assert!(routines.keep("figma", "export it", steps()));
        let now = || Routines::new(&desk).find("figma", "export it");
        let routine = routines.find("Figma", "Export it!").unwrap();
        routines.went(&routine, true);
        routines.went(&routine, false);
        assert_eq!(now().map(|one| (one.worked, one.failed)), Some((1, 1)));
        // It worked again, so the failure is forgiven.
        routines.went(&routine, true);
        routines.went(&routine, false);
        assert_eq!(now().map(|one| (one.worked, one.failed)), Some((2, 1)));
        routines.went(&routine, false);
        assert_eq!(now(), None);
    }

    #[test]
    fn typed_text_and_places_are_never_kept() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        for bad in [
            json!({"action": "type", "text": "my password"}),
            json!({"action": "paste", "text": "private"}),
            json!({"action": "click", "x": 0.5, "y": 0.5, "name": "Save"}),
            json!({"action": "drag", "name": "x"}),
            json!("keys"),
        ] {
            let mut list = steps();
            list.push(bad.clone());
            assert!(!routines.keep("notepad", "save it", list), "{bad}");
        }
        assert!(!routines.keep("notepad", "save it", Vec::new()));
        assert!(!routines.keep("notepad", "save it", vec![steps()[0].clone(); 31]));
        // A file changed by hand is read by the same rules.
        let file = desk.world().folder.clone().unwrap().join(FILE);
        std::fs::write(
            &file,
            json!([
                {"app": "notepad", "request": "a", "steps": [{"action": "type", "text": "x"}]},
                {"app": "notepad", "request": "b", "steps": [{"action": "keys", "keys": "Ctrl+S"}]},
                "nonsense",
            ])
            .to_string(),
        )
        .unwrap();
        let read = Routines::new(&desk);
        assert!(read.find("notepad", "a").is_none());
        assert!(read.find("notepad", "b").is_some());
        assert_eq!(read.clear(), 1);
        assert!(Routines::new(&desk).find("notepad", "b").is_none());
    }

    #[test]
    fn what_came_from_the_request_is_kept_as_a_blank() {
        let (dir, desk) = folder();
        let routines = Routines::new(&desk);
        let typed = |text: &str| json!({"action": "type", "text": text});
        let steps = vec![
            json!({"action": "keys", "keys": "f"}),
            typed("1080\t"),
            typed("1350\n"),
        ];
        assert!(routines.keep("Figma", "Make a frame 1080 by 1350", steps));
        let file = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(!file.contains("1080") && !file.contains("1350"), "{file}");
        // There after a restart, for another size too.
        let again = Routines::new(&desk);
        let found = again.find("figma", "make a frame 800 by 600").unwrap();
        assert_eq!(found.steps[1], typed("800"));
        assert_eq!(found.steps[3], typed("600"));
        again.went(&found, true);
        assert_eq!(again.all()[0].worked, 1);
        // The very same words win over a blank, and more words over fewer.
        let one = |keys: &str| vec![json!({"action": "keys", "keys": keys}), typed("9")];
        assert!(again.keep("figma", "make a frame 9 by 600", one("a")));
        let found = again.find("figma", "make a frame 5 by 600").unwrap();
        assert_eq!(found.request, "make a frame {1 number} by 600");
        again.drop_one("figma", "make a frame {1 number} by 600", None);
        assert_eq!(again.count(), 1);
        // A file changed by hand cannot bring a text in.
        std::fs::write(
            dir.path().join(FILE),
            json!([
                {"app": "figma", "request": "type {1 text}", "steps": [typed("hunter2")]},
                {"app": "figma", "request": "type {1 text}", "steps": [typed("{2}")]},
                {"app": "figma", "request": "type it", "steps": [typed("{1}")]},
            ])
            .to_string(),
        )
        .unwrap();
        assert_eq!(Routines::new(&desk).count(), 0);
    }

    #[test]
    fn offered_steps_are_kept_only_after_keep() {
        let (_dir, desk) = folder();
        let routines = Routines::new(&desk);
        assert!(routines.offer("Figma", "export this as png", steps()));
        // Waiting is not kept: not found, and gone after a restart.
        assert!(routines.find("figma", "export this as png").is_none());
        assert!(Routines::new(&desk).waiting().is_none());
        // A newer offer takes the place of the older one.
        assert!(routines.offer("figma", "make a frame", steps()));
        assert_eq!(routines.waiting().unwrap().request, "make a frame");
        let kept = routines.keep_waiting().unwrap();
        assert_eq!(kept.request, "make a frame");
        assert!(routines.keep_waiting().is_none());
        assert!(Routines::new(&desk).find("figma", "make a frame").is_some());
        assert!(routines.find("figma", "export this as png").is_none());
        // No: nothing is kept.
        assert!(routines.offer("figma", "rename it", steps()));
        assert!(routines.drop_waiting());
        assert!(!routines.drop_waiting());
        assert!(routines.find("figma", "rename it").is_none());
        // The same rules as keeping.
        let typed = vec![json!({"action": "type", "text": "secret"})];
        assert!(!routines.offer("figma", "type it", typed));
        assert!(routines.waiting().is_none());
    }

    #[test]
    fn only_a_whole_request_forgets_them() {
        assert!(forget_all("Forget the saved steps."));
        assert!(forget_all("Mikuda, delete routines"));
        assert!(!forget_all("forget that"));
        assert!(!forget_all(
            "forget the saved steps for photoshop and open it"
        ));
    }
}
