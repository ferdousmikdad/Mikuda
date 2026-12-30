//! Jobs that come back: "every day at 10, check my sales page and tell me".
//! Kept in `daily-jobs.json`. Each was set up with a real click that named
//! what, when, where and which AI. They work on web pages in Mikuda's own
//! Chrome window, or on files in one folder, and never use the mouse. See
//! `safety.md` 12l.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde_json::{Value, json};

use super::{
    Store, new_id,
    when::{self, Moment, Words, a_weekday, is, say_day, say_time, weekday},
};
use crate::{instant::bangla, memory, system::System, tongue::own};

const FILE: &str = "daily-jobs.json";
pub const JOBS_AT_MOST: usize = 30;
/// A job this many minutes late is missed, not done by surprise.
pub const LATE: u32 = 120;
/// It starts only when the user's hands have rested this long.
pub const RESTED: Duration = Duration::from_secs(30);
/// It stops by itself after this many failures in a row.
pub const FAILS_AT_MOST: u32 = 3;
/// A job that was sent to work and did not begin is sent again after this.
const AGAIN: Duration = Duration::from_secs(120);
const REPORT_AT_MOST: usize = 4000;

/// Sent by the clock to start one. It cannot be typed or said.
pub const DAILY_MARK: &str = "\u{1}daily ";

/// Where a job works.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Web pages, in Mikuda's own Chrome window.
    Web,
    /// Files in this folder, as a job (12c).
    Folder(PathBuf),
    /// A helper or a branch, by its id. It works as it always does: on web
    /// pages from its list.
    Team(String),
    /// The steps of a workflow, by its id.
    Flow(String),
    /// The question of a card on the dashboard, by its id.
    Card(String),
    /// Only a reminder: nothing is done.
    Remind,
}

/// How the last run went.
#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub day: i64,
    pub how: String,
    pub report: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    pub what: String,
    /// Monday first.
    pub days: [bool; 7],
    /// Minutes since midnight.
    pub at: u32,
    pub place: Place,
    /// The AI the user agreed to, as the settings write it.
    pub brain: String,
    pub on: bool,
    /// The last day it was done, missed or let go.
    pub seen: i64,
    pub fails: u32,
    pub last: Option<Last>,
    /// Risky steps it left for the user.
    pub waits: Vec<String>,
}

