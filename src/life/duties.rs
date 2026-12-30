//! "My jobs": the few daily jobs of the user that Mikuda should learn to do
//! right every time (`safety.md` 12zb). Kept in `my-jobs.json`. A job is a
//! request in the user's own words. At its time Mikuda says so; the user
//! starts it, and says after it whether it was right. Nothing here acts:
//! starting one is asking for it, with every rule of a request.

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{
    Store, daily, new_id,
    when::{self, Moment, a_weekday},
};
use crate::{memory, routines, system::System, tongue::own};

const FILE: &str = "my-jobs.json";
pub const JOBS_AT_MOST: usize = 10;
/// Right this often in a row, and Mikuda knows it.
pub const GOAL: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Duty {
    pub id: String,
    /// The request, as the user says it.
    pub what: String,
    pub days: [bool; 7],
    /// Minutes since midnight. None: only when the user asks for it.
    pub at: Option<u32>,
    /// The last day its time was told.
    told: i64,
    /// The day it is due and was not begun yet.
    due: Option<i64>,
    /// It was done, and the user did not say yet whether it was right.
    asks: bool,
    /// Right this often in a row.
    pub row: u32,
    pub right: u32,
    pub wrong: u32,
}

impl Duty {
    fn from_json(value: &Value) -> Option<Self> {
        let mut days = [false; 7];
        for day in value["days"].as_array()? {
            days[a_weekday(&day.as_str()?.to_lowercase())?] = true;
        }
        let count = |name: &str| value[name].as_u64().unwrap_or(0) as u32;
        Some(Self {
            id: value["id"].as_str()?.into(),
            what: memory::clean(value["what"].as_str()?),
            days,
            at: value["at"]
                .as_u64()
                .map(|at| at as u32)
                .filter(|at| *at < 1440),
            told: value["told"].as_i64().unwrap_or(0),
            due: value["due"].as_i64(),
            asks: value["asks"] == true,
            row: count("row"),
            right: count("right"),
            wrong: count("wrong"),
        })
        .filter(|duty| !duty.what.is_empty())
    }

    fn to_json(&self) -> Value {
        let days: Vec<&str> = (0..7)
            .filter(|day| self.days[*day])
            .map(|day| when::DAYS[day])
            .collect();
        json!({"id": self.id, "what": self.what, "days": days, "at": self.at,
               "told": self.told, "due": self.due, "asks": self.asks, "row": self.row,
               "right": self.right, "wrong": self.wrong})
    }

    fn when(&self) -> String {
        self.at.map_or_else(
            || "When you ask".into(),
            |at| format!("{} at {}", daily::say_days(self.days), when::say_time(at)),
        )
    }

    pub fn view(&self) -> Value {
        json!({"id": self.id, "what": self.what, "when": self.when(), "row": self.row,
               "goal": GOAL, "right": self.right, "wrong": self.wrong})
    }
}

pub struct Duties {
    store: Store,
    list: Mutex<Vec<Duty>>,
}

const GONE: &str = "That job is gone.";

impl Duties {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        let list = store.read().iter().filter_map(Duty::from_json).collect();
        Self {
            store,
            list: Mutex::new(list),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Duty>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &[Duty]) -> Result<(), String> {
        self.store.write(list.iter().map(Duty::to_json).collect())
    }

    pub fn all(&self) -> Vec<Duty> {
        self.lock().clone()
    }

    pub fn find(&self, id: &str) -> Option<Duty> {
        self.lock().iter().find(|duty| duty.id == id).cloned()
    }

