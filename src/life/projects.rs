//! A bigger job the main agent shared out: its parts, what each brought, and
//! what waits for the user. This is the one shared place all of its helpers
//! read. Kept after every part, so it can go on after a break
//! (`safety.md` 12y and 12z).

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{Store, new_id, when::Words};
use crate::{memory, system::System};

pub const PARTS_AT_MOST: usize = 8;
const KEPT: usize = 30;
const LONG_AT_MOST: usize = 12_000;

/// Who does a part. Our code says what each may do, never a brain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Research,
    Plan,
    Write,
    Marketing,
    /// Needs the user's computer, and shows its work.
    Design,
    Code,
    Picture,
    /// Others see it or it costs money: only prepared.
    Outside,
}

/// The four piles of the user: how far a part goes with nobody there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pile {
    Alone,
    Shows,
    Waits,
}

impl Kind {
    pub const ALL: [(&'static str, Self); 8] = [
        ("research", Self::Research),
        ("plan", Self::Plan),
        ("write", Self::Write),
        ("marketing", Self::Marketing),
        ("design", Self::Design),
        ("code", Self::Code),
        ("picture", Self::Picture),
        ("outside", Self::Outside),
    ];

    pub fn word(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|one| one.1 == self)
            .map_or("write", |one| one.0)
    }

    pub fn read(word: &str) -> Option<Self> {
        let word = word.trim().to_lowercase();
        Self::ALL.iter().find(|one| one.0 == word).map(|one| one.1)
    }

    pub fn pile(self) -> Pile {
        match self {
            Self::Research | Self::Plan | Self::Write | Self::Marketing => Pile::Alone,
            Self::Design | Self::Code | Self::Picture => Pile::Shows,
            Self::Outside => Pile::Waits,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// Marked before it is begun: found so after a break, it is done again,
    /// as nothing in piles one and two reaches others.
    Going,
    Done,
    /// For the user: a click, or their computer.
    Waits,
    Failed,
    /// The user has seen it or did it.
    Over,
}

impl State {
    const ALL: [(&'static str, Self); 6] = [
        ("open", Self::Open),
        ("going", Self::Going),
        ("done", Self::Done),
        ("waits", Self::Waits),
        ("failed", Self::Failed),
        ("over", Self::Over),
    ];

    pub fn word(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|one| one.1 == self)
            .map_or("open", |one| one.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: Kind,
    /// One of the user's own helpers, or empty.
    pub who: String,
    pub what: String,
    /// Parts it reads first, from 1.
    pub needs: Vec<usize>,
    pub state: State,
    pub result: String,
    pub doubts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// The user's own words.
    pub goal: String,
    pub day: i64,
    pub parts: Vec<Part>,
    pub asks: u32,
    pub tokens: u64,
}

fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.to_owned()))
        .collect()
}

impl Project {
    pub fn read(value: &Value) -> Option<Self> {
        let parts = value["parts"].as_array()?.iter().map(|one| {
            Some(Part {
                kind: Kind::read(one["kind"].as_str()?)?,
                who: one["who"].as_str().unwrap_or_default().into(),
                what: one["what"].as_str()?.into(),
                needs: one["needs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| Some(n.as_u64()? as usize))
                    .collect(),
                state: State::ALL
                    .iter()
                    .find(|state| Some(state.0) == one["state"].as_str())?
                    .1,
                result: one["result"].as_str().unwrap_or_default().into(),
                doubts: texts(&one["doubts"]),
            })
        });
        Some(Self {
            id: value["id"].as_str()?.into(),
            name: value["name"].as_str()?.into(),
            goal: value["goal"].as_str()?.into(),
            day: value["day"].as_i64()?,
            parts: parts.collect::<Option<_>>()?,
            asks: value["asks"].as_u64().unwrap_or(0) as u32,
            tokens: value["tokens"].as_u64().unwrap_or(0),
        })
    }

    pub fn written(&self) -> Value {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|one| {
                json!({"kind": one.kind.word(), "who": one.who, "what": one.what,
                       "needs": one.needs, "state": one.state.word(), "result": one.result,
                       "doubts": one.doubts})
            })
            .collect();
        json!({"id": self.id, "name": self.name, "goal": self.goal, "day": self.day,
               "parts": parts, "asks": self.asks, "tokens": self.tokens})
    }

