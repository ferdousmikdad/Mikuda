//! Workflows: a job of steps that is kept and run again. "Every morning at 8,
//! read my mail, then sum it up, then put it in Notion." Each step gets what
//! the steps before it brought. Kept in `workflows.json`; when it comes back
//! by itself, the clock's part is a daily job. See `safety.md` 12zd.

use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::{
    Store,
    daily::{self, Daily, Job, Place},
    new_id,
    team::Team,
    when::{Moment, Words, is},
};
use crate::{memory, system::System};

const FILE: &str = "workflows.json";
const FLOWS_AT_MOST: usize = 40;
pub const STEPS_AT_MOST: usize = 10;
const NAME_AT_MOST: usize = 60;
const WORDS_AT_MOST: usize = 1000;
/// The last runs that can be looked at.
const RUNS_KEPT: usize = 10;
/// Of what one step brought, so much is kept to look at.
const SAID_KEPT: usize = 3000;

/// From the window: run this one. It cannot be typed or said.
pub const FLOW_MARK: &str = "\u{1}flow ";

/// What a step is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Bring something: from an app that is connected, or from web pages.
    Get,
    /// Only the AI, in words.
    Think,
    /// A question about what was brought. "No" ends the run.
    Check,
    /// Put it somewhere. What others see waits for the user's click.
    Do,
}

impl Kind {
    const ALL: [(&'static str, Self); 4] = [
        ("get", Self::Get),
        ("think", Self::Think),
        ("check", Self::Check),
        ("do", Self::Do),
    ];

    pub fn word(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|one| one.1 == self)
            .map_or("think", |one| one.0)
    }

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|one| one.0 == word).map(|one| one.1)
    }

    /// From the first words of a step, as people say it.
    fn of(what: &str) -> Self {
        let words = Words::new(what).plain;
        let plain: Vec<&str> = words.iter().map(String::as_str).collect();
        match plain.as_slice() {
            ["if" | "only", ..] | ["check" | "see", "if" | "that" | "whether", ..] => Self::Check,
            [
                "get" | "read" | "find" | "look" | "check" | "search" | "collect" | "open" | "see"
                | "go",
                ..,
            ] => Self::Get,
            [
                "send" | "post" | "put" | "save" | "add" | "mail" | "email" | "message" | "tell"
                | "share" | "book" | "update" | "create",
                ..,
            ] => Self::Do,
            [first, ..] if is(first, &["পড়ো", "খোঁজো", "দেখো", "আনো"]) => {
                Self::Get
            }
            [.., last] if is(last, &["পড়ো", "খোঁজো", "দেখো", "আনো"]) => {
                Self::Get
            }
            [.., last] if is(last, &["পাঠাও", "রাখো"]) => Self::Do,
            _ => Self::Think,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: Kind,
    /// The id of a helper or a branch. Empty: Mikuda.
    pub who: String,
    pub what: String,
}

/// How one step went.
#[derive(Clone, Debug, PartialEq)]
pub struct Did {
    pub how: String,
    pub said: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub day: i64,
    /// Minutes since midnight.
    pub at: u32,
    pub how: String,
    pub steps: Vec<Did>,
    pub waits: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
    /// The newest first.
    pub runs: Vec<Run>,
}

fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.to_owned()))
        .collect()
}

fn read_steps(value: &Value) -> Option<Vec<Step>> {
    value
        .as_array()?
        .iter()
        .map(|one| {
            Some(Step {
                kind: Kind::read(one["kind"].as_str()?)?,
                who: one["who"].as_str().unwrap_or_default().into(),
                what: one["what"].as_str()?.trim().into(),
            })
        })
        .collect()
}

impl Flow {
    fn read(value: &Value) -> Option<Self> {
        let runs = value["runs"].as_array().into_iter().flatten();
        Some(Self {
            id: value["id"].as_str()?.into(),
            name: value["name"].as_str()?.into(),
            steps: read_steps(&value["steps"])?,
            runs: runs
                .filter_map(|run| {
                    let steps = run["steps"].as_array()?.iter().map(|one| Did {
                        how: one["how"].as_str().unwrap_or_default().into(),
                        said: one["said"].as_str().unwrap_or_default().into(),
                    });
                    Some(Run {
                        day: run["day"].as_i64()?,
                        at: run["at"].as_u64().unwrap_or(0) as u32,
                        how: run["how"].as_str()?.into(),
                        steps: steps.collect(),
                        waits: texts(&run["waits"]),
                    })
                })
                .collect(),
        })
    }

