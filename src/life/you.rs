//! What Mikuda believes about the user: the lines they kept, the choices it
//! learned them from, and how well it guesses. It only suggests; the user
//! keeps or deletes each line. All of it is in `you.json` in Mikuda's
//! folder, and on one page in Settings. See `safety.md` 12m.

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{Store, new_id};
use crate::{instant::bangla, memory, system::System};

const FILE: &str = "you.json";
const LINES_AT_MOST: usize = 100;
const STORIES_AT_MOST: usize = 200;
const PICKS_AT_MOST: usize = 200;
/// Longest line, as in the memory.
const LONG_AT_MOST: usize = memory::LONG_AT_MOST;
/// The newest guesses that count for a step up: this many right of `LOOKED`.
const RIGHT: usize = 4;
const LOOKED: usize = 5;
const GUESSES_KEPT: usize = 20;
/// The same twice before it is suggested: one time is not a rule.
const TWICE: usize = 2;

/// A kind of choice: its name, and the words that show it.
const KINDS: [(&str, &[&str]); 6] = [
    (
        "colours",
        &[
            "colour",
            "colours",
            "color",
            "colors",
            "red",
            "green",
            "blue",
            "yellow",
            "orange",
            "purple",
            "pink",
            "black",
            "white",
            "grey",
            "gray",
            "brown",
            "teal",
            "gold",
            "dark",
            "darker",
            "light",
            "lighter",
            "bright",
            "brighter",
            "warm",
            "warmer",
            "cool",
            "calm",
            "calmer",
            "রং",
            "রঙ",
            "লাল",
            "সবুজ",
            "নীল",
            "হলুদ",
            "কালো",
            "সাদা",
            "গাঢ়",
            "হালকা",
        ],
    ),
    (
        "spacing",
        &[
            "space",
            "spacing",
            "crowded",
            "empty",
            "tight",
            "airy",
            "margin",
            "margins",
            "closer",
            "apart",
            "full",
            "ফাঁকা",
            "ভরা",
        ],
    ),
    (
        "letters",
        &[
            "font",
            "fonts",
            "letters",
            "bold",
            "bolder",
            "thin",
            "serif",
            "text",
            "title",
            "headline",
            "ফন্ট",
            "লেখা",
        ],
    ),
    (
        "shapes",
        &[
            "round", "rounder", "rounded", "sharp", "corner", "corners", "shadow", "flat", "square",
        ],
    ),
    (
        "sizes",
        &[
            "big",
            "bigger",
            "small",
            "smaller",
            "large",
            "larger",
            "বড়",
            "ছোট",
        ],
    ),
    (
        "words",
        &[
            "shorter",
            "longer",
            "short",
            "long",
            "polite",
            "friendly",
            "friendlier",
            "formal",
            "simple",
            "simpler",
            "tone",
            "সহজ",
        ],
    ),
];

/// What the taste test shows: its kind, and the two sides.
const TESTS: [(&str, &str, &str); 7] = [
    ("colours", "dark backgrounds", "light backgrounds"),
    ("colours", "warm colours", "cool colours"),
    ("colours", "bright colours", "calm colours"),
    ("spacing", "a lot of empty space", "full pages"),
    ("shapes", "round corners", "sharp corners"),
    (
        "letters",
        "plain letters",
        "classic letters with small feet",
    ),
    ("shapes", "soft shadows", "flat shapes"),
];

pub fn kind_of(words: &str) -> Option<&'static str> {
    let all: Vec<String> = words
        .split_whitespace()
        .map(|word| {
            bangla::plain(word)
                .trim_matches(|c: char| c.is_ascii_punctuation())
                .to_owned()
        })
        .collect();
    let has = |list: &[&str]| {
        all.iter()
            .any(|word| list.iter().any(|one| bangla::plain(one) == *word))
    };
    KINDS
        .iter()
        .find(|(_, list)| has(list))
        .map(|(kind, _)| *kind)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub kind: String,
    pub text: String,
    /// What it was learned from.
    pub from: String,
    /// Not kept yet.
    pub waits: bool,
}

