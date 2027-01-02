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
    /// Something was only shown, with "Now do it".
    Shown,
    /// What research found, with its sources and "Keep it".
    Card,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub number: u64,
    pub who: Who,
    pub text: String,
    pub took: Option<Duration>,
    /// How much AI it used, in a few words.
    pub used: Option<String>,
    /// The agent that said it, when it was not Mikuda.
    pub by: Option<String>,
    /// Whose chat it is in: `MIKUDA`, `DESIGN`, or "helper:", "branch:" and
    /// "group:" with which one.
    pub chat: String,
    /// The chat it leads to, when clicked.
    pub link: Option<String>,
    /// A file that came or went, and the device at the other end.
    pub file: Option<(String, String)>,
}

/// The chats: Mikuda's own, and that of the Head of Design and its experts.
pub const MIKUDA: &str = "mikuda";
pub const DESIGN: &str = "design";

/// The lines, and the last place the window was asked to open, with its
/// number, so each ask opens it once.
#[derive(Default)]
pub struct Story(
    Mutex<(VecDeque<Line>, u64)>,
    Mutex<(u64, String)>,
    Mutex<Now>,
);

/// Which chat this work's lines go to, and the request it started with.
#[derive(Default)]
struct Now {
    chat: Option<String>,
    asked: Option<String>,
}

impl Story {
    fn lock(&self) -> MutexGuard<'_, (VecDeque<Line>, u64)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn add(&self, who: Who, text: &str, took: Option<Duration>) {
        self.add_by(None, who, text, took, None);
    }

    /// Mikuda's answer to a finished task: how long it took, and how much AI
    /// it used.
    pub fn answered(&self, by: Option<&str>, text: &str, took: Duration, used: String) {
        self.add_by(by, Who::Mikuda, text, Some(took), Some(used));
    }

    /// The same, from the agent with this name.
    fn add_by(
        &self,
        by: Option<&str>,
        who: Who,
        text: &str,
        took: Option<Duration>,
        used: Option<String>,
    ) {
        let chat = {
            let mut now = self.2.lock().unwrap_or_else(|e| e.into_inner());
            if who == Who::You {
                // A new request starts with Mikuda.
                *now = Now {
                    chat: None,
                    asked: Some(text.trim().into()),
                };
            }
            now.chat.clone().unwrap_or_else(|| MIKUDA.into())
        };
        self.put(by, who, text, (took, used), &chat, None);
    }

    /// From now on this work is the Head of Design's: Mikuda's chat says so,
    /// with a link, and the request and the rest go to the design chat.
    pub fn hand_over(&self, expert: &str) {
        let asked = {
            let mut now = self.2.lock().unwrap_or_else(|e| e.into_inner());
            if now.chat.as_deref() == Some(DESIGN) {
                return;
            }
            now.chat = Some(DESIGN.into());
            now.asked.clone()
        };
        let lead = crate::skills::LEAD;
        let gave = format!("Gave this to @{lead}.");
        self.put(None, Who::Note, &gave, (None, None), MIKUDA, Some(DESIGN));
        if let Some(asked) = asked {
            self.put(None, Who::You, &asked, (None, None), DESIGN, None);
        }
        let gave = format!("{lead} gave this to {expert}.");
        self.put(None, Who::Note, &gave, (None, None), DESIGN, None);
    }

    /// From now on the lines go to this chat, or with `None` to Mikuda's.
    pub fn turn(&self, chat: Option<&str>) {
        self.2.lock().unwrap_or_else(|e| e.into_inner()).chat = chat.map(String::from);
    }

    /// One line in this chat, whatever the work is.
    pub fn say_in(&self, chat: &str, by: Option<&str>, who: Who, text: &str) {
        self.put(by, who, text, (None, None), chat, None);
    }

    /// "Gave this to @Nova." in Mikuda's chat, which leads to hers.
    pub fn lead_to(&self, chat: &str, words: &str) {
        self.link_in(MIKUDA, words, chat);
    }

    /// The same in another chat.
    pub fn link_in(&self, chat: &str, words: &str, to: &str) {
        self.put(None, Who::Note, words, (None, None), chat, Some(to));
    }

    /// A note about a file that came or went: the page shows it as a card.
    pub fn file(&self, text: &str, name: &str, other: &str) {
        self.put(None, Who::Note, text, (None, None), MIKUDA, None);
        if let Some(line) = self.lock().0.back_mut().filter(|line| line.text == text) {
            line.file = Some((name.into(), other.into()));
        }
    }

    fn put(
        &self,
        by: Option<&str>,
        who: Who,
        text: &str,
        (took, used): (Option<Duration>, Option<String>),
        chat: &str,
        link: Option<&str>,
    ) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mut story = self.lock();
        // The same note twice in a row says nothing new.
        if story.0.back().is_some_and(|last| {
            last.who == who && last.text == text && last.chat == chat && took.is_none()
        }) {
            return;
        }
        story.1 += 1;
        let number = story.1;
        story.0.push_back(Line {
            number,
            who,
            text: text.to_owned(),
            took,
            used,
            by: by.map(String::from),
            chat: chat.into(),
            link: link.map(String::from),
            file: None,
        });
        if story.0.len() > LINES {
            story.0.pop_front();
        }
    }

    /// Ask the window to open a place: a part of Settings, `picker` or `way`.
    pub fn open(&self, place: &str) {
        let mut asked = self.1.lock().unwrap_or_else(|e| e.into_inner());
        *asked = (asked.0 + 1, place.into());
    }

    /// The last place asked for, and how many were asked.
    pub fn opened(&self) -> (u64, String) {
        self.1.lock().unwrap_or_else(|e| e.into_inner()).clone()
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

    #[test]
    fn handed_over_work_goes_on_in_the_design_chat() {
        let story = Story::default();
        story.add(Who::You, "make one like this", None);
        story.add(Who::Note, "Looking at it", None);
        story.hand_over("Pixie");
        story.hand_over("Pixie");
        story.add_by(Some("Pixie"), Who::Mikuda, "Ready.", None, None);
        story.add(Who::You, "what time is it", None);
        story.add(Who::Mikuda, "10:41.", None);
        let all: Vec<(String, String, Option<String>)> = story
            .since(0)
            .into_iter()
            .map(|line| (line.chat, line.text, line.link))
            .collect();
        let line = |chat: &str, text: &str, link: Option<&str>| {
            (chat.to_string(), text.to_string(), link.map(String::from))
        };
        assert_eq!(
            all,
            [
                line(MIKUDA, "make one like this", None),
                line(MIKUDA, "Looking at it", None),
                line(MIKUDA, "Gave this to @Head of Design.", Some(DESIGN)),
                line(DESIGN, "make one like this", None),
                line(DESIGN, "Head of Design gave this to Pixie.", None),
                line(DESIGN, "Ready.", None),
                line(MIKUDA, "what time is it", None),
                line(MIKUDA, "10:41.", None),
            ]
        );
    }
}