impl Job {
    fn from_json(value: &Value) -> Option<Self> {
        let days = value["days"].as_array()?;
        let mut on = [false; 7];
        for day in days {
            on[a_weekday(&day.as_str()?.to_lowercase())?] = true;
        }
        let place = match value["place"].as_str()? {
            "web" => Place::Web,
            "remind" => Place::Remind,
            "team" => Place::Team(value["folder"].as_str()?.into()),
            "flow" => Place::Flow(value["folder"].as_str()?.into()),
            "card" => Place::Card(value["folder"].as_str()?.into()),
            "folder" => Place::Folder(value["folder"].as_str()?.into()),
            _ => return None,
        };
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let last = &value["last"];
        Some(Self {
            id: value["id"].as_str()?.into(),
            what: memory::clean(value["what"].as_str()?),
            days: on,
            at: u32::try_from(value["at"].as_u64()?)
                .ok()
                .filter(|at| *at < 1440)?,
            place,
            brain: text("brain"),
            on: value["on"].as_bool()?,
            seen: value["seen"].as_i64()?,
            fails: value["fails"].as_u64().unwrap_or(0) as u32,
            last: last["day"].as_i64().map(|day| Last {
                day,
                how: last["how"].as_str().unwrap_or_default().into(),
                report: last["report"].as_str().unwrap_or_default().into(),
            }),
            waits: value["waits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect(),
        })
        .filter(|job| !job.what.is_empty() && job.days.contains(&true))
    }

    pub fn to_json(&self) -> Value {
        let days: Vec<&str> = (0..7)
            .filter(|day| self.days[*day])
            .map(|day| when::DAYS[day])
            .collect();
        let (place, folder) = match &self.place {
            Place::Web => ("web", None),
            Place::Remind => ("remind", None),
            Place::Team(id) => ("team", Some(id.as_str())),
            Place::Flow(id) => ("flow", Some(id.as_str())),
            Place::Card(id) => ("card", Some(id.as_str())),
            Place::Folder(folder) => ("folder", folder.to_str()),
        };
        json!({
            "id": self.id, "what": self.what, "days": days, "at": self.at,
            "when": self.when(), "place": place, "folder": folder, "brain": self.brain,
            "on": self.on, "seen": self.seen, "fails": self.fails, "waits": self.waits,
            "last": self.last.as_ref().map(|last| {
                json!({"day": last.day, "how": last.how, "report": last.report})
            }),
        })
    }

    /// "every weekday at 9:00 AM".
    pub fn when(&self) -> String {
        format!("{} at {}", say_days(self.days), say_time(self.at))
    }

    pub fn place_said(&self) -> String {
        match &self.place {
            Place::Web => "web pages in my own Chrome window".into(),
            Place::Remind => "only a reminder".into(),
            Place::Team(_) => "the sites on its list".into(),
            Place::Flow(_) => "the steps of a workflow".into(),
            Place::Card(_) => "a card on the dashboard".into(),
            Place::Folder(folder) => format!("files in {}", folder.display()),
        }
    }

    /// The next day it is due, from this moment.
    pub fn next(&self, now: Moment) -> Option<i64> {
        self.on
            .then(|| {
                (now.day..now.day + 8).find(|day| {
                    self.days[weekday(*day)]
                        && *day > self.seen
                        && (*day > now.day || now.minute() <= self.at + LATE)
                })
            })
            .flatten()
    }

    pub fn next_said(&self, now: Moment) -> String {
        match self.next(now) {
            Some(day) => format!("{} at {}", say_day(day, now.day), say_time(self.at)),
            None => "off".into(),
        }
    }
}

pub fn say_days(days: [bool; 7]) -> String {
    let on: Vec<usize> = (0..7).filter(|day| days[*day]).collect();
    match on.as_slice() {
        [0, 1, 2, 3, 4, 5, 6] => "every day".into(),
        [0, 1, 2, 3, 4] => "every weekday".into(),
        [5, 6] => "every weekend".into(),
        some => format!(
            "every {}",
            some.iter()
                .map(|day| when::DAYS[*day])
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    }
}

/// What a request about jobs that come back asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    New {
        what: String,
        days: [bool; 7],
        at: u32,
        remind: bool,
    },
    /// "Every morning, check my mail": at what time?
    NoTime,
    List,
    /// Turn off the one with these words. Only when one has them.
    Off(String),
}