    pub fn written(&self) -> Value {
        let steps: Vec<Value> = self
            .steps
            .iter()
            .map(|one| json!({"kind": one.kind.word(), "who": one.who, "what": one.what}))
            .collect();
        let runs: Vec<Value> = self
            .runs
            .iter()
            .map(|run| {
                let steps: Vec<Value> = run
                    .steps
                    .iter()
                    .map(|one| json!({"how": one.how, "said": one.said}))
                    .collect();
                json!({"day": run.day, "at": run.at, "how": run.how, "steps": steps,
                       "waits": run.waits})
            })
            .collect();
        json!({"id": self.id, "name": self.name, "steps": steps, "runs": runs})
    }
}

/// What a request about workflows asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A new one, with its times when they were said.
    New {
        name: String,
        steps: Vec<Step>,
        when: Option<([bool; 7], u32)>,
    },
    Run(String),
    List,
}

/// The parts of "read my mail, then sum it up and then put it in Notion".
fn parts(what: &str) -> Vec<String> {
    const CUT: char = '\u{1}';
    let mut text = what.replace([';', '\n'], "\u{1}");
    for between in [
        ", and then ",
        " and then ",
        ", then ",
        " then ",
        ", and ",
        ", ",
        " তারপর ",
        " এরপর ",
    ] {
        text = text.replace(between, "\u{1}");
    }
    text.split(CUT)
        .map(|part| {
            part.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '।'))
                .to_owned()
        })
        .filter(|part| !part.is_empty())
        .take(STEPS_AT_MOST)
        .collect()
}

pub fn understand(request: &str) -> Option<Ask> {
    let words = Words::new(request);
    let plain = words.as_strs();
    let flow = |word: &str| {
        matches!(word, "workflow" | "workflows") || is(word, &["ওয়ার্কফ্লো", "ওয়ার্কফ্লো", "ওয়ার্কফ্লোগুলো"])
    };
    let place = plain.iter().position(|word| flow(word))?;
    let (before, after) = (&plain[..place], &plain[place + 1..]);
    if matches!(
        before,
        ["show" | "open" | "list", "my"] | ["show", "me", "my"] | ["what", "are", "my"] | ["my"]
    ) && after.is_empty()
    {
        return Some(Ask::List);
    }
    // "Run the workflow morning mail", "start my morning mail workflow".
    if let ["run" | "start", rest @ ..] = before {
        let small = |word: &&&str| !matches!(**word, "the" | "my" | "a" | "called" | "named");
        let which: Vec<&str> = rest.iter().chain(after).filter(small).copied().collect();
        return (!which.is_empty()).then(|| Ask::Run(which.join(" ")));
    }
    let makes = matches!(
        before,
        ["make" | "create" | "build", "a"]
            | ["make" | "create" | "build", "a", "new"]
            | ["make" | "create" | "build", "me", "a"]
            | ["new"]
            | ["a", "new"]
            | []
    ) || before.first().is_some_and(|word| is(word, &["নতুন"]));
    if !makes {
        return None;
    }
    let mut from = place + 1;
    while plain.get(from).is_some_and(|word| {
        matches!(*word, "to" | "that" | "for" | "which" | "called" | ":")
            || is(word, &["বানাও", "তৈরি", "করো"])
    }) {
        from += 1;
    }
    let what = words.text(from, plain.len());
    if what.is_empty() {
        return None;
    }
    let (what, when) = match daily::understand(&what) {
        Some(daily::Ask::New { what, days, at, .. }) => (what, Some((days, at))),
        _ => (what, None),
    };
    let steps: Vec<Step> = parts(&what)
        .into_iter()
        .map(|what| Step {
            kind: Kind::of(&what),
            who: String::new(),
            what,
        })
        .collect();
    let mut name: String = steps.first()?.what.chars().take(NAME_AT_MOST).collect();
    if let Some(first) = name.chars().next() {
        name.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    }
    Some(Ask::New { name, steps, when })
}

pub struct Flows {
    store: Store,
    all: Mutex<Vec<Flow>>,
}

impl Flows {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        let all = store.read().iter().filter_map(Flow::read).collect();
        Self {
            store,
            all: Mutex::new(all),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Flow>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, all: &[Flow]) -> Result<(), String> {
        self.store.write(all.iter().map(Flow::written).collect())
    }

