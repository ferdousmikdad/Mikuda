//! Powers: what Mikuda may send without a click, for one app, to people the
//! user picked, at most so many a day. Only sending can be given
//! (`safety.md` 12y, 5 and 6).

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{life::Store, system::System};

const MOST_A_DAY: u32 = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Power {
    pub app: String,
    /// The ids of people in the people book.
    pub people: Vec<String>,
    pub a_day: u32,
    day: i64,
    used: u32,
}

impl Power {
    fn read(value: &Value) -> Option<Self> {
        let number = |name: &str| value[name].as_u64().unwrap_or(0) as u32;
        Some(Self {
            app: value["app"].as_str()?.into(),
            people: value["people"]
                .as_array()?
                .iter()
                .filter_map(|one| Some(one.as_str()?.to_owned()))
                .collect(),
            a_day: number("a_day").clamp(1, MOST_A_DAY),
            day: value["day"].as_i64().unwrap_or(0),
            used: number("used"),
        })
    }

    fn written(&self) -> Value {
        json!({"app": self.app, "people": self.people, "a_day": self.a_day,
               "day": self.day, "used": self.used})
    }
}

/// A power that was read out whole and waits for the second click.
struct Asked {
    app: String,
    people: Vec<String>,
    a_day: u32,
    at: Duration,
}

/// The second click is not the second half of a double click, and not one
/// long after the sentence was read.
const SOON: Duration = Duration::from_millis(700);
const LATE: Duration = Duration::from_secs(120);

pub struct Powers {
    asked: Mutex<Option<Asked>>,
    all: Mutex<Vec<Power>>,
    store: Store,
}

impl Powers {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, "powers.json");
        let all = store.read().iter().filter_map(Power::read).collect();
        Self {
            asked: Mutex::default(),
            all: Mutex::new(all),
            store,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Power>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Power]) -> Result<(), String> {
        self.store.write(all.iter().map(Power::written).collect())
    }

    pub fn all(&self) -> Vec<Power> {
        self.lock().clone()
    }

    /// The first click: the whole power in one sentence.
    pub fn ask(
        &self,
        app: &str,
        people: Vec<String>,
        names: &[String],
        a_day: u32,
        now: Duration,
    ) -> Result<String, String> {
        if people.is_empty() || names.len() != people.len() {
            return Err("Pick at least one person.".into());
        }
        let a_day = a_day.clamp(1, MOST_A_DAY);
        let does = match app {
            "gmail" => "send mail without asking you",
            "whatsapp" => "open WhatsApp with the words without asking you",
            _ => return Err("Only sending mail or messages can be given.".into()),
        };
        let said = format!(
            "Mikuda may {does}, only when you ask for it by name, only to {}, and at most {a_day} \
             a day.",
            names.join(", ")
        );
        let asked = Asked {
            app: app.into(),
            people,
            a_day,
            at: now,
        };
        *self.asked.lock().unwrap_or_else(|e| e.into_inner()) = Some(asked);
        Ok(said)
    }

    /// The second click agrees to exactly that sentence.
    pub fn agree(&self, now: Duration) -> Result<(), String> {
        let mut asked = self.asked.lock().unwrap_or_else(|e| e.into_inner());
        let passed = |one: &Asked| now.saturating_sub(one.at);
        if asked.as_ref().is_some_and(|one| passed(one) < SOON) {
            return Err("Read it first, then click again.".into());
        }
        let one = asked
            .take()
            .filter(|one| passed(one) < LATE)
            .ok_or("That took too long. Choose again.")?;
        self.give(&one.app, one.people, one.a_day)
    }

    /// Nobody picked is no power.
    pub fn give(&self, app: &str, people: Vec<String>, a_day: u32) -> Result<(), String> {
        if !matches!(app, "gmail" | "whatsapp") {
            return Err("Only sending mail or messages can be given.".into());
        }
        if people.is_empty() {
            return Err("Pick at least one person.".into());
        }
        let mut all = self.lock();
        let old = all.iter().find(|one| one.app == app).cloned();
        let old = old.unwrap_or_default();
        all.retain(|one| one.app != app);
        all.push(Power {
            app: app.into(),
            people,
            a_day: a_day.clamp(1, MOST_A_DAY),
            ..old
        });
        self.save(&all)
    }

    /// Take one back, or all of them. This only makes Mikuda safer.
    pub fn end(&self, app: Option<&str>) -> Result<(), String> {
        let mut all = self.lock();
        all.retain(|one| app.is_some_and(|app| one.app != app));
        self.save(&all)
    }

    /// A person was taken out of the book.
    pub fn without(&self, person: &str) {
        let mut all = self.lock();
        for one in all.iter_mut() {
            one.people.retain(|id| id != person);
        }
        all.retain(|one| !one.people.is_empty());
        let _ = self.save(&all);
    }

    /// Whether this may go now. It counts one, before anything is sent, and
    /// what cannot be counted does not go.
    pub fn use_one(&self, app: &str, person: &str, today: i64) -> bool {
        let mut all = self.lock();
        let Some(one) = all.iter_mut().find(|one| one.app == app) else {
            return false;
        };
        if !one.people.iter().any(|id| id == person) {
            return false;
        }
        // A clock that goes back gives no new day.
        if today > one.day {
            (one.day, one.used) = (today, 0);
        }
        if one.used >= one.a_day {
            return false;
        }
        one.used += 1;
        self.save(&all).is_ok()
    }
}