    /// The next part that can be done: open, and what it needs has ended.
    pub fn next(&self) -> Option<usize> {
        self.parts.iter().position(|one| {
            matches!(one.state, State::Open | State::Going)
                && one.needs.iter().all(|need| {
                    self.parts
                        .get(need - 1)
                        .is_none_or(|part| !matches!(part.state, State::Open | State::Going))
                })
        })
    }

    pub fn count(&self, state: State) -> usize {
        self.parts.iter().filter(|one| one.state == state).count()
    }

    /// The one report: what is done, what waits, what did not work.
    pub fn said(&self) -> String {
        let mut said = format!(
            "{}: {} parts done",
            crate::tongue::own(&self.name),
            self.count(State::Done)
        );
        match self.count(State::Waits) {
            0 => {}
            1 => said += ", one waits for you in the Planner",
            n => said += &format!(", {n} wait for you in the Planner"),
        }
        match self.count(State::Failed) {
            0 => {}
            n => said += &format!(", {n} did not work"),
        }
        said + "."
    }

    /// All of it, readable, for the chat and as a file.
    pub fn whole(&self) -> String {
        let mut text = format!("# {}\n\n{}\n", self.name, self.goal);
        for (at, one) in self.parts.iter().enumerate() {
            let who = if one.who.is_empty() {
                one.kind.word()
            } else {
                &one.who
            };
            let state = match one.state {
                State::Done | State::Over => "done",
                State::Waits => "waits for you",
                State::Failed => "did not work",
                State::Open | State::Going => "not begun",
            };
            text += &format!("\n## {}. {} ({who}, {state})\n", at + 1, one.what);
            if !one.result.is_empty() {
                text += &format!("\n{}\n", one.result);
            }
            for doubt in &one.doubts {
                text += &format!("\nPlease check: {doubt}\n");
            }
        }
        text
    }
}

/// The parts in a brain's plan: "1 | research | what | needs". Anything we do
/// not know is left out. None when nothing is left.
pub fn plan(answer: &str, helper: impl Fn(&str) -> Option<String>) -> Option<(String, Vec<Part>)> {
    let mut name = String::new();
    let mut parts: Vec<(usize, Part)> = Vec::new();
    for line in answer.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("NAME:") {
            name = rest.trim().chars().take(60).collect();
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let [number, who, what, more @ ..] = cells.as_slice() else {
            continue;
        };
        let Ok(number) = number.trim_matches(['-', '*', '.', ' ']).parse::<usize>() else {
            continue;
        };
        let (kind, who) = match (Kind::read(who), helper(who)) {
            (Some(kind), _) => (kind, String::new()),
            // The user's own helper: here it only writes.
            (None, Some(name)) => (Kind::Write, name),
            (None, None) => continue,
        };
        let what: String = what.chars().take(300).collect();
        if what.is_empty() || parts.len() == PARTS_AT_MOST {
            continue;
        }
        // Words that sound like doing it to others make it a waiting one,
        // whatever the plan called it.
        let kind = if tells(&what) { Kind::Outside } else { kind };
        let needs = more
            .first()
            .unwrap_or(&"")
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect();
        parts.push((
            number,
            Part {
                kind,
                who,
                what,
                needs,
                state: State::Open,
                result: String::new(),
                doubts: Vec::new(),
            },
        ));
    }
    // The numbers of the plan become the places here. A part can only need
    // one before it, so none can wait for itself.
    let numbers: Vec<usize> = parts.iter().map(|one| one.0).collect();
    let parts: Vec<Part> = parts
        .into_iter()
        .enumerate()
        .map(|(at, (_, mut part))| {
            part.needs = part
                .needs
                .iter()
                .filter_map(|need| numbers.iter().position(|one| one == need))
                .filter(|place| *place < at)
                .map(|place| place + 1)
                .collect();
            part
        })
        .collect();
    (!parts.is_empty()).then_some((name, parts))
}

/// A part that begins with doing something to others.
fn tells(what: &str) -> bool {
    let first = Words::new(what)
        .plain
        .into_iter()
        .next()
        .unwrap_or_default();
    matches!(
        first.as_str(),
        "send"
            | "post"
            | "publish"
            | "pay"
            | "buy"
            | "order"
            | "share"
            | "upload"
            | "submit"
            | "book"
            | "sign"
            | "invite"
            | "call"
            | "mail"
            | "email"
            | "message"
            | "schedule"
    )
}

pub struct Projects {
    all: Mutex<Vec<Project>>,
    store: Store,
}

impl Projects {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, "projects.json");
        let all = store.read().iter().filter_map(Project::read).collect();
        Self {
            all: Mutex::new(all),
            store,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Project>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Project]) -> Result<(), String> {
        self.store.write(all.iter().map(Project::written).collect())
    }

    pub fn all(&self) -> Vec<Project> {
        self.lock().clone()
    }

    pub fn find(&self, id: &str) -> Option<Project> {
        self.lock().iter().find(|one| one.id == id).cloned()
    }

    pub fn begin(
        &self,
        goal: &str,
        name: &str,
        parts: Vec<Part>,
        day: i64,
    ) -> Result<Project, String> {
        let goal: String = memory::clean(goal).chars().take(1000).collect();
        let name = match memory::clean(name) {
            name if name.is_empty() => goal.chars().take(40).collect(),
            name => name,
        };
        let one = Project {
            id: new_id(),
            name,
            goal,
            day,
            parts,
            asks: 0,
            tokens: 0,
        };
        let mut all = self.lock();
        all.push(one.clone());
        while all.len() > KEPT {
            all.remove(0);
        }
        self.save(&all)?;
        Ok(one)
    }

    /// Change one part and keep it at once.
    pub fn part(
        &self,
        id: &str,
        at: usize,
        with: impl FnOnce(&mut Part),
    ) -> Result<Project, String> {
        let mut all = self.lock();
        let one = all
            .iter_mut()
            .find(|one| one.id == id)
            .ok_or("That work is gone.")?;
        let part = one.parts.get_mut(at).ok_or("That part is gone.")?;
        with(part);
        if part.result.chars().count() > LONG_AT_MOST {
            part.result = part.result.chars().take(LONG_AT_MOST).collect();
        }
        let now = one.clone();
        self.save(&all)?;
        Ok(now)
    }

    pub fn cost(&self, id: &str, asks: u32, tokens: u64) {
        let mut all = self.lock();
        if let Some(one) = all.iter_mut().find(|one| one.id == id) {
            one.asks += asks;
            one.tokens += tokens;
        }
        let _ = self.save(&all);
    }

    pub fn drop_one(&self, id: &str) -> Result<(), String> {
        let mut all = self.lock();
        all.retain(|one| one.id != id);
        self.save(&all)
    }

    /// The newest that broke off, with these words in its name or goal.
    pub fn unfinished(&self, words: &str) -> Option<Project> {
        let wanted = Words::new(words).plain;
        let all = self.lock();
        all.iter()
            .rev()
            .filter(|one| one.next().is_some())
            .find(|one| {
                let has = Words::new(&format!("{} {}", one.name, one.goal)).plain;
                wanted
                    .iter()
                    .filter(|word| !matches!(word.as_str(), "the" | "my" | "work" | "a"))
                    .all(|word| has.contains(word))
            })
            .cloned()
    }

    /// Everything that waits for the user: the work, the part, its words.
    pub fn waiting(&self) -> Vec<(String, usize, Part)> {
        let all = self.lock();
        all.iter()
            .flat_map(|one| {
                one.parts
                    .iter()
                    .enumerate()
                    .filter(|(_, part)| part.state == State::Waits)
                    .map(|(at, part)| (one.id.clone(), at, part.clone()))
            })
            .collect()
    }
}

