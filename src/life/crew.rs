//! Who works now, for the bar at the right edge of the screen: each helper at
//! work, its last step, and a way to stop only that one.

use std::sync::{Arc, Mutex, MutexGuard};

type Stop = Arc<dyn Fn() + Send + Sync>;

struct One {
    number: u64,
    id: String,
    name: String,
    step: String,
    stop: Stop,
}

/// A helper at work, as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub number: u64,
    pub id: String,
    pub name: String,
    pub step: String,
}

#[derive(Default)]
pub struct Crew(Mutex<(u64, Vec<One>)>);

/// One is at work for as long as this is kept.
pub struct Works<'a> {
    crew: &'a Crew,
    number: u64,
}

impl Drop for Works<'_> {
    fn drop(&mut self) {
        self.crew.lock().1.retain(|one| one.number != self.number);
    }
}

impl Works<'_> {
    pub fn number(&self) -> u64 {
        self.number
    }
}

impl Crew {
    fn lock(&self) -> MutexGuard<'_, (u64, Vec<One>)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `stop` ends the work of this one, and may be called from any thread.
    pub fn begins(
        &self,
        id: &str,
        name: &str,
        stop: impl Fn() + Send + Sync + 'static,
    ) -> Works<'_> {
        let mut all = self.lock();
        all.0 += 1;
        let number = all.0;
        all.1.push(One {
            number,
            id: id.into(),
            name: name.into(),
            step: String::new(),
            stop: Arc::new(stop),
        });
        Works { crew: self, number }
    }

    pub fn step(&self, number: u64, words: &str) {
        if let Some(one) = self.lock().1.iter_mut().find(|one| one.number == number) {
            one.step = words.trim().chars().take(120).collect();
        }
    }

    pub fn all(&self) -> Vec<Shown> {
        let all = self.lock();
        let show = |one: &One| Shown {
            number: one.number,
            id: one.id.clone(),
            name: one.name.clone(),
            step: one.step.clone(),
        };
        all.1.iter().map(show).collect()
    }

    /// Stop this one. The others go on.
    pub fn stop(&self, number: u64) -> bool {
        // Called without the lock: it may wait for something.
        let stop = {
            let all = self.lock();
            let one = all.1.iter().find(|one| one.number == number);
            one.map(|one| one.stop.clone())
        };
        stop.inspect(|stop| stop()).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn each_is_there_while_it_works_and_is_stopped_alone() {
        let crew = Crew::default();
        let stopped = Arc::new(AtomicU32::new(0));
        let add = |by: u32| {
            let stopped = stopped.clone();
            move || {
                stopped.fetch_add(by, Ordering::Relaxed);
            }
        };
        let nova = crew.begins("1", "Nova", add(1));
        let rex = crew.begins("2", "Rex", add(10));
        crew.step(rex.number(), " Reading shop.example.com ");
        let all = crew.all();
        assert_eq!(all[1].step, "Reading shop.example.com");
        assert!(crew.stop(all[1].number));
        assert_eq!(stopped.load(Ordering::Relaxed), 10);
        drop(rex);
        assert!(!crew.stop(all[1].number), "it ended already");
        assert_eq!(crew.all().len(), 1);
        drop(nova);
        assert!(crew.all().is_empty());
    }
}
