//! What the window shows when the user looks back or ahead: how much AI was
//! used, the days with their jobs and reminders, and the files that were made.
//! All of it is read from what Mikuda keeps on this computer already.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use super::{Answer, Window};
use crate::{
    brain::{
        Choice, left,
        link::{self, Service},
    },
    life::{
        daily::Place,
        when::{Moment, day_of, weekday},
    },
    speed,
    ui::timer_label,
};

/// The services that say how much credit is left.
const ASKED: [Service; 2] = [Service::OpenRouter, Service::DeepSeek];
const DAY: i64 = 86_400;
/// The calendar shows this many days before and after today.
const BEFORE: i64 = 62;
const AFTER: i64 = 100;
const FILES_AT_MOST: usize = 300;

/// The local day of a time as task-times.csv writes it, in UTC.
pub(super) fn local_day(written: &str, ahead: i64) -> Option<i64> {
    let number = |from: usize, to: usize| written.get(from..to)?.parse::<u32>().ok();
    let day = day_of(i64::from(number(0, 4)?), number(5, 7)?, number(8, 10)?)?;
    let seconds = number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    Some((day * DAY + i64::from(seconds) + ahead).div_euclid(DAY))
}

impl Window {
    /// How far the clock here is ahead of UTC, in seconds, and what it says.
    pub(super) fn here(&self) -> Option<(Moment, i64)> {
        let system = &*self.parts.system;
        let now = Moment::now(system)?;
        let utc = system.calendar().cast_signed();
        // The two clocks are read one after the other: whole minutes only.
        let ahead = (now.day * DAY + i64::from(now.secs) - utc + 30).div_euclid(60) * 60;
        Some((now, ahead))
    }

    /// Each day and brain added up, the newest day first. No request's words.
    pub(super) fn usage(&self) -> Answer {
        let Some((now, ahead)) = self.here() else {
            return Answer::text(409, "I cannot read the clock of this computer yet.");
        };
        let folder = self.parts.system.data_folder();
        let rows = folder.map_or_else(Vec::new, |folder| speed::all_rows(&folder));
        let mut sums: BTreeMap<(i64, String, String), [f64; 7]> = BTreeMap::new();
        for row in &rows {
            let Some(day) = local_day(&row.time, ahead) else {
                continue;
            };
            let sum = sums
                .entry((day, row.brain.clone(), row.model.clone()))
                .or_default();
            let cost = left::cost(&row.model, row.read, row.written, row.kept);
            let asked = row.replies.unwrap_or(0.0) > 0.0;
            let more = [
                1.0,
                f64::from(row.replies.unwrap_or(0.0)),
                row.read as f64,
                row.written as f64,
                f64::from(row.all.unwrap_or(0.0)),
                cost.unwrap_or(0.0),
                // The AI answered, and what it costs is not known.
                f64::from(u8::from(asked && cost.is_none())),
            ];
            for (sum, more) in sum.iter_mut().zip(more) {
                *sum += more;
            }
        }
        let all: Vec<Value> = sums
            .iter()
            .rev()
            .map(
                |((day, brain, model), [tasks, replies, read, written, seconds, cost, unknown])| {
                    json!({"day": day, "brain": brain, "tasks": tasks, "replies": replies,
                       "read": read, "written": written, "seconds": seconds.round(),
                       "model": model, "cost": cost, "unknown": unknown})
                },
            )
            .collect();
        // A limit whose time is over says nothing any more.
        let clock = self.parts.system.calendar();
        let left: Vec<Value> = self
            .parts
            .life
            .left
            .all()
            .into_iter()
            .filter(|one| one["resets"].as_u64().is_none_or(|at| at > clock))
            .collect();
        let system = &*self.parts.system;
        let asks: Vec<&str> = ASKED
            .iter()
            .filter(|one| {
                one.key()
                    .is_some_and(|key| crate::keys::get(system, key).is_some())
            })
            .map(|one| one.name())
            .collect();
        let plan = Choice::saved(system)
            .filter(|one| matches!(one, Choice::ClaudeCode | Choice::Codex))
            .map(|one| one.title());
        Answer::json(
            &json!({"today": now.day, "clock": clock, "rows": all, "left": left,
                             "asks": asks, "plan": plan, "prices": left::PRICES_OF}),
        )
    }

