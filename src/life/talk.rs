//! The morning plan and the evening report, each once a day and off at
//! first; and the work that was begun and not ended. See `safety.md` 12n.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde_json::{Value, json};

use super::{
    Store, new_id,
    when::{Moment, Words},
};
use crate::{memory, settings, system::System};

const TALKS: &str = "talks.json";
const UNFINISHED: &str = "unfinished.json";
const UNFINISHED_AT_MOST: usize = 20;
/// Older than this many days, it is not offered any more.
const TOO_OLD: i64 = 14;
/// Hours of the day for each talk, from and until.
const MORNING: (u32, u32) = (5, 12);
const EVENING: (u32, u32) = (18, 24);
/// It speaks only to somebody who is there: a hand moved this lately.
pub const HERE: Duration = Duration::from_secs(120);

/// Settings, each off until a click.
pub const MORNING_ON: &str = "morning";
pub const EVENING_ON: &str = "evening";
/// Whether a brain gets the last requests when the user speaks of them.
pub const RECALL_ON: &str = "recall";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Talk {
    Morning,
    Evening,
}

/// Something begun and not ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Unfinished {
    pub id: String,
    pub request: String,
    /// "you stopped it" and the like.
    pub how: String,
    pub day: i64,
}

pub struct Talks {
    store: Store,
    told: Mutex<(Option<i64>, Option<i64>)>,
    unfinished: Store,
    open: Mutex<Vec<Unfinished>>,
}

impl Talks {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, TALKS);
        let told = store
            .read()
            .first()
            .map(|told| (told["morning"].as_i64(), told["evening"].as_i64()))
            .unwrap_or_default();
        let unfinished = Store::new(system, UNFINISHED);
        let open = unfinished
            .read()
            .iter()
            .filter_map(|one| {
                Some(Unfinished {
                    id: one["id"].as_str()?.into(),
                    request: memory::clean(one["request"].as_str()?),
                    how: memory::clean(one["how"].as_str()?),
                    day: one["day"].as_i64()?,
                })
            })
            .collect();
        Self {
            store,
            told: Mutex::new(told),
            unfinished,
            open: Mutex::new(open),
        }
    }

    /// Which talk is due, once: only when it is on and somebody is there.
    pub fn due(&self, system: &dyn System, now: Moment, here: bool) -> Option<Talk> {
        let hour = now.secs / 3600;
        let within = |(from, until): (u32, u32)| (from..until).contains(&hour);
        let mut told = self.told.lock().unwrap_or_else(|e| e.into_inner());
        let on = |name| settings::on(system, name) == Some(true);
        let talk = if within(MORNING) && told.0.is_none_or(|day| day < now.day) && here {
            Talk::Morning
        } else if within(EVENING) && told.1.is_none_or(|day| day < now.day) && here {
            Talk::Evening
        } else {
            return None;
        };
        match talk {
            Talk::Morning if on(MORNING_ON) => told.0 = Some(now.day),
            Talk::Evening if on(EVENING_ON) => told.1 = Some(now.day),
            _ => return None,
        }
        // Not saved, it could be told again after a restart: then rather not.
        self.store
            .write(vec![json!({"morning": told.0, "evening": told.1})])
            .ok()
            .map(|()| talk)
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Unfinished>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, open: &[Unfinished]) {
        // Not kept only means it is not offered.
        let _ = self.unfinished.write(
            open.iter()
                .map(|one| {
                    json!({"id": one.id, "request": one.request, "how": one.how, "day": one.day})
                })
                .collect::<Vec<Value>>(),
        );
    }

    /// The newest first, without the old ones.
    pub fn unfinished(&self, today: i64) -> Vec<Unfinished> {
        let open = self.lock();
        let fresh = open.iter().filter(|one| today - one.day <= TOO_OLD);
        fresh.rev().cloned().collect()
    }

    /// A request ended before it was done.
    pub fn cut(&self, request: &str, how: &str, day: i64) {
        let request = memory::clean(request);
        // Small talk and one-word orders are not work to go on with.
        if request.split_whitespace().count() < 3 || memory::private(&request) {
            return;
        }
        let mut open = self.lock();
        open.retain(|one| !one.request.eq_ignore_ascii_case(&request));
        open.push(Unfinished {
            id: new_id(),
            request: request.chars().take(300).collect(),
            how: how.into(),
            day,
        });
        if open.len() > UNFINISHED_AT_MOST {
            open.remove(0);
        }
        self.save(&open);
    }

    /// It was done after all, or the user went on with it.
    pub fn done(&self, request: &str) {
        let request = memory::clean(request);
        let mut open = self.lock();
        let before = open.len();
        open.retain(|one| !one.request.eq_ignore_ascii_case(&request));
        if open.len() != before {
            self.save(&open);
        }
    }

    pub fn find(&self, id: &str) -> Option<Unfinished> {
        self.lock().iter().find(|one| one.id == id).cloned()
    }

    /// "Forget it". Gives how many went.
    pub fn forget(&self, id: Option<&str>) -> usize {
        let mut open = self.lock();
        let before = open.len();
        open.retain(|one| id.is_some_and(|id| one.id != id));
        self.save(&open);
        before - open.len()
    }

    /// The newest one with all these words, or the newest of all.
    pub fn meant(&self, which: &str, today: i64) -> Option<Unfinished> {
        let wanted: Vec<&str> = which
            .split_whitespace()
            .filter(|word| !matches!(*word, "the" | "that" | "my" | "a" | "thing" | "one"))
            .collect();
        self.unfinished(today).into_iter().find(|one| {
            let words = Words::new(&one.request).plain;
            wanted.iter().all(|word| words.iter().any(|w| w == word))
        })
    }
}

