//! The people book: one page for each person the user works with. Mikuda
//! suggests a line, the user keeps it. It stays on this computer
//! (`safety.md` 12y).

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{Store, new_id, when::Words};
use crate::{
    apps::{files::digits, google::plain_address},
    instant::bangla,
    memory,
    system::System,
};

const PEOPLE_AT_MOST: usize = 500;
const LINES_AT_MOST: usize = 40;
const LONG_AT_MOST: usize = 200;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub id: String,
    pub text: String,
    /// Suggested, and not kept yet.
    pub waits: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Other names, such as the same in Bangla letters.
    pub also: Vec<String>,
    pub mail: String,
    /// With the country, as WhatsApp needs it.
    pub phone: String,
    /// How the user writes to them.
    pub style: String,
    pub lines: Vec<Line>,
    /// Suggested by Mikuda, and not kept yet.
    pub waits: bool,
}

impl Person {
    fn read(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let texts = |value: &Value| -> Vec<Value> { value.as_array().cloned().unwrap_or_default() };
        Some(Self {
            id: value["id"].as_str()?.into(),
            name: value["name"].as_str()?.into(),
            also: texts(&value["also"])
                .iter()
                .filter_map(|one| Some(one.as_str()?.to_owned()))
                .collect(),
            mail: text("mail"),
            phone: text("phone"),
            style: text("style"),
            lines: texts(&value["lines"])
                .iter()
                .filter_map(|one| {
                    Some(Line {
                        id: one["id"].as_str()?.into(),
                        text: one["text"].as_str()?.into(),
                        waits: one["waits"] == true,
                    })
                })
                .collect(),
            waits: value["waits"] == true,
        })
    }

    pub fn written(&self) -> Value {
        let lines: Vec<Value> = self
            .lines
            .iter()
            .map(|line| json!({"id": line.id, "text": line.text, "waits": line.waits}))
            .collect();
        json!({"id": self.id, "name": self.name, "also": self.also, "mail": self.mail,
               "phone": self.phone, "style": self.style, "lines": lines, "waits": self.waits})
    }

    /// What Mikuda says about them. Never a number or an address aloud.
    pub fn said(&self) -> String {
        let kept: Vec<String> = self
            .lines
            .iter()
            .filter(|line| !line.waits)
            .map(|line| crate::tongue::own(&line.text))
            .collect();
        let name = crate::tongue::own(&self.name);
        if kept.is_empty() {
            format!("{name} is in your people book, with no lines yet.")
        } else {
            format!("{name}: {}.", kept.join("; "))
        }
    }
}

/// How a name is compared: small letters, one way of writing Bangla.
fn flat(name: &str) -> String {
    let words = Words::new(name).plain;
    let words: Vec<&str> = words
        .iter()
        .map(|word| {
            word.strip_suffix("'s")
                .or_else(|| word.strip_suffix("’s"))
                .unwrap_or(word)
        })
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ").to_lowercase()
}

/// Things that are never kept about a person.
pub fn forbidden(text: &str) -> bool {
    const NEVER: [&str; 48] = [
        "religion",
        "religious",
        "muslim",
        "hindu",
        "christian",
        "buddhist",
        "jewish",
        "atheist",
        "sick",
        "illness",
        "disease",
        "cancer",
        "diabetes",
        "pregnant",
        "depressed",
        "depression",
        "medicine",
        "hospital",
        "hiv",
        "disabled",
        "politics",
        "political",
        "votes",
        "party",
        "awami",
        "bnp",
        "jamaat",
        "democrat",
        "republican",
        "gay",
        "lesbian",
        "salary",
        "debt",
        "iban",
        "bank account",
        "account number",
        "ধর্ম",
        "মুসলিম",
        "হিন্দু",
        "খ্রিস্টান",
        "অসুস্থ",
        "রোগ",
        "ক্যান্সার",
        "গর্ভবতী",
        "রাজনীতি",
        "দল করে",
        "পাসওয়ার্ড",
        "ব্যাংক একাউন্ট",
    ];
    let flat = format!(" {} ", flat(text));
    memory::tells_secret(text)
        || memory::private(text)
        || NEVER.iter().any(|never| {
            let never = bangla::plain(never);
            if bangla::is_bangla(&never) {
                flat.contains(&format!(" {never}"))
            } else {
                flat.contains(&format!(" {never} "))
            }
        })
}

const NOT_KEPT: &str = "I do not keep that about a person: no passwords, bank, health, religion \
                        or politics.";

