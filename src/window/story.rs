//! What happened, for the app window: each request, each reply, what Mikuda
//! is doing and how long it took. Only the last lines are kept.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

const LINES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    You,
    Mikuda,
    /// What Mikuda does, a question or a problem.
    Note,
    /// Steps that worked, offered with Keep and No (`safety.md` 12f).
    Keep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub number: u64,
    pub who: Who,
    pub text: String,
    pub took: Option<Duration>,
    /// The agent that said it, when it was not Mikuda.
    pub by: Option<String>,
}

/// The lines, and the last place the window was asked to open, with its
/// number, so each ask opens it once.
#[derive(Default)]
pub struct Story(Mutex<(VecDeque<Line>, u64)>, Mutex<(u64, &'static str)>);

impl Story {
    fn lock(&self) -> MutexGuard<'_, (VecDeque<Line>, u64)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn add(&self, who: Who, text: &str, took: Option<Duration>) {
        self.add_by(None, who, text, took);
    }

    /// The same, from the agent with this name.
    pub fn add_by(&self, by: Option<&str>, who: Who, text: &str, took: Option<Duration>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mut story = self.lock();
        // The same note twice in a row says nothing new.
        if story
            .0
            .back()
            .is_some_and(|last| last.who == who && last.text == text && took.is_none())
        {
            return;
        }
        story.1 += 1;
        let number = story.1;
        story.0.push_back(Line {
            number,
            who,
            text: text.to_owned(),
            took,
            by: by.map(String::from),
        });
        if story.0.len() > LINES {
            story.0.pop_front();
        }
    }

    /// Ask the window to open a place: a part of Settings, `picker` or `way`.
    pub fn open(&self, place: &'static str) {
        let mut asked = self.1.lock().unwrap_or_else(|e| e.into_inner());
        *asked = (asked.0 + 1, place);
    }

    /// The last place asked for, and how many were asked.
    pub fn opened(&self) -> (u64, &'static str) {
        *self.1.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The lines after this number.
    pub fn since(&self, number: u64) -> Vec<Line> {
        self.lock()
            .0
            .iter()
            .filter(|line| line.number > number)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_lines_are_kept() {
        let story = Story::default();
        for n in 0..250 {
            story.add(Who::You, &format!("request {n}"), None);
        }
        story.add(Who::Note, "  ", None);
        let all = story.since(0);
        assert_eq!(all.len(), LINES);
        assert_eq!(all[0].text, "request 50");
        assert_eq!(story.since(249).len(), 1);
        story.add(Who::Note, "same", None);
        story.add(Who::Note, "same", None);
        assert_eq!(story.since(250).len(), 1);
    }
}
