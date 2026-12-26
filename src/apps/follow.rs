//! Follow-ups: mails the user sent that got no answer, and promises in them.
//! Found by rules with no brain, at most three a day. "Forget it" is for good
//! (`safety.md` 12y).

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{
    google::{Google, Mail, address_in, name_in},
    mail::asks,
};
use crate::{
    life::{
        Store,
        when::{self, Words},
    },
    system::System,
};

/// Whether Mikuda looks for them. Off until the user turns it on.
pub const ON: &str = "follow_ups";
/// After how many days with no answer.
pub const DAYS: &str = "follow_days";
const DAYS_FIRST: i64 = 3;
const A_DAY: usize = 3;
/// Older ones are not worth it any more.
const OLD: i64 = 21;
const LOOKED_AT: usize = 30;
const KEPT: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    NoAnswer,
    Promise,
}

#[derive(Clone, Debug, PartialEq)]
pub struct One {
    /// The talk in Gmail, and for a promise "p" before it.
    pub id: String,
    pub about: About,
    pub who: String,
    pub address: String,
    pub subject: String,
    /// The promise, in the user's words.
    pub words: String,
    /// When the mail was sent.
    pub day: i64,
    /// Forgotten for good.
    pub gone: bool,
}

impl One {
    fn read(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let id = value["id"].as_str()?.to_owned();
        Some(Self {
            about: if id.starts_with('p') && value["promise"] == true {
                About::Promise
            } else {
                About::NoAnswer
            },
            id,
            who: text("who"),
            address: text("address"),
            subject: text("subject"),
            words: text("words"),
            day: value["day"].as_i64()?,
            gone: value["gone"] == true,
        })
    }

    fn written(&self) -> Value {
        if self.gone {
            // Only what is needed to never name it again.
            return json!({"id": self.id, "day": self.day, "gone": true});
        }
        json!({"id": self.id, "promise": self.about == About::Promise, "who": self.who,
               "address": self.address, "subject": self.subject, "words": self.words,
               "day": self.day})
    }

    pub fn thread(&self) -> &str {
        match self.about {
            About::Promise => self.id.strip_prefix('p').unwrap_or(&self.id),
            About::NoAnswer => &self.id,
        }
    }

    pub fn said(&self, today: i64) -> String {
        let who = crate::tongue::own(&self.who);
        match self.about {
            About::NoAnswer => {
                let subject = crate::tongue::own(&self.subject);
                let days = today - self.day;
                format!("{who} did not answer your mail \"{subject}\" for {days} days")
            }
            About::Promise => {
                let words = crate::tongue::own(&self.words);
                format!("You wrote to {who}: \"{words}\"")
            }
        }
    }
}

#[derive(Default)]
struct Inner {
    all: Vec<One>,
    /// The day it looked last, and what it names today.
    looked: i64,
    named: (i64, Vec<String>),
}

pub struct Follow {
    inner: Mutex<Inner>,
    store: Store,
}

/// The sentence with a promise in it, and its day when it names one.
pub fn promise(text: &str, sent: i64) -> Option<(String, Option<i64>)> {
    text.split_inclusive(['.', '!', '?', '\n', '\u{0964}'])
        .find_map(|sentence| {
            let words = Words::new(sentence);
            let plain = words.as_strs();
            let does = |word: &&str| {
                matches!(
                    *word,
                    "send"
                        | "share"
                        | "call"
                        | "finish"
                        | "deliver"
                        | "reply"
                        | "give"
                        | "pay"
                        | "bring"
                        | "write"
                        | "get"
                        | "make"
                )
            };
            let english = plain.iter().enumerate().any(|(at, word)| {
                let rest = match *word {
                    "i'll" | "i’ll" | "we'll" | "we’ll" => &plain[at + 1..],
                    "will" if at > 0 && matches!(plain[at - 1], "i" | "we") => &plain[at + 1..],
                    _ => return false,
                };
                rest.iter().take(3).any(does) && !rest.starts_with(&["not"])
            });
            let bengali = plain.last().is_some_and(|word| {
                when::is(
                    word,
                    &[
                        "পাঠাব",
                        "পাঠাবো",
                        "জানাব",
                        "জানাবো",
                        "দেব",
                        "দেবো",
                        "পাঠিয়ে দেব",
                        "করব",
                        "করবো",
                    ],
                )
            });
            if !(english || bengali) || sentence.trim_end().ends_with('?') {
                return None;
            }
            let day = (0..plain.len())
                .flat_map(|from| (from + 1..=plain.len().min(from + 4)).map(move |to| (from, to)))
                .rev()
                .find_map(|(from, to)| when::day_and_time(&plain[from..to], sent)?.0);
            let short: String = words.text(0, words.said.len()).chars().take(160).collect();
            Some((short, day))
        })
}