/// "Stop sending by yourself", which makes Mikuda safer and needs no click.
pub fn end_asked(request: &str) -> bool {
    let words = crate::instant::words::words(request);
    [
        "stop sending by yourself",
        "stop sending messages by yourself",
        "stop sending mails by yourself",
        "stop sending without asking",
        "do not send without asking",
        "dont send without asking",
        "don't send without asking",
        "ask me before you send",
        "always ask before you send",
        "take back the power",
        "take back all powers",
    ]
    .contains(&&*words)
        || ["নিজে নিজে পাঠিও না", "আমাকে জিজ্ঞেস করে পাঠাও"]
            .iter()
            .any(|one| crate::instant::bangla::plain(one) == crate::instant::bangla::plain(request))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn a_power_is_for_one_app_some_people_and_so_many_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let powers = Powers::new(&desk);
        assert!(!powers.use_one("gmail", "rafi", 5), "none is given");
        assert!(powers.give("pay", vec!["rafi".into()], 5).is_err());
        assert!(powers.give("gmail", Vec::new(), 5).is_err());
        powers.give("gmail", vec!["rafi".into()], 2).unwrap();
        assert!(!powers.use_one("gmail", "mina", 5), "not on the list");
        assert!(!powers.use_one("whatsapp", "rafi", 5), "another app");
        assert!(powers.use_one("gmail", "rafi", 5));
        // Kept over a restart, also how many were sent.
        let powers = Powers::new(&desk);
        assert!(powers.use_one("gmail", "rafi", 5));
        assert!(!powers.use_one("gmail", "rafi", 5), "the limit");
        assert!(!powers.use_one("gmail", "rafi", 4), "a clock set back");
        assert!(powers.use_one("gmail", "rafi", 6), "a new day");
        // Given again, the day's count stays.
        powers.give("gmail", vec!["rafi".into()], 1).unwrap();
        assert!(!powers.use_one("gmail", "rafi", 6));
        powers.without("rafi");
        assert!(powers.all().is_empty());
        powers.give("gmail", vec!["mina".into()], 0).unwrap();
        assert_eq!(powers.all()[0].a_day, 1);
        powers.end(None).unwrap();
        assert!(Powers::new(&desk).all().is_empty());
    }

    #[test]
    fn it_is_given_with_two_clicks_on_one_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let powers = Powers::new(&desk);
        let at = Duration::from_millis;
        assert!(powers.agree(at(0)).is_err(), "nothing was asked");
        let ask = |now| powers.ask("gmail", vec!["r1".into()], &["Rafi".into()], 5, now);
        let said = ask(at(0)).unwrap();
        assert!(said.contains("only to Rafi, and at most 5 a day"));
        assert!(powers.agree(at(200)).is_err(), "a double click");
        powers.agree(at(2000)).unwrap();
        assert_eq!(powers.all()[0].a_day, 5);
        powers.end(Some("gmail")).unwrap();
        assert!(powers.agree(at(3000)).is_err(), "only once");
        ask(at(4000)).unwrap();
        assert!(powers.agree(at(200_000)).is_err(), "too late");
        assert!(powers.all().is_empty());
        assert!(
            powers
                .ask("pay", vec!["r1".into()], &["Rafi".into()], 5, at(0))
                .is_err()
        );
    }

    #[test]
    fn the_words_that_end_it() {
        assert!(end_asked("Stop sending by yourself."));
        assert!(end_asked("Don't send without asking"));
        assert!(!end_asked("stop sending the file"));
    }
}
