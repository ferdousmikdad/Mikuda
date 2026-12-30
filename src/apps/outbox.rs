//! What waits to be told to others: whole, until the user presses Send
//! (`safety.md` 12y, 4). Each goes out once.

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use crate::{
    life::{Store, new_id},
    system::System,
};

/// Most that wait at once, and most old ones kept to look at.
const MOST: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waits,
    /// Marked before it is sent. Found so after a restart, it broke off.
    Going,
    Sent,
    Failed,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            Self::Waits => "waits",
            Self::Going => "going",
            Self::Sent => "sent",
            Self::Failed => "failed",
        }
    }

    fn read(word: &str) -> Option<Self> {
        [Self::Waits, Self::Going, Self::Sent, Self::Failed]
            .into_iter()
            .find(|one| one.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub app: String,
    /// To whom, as shown.
    pub to: String,
    /// The person in the people book, when it is one.
    pub person: String,
    /// Every word of it, as shown.
    pub words: String,
    /// What the app needs to do it.
    pub data: Value,
    pub state: State,
    /// Why it failed.
    pub why: String,
    pub day: i64,
}

impl Item {
    fn read(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        Some(Self {
            id: value["id"].as_str()?.into(),
            app: value["app"].as_str()?.into(),
            to: text("to"),
            person: text("person"),
            words: text("words"),
            data: value["data"].clone(),
            state: State::read(value["state"].as_str()?)?,
            why: text("why"),
            day: value["day"].as_i64().unwrap_or(0),
        })
    }

    pub fn written(&self) -> Value {
        json!({"id": self.id, "app": self.app, "to": self.to, "person": self.person,
               "words": self.words, "data": self.data, "state": self.state.word(),
               "why": self.why, "day": self.day})
    }
}

pub struct Outbox {
    all: Mutex<Vec<Item>>,
    store: Store,
}

const BROKE: &str = "It broke off while it was sent. Look in the app if it went out.";

impl Outbox {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, "outbox.json");
        let mut all: Vec<Item> = store.read().iter().filter_map(Item::read).collect();
        for one in &mut all {
            if one.state == State::Going {
                one.state = State::Failed;
                one.why = BROKE.into();
            }
        }
        Self {
            all: Mutex::new(all),
            store,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Item>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Item]) -> Result<(), String> {
        self.store.write(all.iter().map(Item::written).collect())
    }

    pub fn all(&self) -> Vec<Item> {
        self.lock().clone()
    }

    #[cfg(test)]
    pub fn waiting(&self) -> Vec<Item> {
        let mut all = self.all();
        all.retain(|one| one.state == State::Waits);
        all
    }

    pub fn put(
        &self,
        app: &str,
        (to, person): (&str, &str),
        words: &str,
        data: Value,
        day: i64,
    ) -> Result<Item, String> {
        let mut all = self.lock();
        let waits = all.iter().filter(|one| one.state == State::Waits).count();
        if waits >= MOST {
            return Err("Too much waits already. Look at the Planner first.".into());
        }
        let item = Item {
            id: new_id(),
            app: app.into(),
            to: to.into(),
            person: person.into(),
            words: words.into(),
            data,
            state: State::Waits,
            why: String::new(),
            day,
        };
        all.push(item.clone());
        // The oldest that are over go first.
        while all.len() > MOST * 2 {
            let Some(at) = all.iter().position(|one| one.state != State::Waits) else {
                break;
            };
            all.remove(at);
        }
        self.save(&all)?;
        Ok(item)
    }

    /// Take one to send it. Only one that waits, and only once: what cannot
    /// be marked is not sent.
    pub fn take(&self, id: &str) -> Result<Item, String> {
        let mut all = self.lock();
        let one = all
            .iter_mut()
            .find(|one| one.id == id && one.state == State::Waits)
            .ok_or("That one no longer waits.")?;
        one.state = State::Going;
        let item = one.clone();
        if let Err(why) = self.save(&all) {
            if let Some(one) = all.iter_mut().find(|one| one.id == id) {
                one.state = State::Waits;
            }
            return Err(why);
        }
        Ok(item)
    }

    pub fn ended(&self, id: &str, how: Result<(), String>) {
        let mut all = self.lock();
        if let Some(one) = all.iter_mut().find(|one| one.id == id) {
            match how {
                Ok(()) => one.state = State::Sent,
                Err(why) => (one.state, one.why) = (State::Failed, why),
            }
        }
        let _ = self.save(&all);
    }

    /// The user does not want it, or has seen how it ended.
    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut all = self.lock();
        all.retain(|one| one.id != id || one.state == State::Going);
        self.save(&all)
    }

    /// The user changed the words before sending. Only plain words can be.
    pub fn change(&self, id: &str, words: &str) -> Result<(), String> {
        let mut all = self.lock();
        let one = all
            .iter_mut()
            .find(|one| one.id == id && one.state == State::Waits)
            .ok_or("That one no longer waits.")?;
        if !one.data["body"].is_string() {
            return Err("This one cannot be changed here.".into());
        }
        if words.trim().is_empty() || words.len() > 20_000 {
            return Err("Write what to send.".into());
        }
        one.words = words.into();
        one.data["body"] = words.into();
        self.save(&all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn each_goes_out_once_and_one_that_broke_off_is_never_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let box_ = Outbox::new(&desk);
        let to = ("Rafi <rafi@x.example>", "r1");
        let one = box_
            .put("gmail", to, "Hello", json!({"body": "Hello"}), 9)
            .unwrap();
        box_.change(&one.id, "Hello Rafi").unwrap();
        let taken = box_.take(&one.id).unwrap();
        assert_eq!(taken.data["body"], "Hello Rafi");
        assert!(box_.take(&one.id).is_err(), "twice");
        assert!(box_.change(&one.id, "Other").is_err());
        // Mikuda ends in the middle.
        let again = Outbox::new(&desk);
        assert_eq!(again.all()[0].state, State::Failed);
        assert!(again.all()[0].why.contains("broke off"));
        assert!(again.take(&one.id).is_err());
        again.drop_one(&one.id).unwrap();
        assert!(again.all().is_empty());
        let two = again
            .put("notion", ("a page", ""), "x", json!({}), 9)
            .unwrap();
        assert!(again.change(&two.id, "y").is_err());
        again.take(&two.id).unwrap();
        again.ended(&two.id, Ok(()));
        assert_eq!(Outbox::new(&desk).all()[0].state, State::Sent);
        assert!(again.waiting().is_empty());
    }
}