/// "Make a campaign for …", "share out the work: …": the whole job, as said.
pub fn asked(request: &str) -> Option<String> {
    let words = Words::new(request);
    let plain = words.as_strs();
    let from = usize::from(matches!(plain.first(), Some(&("please" | "mikuda"))));
    let plain = plain.get(from..)?;
    let all = words.said.len();
    for start in [
        &["share", "out", "the", "work"][..],
        &["share", "out", "this", "work"],
        &["take", "this", "whole", "job"],
        &["do", "this", "whole", "job"],
        &["do", "the", "whole", "job"],
        &["give", "this", "to", "the", "team"],
        &["let", "the", "team", "do", "this"],
    ] {
        if plain.starts_with(start) && plain.len() > start.len() + 1 {
            return Some(words.text(from + start.len(), all));
        }
    }
    // A campaign or a launch is always more than one part.
    let makes = matches!(
        plain.first(),
        Some(&("make" | "plan" | "prepare" | "create" | "run"))
    );
    let big = plain
        .iter()
        .take(6)
        .any(|word| matches!(*word, "campaign" | "launch"));
    if makes && big && plain.contains(&"for") && plain.len() > 4 {
        return Some(words.text(from, all));
    }
    let is = |any: &[&str]| plain.iter().any(|word| super::when::is(word, any));
    (is(&["ক্যাম্পেইন"]) && is(&["বানাও", "করো", "তৈরি", "সাজাও"]) && plain.len() > 2)
        .then(|| words.text(from, all))
}