pub struct People {
    all: Mutex<Vec<Person>>,
    store: Store,
}

impl People {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, "people.json");
        let all = store.read().iter().filter_map(Person::read).collect();
        Self {
            all: Mutex::new(all),
            store,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Person>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Person]) -> Result<(), String> {
        self.store.write(all.iter().map(Person::written).collect())
    }

    pub fn all(&self) -> Vec<Person> {
        self.lock().clone()
    }

    pub fn by_id(&self, id: &str) -> Option<Person> {
        self.lock().iter().find(|one| one.id == id).cloned()
    }

    /// Everybody this name fits. A whole name wins over a part of one, but
    /// never when two have it.
    pub fn named(&self, name: &str) -> Vec<Person> {
        let wanted = flat(name);
        if wanted.is_empty() {
            return Vec::new();
        }
        let all = self.lock();
        let kept = || all.iter().filter(|one| !one.waits);
        let whole = |one: &&Person| {
            flat(&one.name) == wanted || one.also.iter().any(|name| flat(name) == wanted)
        };
        let part = |one: &&Person| {
            std::iter::once(&one.name).chain(&one.also).any(|name| {
                let name = flat(name);
                name.split(' ').any(|word| word == wanted)
                    || name.starts_with(&format!("{wanted} "))
            })
        };
        // "Rafi" is Rafi, but also Rafi Khan: both may be meant.
        kept()
            .filter(|one| whole(one) || part(one))
            .cloned()
            .collect()
    }

    pub fn with_mail(&self, address: &str) -> Option<Person> {
        let all = self.lock();
        all.iter()
            .find(|one| !one.mail.is_empty() && one.mail.eq_ignore_ascii_case(address))
            .cloned()
    }

    /// Written by the user in the window, whole: a new one has no id.
    pub fn set(&self, form: &Value) -> Result<String, String> {
        let text = |name: &str| -> String {
            let text = form[name].as_str().unwrap_or_default();
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let (name, mail, phone, style) = (text("name"), text("mail"), text("phone"), text("style"));
        if name.is_empty() || name.chars().count() > 60 {
            return Err("Write a name.".into());
        }
        if !mail.is_empty() && plain_address(&mail).is_none() {
            return Err("That is no mail address.".into());
        }
        if !phone.is_empty() && digits(&phone).is_none() {
            return Err("The number needs its country, like +880.".into());
        }
        if style.chars().count() > LONG_AT_MOST {
            return Err("That is too long.".into());
        }
        if forbidden(&style) || forbidden(&name) {
            return Err(NOT_KEPT.into());
        }
        let also: Vec<String> = form["also"]
            .as_str()
            .unwrap_or_default()
            .split(',')
            .map(|one| one.trim().chars().take(60).collect::<String>())
            .filter(|one| !one.is_empty())
            .take(5)
            .collect();
        let mut all = self.lock();
        let id = text("id");
        let new = Person {
            id: if id.is_empty() { new_id() } else { id.clone() },
            name,
            also,
            mail,
            phone,
            style,
            ..Person::default()
        };
        let given = new.id.clone();
        if id.is_empty() {
            if all.len() >= PEOPLE_AT_MOST {
                return Err("The people book is full.".into());
            }
            all.push(new);
        } else {
            let one = all.iter_mut().find(|one| one.id == id).ok_or(GONE)?;
            *one = Person {
                lines: std::mem::take(&mut one.lines),
                ..new
            };
        }
        self.save(&all)?;
        Ok(given)
    }

    /// One thing said by voice: a mail address or a number.
    pub fn reach(
        &self,
        name: &str,
        mail: Option<&str>,
        phone: Option<&str>,
    ) -> Result<String, String> {
        let found = self.named(name);
        let one = match &found[..] {
            [] => Person {
                name: name
                    .split_whitespace()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" "),
                ..Person::default()
            },
            [one] => one.clone(),
            _ => return Err(which(&found)),
        };
        let form = json!({
            "id": one.id, "name": one.name, "also": one.also.join(","),
            "mail": mail.unwrap_or(&one.mail), "phone": phone.unwrap_or(&one.phone),
            "style": one.style,
        });
        self.set(&form)?;
        Ok(one.name)
    }

    /// A line. Said by the user it is kept; from Mikuda it waits.
    pub fn line(&self, id: &str, text: &str, waits: bool) -> Result<(), String> {
        let text = memory::clean(text);
        if text.is_empty() || text.chars().count() > LONG_AT_MOST {
            return Err("Write one short line.".into());
        }
        if forbidden(&text) {
            return Err(NOT_KEPT.into());
        }
        let mut all = self.lock();
        let one = all.iter_mut().find(|one| one.id == id).ok_or(GONE)?;
        if one
            .lines
            .iter()
            .any(|line| line.text.eq_ignore_ascii_case(&text))
        {
            return Ok(());
        }
        // One suggestion at a time for each person: the newest.
        if waits {
            one.lines.retain(|line| !line.waits);
        }
        if one.lines.len() >= LINES_AT_MOST {
            return Err("That page is full. Delete a line first.".into());
        }
        one.lines.push(Line {
            id: new_id(),
            text,
            waits,
        });
        self.save(&all)
    }

    /// Somebody the user wrote to and who is not in the book.
    pub fn suggest(&self, name: &str, mail: &str) {
        let Some(mail) = plain_address(mail) else {
            return;
        };
        if self.with_mail(mail).is_some() || forbidden(name) {
            return;
        }
        let mut all = self.lock();
        if all.len() >= PEOPLE_AT_MOST || all.iter().filter(|one| one.waits).count() >= 10 {
            return;
        }
        all.push(Person {
            id: new_id(),
            name: name.chars().take(60).collect(),
            mail: mail.into(),
            waits: true,
            ..Person::default()
        });
        let _ = self.save(&all);
    }

    /// The user keeps what was suggested: a person, or one line.
    pub fn keep(&self, id: &str) -> Result<(), String> {
        let mut all = self.lock();
        let mut found = false;
        for one in all.iter_mut() {
            if one.id == id {
                (one.waits, found) = (false, true);
            }
            for line in one.lines.iter_mut().filter(|line| line.id == id) {
                (line.waits, found) = (false, true);
            }
        }
        if !found {
            return Err(GONE.into());
        }
        self.save(&all)
    }

    /// Delete a person or one line.
    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut all = self.lock();
        all.retain(|one| one.id != id);
        for one in all.iter_mut() {
            one.lines.retain(|line| line.id != id);
        }
        self.save(&all)
    }

    /// How many suggestions wait.
    pub fn waiting(&self) -> usize {
        let all = self.lock();
        all.iter()
            .map(|one| usize::from(one.waits) + one.lines.iter().filter(|line| line.waits).count())
            .sum()
    }
}