/// A request about unfinished work or what waits.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// "What is waiting for me?"
    Waiting,
    Unfinished,
    /// Go on with the unfinished one that has these words.
    GoOn(String),
    Forget,
    Morning,
    Evening,
}

pub fn understand(request: &str) -> Option<Ask> {
    let said = crate::instant::words::words(request).replace(['\'', '’'], "");
    let bengali = |all: &[&str]| {
        let plain = crate::instant::bangla::plain(request);
        all.iter()
            .any(|one| crate::instant::bangla::plain(one) == plain)
    };
    if bengali(&["কী বাকি আছে", "কি বাকি আছে", "আমার জন্য কী আছে"])
    {
        return Some(Ask::Waiting);
    }
    Some(match said.as_str() {
        // The end "for me" is taken off as politeness.
        "what is waiting" | "whats waiting" | "what waits" | "what needs me" | "waiting" => {
            Ask::Waiting
        }
        "what is unfinished"
        | "whats unfinished"
        | "show unfinished work"
        | "show my unfinished work"
        | "what did we not finish" => Ask::Unfinished,
        "forget the unfinished work" | "forget unfinished work" => Ask::Forget,
        "good morning report" | "morning report" | "give me the morning plan" => Ask::Morning,
        "evening report" | "give me the evening report" | "what did you do today" => Ask::Evening,
        said => {
            let which = said
                .strip_prefix("go on with the unfinished ")
                .or_else(|| said.strip_prefix("finish the unfinished "))
                .or_else(|| said.strip_prefix("go on with "))?;
            Ask::GoOn(which.to_owned())
        }
    })
}

/// "That thing from yesterday": the user speaks of earlier work.
pub fn speaks_of_earlier(request: &str) -> bool {
    let words = Words::new(request).plain;
    let has = |word: &str| words.iter().any(|one| one == word);
    has("yesterday")
        || has("earlier")
        || has("again") && has("same")
        || words.windows(2).any(|two| {
            matches!(
                (two[0].as_str(), two[1].as_str()),
                ("last", "time") | ("that", "thing") | ("this", "morning")
            )
        })
        || words
            .iter()
            .any(|word| super::when::is(word, &["গতকাল", "গতকালের", "আগেরটা"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn desk() -> (tempfile::TempDir, Pretend) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        (dir, desk)
    }

    fn at(day: i64, hour: u32) -> Moment {
        Moment {
            day,
            secs: hour * 3600,
        }
    }

    #[test]
    fn each_talk_is_off_at_first_and_then_once_a_day() {
        let (_dir, desk) = desk();
        let talks = Talks::new(&desk);
        assert_eq!(talks.due(&desk, at(5, 8), true), None);
        settings::set(&desk, &[(MORNING_ON, Some("true".into()))]).unwrap();
        // Nobody is there.
        assert_eq!(talks.due(&desk, at(5, 8), false), None);
        assert_eq!(talks.due(&desk, at(5, 8), true), Some(Talk::Morning));
        assert_eq!(talks.due(&desk, at(5, 9), true), None);
        // Not again after a restart, and not in the evening.
        let again = Talks::new(&desk);
        assert_eq!(again.due(&desk, at(5, 9), true), None);
        assert_eq!(again.due(&desk, at(5, 20), true), None);
        assert_eq!(again.due(&desk, at(6, 7), true), Some(Talk::Morning));
    }

    #[test]
    fn unfinished_work_is_kept_until_done_or_forgotten() {
        let (_dir, desk) = desk();
        let talks = Talks::new(&desk);
        talks.cut("make a banner for the shop", "you stopped it", 5);
        talks.cut("stop it", "you stopped it", 5);
        talks.cut("my password is hunter two", "you stopped it", 5);
        talks.cut("sort the bills of May", "it ended with a problem", 6);
        let again = Talks::new(&desk);
        assert_eq!(again.unfinished(6).len(), 2);
        assert_eq!(again.unfinished(6)[0].request, "sort the bills of May");
        assert_eq!(again.unfinished(20).len(), 1, "one is too old");
        let banner = again.meant("the banner", 6).unwrap();
        assert_eq!(banner.request, "make a banner for the shop");
        assert!(again.meant("the house", 6).is_none());
        again.done("Make a banner for the shop");
        assert_eq!(again.forget(None), 1);
        assert!(Talks::new(&desk).unfinished(6).is_empty());
    }

    #[test]
    fn the_words_are_known() {
        assert_eq!(understand("What's waiting for me?"), Some(Ask::Waiting));
        assert_eq!(
            understand("go on with the banner"),
            Some(Ask::GoOn("the banner".into()))
        );
        assert_eq!(understand("go on"), None);
        assert!(speaks_of_earlier("finish that thing from yesterday"));
        assert!(!speaks_of_earlier("open the last page"));
    }
}