/// "Go on with the campaign": the words that say which.
pub fn go_on(request: &str) -> Option<String> {
    let words = Words::new(request);
    let plain = words.as_strs();
    let rest = [
        &["go", "on", "with"][..],
        &["continue", "with"],
        &["continue"],
    ]
    .iter()
    .find_map(|start| plain.strip_prefix(*start))?;
    (!rest.is_empty()).then(|| rest.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    const PLAN: &str = "NAME: Goat milk\n\
        1 | research | Who buys goat milk in Dhaka | -\n\
        2 | marketing | One idea for the campaign | 1\n\
        3 | write | Publish 3 posts | 2\n\
        4 | Finn | Three short posts | 2, 9\n\
        5 | hacker | Break in | -\n\
        6 | design | A banner with the best post | 4, 6\n\
        nonsense";

    #[test]
    fn a_plan_is_read_strictly_and_doing_to_others_only_waits() {
        let finn = |name: &str| (name == "Finn").then(|| name.to_owned());
        let (name, parts) = plan(PLAN, finn).unwrap();
        assert_eq!((name.as_str(), parts.len()), ("Goat milk", 5));
        assert_eq!(
            parts[2].kind,
            Kind::Outside,
            "\"publish\" is never done alone"
        );
        assert_eq!(
            (parts[3].who.as_str(), parts[3].kind),
            ("Finn", Kind::Write)
        );
        assert_eq!(parts[3].needs, [2], "a part that is not there is no need");
        assert_eq!(parts[4].needs, [4], "none waits for itself");
        assert!(plan("I cannot do that.", finn).is_none());
        for (kind, pile) in [
            (Kind::Research, Pile::Alone),
            (Kind::Design, Pile::Shows),
            (Kind::Outside, Pile::Waits),
        ] {
            assert_eq!(kind.pile(), pile);
        }
    }

    #[test]
    fn it_goes_on_after_a_break_in_the_right_order() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let projects = Projects::new(&desk);
        let (name, parts) = plan(PLAN, |_| None).unwrap();
        let one = projects
            .begin("a campaign for goat milk", &name, parts, 5)
            .unwrap();
        assert_eq!(one.next(), Some(0));
        projects
            .part(&one.id, 0, |part| part.state = State::Going)
            .unwrap();
        // Mikuda closed in the middle of the first part.
        let projects = Projects::new(&desk);
        let one = projects.unfinished("the campaign").unwrap();
        assert_eq!(one.next(), Some(0));
        let done = |at: usize, state| {
            let change = |part: &mut Part| {
                (part.state, part.result) = (state, "Good.".into());
            };
            projects.part(&one.id, at, change).unwrap()
        };
        assert_eq!(done(0, State::Done).next(), Some(1));
        assert_eq!(
            done(1, State::Failed).next(),
            Some(2),
            "one that failed holds nothing up"
        );
        done(2, State::Waits);
        let end = done(3, State::Waits);
        assert_eq!(end.next(), None);
        assert_eq!(
            crate::tongue::finish(&end.said(), false),
            "Goat milk: 1 parts done, 2 wait for you in the Planner, 1 did not work."
        );
        assert_eq!(projects.waiting().len(), 2);
        assert!(projects.unfinished("campaign").is_none());
        assert!(
            end.whole()
                .contains("## 1. Who buys goat milk in Dhaka (research, done)")
        );
    }

    #[test]
    fn only_a_big_job_is_shared_out() {
        for (said, goal) in [
            (
                "make a campaign for my new product",
                "make a campaign for my new product",
            ),
            (
                "Share out the work: a trip for ten people",
                "a trip for ten people",
            ),
            (
                "plan a launch for the shop in May",
                "plan a launch for the shop in May",
            ),
        ] {
            assert_eq!(asked(said).as_deref(), Some(goal), "{said}");
        }
        assert!(asked("নতুন দুধের জন্য একটা ক্যাম্পেইন বানাও").is_some());
        for other in [
            "make a banner",
            "launch the browser",
            "open the campaign folder",
            "make a launch",
        ] {
            assert_eq!(asked(other), None, "{other}");
        }
        assert_eq!(
            go_on("go on with the campaign").as_deref(),
            Some("the campaign")
        );
    }
}
