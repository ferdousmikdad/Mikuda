//! The user's tasks, and the plan of a day. Kept in `tasks.json`, read and
//! said with no brain, and never sent anywhere by themselves.

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{
    Store, new_id,
    when::{self, Moment, Words, is, say_day, say_time},
};
use crate::{instant::bangla, memory, system::System, tongue::own};

const FILE: &str = "tasks.json";
pub const OPEN_AT_MOST: usize = 300;
/// Longest task, in characters.
const LONG_AT_MOST: usize = 200;
/// Done ones are kept this many days, for the evening.
const DONE_KEPT: i64 = 14;
/// Those of a project stay longer, so its progress is right.
const DONE_IN_PROJECT: i64 = 120;
const ALL_AT_MOST: usize = 1200;
/// Longest note, and longest answer of a helper, in characters.
pub const NOTE_AT_MOST: usize = 4000;

/// How far an open task is, as the board shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Todo,
    Doing,
    /// A helper did it. The user looks and says if it is done.
    Check,
}

impl Stage {
    const ALL: [(&'static str, Self); 3] = [
        ("todo", Self::Todo),
        ("doing", Self::Doing),
        ("check", Self::Check),
    ];

    pub fn word(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|one| one.1 == self)
            .map_or("todo", |one| one.0)
    }

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|one| one.0 == word).map(|one| one.1)
    }
}

/// "high" and "low"; what lies between has no word.
pub fn a_level(word: &str) -> &'static str {
    match word.trim().to_lowercase().as_str() {
        "high" | "urgent" => "high",
        "low" => "low",
        _ => "",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub what: String,
    pub day: Option<i64>,
    /// Minutes since midnight.
    pub at: Option<u32>,
    /// The day it was done.
    pub done: Option<i64>,
    pub stage: Stage,
    /// Who does it: nobody else than the user when empty, "mikuda", or the id
    /// of a helper or a branch.
    pub who: String,
    /// The id of its project, or empty.
    pub project: String,
    /// "high", "low" or empty.
    pub level: &'static str,
    pub note: String,
    /// What the helper brought, or why it did not work.
    pub result: String,
    pub failed: bool,
    /// The name of the helper that wrote this task. Empty: the user did.
    pub by: String,
    /// The day it was written down.
    pub made: Option<i64>,
}

impl Task {
    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        Some(Self {
            id: value["id"].as_str()?.into(),
            what: value["what"].as_str().map(memory::clean)?,
            day: value["day"].as_i64(),
            at: value["at"]
                .as_u64()
                .and_then(|at| u32::try_from(at).ok())
                .filter(|at| *at < 1440),
            done: value["done"].as_i64(),
            stage: Stage::read(&text("stage")).unwrap_or_default(),
            who: text("who"),
            project: text("project"),
            level: a_level(&text("level")),
            note: text("note"),
            result: text("result"),
            failed: value["failed"] == true,
            by: text("by"),
            made: value["made"].as_i64(),
        })
        .filter(|task| !task.what.is_empty())
    }

    pub fn to_json(&self) -> Value {
        let mut whole = self.short();
        let more = json!({"stage": self.stage.word(), "who": self.who, "project": self.project,
            "level": self.level, "note": self.note, "result": self.result, "failed": self.failed,
            "by": self.by, "made": self.made});
        if let (Some(whole), Value::Object(more)) = (whole.as_object_mut(), more) {
            whole.extend(more);
        }
        whole
    }

    /// What the user's phone gets: not the notes, and not what a helper
    /// brought.
    pub fn short(&self) -> Value {
        // The date in words is for a person who opens the file.
        let written = self.day.map(|day| {
            let (year, month, date) = when::date(day);
            format!("{year}-{month:02}-{date:02}")
        });
        json!({"id": self.id, "what": self.what, "day": self.day, "date": written,
               "at": self.at, "done": self.done})
    }

    pub fn when(&self, today: i64) -> Option<String> {
        when_said(self.day, self.at, today)
    }

    /// "finish the banner, by Friday 5:00 PM".
    pub fn said(&self, today: i64) -> String {
        match when_said(self.day, self.at, today) {
            Some(when) => format!("{}, {when}", own(&self.what)),
            None => own(&self.what),
        }
    }
}

