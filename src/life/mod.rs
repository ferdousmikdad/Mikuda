//! The user's own days with Mikuda: their tasks and the jobs that come back.
//! All of it is in readable files in Mikuda's folder on this computer, read
//! and spoken with no brain. See `safety.md` 12l.

pub mod crew;
pub mod daily;
pub mod dash;
pub mod duties;
pub mod flows;
pub mod manner;
pub mod marks;
pub mod people;
pub mod planner;
pub mod projects;
pub mod talk;
pub mod tasks;
pub mod team;
pub mod when;
pub mod you;

use std::{path::PathBuf, sync::Arc};

use serde_json::Value;

use crate::{
    apps::{
        Apps,
        outbox::{Item, State},
    },
    instant::timers::Timers,
    settings,
    system::System,
    tongue::own,
};

/// Everything that belongs to the user's days.
pub struct Life {
    pub tasks: tasks::Tasks,
    pub daily: daily::Daily,
    /// The jobs Mikuda learns to do right every time.
    pub duties: duties::Duties,
    pub you: you::You,
    pub talks: talk::Talks,
    pub team: team::Team,
    /// Who of them works now.
    pub crew: crew::Crew,
    /// The last card of research.
    pub cards: crate::brain::research::Cards,
    pub timers: Arc<Timers>,
    /// The user's own apps, when they connected some.
    pub apps: Arc<Apps>,
    /// The user's own cloud and phone, when they set it up.
    pub cloud: Arc<crate::cloud::Cloud>,
    pub people: people::People,
    /// Bigger jobs that were shared out.
    pub projects: projects::Projects,
    /// The projects of the user's own plan.
    pub planner: planner::Planner,
    pub flows: flows::Flows,
    pub dash: dash::Dash,
    /// What the user marked on the screen.
    pub marks: marks::Marks,
    /// What the AIs said about their limits.
    pub left: crate::brain::left::Left,
}

impl Life {
    pub fn new(whole: Arc<dyn System>, timers: Arc<Timers>) -> Self {
        let apps = Arc::new(Apps::new(whole.clone()));
        let cloud = Arc::new(crate::cloud::Cloud::new(whole.clone()));
        Self::with(&*whole, timers, apps, cloud)
    }

    pub fn with(
        system: &dyn System,
        timers: Arc<Timers>,
        apps: Arc<Apps>,
        cloud: Arc<crate::cloud::Cloud>,
    ) -> Self {
        Self {
            apps,
            cloud,
            people: people::People::new(system),
            projects: projects::Projects::new(system),
            planner: planner::Planner::new(system),
            flows: flows::Flows::new(system),
            dash: dash::Dash::new(system),
            left: crate::brain::left::Left::new(system),
            tasks: tasks::Tasks::new(system),
            daily: daily::Daily::new(system),
            duties: duties::Duties::new(system),
            you: you::You::new(system),
            talks: talk::Talks::new(system),
            team: team::Team::new(system),
            crew: crew::Crew::default(),
            marks: Default::default(),
            cards: Default::default(),
            timers,
        }
    }

    /// Turn a daily job on with the AI that is chosen now.
    pub fn agree(&self, system: &dyn System, id: &str, now: when::Moment) -> Result<(), String> {
        let job = self.daily.find(id).ok_or("That job is gone.")?;
        let brain = match &job.place {
            daily::Place::Remind => String::new(),
            daily::Place::Web
            | daily::Place::Team(_)
            | daily::Place::Flow(_)
            | daily::Place::Card(_) => crate::brain::Choice::saved(system)
                .ok_or("Choose an AI first.")?
                .written(),
            daily::Place::Folder(_) => crate::job::doer(system)?.written().into(),
        };
        self.daily.change(id, |job| job.brain = brain)?;
        self.daily.turn(id, true, now)
    }

