//! The user's own days with Mikuda: their tasks and the jobs that come back.
//! All of it is in readable files in Mikuda's folder on this computer, read
//! and spoken with no brain. See `safety.md` 12l.

pub mod daily;
pub mod tasks;
pub mod when;
pub mod you;

use std::{path::PathBuf, sync::Arc};

use serde_json::Value;

use crate::{instant::timers::Timers, settings, system::System};

/// Everything that belongs to the user's days.
pub struct Life {
    pub tasks: tasks::Tasks,
    pub daily: daily::Daily,
    pub you: you::You,

    pub timers: Arc<Timers>,
}

impl Life {
    pub fn new(system: &dyn System, timers: Arc<Timers>) -> Self {
        Self {
            tasks: tasks::Tasks::new(system),
            daily: daily::Daily::new(system),
            you: you::You::new(system),
            timers,
        }
    }

    /// Turn a daily job on with the AI that is chosen now.
    pub fn agree(&self, system: &dyn System, id: &str, now: when::Moment) -> Result<(), String> {
        let job = self.daily.find(id).ok_or("That job is gone.")?;
        let brain = match &job.place {
            daily::Place::Remind => String::new(),
            daily::Place::Web => crate::brain::Choice::saved(system)
                .ok_or("Choose an AI first.")?
                .written(),
            daily::Place::Folder(_) => crate::job::doer(system)?.written().into(),
        };
        self.daily.change(id, |job| job.brain = brain)?;
        self.daily.turn(id, true, now)
    }

    /// Kept nowhere.
    #[cfg(test)]
    pub fn for_test() -> Arc<Self> {
        let desk = Arc::new(crate::pretend::Pretend::new());
        Arc::new(Self::new(&*desk, Arc::new(Timers::new(desk.clone()))))
    }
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