pub fn understand(request: &str) -> Option<Ask> {
    let mut words = Words::new(request);
    while words
        .plain
        .first()
        .is_some_and(|word| matches!(word.as_str(), "mikuda" | "please" | "hey" | "ok"))
    {
        words.said.remove(0);
        words.plain.remove(0);
    }
    let plain = words.as_strs();
    if plain.is_empty() {
        return None;
    }
    let same = |all: &[&str]| plain == all;
    if [
        ["my", "daily", "jobs"].as_slice(),
        &["show", "my", "daily", "jobs"],
        &["show", "me", "my", "daily", "jobs"],
        &["what", "are", "my", "daily", "jobs"],
        &["what", "do", "you", "do", "every", "day"],
    ]
    .iter()
    .any(|all| same(all))
    {
        return Some(Ask::List);
    }
    if let ["stop" | "cancel" | "delete" | "remove", rest @ ..] = plain.as_slice() {
        let rest = rest
            .strip_prefix(&["the"])
            .or_else(|| rest.strip_prefix(&["my"]))
            .unwrap_or(rest);
        let which = match rest {
            ["daily", "job", "about" | "for" | "with", which @ ..]
            | ["daily", "job", which @ ..] => which,
            [which @ .., "daily", "job"] => which,
            _ => return None,
        };
        return Some(Ask::Off(which.join(" ")));
    }
    let found = if bangla::is_bangla(request) {
        (0..plain.len()).find_map(|from| every_bn(&plain[from..]).map(|f| (from, f)))
    } else {
        (0..plain.len()).find_map(|from| every(&plain[from..]).map(|f| (from, f)))
    };
    let (from, (used, days, part)) = found?;
    let after = from + used;
    // The time right after the days, else right before them. The longest
    // run of words that is a time.
    let time_after = (after + 1..=plain.len().min(after + 5))
        .rev()
        .find_map(|to| {
            Some((
                to,
                when::time(&plain[after..to]).filter(|_| clear(&plain[after..to]))?,
            ))
        });
    let time_before = (from.saturating_sub(5)..from).find_map(|at| {
        Some((
            at,
            when::time(&plain[at..from]).filter(|_| clear(&plain[at..from]))?,
        ))
    });
    let (start, end, at) = match (time_after, time_before) {
        (Some((to, at)), _) => (from, to, at),
        (None, Some((begin, at))) => (begin, after, at),
        // "Every day I am tired" is no job.
        (None, None) => {
            let talks = plain.iter().any(|word| {
                matches!(
                    *word,
                    "i" | "i'm" | "is" | "are" | "why" | "we" | "you" | "list"
                )
            });
            // "Daily" may only say which: "daily order report".
            let asks = plain[0] != "daily" && !bangla::is_banglish(request);
            return (from == 0 && !talks && asks && plain.len() > used + 1).then_some(Ask::NoTime);
        }
    };
    // "Every evening at 8" is not in the morning.
    let at = match part {
        "evening" | "night"
            if (5 * 60..12 * 60).contains(&at) && !said_part(&plain[start..end]) =>
        {
            at + 12 * 60
        }
        _ => at,
    };
    let (first, second) = (words.text(0, start), words.text(end, plain.len()));
    let what = match (first.is_empty(), second.is_empty()) {
        (true, true) => return None,
        (true, false) => second,
        (false, true) => first,
        // "Every day at 10" in the middle joins two parts.
        (false, false) => format!("{first} {second}"),
    };
    let lower = what.to_lowercase();
    let remind = ["remind me to ", "remind me ", "tell me to "]
        .iter()
        .find(|start| lower.starts_with(*start))
        .map(|start| what[start.len()..].to_owned())
        .or_else(|| {
            let mut words: Vec<&str> = what.split_whitespace().collect();
            let last = words.pop().map(bangla::plain)?;
            let (a, b) = (words.pop().map(bangla::plain)?, last);
            // "… মনে করিয়ে দিও": three words.
            let three = is(&b, &["দিও", "দাও", "দিয়ো"])
                && is(&a, &["করিয়ে"])
                && words
                    .pop()
                    .is_some_and(|word| is(&bangla::plain(word), &["মনে"]));
            three.then(|| words.join(" "))
        })
        .filter(|what| !what.trim().is_empty());
    Some(Ask::New {
        remind: remind.is_some(),
        what: remind.unwrap_or(what),
        days,
        at,
    })
}

/// Said so that it can only be a time.
fn clear(words: &[&str]) -> bool {
    words[0] == "at"
        || bangla::is_bangla(words[0])
        || words
            .iter()
            .any(|word| word.ends_with("am") || word.ends_with("pm") || word.contains(':'))
}

fn said_part(words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| word.ends_with("am") || word.ends_with("pm") || *word == "morning")
}