    /// What else is on this day: reminders and Mikuda's own jobs.
    pub fn others(&self, system: &dyn System, day: i64, now: when::Moment) -> tasks::Others {
        let start = system.calendar().saturating_sub(u64::from(now.secs));
        let reminders = self
            .timers
            .waiting()
            .into_iter()
            .filter(|(due, _)| {
                day >= now.day && *due >= start && (*due - start) / 86_400 == day.abs_diff(now.day)
            })
            .map(|(due, message)| {
                let minute = ((due - start) % 86_400 / 60) as u32;
                let message = message
                    .trim_start_matches("Reminder: ")
                    .trim_end_matches('.');
                format!("{} at {}", own(message), when::say_time(minute))
            })
            .collect();
        tasks::Others {
            reminders,
            jobs: self.daily.on_day(day),
        }
    }

    /// All that waits for the user, in one list: a kind, its id, and words.
    pub fn waiting(&self, now: when::Moment, jobs: Option<&crate::job::Jobs>) -> Vec<Waits> {
        let mut all = Vec::new();
        let mut add = |kind: &'static str, id: &str, what: String| {
            all.push(Waits {
                kind,
                id: id.into(),
                what,
            });
        };
        for (kind, id, what) in self.duties.waiting() {
            let what = own(&what);
            let words = if kind == "duty-asks" {
                format!("Was this right? {what}")
            } else {
                format!("It is time for: {what}")
            };
            add(kind, &id, words);
        }
        for job in self.daily.all() {
            for wait in &job.waits {
                add("daily", &job.id, format!("{}: {wait}", job.what));
            }
            if !job.on && job.fails >= daily::FAILS_AT_MOST {
                add(
                    "daily",
                    &job.id,
                    format!("{}: turned off after failures", job.what),
                );
            }
        }
        for one in self.team.helpers() {
            for wait in &one.waits {
                add("helper", &one.id, format!("{}: {wait}", one.name));
            }
        }
        for one in self.team.branches() {
            for wait in &one.waits {
                add("branch", &one.id, format!("{}: {wait}", one.name));
            }
        }
        if jobs.is_some_and(crate::job::Jobs::has_wishes) {
            add("job", "", "The last job suggests things to recycle".into());
        }
        for one in self.talks.unfinished(now.day) {
            add(
                "unfinished",
                &one.id,
                format!("{}, as {}", one.request, one.how),
            );
        }
        let lines = self
            .you
            .book()
            .lines
            .iter()
            .filter(|line| line.waits)
            .count();
        if lines > 0 {
            add("you", "", format!("{lines} suggested for the Book of You"));
        }
        for one in self.apps.outbox.all() {
            match one.state {
                State::Waits => add("send", &one.id, format!("Send to {}", own(&one.to))),
                State::Failed => add(
                    "not-sent",
                    &one.id,
                    format!("Not sent to {}: {}", own(&one.to), one.why),
                ),
                State::Going | State::Sent => {}
            }
        }
        for one in self.projects.all() {
            if one.next().is_some() {
                let done = one.parts.len() - one.count(projects::State::Open);
                let what = format!(
                    "{}: {done} / {} parts are done",
                    own(&one.name),
                    one.parts.len()
                );
                add("project", &one.id, what);
            }
        }
        for (id, at, part) in self.projects.waiting() {
            add("part", &format!("{id} {at}"), part.what);
        }
        for one in self.apps.follow.today(now.day) {
            add("follow", &one.id, one.said(now.day));
        }
        for one in self.cloud.phone_jobs() {
            let from = match &*one.from {
                "your phone" => "From your phone".to_owned(),
                name => format!("Asked on {}", own(name)),
            };
            add("phone", &one.id, format!("{from}: {}", own(&one.what)));
        }
        let people = self.people.waiting();
        if people > 0 {
            add(
                "people",
                "",
                format!("{people} suggested for the people book"),
            );
        }
        all
    }

    /// Something went out to somebody: what the people book may learn of it.
    /// The user keeps each line or not.
    pub fn sent(&self, item: &Item) {
        let text = |name: &str| item.data[name].as_str().unwrap_or_default();
        if !text("thread").is_empty() {
            let _ = self.apps.follow.forget(text("thread"));
        }
        if item.app != "gmail" {
            return;
        }
        if item.person.is_empty() {
            let name = crate::apps::google::name_in(&item.to);
            return self.people.suggest(&name, text("to"));
        }
        let line = match text("file_name") {
            "" => format!("Last mail: {}", text("subject")),
            file => format!("Usual file: {file}"),
        };
        let _ = self.people.line(&item.person, &line, true);
    }

    /// The words of the morning or the evening.
    pub fn talk(
        &self,
        talk: talk::Talk,
        system: &dyn System,
        now: when::Moment,
        jobs: Option<&crate::job::Jobs>,
    ) -> String {
        let waiting = self.waiting(now, jobs).len();
        let waits = match waiting {
            0 => String::new(),
            1 => " One thing waits for you, see the Planner.".into(),
            n => format!(" {n} things wait for you, see the Planner."),
        };
        match talk {
            talk::Talk::Morning => {
                let plan = self
                    .tasks
                    .plan(now.day, now, &self.others(system, now.day, now));
                format!("Good morning{}. {plan}{waits}", called(system))
            }
            talk::Talk::Evening => {
                let mut said = Vec::new();
                let done: Vec<String> = self
                    .tasks
                    .done_on(now.day)
                    .into_iter()
                    .map(|task| own(&task.what))
                    .collect();
                if !done.is_empty() {
                    said.push(format!("Done today: {}.", done.join("; ")));
                }
                let ran: Vec<String> = self
                    .daily
                    .all()
                    .into_iter()
                    .filter_map(|job| {
                        let last = job.last.filter(|last| last.day == now.day)?;
                        Some(format!("{}: {}", own(&job.what), last.how))
                    })
                    .collect();
                if !ran.is_empty() {
                    said.push(format!("My jobs: {}.", ran.join("; ")));
                }
                if said.is_empty() {
                    said.push("Nothing was ticked off today, and that is fine.".into());
                }
                // Asked for in the middle of the day, it is no evening yet.
                let hello = if now.secs >= 17 * 3600 {
                    format!("Good evening{}. ", called(system))
                } else {
                    String::new()
                };
                format!("{hello}{}{waits}", said.join(" "))
            }
        }
    }

    /// Kept nowhere.
    #[cfg(test)]
    pub fn for_test() -> Arc<Self> {
        let desk = Arc::new(crate::pretend::Pretend::new());
        Arc::new(Self::new(desk.clone(), Arc::new(Timers::new(desk))))
    }
}