    /// "fill my sales sheet every day at 10", or only "fill my sales sheet".
    pub fn add(&self, line: &str, now: Moment) -> Result<(), String> {
        let line = line.trim();
        let (what, days, at) = match daily::understand(line) {
            Some(daily::Ask::New { what, days, at, .. }) => (what, days, Some(at)),
            Some(daily::Ask::NoTime) => {
                return Err("At what time? Say it as \"every day at 10 am\".".into());
            }
            _ => (line.to_owned(), [true; 7], None),
        };
        let what = memory::clean(&what);
        if what.is_empty() || what.chars().count() > 300 {
            return Err("Say the job in a few words.".into());
        }
        if memory::private(&what) || memory::tells_secret(&what) {
            return Err("That looks like something private, so I did not keep it.".into());
        }
        let mut list = self.lock();
        if list.len() >= JOBS_AT_MOST {
            return Err("Ten jobs are enough to learn. Delete one first.".into());
        }
        if list
            .iter()
            .any(|duty| routines::key(&duty.what) == routines::key(&what))
        {
            return Err("That job is there already.".into());
        }
        list.push(Duty {
            id: new_id(),
            what,
            days,
            // Its time is over today: it begins with the next one.
            told: if at.is_some_and(|at| at <= now.minute()) {
                now.day
            } else {
                now.day - 1
            },
            at,
            due: None,
            asks: false,
            row: 0,
            right: 0,
            wrong: 0,
        });
        self.save(&list)
    }

    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut list = self.lock();
        list.retain(|duty| duty.id != id);
        self.save(&list)
    }

    fn change(&self, id: &str, what: impl FnOnce(&mut Duty)) -> Result<(), String> {
        let mut list = self.lock();
        what(list.iter_mut().find(|duty| duty.id == id).ok_or(GONE)?);
        self.save(&list)
    }

    pub fn not_today(&self, id: &str) -> Result<(), String> {
        self.change(id, |duty| duty.due = None)
    }

    /// The user says how it went. Only their word counts.
    pub fn mark(&self, id: &str, right: bool) -> Result<(), String> {
        self.change(id, |duty| {
            // One answer for each time it was done.
            if !std::mem::take(&mut duty.asks) {
                return;
            }
            if right {
                duty.row += 1;
                duty.right += 1;
            } else {
                duty.row = 0;
                duty.wrong += 1;
            }
        })
    }

    /// A request ended. When it was one of these jobs, ask how it went. One
    /// that failed is wrong already; one the user stopped says nothing.
    pub fn ran(&self, request: &str, how: &str) {
        let wanted = routines::key(request);
        let mut list = self.lock();
        let Some(duty) = list
            .iter_mut()
            .find(|duty| routines::key(&duty.what) == wanted)
        else {
            return;
        };
        match how {
            "finished" => {
                duty.asks = true;
                duty.due = None;
            }
            "error" | "refused" => {
                duty.asks = false;
                duty.row = 0;
                duty.wrong += 1;
            }
            _ => return,
        }
        let _ = self.save(&list);
    }

    /// What to say now, as the time of a job has come. One that is much too
    /// late only waits in the Planner.
    pub fn look(&self, now: Moment) -> Vec<String> {
        let mut list = self.lock();
        let mut say = Vec::new();
        let mut changed = false;
        for duty in list.iter_mut() {
            // What was not begun yesterday is over.
            if duty.due.is_some_and(|day| day != now.day) {
                duty.due = None;
                changed = true;
            }
            let Some(at) = duty.at else { continue };
            if duty.told >= now.day || at > now.minute() || !duty.days[when::weekday(now.day)] {
                continue;
            }
            duty.told = now.day;
            duty.due = Some(now.day);
            changed = true;
            if now.minute() - at <= daily::LATE {
                say.push(format!(
                    "It is time for: {}. Say it, or click Start in the Planner.",
                    own(&duty.what)
                ));
            }
        }
        if changed {
            let _ = self.save(&list);
        }
        say
    }

    /// For "Waiting for you": the kind, the id and the job.
    pub fn waiting(&self) -> Vec<(&'static str, String, String)> {
        self.lock()
            .iter()
            .filter_map(|duty| {
                let kind = if duty.asks {
                    "duty-asks"
                } else if duty.due.is_some() {
                    "duty-due"
                } else {
                    return None;
                };
                Some((kind, duty.id.clone(), duty.what.clone()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn desk() -> (tempfile::TempDir, Pretend) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().into());
        (dir, desk)
    }

    fn at(day: i64, hour: u32, minute: u32) -> Moment {
        Moment {
            day,
            secs: (hour * 60 + minute) * 60,
        }
    }

    #[test]
    fn a_job_is_told_at_its_time_once_and_starts_nothing() {
        let (_dir, desk) = desk();
        let duties = Duties::new(&desk);
        duties
            .add("fill my sales sheet every day at 10 am", at(100, 9, 0))
            .unwrap();
        assert_eq!(duties.all()[0].what, "fill my sales sheet");
        assert!(duties.look(at(100, 9, 59)).is_empty());
        let said = duties.look(at(100, 10, 0));
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("fill my sales sheet"));
        assert!(duties.look(at(100, 10, 1)).is_empty(), "only once");
        assert_eq!(duties.waiting()[0].0, "duty-due");
        // The computer was off until the evening: it waits, with no words.
        assert!(duties.look(at(101, 18, 0)).is_empty());
        assert_eq!(duties.waiting()[0].0, "duty-due");
        assert!(duties.look(at(102, 0, 5)).is_empty());
        assert!(duties.waiting().is_empty(), "yesterday is over");
    }

    #[test]
    fn only_the_users_word_counts_and_one_mistake_starts_again() {
        let (_dir, desk) = desk();
        let duties = Duties::new(&desk);
        duties.add("fill my sales sheet", at(100, 9, 0)).unwrap();
        let id = duties.all()[0].id.clone();
        let row = || duties.find(&id).unwrap().row;
        duties.mark(&id, true).unwrap();
        assert_eq!(row(), 0, "it was not done yet");
        for _ in 0..3 {
            duties.ran("Mikuda, fill my sales sheet.", "finished");
            assert_eq!(duties.waiting()[0].0, "duty-asks");
            duties.mark(&id, true).unwrap();
            duties.mark(&id, true).unwrap();
        }
        assert_eq!(row(), 3, "one answer each time");
        duties.ran("fill my sales sheet", "stopped");
        duties.ran("another thing", "error");
        assert_eq!(row(), 3);
        duties.ran("fill my sales sheet", "error");
        assert_eq!(row(), 0);
        duties.ran("fill my sales sheet", "finished");
        duties.mark(&id, false).unwrap();
        // All of it is there after a new start.
        let again = Duties::new(&desk).find(&id).unwrap();
        assert_eq!((again.row, again.right, again.wrong), (0, 3, 2));
    }

    #[test]
    fn ten_at_most_none_twice_and_nothing_private() {
        let (_dir, desk) = desk();
        let duties = Duties::new(&desk);
        let now = at(100, 9, 0);
        assert!(duties.add("  ", now).is_err());
        assert!(duties.add("my password is hunter2 log in", now).is_err());
        for one in 0..10 {
            duties.add(&format!("job {one}"), now).unwrap();
        }
        assert!(duties.add("Job 3.", now).is_err());
        assert!(duties.add("one more", now).is_err());
        assert_eq!(duties.all().len(), 10);
    }
}