impl Follow {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, "follow-ups.json");
        let all = store.read().iter().filter_map(One::read).collect();
        Self {
            inner: Mutex::new(Inner {
                all,
                ..Inner::default()
            }),
            store,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[One]) -> Result<(), String> {
        self.store.write(all.iter().map(One::written).collect())
    }

    /// Whether to look today. Once a day is enough.
    pub fn due(&self, today: i64) -> bool {
        self.lock().looked != today
    }

    /// Look through the mails sent lately. `ahead`: minutes ahead of London.
    pub fn look(
        &self,
        google: &Google,
        today: i64,
        ahead: i64,
        after: Option<i64>,
    ) -> Result<(), String> {
        let after = after.unwrap_or(DAYS_FIRST).clamp(1, 14);
        // Marked first: with no line it is not tried again and again.
        self.lock().looked = today;
        let sent = google.mails(&format!("in:sent newer_than:{OLD}d"), LOOKED_AT)?;
        let mut found: Vec<One> = Vec::new();
        for mail in sent {
            if found.iter().any(|one| one.thread() == mail.thread) {
                continue;
            }
            let day = (mail.at as i64 / 60 + ahead).div_euclid(1440);
            let Some(address) = address_in(&mail.to).map(str::to_owned) else {
                // To many at once, or to nobody we can name.
                continue;
            };
            let whole = format!("{}\n{}", mail.subject, mail.first);
            let waits = asks(&whole) && today - day >= after;
            let promised =
                promise(&mail.first, day).filter(|(_, by)| by.unwrap_or(day + 2) <= today);
            if !waits && promised.is_none() {
                continue;
            }
            // Answered, or written again: the talk went on.
            let talk = google.thread(&mail.thread)?;
            if talk.last().is_some_and(|last| last.id != mail.id) {
                continue;
            }
            let one = |id: String, about, words| One {
                id,
                about,
                who: name_in(&mail.to),
                address: address.clone(),
                subject: subject(&mail),
                words,
                day,
                gone: false,
            };
            if let Some((words, _)) = promised {
                found.push(one(format!("p{}", mail.thread), About::Promise, words));
            } else {
                found.push(one(mail.thread.clone(), About::NoAnswer, String::new()));
            }
        }
        let mut inner = self.lock();
        let gone: Vec<One> = inner.all.iter().filter(|one| one.gone).cloned().collect();
        found.retain(|one| !gone.iter().any(|old| old.id == one.id));
        found.sort_by_key(|one| one.day);
        inner.all = gone;
        inner.all.extend(found);
        while inner.all.len() > KEPT {
            inner.all.remove(0);
        }
        self.save(&inner.all)
    }

    /// Today's, at most three, the oldest first. One that is forgotten makes
    /// no place for a fourth.
    pub fn today(&self, today: i64) -> Vec<One> {
        let mut inner = self.lock();
        if inner.named.0 != today {
            let open = inner.all.iter().filter(|one| !one.gone).take(A_DAY);
            inner.named = (today, open.map(|one| one.id.clone()).collect());
        } else if inner.named.1.is_empty() {
            let open = inner.all.iter().filter(|one| !one.gone).take(A_DAY);
            inner.named.1 = open.map(|one| one.id.clone()).collect();
        }
        inner
            .all
            .iter()
            .filter(|one| !one.gone && inner.named.1.contains(&one.id))
            .cloned()
            .collect()
    }

    pub fn find(&self, id: &str) -> Option<One> {
        let inner = self.lock();
        inner
            .all
            .iter()
            .find(|one| one.id == id && !one.gone)
            .cloned()
    }

    /// For good.
    pub fn forget(&self, id: &str) -> Result<(), String> {
        let mut inner = self.lock();
        for one in inner.all.iter_mut().filter(|one| one.id == id) {
            one.gone = true;
        }
        self.save(&inner.all)
    }

    /// Mail was disconnected: nothing of it stays but what was forgotten.
    pub fn clear(&self) {
        let mut inner = self.lock();
        inner.all.retain(|one| one.gone);
        inner.looked = 0;
        let _ = self.save(&inner.all);
    }
}