/// ", Name", when the user gave one.
fn called(system: &dyn System) -> String {
    manner::name(system).map_or_else(String::new, |name| format!(", {}", own(&name)))
}

/// One thing that waits for the user.
pub struct Waits {
    pub kind: &'static str,
    pub id: String,
    pub what: String,
}

/// One readable file of things. A broken one is kept beside, never written
/// over.
pub(crate) struct Store {
    file: Option<PathBuf>,
}

impl Store {
    pub fn new(system: &dyn System, name: &str) -> Self {
        Self {
            file: system.data_folder().map(|folder| folder.join(name)),
        }
    }

    pub fn read(&self) -> Vec<Value> {
        let Some(file) = &self.file else {
            return Vec::new();
        };
        let Ok(text) = std::fs::read_to_string(file) else {
            return Vec::new();
        };
        match serde_json::from_str(&text) {
            Ok(Value::Array(all)) => all,
            _ => {
                let _ = std::fs::rename(file, file.with_extension("broken.json"));
                Vec::new()
            }
        }
    }

    pub fn write(&self, all: Vec<Value>) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Err("There is no place to keep that on this computer.".into());
        };
        let text = serde_json::to_string_pretty(&Value::Array(all)).unwrap_or_default();
        settings::write_safely(file, &text).map_err(|_| "I could not save that.".to_string())
    }
}

/// A short id nobody has to remember.
pub(crate) fn new_id() -> String {
    let mut bytes = [0_u8; 6];
    let _ = getrandom::fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