    pub fn all(&self) -> Vec<Flow> {
        self.lock().clone()
    }

    pub fn find(&self, id: &str) -> Option<Flow> {
        self.lock().iter().find(|one| one.id == id).cloned()
    }

    /// The one with all these words in its name.
    pub fn named(&self, words: &str) -> Result<Flow, String> {
        let wanted = Words::new(words).plain;
        let all = self.lock();
        let found: Vec<&Flow> = all
            .iter()
            .filter(|one| {
                let has = Words::new(&one.name).plain;
                wanted.iter().all(|word| has.contains(word))
            })
            .collect();
        match found.as_slice() {
            [] => Err("I know no workflow with that name.".into()),
            [one] => Ok((*one).clone()),
            _ => Err("More than one workflow fits. Say more of its name.".into()),
        }
    }

    /// Keep a new one, or a changed one. Gives its id.
    pub fn set(
        &self,
        id: &str,
        name: &str,
        steps: Vec<Step>,
        team: &Team,
    ) -> Result<String, String> {
        let name: String = memory::clean(name).chars().take(NAME_AT_MOST).collect();
        if name.is_empty() {
            return Err("Give the workflow a name.".into());
        }
        let steps: Vec<Step> = steps
            .into_iter()
            .filter(|one| !one.what.trim().is_empty())
            .collect();
        if steps.is_empty() {
            return Err("Write at least one step.".into());
        }
        if steps.len() > STEPS_AT_MOST {
            return Err("That is too many steps for one workflow.".into());
        }
        for one in &steps {
            if one.what.chars().count() > WORDS_AT_MOST {
                return Err("That step is too long.".into());
            }
            if memory::private(&one.what) {
                return Err(memory::PRIVATE.into());
            }
            let there = one.who.is_empty()
                || team.helper(&one.who).is_some()
                || team.branch(&one.who).is_some();
            if !there {
                return Err("That helper is gone.".into());
            }
        }
        let mut all = self.lock();
        if id.is_empty() {
            if all.len() >= FLOWS_AT_MOST {
                return Err("There are too many workflows. Delete one first.".into());
            }
            let id = new_id();
            all.push(Flow {
                id: id.clone(),
                name,
                steps,
                runs: Vec::new(),
            });
            self.save(&all)?;
            return Ok(id);
        }
        let one = all.iter_mut().find(|one| one.id == id);
        let one = one.ok_or("That workflow is gone.")?;
        (one.name, one.steps) = (name, steps);
        self.save(&all)?;
        Ok(id.into())
    }

    /// From the form in the window: the steps, and when it comes back. `brain`
    /// is the AI the button named: turning it on agrees to it.
    pub fn set_from(
        &self,
        form: &Value,
        (daily, team): (&Daily, &Team),
        brain: Option<String>,
        now: Moment,
    ) -> Result<String, String> {
        let text = |name: &str| form[name].as_str().unwrap_or_default();
        let steps = read_steps(&form["steps"]).ok_or("Broken request.")?;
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
        let id = self.set(text("id"), text("name"), steps, team)?;
        let name = self.find(&id).map_or(String::new(), |one| one.name);
        clock(
            daily,
            &id,
            &name,
            at.map(|at| (days, at)),
            on.then_some(brain).flatten(),
            now,
        )?;
        Ok(id)
    }

    pub fn drop_one(&self, id: &str, daily: &Daily) -> Result<(), String> {
        if let Some(job) = daily.of_flow(id) {
            daily.drop_one(&job.id)?;
        }
        let mut all = self.lock();
        all.retain(|one| one.id != id);
        self.save(&all)
    }

    /// Keep how it went.
    pub fn ran(&self, id: &str, mut run: Run) {
        for one in &mut run.steps {
            if one.said.chars().count() > SAID_KEPT {
                one.said = one.said.chars().take(SAID_KEPT).collect::<String>() + "…";
            }
        }
        let mut all = self.lock();
        if let Some(one) = all.iter_mut().find(|one| one.id == id) {
            one.runs.insert(0, run);
            one.runs.truncate(RUNS_KEPT);
        }
        let _ = self.save(&all);
    }
}