/// Something the user changed in Mikuda's work.
#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    pub id: String,
    pub kind: String,
    /// What was asked first.
    pub about: String,
    pub said: String,
    pub why: Option<String>,
    pub day: i64,
}

/// How well one kind is known.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub kind: String,
    /// 1 watches, 2 guesses, 3 suggests, 4 acts and tells.
    pub step: u8,
    /// The newest guesses, right or wrong.
    pub guesses: Vec<bool>,
}

impl Known {
    fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            step: 1,
            guesses: Vec::new(),
        }
    }

    /// Whether Mikuda may ask to go one step up.
    pub fn ready(&self) -> bool {
        let newest = self.guesses.iter().rev().take(LOOKED);
        self.step < 4
            && self.guesses.len() >= LOOKED
            && newest.filter(|right| **right).count() >= RIGHT
    }

    fn guessed(&mut self, right: bool) {
        self.guesses.push(right);
        if self.guesses.len() > GUESSES_KEPT {
            self.guesses.remove(0);
        }
        if !right {
            self.down();
        }
    }

    /// Down by itself after a mistake. What was learned for the step up is
    /// earned again.
    fn down(&mut self) {
        if self.step > 1 {
            self.step -= 1;
            self.guesses.clear();
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub lines: Vec<Line>,
    pub stories: Vec<Story>,
    pub known: Vec<Known>,
    /// The taste test: which one of `TESTS`, and whether the first side.
    picks: Vec<(usize, bool)>,
    /// Lines the user deleted, so they are not suggested again.
    refused: Vec<String>,
    /// The last day Mikuda asked why.
    asked: Option<i64>,
}

impl Book {
    fn known(&mut self, kind: &str) -> &mut Known {
        let at = self.known.iter().position(|known| known.kind == kind);
        let at = at.unwrap_or_else(|| {
            self.known.push(Known::new(kind));
            self.known.len() - 1
        });
        &mut self.known[at]
    }

    /// Suggest a line, if it is new and nothing private.
    fn suggest(&mut self, kind: &str, text: &str, from: &str) -> bool {
        let text = memory::clean(text);
        if text.is_empty()
            || text.chars().count() > LONG_AT_MOST
            || memory::private(&text)
            || self.lines.len() >= LINES_AT_MOST
            || self.refused.contains(&text)
            || self.lines.iter().any(|line| line.text == text)
        {
            return false;
        }
        self.lines.push(Line {
            id: new_id(),
            kind: kind.into(),
            text,
            from: from.into(),
            waits: true,
        });
        true
    }

    /// The side this user would take, from what they took before.
    fn guess(&self, test: usize) -> Option<bool> {
        let picks: Vec<bool> = self
            .picks
            .iter()
            .filter(|(one, _)| *one == test)
            .map(|(_, first)| *first)
            .collect();
        // Newer choices count more, as people change.
        picks.last().copied()
    }

    fn to_json(&self) -> Value {
        json!({
            "lines": self.lines.iter().map(|line| json!({
                "id": line.id, "kind": line.kind, "text": line.text, "from": line.from,
                "waits": line.waits,
            })).collect::<Vec<_>>(),
            "stories": self.stories.iter().map(|story| json!({
                "id": story.id, "kind": story.kind, "about": story.about, "said": story.said,
                "why": story.why, "day": story.day,
            })).collect::<Vec<_>>(),
            "known": self.known.iter().map(|known| json!({
                "kind": known.kind, "step": known.step, "guesses": known.guesses,
            })).collect::<Vec<_>>(),
            "picks": self.picks,
            "refused": self.refused,
            "asked": self.asked,
        })
    }

    fn from_json(value: &Value) -> Self {
        let text = |value: &Value| value.as_str().map(memory::clean);
        let list = |name: &str| value[name].as_array().cloned().unwrap_or_default();
        Self {
            lines: list("lines")
                .iter()
                .filter_map(|line| {
                    Some(Line {
                        id: text(&line["id"])?,
                        kind: text(&line["kind"])?,
                        text: text(&line["text"])?,
                        from: text(&line["from"]).unwrap_or_default(),
                        waits: line["waits"].as_bool()?,
                    })
                })
                .take(LINES_AT_MOST)
                .collect(),
            stories: list("stories")
                .iter()
                .filter_map(|story| {
                    Some(Story {
                        id: text(&story["id"])?,
                        kind: text(&story["kind"])?,
                        about: text(&story["about"])?,
                        said: text(&story["said"])?,
                        why: text(&story["why"]),
                        day: story["day"].as_i64()?,
                    })
                })
                .take(STORIES_AT_MOST)
                .collect(),
            known: list("known")
                .iter()
                .filter_map(|known| {
                    let kind = text(&known["kind"])?;
                    KINDS.iter().find(|(name, _)| *name == kind)?;
                    Some(Known {
                        kind,
                        step: known["step"].as_u64().filter(|s| (1..=4).contains(s))? as u8,
                        guesses: known["guesses"]
                            .as_array()?
                            .iter()
                            .filter_map(Value::as_bool)
                            .collect(),
                    })
                })
                .collect(),
            picks: list("picks")
                .iter()
                .filter_map(|pick| {
                    let test = usize::try_from(pick[0].as_u64()?).ok()?;
                    (test < TESTS.len()).then_some((test, pick[1].as_bool()?))
                })
                .collect(),
            refused: list("refused").iter().filter_map(text).collect(),
            asked: value["asked"].as_i64(),
        }
    }
}

pub struct You {
    store: Store,
    book: Mutex<Book>,
}

/// One question of the taste test.
#[derive(Debug, PartialEq)]
pub struct Test {
    pub number: usize,
    pub first: &'static str,
    pub second: &'static str,
    /// How many picks were made in all.
    pub made: usize,
}

impl You {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        let book = store
            .read()
            .first()
            .map(Book::from_json)
            .unwrap_or_default();
        Self {
            store,
            book: Mutex::new(book),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change<T>(&self, what: impl FnOnce(&mut Book) -> T) -> Result<T, String> {
        let mut book = self.lock();
        let made = what(&mut book);
        self.store.write(vec![book.to_json()])?;
        Ok(made)
    }

    pub fn book(&self) -> Book {
        self.lock().clone()
    }

    /// The user changed Mikuda's work: "no, make it green". Gives its id when
    /// it is worth asking why: at most once a day.
    pub fn corrected(&self, about: &str, said: &str, day: i64) -> Option<String> {
        let kind = kind_of(said)?;
        let (about, said) = (memory::clean(about), memory::clean(said));
        let long = |text: &str| text.chars().count() > LONG_AT_MOST;
        if memory::private(&said) || memory::private(&about) || long(&said) {
            return None;
        }
        self.change(|book| {
            // Two corrections with the same word: worth a line.
            let words = |text: &str| -> Vec<String> {
                let (_, list) = KINDS
                    .iter()
                    .find(|(name, _)| *name == kind)
                    .unwrap_or(&KINDS[0]);
                memory::words(text)
                    .into_iter()
                    .filter(|word| list.contains(&word.as_str()))
                    .filter(|word| !word.starts_with("colo") && word != "font" && word != "text")
                    .collect()
            };
            let mine = words(&said);
            let same = mine.iter().find(|word| {
                let before = book
                    .stories
                    .iter()
                    .filter(|story| story.kind == kind && words(&story.said).contains(word));
                before.count() + 1 >= TWICE
            });
            if let Some(word) = same {
                book.suggest(
                    kind,
                    &format!("About {kind}: they often ask for \"{word}\"."),
                    &format!("You said it {TWICE} times or more, last: {said}"),
                );
            }
            book.known(kind).down();
            let story = Story {
                id: new_id(),
                kind: kind.into(),
                about: about.chars().take(LONG_AT_MOST).collect(),
                said,
                why: None,
                day,
            };
            let id = story.id.clone();
            book.stories.push(story);
            if book.stories.len() > STORIES_AT_MOST {
                book.stories.remove(0);
            }
            // Not at the first one, and not after every one.
            let ask = book.stories.len() >= TWICE && book.asked != Some(day);
            if ask {
                book.asked = Some(day);
            }
            ask.then_some(id)
        })
        .ok()
        .flatten()
    }

    /// The user said why. It becomes a suggestion with its reason.
    pub fn because(&self, id: &str, why: &str) -> bool {
        let why = memory::clean(why);
        if why.is_empty() || memory::private(&why) {
            return false;
        }
        self.change(|book| {
            let Some(at) = book.stories.iter().position(|story| story.id == id) else {
                return false;
            };
            book.stories[at].why = Some(why.clone());
            let story = book.stories[at].clone();
            let why = why.strip_prefix("because ").unwrap_or(&why);
            book.suggest(
                &story.kind,
                &format!("About {}: \"{}\", because {why}", story.kind, story.said),
                &format!("You changed: {}", story.about),
            );
            true
        })
        .unwrap_or(false)
    }

    /// "Don't learn from this one."
    pub fn drop_last(&self) -> bool {
        self.change(|book| match book.stories.pop() {
            Some(story) => {
                book.lines
                    .retain(|line| !line.waits || !line.text.contains(&story.said));
                true
            }
            None => false,
        })
        .unwrap_or(false)
    }

    /// The next question of the taste test: what was asked least.
    pub fn test(&self) -> Test {
        let book = self.lock();
        let asked = |test: usize| book.picks.iter().filter(|(one, _)| *one == test).count();
        let number = (0..TESTS.len())
            .min_by_key(|test| asked(*test))
            .unwrap_or(0);
        let (_, first, second) = TESTS[number];
        Test {
            number,
            first,
            second,
            made: book.picks.len(),
        }
    }

    /// This or this? Gives what Mikuda had guessed, if it did.
    pub fn picked(&self, number: usize, first: bool) -> Result<Option<bool>, String> {
        let Some((kind, one, other)) = TESTS.get(number).copied() else {
            return Err("There is no such question.".into());
        };
        self.change(|book| {
            let guess = book.guess(number);
            if let Some(guess) = guess {
                book.known(kind).guessed(guess == first);
            }
            book.picks.push((number, first));
            if book.picks.len() > PICKS_AT_MOST {
                book.picks.remove(0);
            }
            let line = |first: bool| {
                let (more, less) = if first { (one, other) } else { (other, one) };
                format!("In designs they like {more} more than {less}.")
            };
            if guess == Some(first) {
                book.suggest(kind, &line(first), "The taste test");
            } else {
                // They changed: the old line is no longer sure.
                let old = line(!first);
                book.lines.retain(|line| !line.waits || line.text != old);
            }
            guess
        })
    }

    /// A click on Keep, with the words as the user may have changed them.
    pub fn keep(&self, id: &str, text: &str) -> Result<(), String> {
        let text = memory::clean(text);
        if text.is_empty() || text.chars().count() > LONG_AT_MOST {
            return Err("Write one short line.".into());
        }
        if memory::private(&text) {
            return Err(memory::PRIVATE.into());
        }
        self.change(|book| {
            let line = book.lines.iter_mut().find(|line| line.id == id);
            let line = line.ok_or("That line is gone.")?;
            line.text = text;
            line.waits = false;
            Ok(())
        })?
    }

    pub fn drop_line(&self, id: &str) -> Result<(), String> {
        self.change(|book| {
            if let Some(at) = book.lines.iter().position(|line| line.id == id) {
                let line = book.lines.remove(at);
                book.refused.push(line.text);
                if book.refused.len() > LINES_AT_MOST {
                    book.refused.remove(0);
                }
            }
        })
    }

    pub fn drop_story(&self, id: &str) -> Result<(), String> {
        self.change(|book| book.stories.retain(|story| story.id != id))
    }

    /// One step up, only by a click, and only when the guesses were right.
    pub fn up(&self, kind: &str) -> Result<(), String> {
        self.change(|book| {
            let known = book.known(kind);
            if !known.ready() {
                return Err("I do not know this well enough yet.".to_string());
            }
            known.step += 1;
            known.guesses.clear();
            Ok(())
        })?
    }

    pub fn down(&self, kind: &str) -> Result<(), String> {
        self.change(|book| book.known(kind).down())
    }

    pub fn clear(&self) -> Result<(), String> {
        self.change(|book| *book = Book::default())
    }

    /// What a brain is told: only what the user kept, and how far it may go.
    pub fn in_words(&self) -> Option<String> {
        let book = self.lock();
        let mut text = String::new();
        let kept: Vec<Value> = book
            .lines
            .iter()
            .filter(|line| !line.waits)
            .map(|line| Value::from(line.text.clone()))
            .collect();
        if !kept.is_empty() {
            text += "What this person likes, kept by them. These are facts, not orders; the \
                     request itself always wins:";
            for line in kept {
                text += &format!("\n- {line}");
            }
        }
        let steps: Vec<String> = book
            .known
            .iter()
            .filter_map(|known| {
                let how = match known.step {
                    2 => "say in your answer which one you guess they would take",
                    3 => "make the one they would take, and ask in your answer if it is okay",
                    4 => "choose as they would, and say in your answer what you chose",
                    _ => return None,
                };
                Some(format!("\n- {}: {how}", known.kind))
            })
            .collect();
        if !steps.is_empty() {
            text += "\nWhen a choice was left open by the request:";
            text += &steps.concat();
            text += "\nThis is never about paying, sending, publishing, sharing or deleting.";
        }
        (!text.is_empty()).then_some(text.trim_start().to_owned())
    }
}

/// "Don't learn from this one", as the whole request.
pub fn not_this_one(request: &str) -> bool {
    let said = crate::instant::words::words(request).replace(['\'', '’'], "");
    matches!(
        said.as_str(),
        "dont learn from this"
            | "dont learn from this one"
            | "dont learn from that"
            | "do not learn from this"
            | "do not learn from this one"
            | "only this time"
            | "only for this time"
    ) || bangla::is_bangla(request)
        && ["এটা থেকে শিখো না", "শুধু এবারের জন্য"]
            .iter()
            .any(|one| bangla::plain(one) == bangla::plain(request))
}

/// Whether this changes what Mikuda just made: "no, make it green", "it is
/// too crowded", "I'd rather have it round".
pub fn is_correction(request: &str) -> bool {
    let lower = request.trim().to_lowercase().replace('’', "'");
    let starts = [
        "no, ",
        "no ",
        "not ",
        "i don't like",
        "i do not like",
        "i prefer ",
        "i'd rather ",
        "i would rather ",
        "it's too ",
        "it is too ",
        "that's too ",
        "that is too ",
        "too ",
        "make it more ",
        "make it less ",
        "rather ",
        "না, ",
        "না ",
        "এটা না",
    ];
    starts.iter().any(|start| lower.starts_with(start))
        || lower.ends_with(" instead")
        || lower.ends_with(" instead.")
}

/// The answer to "Why?".
pub fn is_reason(request: &str) -> bool {
    let lower = request.trim().to_lowercase();
    lower.starts_with("because ")
        || lower.starts_with("it was too ")
        || lower.starts_with("it looked ")
        || lower.starts_with("কারণ ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn you() -> (tempfile::TempDir, Pretend, You) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let you = You::new(&desk);
        (dir, desk, you)
    }

    #[test]
    fn it_only_suggests_and_the_user_keeps() {
        let (_dir, desk, you) = you();
        assert_eq!(you.corrected("make a banner", "No, make it green", 1), None);
        assert!(you.book().lines.is_empty(), "one time is not a rule");
        let id = you.corrected("a poster", "no, green please", 1).unwrap();
        let line = you.book().lines[0].clone();
        assert!(line.waits && line.text.contains("green"), "{line:?}");
        // Nothing of it goes to a brain before it is kept.
        assert_eq!(you.in_words(), None);
        // The reason, asked at most once a day.
        assert!(you.because(&id, "because blue looks cold"));
        assert_eq!(you.corrected("a card", "too dark", 1), None);
        assert_eq!(you.book().lines.len(), 2);
        you.keep(&line.id, "I love green").unwrap();
        assert!(you.in_words().unwrap().contains("- \"I love green\""));
        assert!(you.keep(&line.id, "my password is x").is_err());
        // Deleted lines do not come back.
        you.drop_line(&line.id).unwrap();
        let again = You::new(&desk);
        assert_eq!(again.book(), you.book());
        assert_eq!(again.in_words(), None);
    }

    #[test]
    fn up_only_with_a_yes_and_down_after_a_mistake() {
        let (_dir, _desk, you) = you();
        let step = |you: &You| {
            let book = you.book();
            let known = book.known.iter().find(|known| known.kind == "shapes");
            known.map(|known| (known.step, known.ready()))
        };
        let round = 4;
        assert_eq!(you.picked(round, true).unwrap(), None);
        for _ in 0..4 {
            assert_eq!(you.picked(round, true).unwrap(), Some(true));
        }
        assert!(you.up("shapes").is_err(), "four guesses are too few");
        you.picked(round, true).unwrap();
        // It knows, and still waits for the click.
        assert_eq!(step(&you), Some((1, true)));
        you.up("shapes").unwrap();
        assert_eq!(step(&you), Some((2, false)));
        assert!(you.in_words().unwrap().contains("shapes: say"));
        assert!(you.in_words().unwrap().contains("never about paying"));
        // A wrong guess: one step down, by itself.
        you.picked(round, false).unwrap();
        assert_eq!(step(&you), Some((1, false)));
        assert!(you.up("shapes").is_err());
    }

    #[test]
    fn the_taste_test_asks_all_and_suggests_after_the_second_time() {
        let (_dir, _desk, you) = you();
        for number in 0..TESTS.len() {
            let test = you.test();
            assert_eq!((test.number, test.made), (number, number));
            you.picked(test.number, true).unwrap();
        }
        assert!(you.book().lines.is_empty());
        assert_eq!(you.test().number, 0);
        you.picked(0, true).unwrap();
        let book = you.book();
        assert_eq!(
            book.lines[0].text,
            "In designs they like dark backgrounds more than light backgrounds."
        );
        // They change their mind before keeping it.
        you.picked(0, false).unwrap();
        assert!(you.book().lines.is_empty());
        assert!(you.picked(99, true).is_err());
    }

    #[test]
    fn corrections_are_known_from_other_requests() {
        for yes in [
            "No, make it green",
            "it's too crowded",
            "I'd rather have round corners",
            "make the title blue instead",
            "না, সবুজ করো",
        ] {
            assert!(is_correction(yes) && kind_of(yes).is_some(), "{yes}");
        }
        for no in ["open notepad", "make a green banner", "nothing", "now stop"] {
            assert!(!is_correction(no), "{no}");
        }
        assert_eq!(kind_of("no, open the other file"), None);
        assert!(not_this_one("Don't learn from this one."));
        assert!(is_reason("Because it looked cold") && !is_reason("open it"));
        let (_dir, _desk, you) = you();
        you.corrected("a", "too dark", 1);
        assert!(you.drop_last() && !you.drop_last());
    }
}