type Every = (usize, [bool; 7], &'static str);

/// "every day", "every weekday", "every monday and friday", at the start of
/// these words: how many of them, the days, and the part of the day.
fn every(words: &[&str]) -> Option<Every> {
    let all = [true; 7];
    let weekdays = [true, true, true, true, true, false, false];
    match words {
        ["daily" | "everyday", ..] => Some((1, all, "")),
        ["every" | "each", "single", "day", ..] => Some((3, all, "")),
        ["every" | "each", "day", ..] => Some((2, all, "")),
        ["every" | "each", "morning", ..] => Some((2, all, "morning")),
        ["every" | "each", "evening", ..] => Some((2, all, "evening")),
        ["every" | "each", "night", ..] => Some((2, all, "night")),
        ["every" | "each", "weekday" | "workday", ..] => Some((2, weekdays, "")),
        ["every" | "each", "weekend", ..] => {
            Some((2, [false, false, false, false, false, true, true], ""))
        }
        ["every" | "each", rest @ ..] => {
            let mut days = [false; 7];
            days[a_weekday(rest.first()?)?] = true;
            let mut used = 2;
            while let Some(word) = words.get(used) {
                let next = usize::from(*word == "and") + used;
                let Some(day) = words.get(next).and_then(|word| a_weekday(word)) else {
                    break;
                };
                days[day] = true;
                used = next + 1;
            }
            Some((used, days, ""))
        }
        _ => None,
    }
}

/// "প্রতিদিন", "রোজ", "প্রতি সোমবার".
fn every_bn(words: &[&str]) -> Option<Every> {
    let all = [true; 7];
    let first = words[0];
    if is(first, &["প্রতিদিন", "রোজ", "প্রত্যেকদিন"]) {
        return Some((1, all, ""));
    }
    if !is(first, &["প্রতি", "প্রত্যেক"]) {
        return None;
    }
    let second = words.get(1)?;
    if is(second, &["দিন"]) {
        return Some((2, all, ""));
    }
    let mut days = [false; 7];
    days[a_weekday(second)?] = true;
    Some((2, days, ""))
}

/// The days and the time of a form in the window, and the AI that was agreed
/// to when it is turned on.
#[allow(clippy::type_complexity)]
pub fn from_form(
    form: &Value,
    brain: Option<String>,
) -> Result<(Option<([bool; 7], u32)>, Option<String>), String> {
    let mut days = [false; 7];
    for day in form["days"].as_array().into_iter().flatten() {
        if let Some(day) = day.as_u64().filter(|day| *day < 7) {
            days[day as usize] = true;
        }
    }
    let at = form["at"]
        .as_u64()
        .and_then(|at| u32::try_from(at).ok())
        .filter(|at| *at < 1440);
    let on = form["on"] == true;
    if on && (at.is_none() || !days.contains(&true)) {
        return Err("Choose the days and the time first.".into());
    }
    if on && brain.is_none() {
        return Err("Choose an AI first.".into());
    }
    Ok((at.map(|at| (days, at)), brain.filter(|_| on)))
}

/// The clock's part of a workflow or a card: its daily job. Off with no
/// `brain`.
pub fn clock(
    daily: &Daily,
    place: Place,
    name: &str,
    when: Option<([bool; 7], u32)>,
    brain: Option<String>,
    now: Moment,
) -> Result<(), String> {
    let old = daily.of(&place);
    let Some((days, at)) = when.filter(|(days, _)| days.contains(&true)) else {
        return old.map_or(Ok(()), |job| daily.drop_one(&job.id));
    };
    let on = brain.is_some();
    let job = match old {
        Some(job) => job.id,
        None => {
            let job = Job {
                id: String::new(),
                what: name.into(),
                days,
                at,
                place,
                brain: String::new(),
                on,
                seen: 0,
                fails: 0,
                last: None,
                waits: Vec::new(),
            };
            daily.keep(job, now)?.id
        }
    };
    daily.change(&job, |job| {
        (job.what, job.days, job.at) = (name.into(), days, at);
        job.brain = brain.unwrap_or_default();
    })?;
    daily.turn(&job, on, now)
}

/// What the clock found.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// Say this.
    Say(String),
    /// Begin this job.
    Start(String),
}

struct List {
    all: Vec<Job>,
    /// Sent to work, and when.
    sent: Option<(String, Duration)>,
}

pub struct Daily {
    store: Store,
    list: Mutex<List>,
}

impl Daily {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        let all = store.read().iter().filter_map(Job::from_json).collect();
        Self {
            store,
            list: Mutex::new(List { all, sent: None }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &List) -> Result<(), String> {
        self.store
            .write(list.all.iter().map(Job::to_json).collect())
    }

    pub fn all(&self) -> Vec<Job> {
        self.lock().all.clone()
    }

    pub fn find(&self, id: &str) -> Option<Job> {
        self.lock().all.iter().find(|job| job.id == id).cloned()
    }

    /// The job of this workflow or this card.
    pub fn of(&self, place: &Place) -> Option<Job> {
        let all = self.lock();
        let mut all = all.all.iter();
        all.find(|job| job.place == *place).cloned()
    }

    /// Keep a job the user said yes to with a real click.
    pub fn keep(&self, mut job: Job, now: Moment) -> Result<Job, String> {
        let mut list = self.lock();
        if list.all.len() >= JOBS_AT_MOST {
            return Err("There are too many daily jobs. Delete one first.".into());
        }
        // When today's time is over it begins with the next day.
        job.seen = if job.at <= now.minute() {
            now.day
        } else {
            now.day - 1
        };
        job.id = new_id();
        list.all.push(job.clone());
        self.save(&list)?;
        Ok(job)
    }

    pub fn change(&self, id: &str, what: impl FnOnce(&mut Job)) -> Result<(), String> {
        let mut list = self.lock();
        let job = list.all.iter_mut().find(|job| job.id == id);
        what(job.ok_or("That job is gone.")?);
        self.save(&list)
    }

    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut list = self.lock();
        list.all.retain(|job| job.id != id);
        self.save(&list)
    }