/// The clock's part of a workflow: its daily job. Off with no `brain`.
pub fn clock(
    daily: &Daily,
    id: &str,
    name: &str,
    when: Option<([bool; 7], u32)>,
    brain: Option<String>,
    now: Moment,
) -> Result<(), String> {
    let Some((days, at)) = when.filter(|(days, _)| days.contains(&true)) else {
        return daily
            .of_flow(id)
            .map_or(Ok(()), |job| daily.drop_one(&job.id));
    };
    let on = brain.is_some();
    let job = match daily.of_flow(id) {
        Some(job) => job.id,
        None => {
            let job = Job {
                id: String::new(),
                what: name.into(),
                days,
                at,
                place: Place::Flow(id.into()),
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

/// Whether the answer to a check lets the run go on. The first word counts,
/// and what is not clearly a yes is a no.
pub fn says_yes(answer: &str) -> bool {
    let words = Words::new(answer).plain;
    words
        .first()
        .is_some_and(|word| word == "yes" || is(word, &["হ্যাঁ", "হ্যা", "হাঁ"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    const NOW: Moment = Moment {
        day: 20_810,
        secs: 10 * 3600,
    };

    #[test]
    fn one_sentence_becomes_steps() {
        let Some(Ask::New { name, steps, when }) = understand(
            "Make a workflow: every morning at 8 am, read my mail, then sum it up, then check if \
             anything is urgent and then put it in Notion",
        ) else {
            panic!()
        };
        assert_eq!(when, Some(([true; 7], 8 * 60)));
        assert_eq!(name, "Read my mail");
        let steps: Vec<(Kind, &str)> = steps
            .iter()
            .map(|one| (one.kind, one.what.as_str()))
            .collect();
        assert_eq!(
            steps,
            [
                (Kind::Get, "read my mail"),
                (Kind::Think, "sum it up"),
                (Kind::Check, "check if anything is urgent"),
                (Kind::Do, "put it in Notion"),
            ]
        );
        assert_eq!(
            understand("run the workflow morning mail"),
            Some(Ask::Run("morning mail".into()))
        );
        assert_eq!(
            understand("start my morning mail workflow"),
            Some(Ask::Run("morning mail".into()))
        );
        assert_eq!(understand("show my workflows"), Some(Ask::List));
        for other in [
            "what is a workflow",
            "open the workflow file in github",
            "read my mail",
        ] {
            assert_eq!(understand(other), None, "{other}");
        }
    }

    #[test]
    fn it_is_kept_with_its_time_and_goes_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let (flows, daily, team) = (Flows::new(&desk), Daily::new(&desk), Team::new(&desk));
        let mut form = json!({"name": "Morning mail", "days": [0, 1], "at": 480, "on": true,
            "steps": [{"kind": "get", "what": "read my mail"}, {"kind": "think", "what": " "}]});
        let set = |form: &Value, brain: Option<&str>| {
            flows.set_from(form, (&daily, &team), brain.map(str::to_owned), NOW)
        };
        assert!(set(&form, None).is_err(), "no AI was agreed to");
        let id = set(&form, Some("claude")).unwrap();
        assert_eq!(flows.find(&id).unwrap().steps.len(), 1);
        let job = daily.of_flow(&id).unwrap();
        assert!(job.on && job.brain == "claude" && job.at == 480);
        assert_eq!(job.when(), "every Monday and Tuesday at 8:00 AM");
        // Off, and with another time: still one job of the clock.
        form["id"] = id.clone().into();
        form["on"] = false.into();
        form["at"] = 540.into();
        set(&form, Some("claude")).unwrap();
        let all = Daily::new(&desk).all();
        assert_eq!((all.len(), all[0].on, all[0].at), (1, false, 540));
        assert_eq!(all[0].place, Place::Flow(id.clone()));
        flows.ran(
            &id,
            Run {
                day: NOW.day,
                at: 600,
                how: "finished".into(),
                steps: vec![Did {
                    how: "finished".into(),
                    said: "x".repeat(SAID_KEPT + 5),
                }],
                waits: Vec::new(),
            },
        );
        let again = Flows::new(&desk).find(&id).unwrap();
        assert_eq!(again.runs[0].steps[0].said.chars().count(), SAID_KEPT + 1);
        form["steps"][0]["who"] = "ghost".into();
        assert!(set(&form, None).is_err());
        flows.drop_one(&id, &daily).unwrap();
        assert!(daily.all().is_empty() && flows.all().is_empty());
    }

    #[test]
    fn only_a_plain_yes_goes_on() {
        assert!(says_yes("YES, two are.") && says_yes("হ্যাঁ, আছে"));
        assert!(!says_yes("No.") && !says_yes("Nothing is missing") && !says_yes(""));
    }
}