fn when_said(day: Option<i64>, at: Option<u32>, today: i64) -> Option<String> {
    let at = at.map(say_time);
    match (day.map(|day| say_day(day, today)), at) {
        (Some(day), Some(at)) => Some(format!("{day} at {at}")),
        (Some(day), None) => Some(day),
        (None, at) => at,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Add {
        what: String,
        day: Option<i64>,
        at: Option<u32>,
    },
    /// The plan of one day.
    Plan(i64),
    Week,
    All,
    /// These count only when a task has these words.
    Move {
        which: String,
        day: Option<i64>,
        at: Option<u32>,
    },
    Done(String),
    Drop(String),
    Do(String),
    /// "Assign the banner to Nova".
    Give {
        which: String,
        who: String,
    },
}

/// What was asked about tasks, as the whole request.
pub fn understand(request: &str, today: i64) -> Option<Ask> {
    let mut words = Words::new(request);
    while words
        .plain
        .first()
        .is_some_and(|word| matches!(word.as_str(), "mikuda" | "please" | "hey" | "and" | "ok"))
    {
        words.said.remove(0);
        words.plain.remove(0);
    }
    if words.plain.is_empty() {
        return None;
    }
    if bangla::is_bangla(request) {
        return bengali(&words, today);
    }
    english(&words, today)
}

/// A task's words with the day and time taken from its end.
fn split_when(words: &Words, from: usize, to: usize, today: i64) -> Option<Ask> {
    let plain = words.as_strs();
    let cut = (from + 1..to).find_map(|cut| {
        // "for 2 people" and "for the shop" are not times.
        let (day, at) = when::day_and_time(&plain[cut..to], today)?;
        Some((cut, day, at))
    });
    let (end, day, at) = cut.unwrap_or((to, None, None));
    let what = words.text(from, end);
    (!what.is_empty()).then_some(Ask::Add { what, day, at })
}

fn english(words: &Words, today: i64) -> Option<Ask> {
    let plain = words.as_strs();
    let all = plain.len();
    let add: [&[&str]; 14] = [
        &["add", "a", "task", "to"],
        &["add", "a", "new", "task"],
        &["add", "a", "task"],
        &["add", "the", "task"],
        &["add", "task"],
        &["new", "task"],
        &["add", "a", "to", "do"],
        &["add", "a", "to-do"],
        &["add", "a", "todo"],
        &["add", "to", "my", "to-do", "list"],
        &["add", "to", "my", "to", "do", "list"],
        &["add", "to", "my", "tasks"],
        &["add", "to", "my", "list"],
        &["add", "to", "my", "plan"],
    ];
    // "Add a task list to the page" is about a design or a program.
    let part = |start: &&&[&str]| {
        start.ends_with(&["task"])
            && plain.get(start.len()).is_some_and(|next| {
                matches!(
                    *next,
                    "list" | "bar" | "manager" | "board" | "card" | "page" | "app"
                )
            })
    };
    if add
        .iter()
        .find(|start| plain.starts_with(start))
        .is_some_and(|start| part(&start))
    {
        return None;
    }
    if let Some(start) = add.iter().find(|start| plain.starts_with(start)) {
        return split_when(words, start.len(), all, today);
    }
    if words.said[0].eq_ignore_ascii_case("add:") {
        return split_when(words, 1, all, today);
    }
    let ends: [&[&str]; 11] = [
        &["to", "my", "to-do", "list"],
        &["to", "my", "to", "do", "list"],
        &["on", "my", "to", "do", "list"],
        &["on", "my", "to-do", "list"],
        &["on", "my", "todo", "list"],
        &["on", "my", "list"],
        &["to", "my", "todo", "list"],
        &["to", "my", "task", "list"],
        &["to", "my", "tasks"],
        &["to", "my", "plan"],
        &["to", "my", "list"],
    ];
    if matches!(plain[0], "add" | "put")
        && let Some(end) = ends.iter().find(|end| plain.ends_with(end))
    {
        return split_when(words, 1, all - end.len(), today);
    }
    // "Remind me on Friday to pay the rent": a reminder rings within a day and
    // at a time, so a later day, or one with no time, goes on that day's list.
    if let ["remind", "me", rest @ ..] = plain.as_slice() {
        let later = |ask: &Ask| matches!(ask, Ask::Add { day: Some(day), at, .. } if *day > today + 1 || at.is_none());
        if rest.first() == Some(&"to") {
            return split_when(words, 3, all, today).filter(later);
        }
        let to = rest.iter().position(|word| *word == "to")?;
        let (day, at) = when::day_and_time(&rest[..to], today)?;
        let what = words.text(to + 3, all);
        return (!what.is_empty())
            .then_some(Ask::Add { what, day, at })
            .filter(later);
    }
    // The plan.
    let bare: Vec<String> = plain
        .iter()
        .flat_map(|word| {
            // "to-do" and "todo" are "to do".
            match word.replace(['\'', '’'], "").as_str() {
                "to-do" | "todo" => vec!["to".to_owned(), "do".to_owned()],
                word => vec![word.to_owned()],
            }
        })
        .collect();
    let bare: Vec<&str> = bare.iter().map(String::as_str).collect();
    // `true`: also with no day.
    let plans: [(&[&str], bool); 25] = [
        (&["whats", "my", "plan"], true),
        (&["what", "is", "my", "plan"], true),
        (&["whats", "the", "plan"], true),
        (&["show", "me", "my", "plan"], true),
        (&["show", "my", "plan"], true),
        (&["show", "me", "my", "tasks"], true),
        (&["show", "my", "tasks"], true),
        (&["what", "are", "my", "tasks"], true),
        (&["whats", "on", "my", "list"], true),
        (&["what", "is", "on", "my", "list"], true),
        (&["whats", "on", "my", "to", "do", "list"], true),
        (&["what", "is", "on", "my", "to", "do", "list"], true),
        (&["show", "my", "to", "do", "list"], true),
        (&["show", "me", "my", "to", "do", "list"], true),
        (&["open", "my", "to", "do", "list"], true),
        (&["show", "my", "list"], true),
        (&["show", "me", "my", "list"], true),
        (&["whats", "on", "my", "plan"], true),
        (&["my", "plan"], true),
        (&["my", "tasks"], true),
        (&["my", "day"], true),
        (&["what", "do", "i", "have", "to", "do"], false),
        (&["what", "do", "i", "need", "to", "do"], false),
        (&["what", "do", "i", "have"], false),
        (&["what", "should", "i", "do"], false),
    ];
    if let Some((start, alone)) = plans.iter().find(|(start, _)| bare.starts_with(start)) {
        let rest = &bare[start.len()..];
        let rest = rest.strip_prefix(&["for"]).unwrap_or(rest);
        return match rest {
            [] if start.contains(&"tasks") || start.contains(&"list") => Some(Ask::All),
            [] => alone.then_some(Ask::Plan(today)),
            ["this", "week"] | ["the", "week"] => Some(Ask::Week),
            day => Some(Ask::Plan(when::day(day, today)?)),
        };
    }
    match plain.as_slice() {
        ["move" | "put", rest @ ..] => {
            let cut = (1..rest.len()).find(|at| matches!(rest[*at], "to" | "until"))?;
            let to = &rest[cut + 1..];
            let (day, at) = when::day_and_time(to, today)?;
            // "Move it to Friday", said on a Friday, is the next one.
            let named = to.iter().any(|word| when::a_weekday(word).is_some());
            let day = day.map(|day| if named && day == today { day + 7 } else { day });
            Some(Ask::Move {
                which: rest[..cut].join(" "),
                day,
                at,
            })
        }
        ["done", "with", which @ ..]
        | ["i", "finished", which @ ..]
        | ["i", "am", "done", "with", which @ ..]
        | ["i'm", "done", "with", which @ ..]
        | ["finished", which @ ..]
        | ["mark", which @ .., "as", "done"]
        | ["mark", which @ .., "done"]
        | [which @ .., "is", "done"]
            if !which.is_empty() =>
        {
            Some(Ask::Done(which.join(" ")))
        }
        ["delete" | "remove" | "cancel", "the", "task", which @ ..]
        | ["delete" | "remove" | "cancel", "task", which @ ..]
        | [
            "remove" | "delete",
            which @ ..,
            "from",
            "my",
            "tasks" | "list" | "plan",
        ] if !which.is_empty() => Some(Ask::Drop(which.join(" "))),
        ["assign" | "give", rest @ ..]
            if plain[0] == "assign" || matches!(rest, ["task", ..] | ["the", "task", ..]) =>
        {
            let cut = rest.iter().rposition(|word| *word == "to")?;
            let who = rest[cut + 1..].join(" ");
            (cut > 0 && !who.is_empty()).then(|| Ask::Give {
                which: rest[..cut].join(" "),
                who,
            })
        }
        ["do", "the", "task", which @ ..] | ["do", "task", which @ ..] if !which.is_empty() => {
            Some(Ask::Do(which.join(" ")))
        }
        _ => None,
    }
}

fn bengali(words: &Words, today: i64) -> Option<Ask> {
    let plain = words.as_strs();
    let all = plain.len();
    let pair = |at: usize, first: &[&str], second: &[&str]| {
        plain.get(at).is_some_and(|word| is(word, first))
            && plain.get(at + 1).is_some_and(|word| is(word, second))
    };
    let add = ["করো", "কর", "করুন"];
    // "কাজ যোগ করো: …", "যোগ করো: …".
    let start = usize::from(is(plain[0], &["কাজ", "নতুন"]));
    if pair(start, &["যোগ"], &add) && all > start + 2 {
        return split_when(words, start + 2, all, today);
    }
    // "… কাজের তালিকায় যোগ করো".
    if all > 4 && pair(all - 2, &["যোগ"], &add) && is(plain[all - 3], &["তালিকায়", "লিস্টে"])
    {
        let end = all - 3 - usize::from(is(plain[all - 4], &["কাজের", "আমার"]));
        // Here the day may also come first.
        return split_when(words, 0, end, today);
    }
    let asks = |rest: &[&str]| {
        let rest = rest
            .split_first()
            .filter(|(first, _)| is(first, &["আমার"]))
            .map_or(rest, |(_, rest)| rest)
            .to_vec();
        let known = ["কাজ", "প্ল্যান", "পরিকল্পনা", "কাজগুলো"];
        match rest.as_slice() {
            [one] => is(one, &known),
            [one, end] => is(one, &known) && is(end, &["কী", "কি", "দেখাও", "বলো"]),
            [a, b, _] => {
                is(a, &["কী", "কি"]) && is(b, &["কাজ", "করতে"])
                    || is(a, &known) && is(b, &["কী", "কি"])
            }
            _ => false,
        }
    };
    if let Some(day) = when::day(&plain[..1], today)
        && asks(&plain[1..])
    {
        return Some(Ask::Plan(day));
    }
    if is(plain[0], &["আমার"]) && asks(&plain) {
        return Some(Ask::All);
    }
    match plain.as_slice() {
        [which @ .., a, b]
            if !which.is_empty()
                && is(a, &["শেষ", "হয়ে"])
                && is(b, &["হয়েছে", "গেছে", "করেছি"]) =>
        {
            Some(Ask::Done(which.join(" ")))
        }
        _ => None,
    }
}

#[derive(Default)]
struct List {
    all: Vec<Task>,
    /// What was spoken about last: "it".
    last: Option<String>,
}

pub struct Tasks {
    store: Store,
    list: Mutex<List>,
}

/// What came of a request.
#[derive(Debug, PartialEq)]
pub enum Said {
    Words(String),
    /// Do this task: a normal request, with every rule.
    Do(Box<Task>),
}

impl Tasks {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        let all = store.read().iter().filter_map(Task::from_json).collect();
        Self {
            store,
            list: Mutex::new(List { all, last: None }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &List) -> Result<(), String> {
        self.store
            .write(list.all.iter().map(Task::to_json).collect())
    }

    pub fn all(&self) -> Vec<Task> {
        self.lock().all.clone()
    }

    pub fn open(&self) -> Vec<Task> {
        let mut open: Vec<Task> = self
            .all()
            .into_iter()
            .filter(|t| t.done.is_none())
            .collect();
        open.sort_by_key(|task| (task.day.unwrap_or(i64::MAX), task.at.unwrap_or(1440)));
        open
    }

    /// Change one by its id, from the window.
    pub fn change(&self, id: &str, what: impl FnOnce(&mut Task)) -> Result<(), String> {
        let mut list = self.lock();
        let task = list.all.iter_mut().find(|task| task.id == id);
        what(task.ok_or("That task is gone.")?);
        self.save(&list)
    }

    /// One from the user's phone, new or changed. Read as strictly as the
    /// file.
    pub fn put(&self, id: &str, data: &Value) -> Result<(), String> {
        const BROKEN: &str = "That is no task.";
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let task = Task::from_json(data).filter(|task| {
            task.id == id && id.len() <= 40 && id.chars().all(plain) && !memory::private(&task.what)
        });
        let task = task.ok_or(BROKEN)?;
        if task.what.chars().count() > LONG_AT_MOST {
            return Err(BROKEN.into());
        }
        let mut list = self.lock();
        let full = list.all.len() >= OPEN_AT_MOST * 2;
        match list.all.iter_mut().find(|one| one.id == id) {
            // The phone knows only these.
            Some(one) => {
                one.what = task.what;
                (one.day, one.at, one.done) = (task.day, task.at, task.done);
            }
            None if full => return Err(BROKEN.into()),
            None => list.all.push(task),
        }
        self.save(&list)
    }

    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut list = self.lock();
        list.all.retain(|task| task.id != id);
        self.save(&list)
    }

    pub fn add(
        &self,
        what: &str,
        day: Option<i64>,
        at: Option<u32>,
        now: Moment,
    ) -> Result<Task, String> {
        let what = memory::clean(what);
        if memory::private(&what) {
            return Err(memory::PRIVATE.into());
        }
        if what.chars().count() > LONG_AT_MOST {
            return Err("That is too long for one task.".into());
        }
        let mut list = self.lock();
        list.all.retain(|task| {
            let kept = if task.project.is_empty() {
                DONE_KEPT
            } else {
                DONE_IN_PROJECT
            };
            task.done.is_none_or(|day| now.day - day <= kept)
        });
        if list.all.len() >= ALL_AT_MOST
            && let Some(old) = list.all.iter().position(|task| task.done.is_some())
        {
            list.all.remove(old);
        }
        if list.all.iter().filter(|task| task.done.is_none()).count() >= OPEN_AT_MOST {
            return Err("Your list is full. Finish or delete some tasks first.".into());
        }
        // Only a time: today, or tomorrow when that is over.
        let day = day.or(at.map(|at| now.day + i64::from(at <= now.minute())));
        let task = Task {
            id: new_id(),
            what,
            day,
            at,
            made: Some(now.day),
            ..Task::default()
        };
        list.last = Some(task.id.clone());
        list.all.push(task.clone());
        self.save(&list)?;
        Ok(task)
    }

    /// One typed in the window: "finish the banner by Friday".
    pub fn add_line(&self, line: &str, now: Moment) -> Result<Task, String> {
        let words = Words::new(line);
        match split_when(&words, 0, words.said.len(), now.day) {
            Some(Ask::Add { what, day, at }) => self.add(&what, day, at, now),
            _ => Err("Write what to do.".into()),
        }
    }

    pub fn find(&self, id: &str) -> Option<Task> {
        self.lock().all.iter().find(|task| task.id == id).cloned()
    }

    /// The open task these words mean. `None` when no task has them, and an
    /// error when more than one does.
    pub fn meant(&self, which: &str) -> Option<Result<Task, String>> {
        let list = self.lock();
        let open: Vec<&Task> = list.all.iter().filter(|t| t.done.is_none()).collect();
        let small = ["the", "a", "an", "my", "task", "that", "this", "it"];
        let wanted: Vec<&str> = which
            .split_whitespace()
            .filter(|word| !small.contains(word))
            .collect();
        if wanted.is_empty() {
            let last = list.last.as_ref()?;
            return open
                .into_iter()
                .find(|task| task.id == *last)
                .map(|task| Ok(task.clone()));
        }
        let has = |task: &&&Task| {
            let words = Words::new(&task.what).plain;
            wanted.iter().all(|word| words.iter().any(|w| w == word))
        };
        let found: Vec<&&Task> = open.iter().filter(has).collect();
        match found.as_slice() {
            [] => None,
            [one] => Some(Ok((**one).clone())),
            more => Some(Err(format!(
                "Which one? {}",
                more.iter()
                    .take(4)
                    .map(|task| own(&task.what))
                    .collect::<Vec<_>>()
                    .join("; ")
            ))),
        }
    }

    /// Do what was asked. `None` when it is about no task here, so it was
    /// meant as something else.
    pub fn handle(&self, ask: Ask, now: Moment, others: &Others) -> Option<Result<Said, String>> {
        let words = |said: String| Some(Ok(Said::Words(said)));
        let today = now.day;
        let change = |which: &str, what: &dyn Fn(&mut Task) -> String| {
            let task = match self.meant(which)? {
                Ok(task) => task,
                Err(why) => return Some(Err(why)),
            };
            let mut said = String::new();
            let kept = self.change(&task.id, |task| said = what(task));
            self.lock().last = Some(task.id);
            Some(kept.map(|()| Said::Words(said)))
        };
        match ask {
            Ask::Add { what, day, at } => Some(
                self.add(&what, day, at, now)
                    .map(|task| Said::Words(format!("Added: {}.", task.said(today)))),
            ),
            Ask::Plan(day) => words(self.plan(day, now, others)),
            Ask::Week => {
                let open = self.open();
                let week: Vec<String> = open
                    .iter()
                    .filter(|task| task.day.is_some_and(|day| day < today + 7))
                    .map(|task| task.said(today))
                    .collect();
                words(if week.is_empty() {
                    "Nothing has a day in the next 7 days.".into()
                } else {
                    format!("In the next 7 days: {}.", week.join("; "))
                })
            }
            Ask::All => {
                let open: Vec<String> = self.open().iter().map(|t| t.said(today)).collect();
                words(match open.len() {
                    0 => "Your list is empty.".into(),
                    1 => format!("One task: {}.", open[0]),
                    n => format!("{n} tasks: {}.", open.join("; ")),
                })
            }
            Ask::Move { which, day, at } => change(&which, &|task: &mut Task| {
                task.day = day.or(task.day).or(Some(today));
                task.at = at.or(task.at);
                format!("Moved: {}.", task.said(today))
            }),
            Ask::Done(which) => change(&which, &|task: &mut Task| {
                task.done = Some(today);
                format!("Done: {}. Well done!", own(&task.what))
            }),
            Ask::Drop(which) => Some(self.meant(&which)?.and_then(|task| {
                self.drop_one(&task.id)?;
                Ok(Said::Words(format!(
                    "I took \"{}\" off your list.",
                    own(&task.what)
                )))
            })),
            Ask::Do(which) => Some(self.meant(&which)?.map(|task| Said::Do(Box::new(task)))),
            // Who that is, the worker knows.
            Ask::Give { .. } => None,
        }
    }

    /// The plan of a day in one or two sentences: what is late, what is due,
    /// then what comes by itself.
    pub fn plan(&self, day: i64, now: Moment, others: &Others) -> String {
        let today = now.day;
        let open = self.open();
        let late: Vec<&Task> = open
            .iter()
            .filter(|task| day == today && task.day.is_some_and(|due| due < today))
            .collect();
        let due: Vec<&Task> = open.iter().filter(|task| task.day == Some(day)).collect();
        let loose = open.iter().filter(|task| task.day.is_none()).count();
        let names = |tasks: &[&Task]| {
            tasks
                .iter()
                .map(|task| match task.at {
                    Some(at) => format!("{} at {}", own(&task.what), say_time(at)),
                    None => own(&task.what),
                })
                .collect::<Vec<_>>()
                .join("; ")
        };
        let mut said = Vec::new();
        if !late.is_empty() {
            said.push(format!("Late: {}.", names(&late)));
        }
        let title = say_day(day, today);
        let title = title[..1].to_uppercase() + &title[1..];
        if !due.is_empty() {
            said.push(format!("{title}: {}.", names(&due)));
        } else if late.is_empty() {
            said.push(format!("{title}: nothing on your list."));
        }
        if !others.reminders.is_empty() {
            said.push(format!("Reminders: {}.", others.reminders.join("; ")));
        }
        if !others.jobs.is_empty() {
            said.push(format!("I will do: {}.", others.jobs.join("; ")));
        }
        if day == today && loose > 0 {
            said.push(format!(
                "{loose} more {} no day.",
                if loose == 1 { "task has" } else { "tasks have" }
            ));
        }
        said.join(" ")
    }

    /// What was done on this day.
    pub fn done_on(&self, day: i64) -> Vec<Task> {
        let all = self.all().into_iter();
        all.filter(|task| task.done == Some(day)).collect()
    }
}

/// What else belongs to a day: reminders and Mikuda's own jobs, in words.
#[derive(Default)]
pub struct Others {
    pub reminders: Vec<String>,
    pub jobs: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    const NOW: Moment = Moment {
        day: 20_810,
        secs: 10 * 3600,
    };

    fn kept() -> (tempfile::TempDir, Pretend) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        (dir, desk)
    }

    fn ask(tasks: &Tasks, request: &str) -> Option<String> {
        match tasks.handle(understand(request, NOW.day)?, NOW, &Others::default())? {
            Ok(Said::Words(said)) => Some(crate::tongue::finish(&said, false)),
            Ok(Said::Do(task)) => Some(format!("do: {}", task.what)),
            Err(why) => Some(crate::tongue::finish(&why, false)),
        }
    }

    #[test]
    fn moving_to_the_weekday_of_today_is_next_week() {
        // Day 0 was a Thursday.
        let day = |said| match understand(said, 0) {
            Some(Ask::Move { day, .. }) => day,
            other => panic!("{other:?}"),
        };
        assert_eq!(day("move it to Thursday"), Some(7));
        assert_eq!(day("move it to Friday"), Some(1));
        assert_eq!(day("move it to today"), Some(0));
    }

    #[test]
    fn a_reminder_for_a_later_day_goes_on_that_day() {
        // Day 0 was a Thursday.
        let add = |what: &str, day, at| {
            Some(Ask::Add {
                what: what.into(),
                day: Some(day),
                at,
            })
        };
        for (said, wanted) in [
            (
                "remind me on Saturday to pay the rent",
                add("pay the rent", 2, None),
            ),
            (
                "Remind me to pay the rent on Saturday",
                add("pay the rent", 2, None),
            ),
            (
                "remind me on Saturday at 5 pm to call Rahim",
                add("call Rahim", 2, Some(17 * 60)),
            ),
        ] {
            assert_eq!(understand(said, 0), wanted, "{said}");
        }
        // These ring, so they are timers.
        for ring in [
            "remind me to call mom at 6 pm",
            "remind me tomorrow at 9 to pay rent",
            "remind me in 10 minutes to stretch",
            "remind me to stretch",
        ] {
            assert_eq!(understand(ring, 0), None, "{ring}");
        }
    }

    #[test]
    fn a_day_of_tasks_by_voice() {
        let (_dir, desk) = kept();
        let tasks = Tasks::new(&desk);
        let said = |request: &str| ask(&tasks, request).unwrap_or_else(|| panic!("{request}"));
        assert_eq!(
            said("Add: finish the Banner by Friday"),
            "Added: finish the Banner, Friday."
        );
        assert_eq!(
            said("move it to tomorrow"),
            "Moved: finish the Banner, tomorrow."
        );
        said("add a task to call Ali today at 5 pm");
        said("add buy seeds to my list");
        assert_eq!(
            said("What's my plan today?"),
            "Today: call Ali at 5:00 PM. 1 more task has no day."
        );
        assert_eq!(
            said("what do I have to do tomorrow"),
            "Tomorrow: finish the Banner."
        );
        assert_eq!(said("do the task call ali"), "do: call Ali");
        assert_eq!(
            said("Done with the banner"),
            "Done: finish the Banner. Well done!"
        );
        assert_eq!(
            said("delete the task buy seeds"),
            "I took \"buy seeds\" off your list."
        );
        assert_eq!(tasks.done_on(NOW.day).len(), 1);
        // It is all there after a restart.
        let again = Tasks::new(&desk);
        assert_eq!(again.open(), tasks.open());
        assert_eq!(again.open().len(), 1);
    }

    #[test]
    fn a_day_of_tasks_in_bangla() {
        let (_dir, desk) = kept();
        let tasks = Tasks::new(&desk);
        let said = |request: &str| ask(&tasks, request).unwrap_or_else(|| panic!("{request}"));
        assert_eq!(
            said("যোগ করো: ব্যানার শেষ করা শুক্রবারের মধ্যে"),
            "Added: ব্যানার শেষ করা, Friday."
        );
        assert!(said("আজকের কাজ কী?").starts_with("Today: nothing"));
        assert!(said("আমার কাজ দেখাও").contains("ব্যানার"));
    }

    #[test]
    fn late_tasks_come_first_and_other_requests_are_left_alone() {
        let (_dir, desk) = kept();
        let tasks = Tasks::new(&desk);
        tasks
            .add("pay the hosting", Some(NOW.day - 2), None, NOW)
            .unwrap();
        tasks
            .add("write the text", Some(NOW.day), None, NOW)
            .unwrap();
        assert_eq!(
            crate::tongue::finish(&tasks.plan(NOW.day, NOW, &Others::default()), false),
            "Late: pay the hosting. Today: write the text."
        );
        for other in [
            "add a border to the picture",
            "move the window to the left",
            "move the logo to today",
            "I finished the book",
            "what should I do",
            "my plan is to sleep",
            "remove the background",
            "the download is done",
        ] {
            assert_eq!(ask(&tasks, other), None, "{other}");
        }
        // Two match, so it asks; a password is not kept.
        tasks.add("write the mail", None, None, NOW).unwrap();
        assert!(
            ask(&tasks, "done with write the")
                .unwrap()
                .starts_with("Which one?")
        );
    }

    #[test]
    fn a_broken_file_is_kept_beside() {
        let (dir, desk) = kept();
        std::fs::write(dir.path().join(FILE), "not ours {").unwrap();
        let tasks = Tasks::new(&desk);
        ask(&tasks, "add: a new one").unwrap();
        let old = std::fs::read_to_string(dir.path().join("tasks.broken.json")).unwrap();
        assert_eq!(old, "not ours {");
    }
}