    /// On again starts with the next time, never at once.
    pub fn turn(&self, id: &str, on: bool, now: Moment) -> Result<(), String> {
        self.change(id, |job| {
            job.on = on;
            job.fails = 0;
            if on {
                job.seen = if job.at <= now.minute() {
                    now.day
                } else {
                    now.day - 1
                };
            }
        })
    }

    /// The jobs that have all these words.
    pub fn with(&self, which: &str) -> Vec<Job> {
        let wanted: Vec<&str> = which.split_whitespace().collect();
        self.all()
            .into_iter()
            .filter(|job| {
                let words = Words::new(&job.what).plain;
                wanted.iter().all(|word| words.iter().any(|w| w == word))
            })
            .collect()
    }

    /// Look at the clock. `free`: nothing runs and the hands have rested.
    /// One job begins at a time.
    pub fn look(&self, now: Moment, tick: Duration, free: bool) -> Vec<Event> {
        let mut list = self.lock();
        let mut events = Vec::new();
        let mut changed = false;
        let sent = list
            .sent
            .as_ref()
            .filter(|(_, at)| tick.saturating_sub(*at) < AGAIN)
            .is_some();
        let mut start = None;
        for job in list.all.iter_mut().filter(|job| job.on) {
            // Days that went by while Mikuda was closed or the computer slept.
            let missed = (job.seen + 1..now.day)
                .rev()
                .take(7)
                .find(|day| job.days[weekday(*day)]);
            if job.seen < now.day - 1 {
                if let Some(day) = missed {
                    job.last = Some(Last {
                        day,
                        how: "missed".into(),
                        report: "Mikuda was closed or the computer slept, so it was not done."
                            .into(),
                    });
                }
                job.seen = now.day - 1;
                changed = true;
            }
            if job.seen >= now.day || !job.days[weekday(now.day)] || now.minute() < job.at {
                continue;
            }
            let late = now.minute() - job.at;
            if job.place == Place::Remind {
                job.seen = now.day;
                changed = true;
                events.push(Event::Say(if late > 1 {
                    format!("This is late. Reminder: {}.", job.what)
                } else {
                    format!("Reminder: {}.", job.what)
                }));
            } else if late > LATE {
                job.seen = now.day;
                changed = true;
                job.last = Some(Last {
                    day: now.day,
                    how: "missed".into(),
                    report: "There was no quiet moment for it in time, so it was not done.".into(),
                });
            } else if free && !sent && start.is_none() {
                start = Some(job.id.clone());
            }
        }
        if let Some(id) = start {
            list.sent = Some((id.clone(), tick));
            events.push(Event::Start(id));
        }
        if changed {
            let _ = self.save(&list);
        }
        events
    }

    /// It begins now: not again today, whatever happens.
    pub fn begins(&self, id: &str, now: Moment) -> Option<Job> {
        let mut list = self.lock();
        list.sent = None;
        let job = list.all.iter_mut().find(|job| job.id == id && job.on)?;
        if job.seen >= now.day {
            return None;
        }
        job.seen = now.day;
        let job = job.clone();
        self.save(&list).ok()?;
        Some(job)
    }

    /// How it went. Gives what to tell when it stops by itself.
    pub fn went(
        &self,
        id: &str,
        day: i64,
        how: &str,
        report: &str,
        waits: Vec<String>,
    ) -> Option<String> {
        let mut stopped = None;
        let _ = self.change(id, |job| {
            job.last = Some(Last {
                day,
                how: how.into(),
                report: report.chars().take(REPORT_AT_MOST).collect(),
            });
            job.waits = waits;
            match how {
                "finished" => job.fails = 0,
                "error" => job.fails += 1,
                _ => {}
            }
            if job.fails >= FAILS_AT_MOST {
                job.on = false;
                stopped = Some(format!(
                    "\"{}\" failed {FAILS_AT_MOST} times in a row, so I turned it off.",
                    job.what
                ));
            }
        });
        stopped
    }