fn subject(mail: &Mail) -> String {
    match mail.subject.as_str() {
        "" => "(no subject)".into(),
        text => text.chars().take(100).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        apps::wire::pretend::{Pretended, json as says},
        pretend::Pretend,
    };

    const TODAY: i64 = 20_000;

    /// Mails as (talk, days ago, to, words, answered).
    fn gmail(mails: &'static [(&str, i64, &str, &str, bool)]) -> Pretended {
        Pretended::new(move |ask| {
            let one = |at: usize| {
                let (thread, ago, to, words, _) = mails[at];
                json!({"id": format!("m{at}"), "threadId": thread, "labelIds": ["SENT"],
                       "internalDate": ((TODAY - ago) * 86_400_000 + 36_000_000).to_string(),
                       "snippet": words,
                       "payload": {"headers": [{"name": "To", "value": to},
                                               {"name": "Subject", "value": "Logo"}]}})
            };
            if ask.url.contains("/messages?") {
                let ids: Vec<Value> = (0..mails.len())
                    .map(|at| json!({"id": format!("m{at}")}))
                    .collect();
                return says(200, json!({"messages": ids}));
            }
            for (at, mail) in mails.iter().enumerate() {
                if ask.url.contains(&format!("/messages/m{at}?")) {
                    return says(200, one(at));
                }
                if ask.url.contains(&format!("/threads/{}?", mail.0)) {
                    let mut all = vec![one(at)];
                    if mail.4 {
                        all.push(json!({"id": "answer", "snippet": "Yes"}));
                    }
                    return says(200, json!({"messages": all}));
                }
            }
            says(404, json!({}))
        })
    }

    #[test]
    fn only_what_waits_is_named_three_a_day_and_forgotten_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let follow = Follow::new(&desk);
        let wire = gmail(&[
            (
                "t0",
                4,
                "Rafi <rafi@x.example>",
                "Can you send the logo?",
                false,
            ),
            ("t1", 5, "Mina <mina@x.example>", "What is the price?", true),
            ("t2", 1, "Mina <mina@x.example>", "Did it come?", false),
            (
                "t3",
                9,
                "Karim <karim@x.example>",
                "Thanks, all good.",
                false,
            ),
            (
                "t4",
                6,
                "Tuli <tuli@x.example>",
                "I will send the banner tomorrow.",
                false,
            ),
            (
                "t5",
                7,
                "Omar <omar@x.example>",
                "Please confirm the time",
                false,
            ),
            (
                "t6",
                8,
                "Nila <nila@x.example>",
                "Which one do you want?",
                false,
            ),
        ]);
        let google = Google::new(&wire, "key".into());
        assert!(follow.due(TODAY));
        follow.look(&google, TODAY, 0, None).unwrap();
        assert!(!follow.due(TODAY));
        let who: Vec<String> = follow.today(TODAY).into_iter().map(|one| one.who).collect();
        assert_eq!(who, ["Nila", "Omar", "Tuli"], "the oldest first, three");
        let said = follow.today(TODAY)[2].said(TODAY);
        assert_eq!(
            crate::tongue::finish(&said, false),
            "You wrote to Tuli: \"I will send the banner tomorrow\""
        );
        follow.forget("t6").unwrap();
        assert_eq!(follow.today(TODAY).len(), 2, "no fourth on the same day");
        // The next day, also after a restart.
        let follow = Follow::new(&desk);
        follow.look(&google, TODAY + 1, 0, None).unwrap();
        let who: Vec<String> = follow
            .today(TODAY + 1)
            .into_iter()
            .map(|one| one.who)
            .collect();
        assert_eq!(who, ["Omar", "Tuli", "Rafi"]);
        // Nothing was sent or changed.
        assert!(wire.urls().iter().all(|url| url.starts_with("GET")));
        follow.clear();
        assert!(follow.today(TODAY + 2).is_empty());
        let kept = std::fs::read_to_string(dir.path().join("follow-ups.json")).unwrap();
        assert!(kept.contains("t6") && !kept.contains("Nila"));
    }

    #[test]
    fn a_promise_is_the_users_own_and_has_its_day() {
        // Day 0 was a Thursday.
        assert_eq!(
            promise("Hi Rafi. I will send it on Friday. Bye.", 0),
            Some(("I will send it on Friday".into(), Some(1)))
        );
        assert_eq!(
            promise("I'll call you back", 0),
            Some(("I'll call you back".into(), None))
        );
        assert_eq!(promise("আমি কাল পাঠাব।", 0).unwrap().1, Some(1));
        for none in [
            "Will you send it?",
            "I will not send it",
            "They will send it",
            "I will miss you",
        ] {
            assert_eq!(promise(none, 0), None, "{none}");
        }
    }
}