const GONE: &str = "That is no longer in the people book.";

/// "Which one": two people of one name are always asked about.
pub fn which(found: &[Person]) -> String {
    let names: Vec<String> = found
        .iter()
        .take(4)
        .map(|one| {
            let name = crate::tongue::own(&one.name);
            // Two with the very same name are told apart by where mail goes.
            let same = found
                .iter()
                .filter(|other| flat(&other.name) == flat(&one.name))
                .count()
                > 1;
            match one.mail.split_once('@') {
                Some((_, site)) if same => format!("{name} at {}", crate::tongue::own(site)),
                _ => name,
            }
        })
        .collect();
    format!(
        "Which one: {}? Say it again with the whole name.",
        names.join(" or ")
    )
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Who(String),
    Mail(String, String),
    Phone(String, String),
    Line(String, String),
}

/// What was said about a person. These count when it is about people only.
pub fn understand(request: &str) -> Option<Ask> {
    let words = Words::new(request);
    let plain = words.as_strs();
    let all = plain.len();
    let owner = |from: usize, to: usize| {
        let name = words.text(from, to);
        let name = name
            .strip_suffix("'s")
            .or_else(|| name.strip_suffix("’s"))?
            .to_owned();
        (!name.is_empty() && name.split(' ').count() <= 3).then_some(name)
    };
    match plain.as_slice() {
        ["who", "is", name @ ..] if (1..=3).contains(&name.len()) => Some(Ask::Who(name.join(" "))),
        ["what", "do", "you", "know", "about", name @ ..] if (1..=3).contains(&name.len()) => {
            Some(Ask::Who(name.join(" ")))
        }
        ["remember" | "note" | "write", "about", _, ..] => {
            let colon = words.said.iter().position(|word| word.ends_with(':'));
            let that = plain.iter().position(|word| *word == "that");
            let (to, from) = match (colon, that) {
                (Some(at), _) => (at + 1, at + 1),
                (None, Some(at)) => (at, at + 1),
                _ => return None,
            };
            let text = words.text(from, all);
            ((3..=5).contains(&to) && !text.is_empty()).then(|| Ask::Line(words.text(2, to), text))
        }
        _ => {
            let is = plain.iter().position(|word| *word == "is")?;
            let start =
                usize::from(plain[0] == "remember") + usize::from(plain.get(1) == Some(&"that"));
            let start = if plain[0] == "remember" { start } else { 0 };
            let value = words.said[is + 1..].concat();
            let value = value.trim_end_matches(['.', ',', '!']);
            for (names, phone) in [
                (&["mail", "email", "address"][..], false),
                (&["number", "phone", "mobile", "whatsapp"][..], true),
            ] {
                // "Rafi's phone number is", "Rafi's mail address is".
                let mut end = is;
                while end > start
                    && (names.contains(&plain[end - 1]) || (!phone && plain[end - 1] == "address"))
                {
                    end -= 1;
                }
                if end == is || end == start {
                    continue;
                }
                let name = owner(start, end)?;
                return if phone {
                    digits(value).map(|_| Ask::Phone(name, value.into()))
                } else {
                    plain_address(value).map(|mail| Ask::Mail(name, mail.into()))
                };
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn book() -> (tempfile::TempDir, Pretend, People) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let people = People::new(&desk);
        (dir, desk, people)
    }

    #[test]
    fn a_name_finds_one_person_or_asks() {
        let (_dir, desk, people) = book();
        let form =
            |name: &str, also: &str, mail: &str| json!({"name": name, "also": also, "mail": mail});
        people
            .set(&form("Rafi Khan", "রাফি", "rafi@x.example"))
            .unwrap();
        people.set(&form("Mina", "", "mina@x.example")).unwrap();
        for said in ["rafi", "Rafi Khan", "RAFI", "রাফি", "khan"] {
            assert_eq!(people.named(said).len(), 1, "{said}");
        }
        assert!(people.named("Raf").is_empty(), "no guessing");
        people.set(&form("Rafi", "", "rafi@y.example")).unwrap();
        let both = People::new(&desk).named("rafi");
        assert_eq!(both.len(), 2, "also when one is only called Rafi");
        assert!(which(&both).contains(" or "));
        assert_eq!(people.named("Rafi Khan").len(), 1);
    }

    #[test]
    fn suggestions_wait_and_forbidden_things_are_never_kept() {
        let (_dir, desk, people) = book();
        people.suggest("Tuli", "tuli@x.example");
        people.suggest("Tuli", "TULI@x.example");
        assert_eq!(people.all().len(), 1);
        assert!(people.named("tuli").is_empty(), "not kept yet");
        let id = people.all()[0].id.clone();
        people.keep(&id).unwrap();
        assert_eq!(people.named("tuli").len(), 1);
        people.line(&id, "Usual file: price list", true).unwrap();
        people.line(&id, "Last mail: the banner", true).unwrap();
        assert_eq!(people.waiting(), 1, "only the newest suggestion");
        assert!(people.by_id(&id).unwrap().said().contains("no lines yet"));
        for never in [
            "She is Muslim",
            "Tuli has cancer",
            "votes for the other party",
            "her password is blue42",
            "Her bank account is in Dhaka",
            "তিনি অসুস্থ",
        ] {
            assert_eq!(
                people.line(&id, never, false),
                Err(NOT_KEPT.into()),
                "{never}"
            );
        }
        people.line(&id, "Likes short mails", false).unwrap();
        let again = People::new(&desk);
        assert!(
            again
                .by_id(&id)
                .unwrap()
                .lines
                .iter()
                .any(|line| line.text == "Likes short mails")
        );
        again.drop_one(&id).unwrap();
        assert!(People::new(&desk).all().is_empty());
    }

    #[test]
    fn what_is_said_about_people() {
        assert_eq!(
            understand("Rafi's email is rafi@x.example."),
            Some(Ask::Mail("Rafi".into(), "rafi@x.example".into()))
        );
        assert_eq!(
            understand("remember that Rafi Khan's phone number is +880 1711 000000"),
            Some(Ask::Phone("Rafi Khan".into(), "+8801711000000".into()))
        );
        assert_eq!(understand("who is Rafi"), Some(Ask::Who("rafi".into())));
        assert_eq!(
            understand("remember about Rafi that he likes blue"),
            Some(Ask::Line("Rafi".into(), "he likes blue".into()))
        );
        for other in [
            "what is my number",
            "the mail is here",
            "Rafi's logo is blue",
            "open mail",
        ] {
            assert_eq!(understand(other), None, "{other}");
        }
    }
}