    /// What comes by itself on this day, in words.
    pub fn on_day(&self, day: i64) -> Vec<String> {
        let mut jobs: Vec<Job> = self
            .all()
            .into_iter()
            .filter(|job| job.on && job.days[weekday(day)] && job.seen < day)
            .collect();
        jobs.sort_by_key(|job| job.at);
        jobs.iter()
            .map(|job| format!("{} at {}", own(&job.what), say_time(job.at)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    /// A Wednesday.
    const DAY: i64 = 20_810;
    const ALL: [bool; 7] = [true; 7];

    fn at(day: i64, hour: u32, minute: u32) -> Moment {
        Moment {
            day,
            secs: (hour * 60 + minute) * 60,
        }
    }

    fn job(what: &str, days: [bool; 7], hour: u32) -> Job {
        Job {
            id: String::new(),
            what: what.into(),
            days,
            at: hour * 60,
            place: Place::Web,
            brain: "claude".into(),
            on: true,
            seen: 0,
            fails: 0,
            last: None,
            waits: Vec::new(),
        }
    }

    fn daily() -> (tempfile::TempDir, Pretend, Daily) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let daily = Daily::new(&desk);
        (dir, desk, daily)
    }

    #[test]
    fn jobs_that_come_back_are_read_in_both_languages() {
        let read = |request: &str| match understand(request) {
            Some(Ask::New {
                what,
                days,
                at,
                remind,
            }) => (what, say_days(days), say_time(at), remind),
            other => panic!("{request}: {other:?}"),
        };
        let is = |request: &str, what: &str, days: &str, at: &str, remind: bool| {
            let wanted = (what.into(), days.into(), at.into(), remind);
            assert_eq!(read(request), wanted, "{request}");
        };
        is(
            "Every day at 10, check my sales page and tell me",
            "check my sales page and tell me",
            "every day",
            "10:00 AM",
            false,
        );
        is(
            "check my sales page every weekday at 9:30 am",
            "check my sales page",
            "every weekday",
            "9:30 AM",
            false,
        );
        is(
            "Every Monday and Thursday at 6 pm sort my Downloads",
            "sort my Downloads",
            "every Monday and Thursday",
            "6:00 PM",
            false,
        );
        is(
            "every evening at 8 remind me to water the plants",
            "water the plants",
            "every day",
            "8:00 PM",
            true,
        );
        is(
            "at 7 am every day read the news page",
            "read the news page",
            "every day",
            "7:00 AM",
            false,
        );
        is(
            "প্রতিদিন সকাল ১০টায় আমার সেলস পেজ দেখো",
            "আমার সেলস পেজ দেখো",
            "every day",
            "10:00 AM",
            false,
        );
        is(
            "প্রতি সোমবার রাত ৯টায় বিল দিতে মনে করিয়ে দিও",
            "বিল দিতে",
            "every Monday",
            "9:00 PM",
            true,
        );
        assert_eq!(understand("every morning check my mail"), Some(Ask::NoTime));
        assert_eq!(understand("show my daily jobs"), Some(Ask::List));
        assert_eq!(
            understand("stop the daily job about sales"),
            Some(Ask::Off("sales".into()))
        );
        for no in [
            "every day I am tired",
            "scroll every 10 seconds",
            "what is the daily limit?",
            "stop",
            "open the daily star",
        ] {
            let read = understand(no);
            assert!(read.is_none(), "{no}: {read:?}");
        }
    }

    #[test]
    fn a_pretend_week_runs_each_job_once_a_day() {
        let (_dir, desk, daily) = daily();
        let weekdays = [true, true, true, true, true, false, false];
        // Set up at noon: today's 10 o'clock is over.
        let id = daily
            .keep(job("check the page", weekdays, 10), at(DAY, 12, 0))
            .unwrap()
            .id;
        let mut ran = Vec::new();
        for day in DAY..DAY + 7 {
            for hour in 0..24 {
                let now = at(day, hour, 1);
                let tick =
                    Duration::from_secs(((day - DAY) * 86_400) as u64 + u64::from(hour) * 3600);
                for event in daily.look(now, tick, true) {
                    assert_eq!(event, Event::Start(id.clone()));
                    assert!(daily.begins(&id, now).is_some());
                    // Asked twice, it still begins once.
                    assert!(daily.begins(&id, now).is_none());
                    daily.went(&id, day, "finished", "All good.", Vec::new());
                    ran.push((weekday(day), hour));
                }
            }
        }
        // Thursday, Friday, then Monday and Tuesday.
        assert_eq!(ran, [(3, 10), (4, 10), (0, 10), (1, 10)]);
        assert_eq!(Daily::new(&desk).all(), daily.all());
    }

    #[test]
    fn sleep_busy_hands_and_a_late_start_mean_missed_not_a_surprise() {
        let (_dir, _desk, daily) = daily();
        let id = daily
            .keep(job("check the page", ALL, 10), at(DAY, 9, 0))
            .unwrap()
            .id;
        let tick = Duration::from_secs;
        // The user works from 10 to 11: it waits, then begins.
        assert!(daily.look(at(DAY, 10, 0), tick(0), false).is_empty());
        assert_eq!(daily.look(at(DAY, 11, 0), tick(3600), true).len(), 1);
        // Sent already: not sent twice.
        assert!(daily.look(at(DAY, 11, 1), tick(3660), true).is_empty());
        daily.begins(&id, at(DAY, 11, 1)).unwrap();
        // The next day the computer wakes up at 15:00.
        assert!(
            daily
                .look(at(DAY + 1, 15, 0), tick(90_000), true)
                .is_empty()
        );
        let last = daily.find(&id).unwrap().last.unwrap();
        assert_eq!((last.day, last.how.as_str()), (DAY + 1, "missed"));
        // It slept for three days.
        assert!(
            daily
                .look(at(DAY + 5, 8, 0), tick(400_000), true)
                .is_empty()
        );
        assert_eq!(daily.find(&id).unwrap().last.unwrap().day, DAY + 4);
        assert_eq!(daily.look(at(DAY + 5, 10, 0), tick(410_000), true).len(), 1);
    }

    #[test]
    fn two_at_once_begin_one_after_the_other() {
        let (_dir, _desk, daily) = daily();
        let now = at(DAY, 9, 0);
        let first = daily.keep(job("first", ALL, 10), now).unwrap().id;
        let second = daily.keep(job("second", ALL, 10), now).unwrap().id;
        let now = at(DAY, 10, 0);
        let events = daily.look(now, Duration::ZERO, true);
        assert_eq!(events, [Event::Start(first.clone())]);
        daily.begins(&first, now).unwrap();
        let events = daily.look(now, Duration::from_secs(5), true);
        assert_eq!(events, [Event::Start(second)]);
    }

    #[test]
    fn summer_time_neither_skips_nor_repeats_a_day() {
        let (_dir, _desk, daily) = daily();
        let mut early = job("early", ALL, 2);
        early.at = 2 * 60 + 30;
        let id = daily.keep(early, at(DAY, 1, 0)).unwrap().id;
        // The clock jumps from 2:00 to 3:00.
        assert_eq!(daily.look(at(DAY, 3, 0), Duration::ZERO, true).len(), 1);
        daily.begins(&id, at(DAY, 3, 0)).unwrap();
        // It goes back from 3:00 to 2:00: the same day, so not again.
        let again = daily.look(at(DAY, 2, 30), Duration::from_secs(900), true);
        assert!(again.is_empty());
    }

    #[test]
    fn three_failures_turn_it_off_and_a_reminder_only_speaks() {
        let (_dir, _desk, daily) = daily();
        let id = daily
            .keep(job("a page", ALL, 10), at(DAY, 9, 0))
            .unwrap()
            .id;
        let fail = |day| daily.went(&id, day, "error", "No answer.", Vec::new());
        assert!(fail(DAY).is_none() && fail(DAY + 1).is_none());
        assert!(fail(DAY + 2).unwrap().contains("turned it off"));
        assert!(!daily.find(&id).unwrap().on);
        let mut one = job("drink water", ALL, 11);
        one.place = Place::Remind;
        daily.keep(one, at(DAY, 9, 0)).unwrap();
        // Also with busy hands, as it touches nothing.
        let said = daily.look(at(DAY, 11, 0), Duration::ZERO, false);
        assert_eq!(said, [Event::Say("Reminder: drink water.".into())]);
        assert!(daily.look(at(DAY, 11, 0), Duration::ZERO, false).is_empty());
    }
}