    /// The user wants to know what is left at the services with a key.
    pub(super) fn ask_left(&self) -> Answer {
        let system = &*self.parts.system;
        let mut wrong = None;
        for service in ASKED {
            if service
                .key()
                .is_none_or(|key| crate::keys::get(system, key).is_none())
            {
                continue;
            }
            match link::credit(system, service) {
                Ok(credit) => {
                    self.parts
                        .life
                        .left
                        .credit(service.name(), &credit, system.calendar());
                }
                Err(why) => wrong = Some(format!("{}: {why}", service.name())),
            }
        }
        super::answered(wrong.map_or(Ok(()), Err))
    }

    /// What is on each day: the jobs that come back, the user's own jobs,
    /// reminders and tasks.
    pub(super) fn calendar(&self) -> Answer {
        let Some((now, ahead)) = self.here() else {
            return Answer::text(409, "I cannot read the clock of this computer yet.");
        };
        let life = &self.parts.life;
        let mut all = Vec::new();
        let mut add = |day: i64, at: Option<u32>, kind: &str, what: &str| {
            if (now.day - BEFORE..=now.day + AFTER).contains(&day) {
                all.push(json!({"day": day, "at": at, "kind": kind, "what": what}));
            }
        };
        for job in life.daily.all() {
            let kind = if matches!(job.place, Place::Remind) {
                "reminder"
            } else {
                "job"
            };
            if let Some(last) = &job.last {
                add(last.day, Some(job.at), "done", &job.what);
            }
            // The first day is the job's own answer, as it knows what is over.
            if let Some(first) = job.next(now) {
                for day in (first..=now.day + AFTER).filter(|day| job.days[weekday(*day)]) {
                    add(day, Some(job.at), kind, &job.what);
                }
            }
        }
        for duty in life.duties.all() {
            // One with no time comes only when the user asks for it.
            let Some(at) = duty.at else {
                continue;
            };
            let days = (now.day..=now.day + AFTER).filter(|day| duty.days[weekday(*day)]);
            for day in days.filter(|day| *day > now.day || at >= now.minute()) {
                add(day, Some(at), "mine", &duty.what);
            }
        }
        for (due, what) in life.timers.waiting() {
            let local = due.cast_signed() + ahead;
            let minute = (local.rem_euclid(DAY) / 60) as u32;
            add(
                local.div_euclid(DAY),
                Some(minute),
                "reminder",
                &timer_label(&what),
            );
        }
        for task in life.tasks.all() {
            match (task.done, task.day) {
                (Some(done), _) => add(done, None, "done", &task.what),
                (None, Some(day)) => add(day, task.at, "task", &task.what),
                (None, None) => {}
            }
        }
        all.sort_by_key(|one| {
            (
                one["day"].as_i64(),
                one["at"].as_u64().is_some(),
                one["at"].as_u64(),
            )
        });
        Answer::json(&json!({"today": now.day, "days": all}))
    }

    /// The files Mikuda made or changed that are still there, newest first.
    /// Where they are stays out of the page, but for the folder's name.
    pub(super) fn library(&self) -> Answer {
        let mut seen = HashSet::new();
        let mut all = Vec::new();
        for entry in self.parts.history.all() {
            let files = entry.undo.as_ref().filter(|_| !entry.undone);
            let files = files.map(|undo| undo.files()).unwrap_or_default();
            for (at, file) in files.iter().enumerate() {
                if all.len() >= FILES_AT_MOST || !file.is_file() || !seen.insert(file.clone()) {
                    continue;
                }
                let name = |part: Option<&std::ffi::OsStr>| {
                    part.map(|part| part.to_string_lossy().into_owned())
                };
                all.push(json!({
                    "id": format!("{} {at}", entry.id),
                    "name": name(file.file_name()),
                    "folder": name(file.parent().and_then(|folder| folder.file_name())),
                    "end": name(file.extension()).unwrap_or_default().to_lowercase(),
                    "at": entry.at,
                    "request": entry.request,
                }));
            }
        }
        Answer::json(&json!({"files": all}))
    }

    /// Show one of them in its folder. It is never opened, so nothing starts.
    pub(super) fn library_show(&self, which: &str) -> Answer {
        let file = which.split_once(' ').and_then(|(id, at)| {
            let entry = self.parts.history.find(id).filter(|one| !one.undone)?;
            entry.undo?.files().get(at.parse::<usize>().ok()?).cloned()
        });
        let Some(file) = file.filter(|file| file.is_file()) else {
            return Answer::text(404, "That file is not there any more.");
        };
        super::answered(match self.parts.system.files() {
            Some(files) => files.show(&file),
            None => Err("Files are not built on this system yet.".into()),
        })
    }
}
