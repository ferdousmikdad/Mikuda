//! The private line to Mikuda's Chrome add-on, for Background. See
//! `docs/describe/background.md` and `docs/describe/safety.md`, 12e.
//!
//! Chrome starts this program as the add-on's helper, and lets only our
//! add-on do so. The helper finds the open Mikuda through the door, with a
//! secret of its own. What goes over the line is a short list of actions:
//! never scripts, never commands for Chrome.

pub mod line;
pub mod setup;

#[cfg(test)]
pub mod pretend;
#[cfg(test)]
mod tests;

use std::{
    sync::{Arc, Mutex, MutexGuard, Weak},
    time::Duration,
};

use serde_json::{Value, json};

use crate::guard::{Browser, Guard, Ticket, Trouble};

/// The longest one action may take, loading a page included.
const ACTION: Duration = Duration::from_secs(30);
/// The longest wait for the add-on to come in. It looks for Mikuda twice a
/// minute.
const REACH: Duration = Duration::from_secs(40);
const NOT_REACHED: &str = "My Chrome add-on does not answer. Open Chrome, and check in Settings, \
                           Background, that the add-on is there.";
const YOURS: &str = "My Chrome window is in front, so it is yours now. Click another window, then \
                     ask again.";

/// Said when nothing is open in the window yet.
pub const NO_PAGE: &str =
    "No page is open in Mikuda's own Chrome window yet. Open one with website.";

type Put = Arc<dyn Fn(Value) + Send + Sync>;

/// The one line to the add-on, for all that work through it.
#[derive(Default)]
struct Line {
    /// The add-on's line and its number.
    now: Option<(u64, Put)>,
    lines: u64,
    number: u64,
    /// It was told once that its files are newer now.
    renewed: bool,
    /// Helpers that work side by side, each in a window of its own.
    parts: Vec<Weak<Web>>,
}

#[derive(Default)]
struct Inner {
    /// The answer that is waited for, and the answer once it came.
    waiting: Option<u64>,
    answer: Option<Value>,
    /// The work the add-on does something for now.
    work: Option<Ticket>,
}

/// What an action came to, when the work goes on.
pub enum Reply {
    Ok(Value),
    /// Not done, and surely so.
    No(String),
    /// It may have been done. It must never be done again.
    Unknown,
}

pub struct Web {
    guard: Arc<Guard>,
    line: Arc<Mutex<Line>>,
    /// Which of Mikuda's Chrome windows: 0 is its usual one.
    lane: u8,
    inner: Mutex<Inner>,
}

impl Web {
    pub fn new(guard: Arc<Guard>) -> Arc<Self> {
        Arc::new(Self {
            guard,
            line: Arc::default(),
            lane: 0,
            inner: Mutex::default(),
        })
    }

    /// The same line for one of several helpers, with a window of its own.
    pub fn beside(&self, guard: Arc<Guard>, lane: u8) -> Arc<Self> {
        let part = Arc::new(Self {
            guard,
            line: self.line.clone(),
            lane,
            inner: Mutex::default(),
        });
        let mut line = self.line();
        line.parts.retain(|part| part.strong_count() > 0);
        line.parts.push(Arc::downgrade(&part));
        part
    }

    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn parts(&self) -> Vec<Arc<Self>> {
        self.line().parts.iter().filter_map(Weak::upgrade).collect()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The add-on came in. `send` must not wait. None when one is in
    /// already, such as from another Chrome profile.
    pub fn join(&self, send: impl Fn(Value) + Send + Sync + 'static) -> Option<u64> {
        let mut line = self.line();
        if line.now.is_some() {
            return None;
        }
        line.lines += 1;
        let number = line.lines;
        line.now = Some((number, Arc::new(send)));
        Some(number)
    }

    /// The add-on is gone.
    pub fn leave(&self, line: u64) {
        {
            let mut now = self.line();
            if now.now.as_ref().is_none_or(|(number, _)| *number != line) {
                return;
            }
            now.now = None;
        }
        self.lost();
        for part in self.parts() {
            part.lost();
        }
    }

    fn lost(&self) {
        let work = self.lock().work.take();
        if let Some(work) = work {
            self.guard.browser(work, Browser::Lost);
        }
    }

    /// The add-on said something. Never waits.
    pub fn heard(&self, said: Value) {
        if let Some(version) = said["hello"].as_str() {
            // Its files were renewed at the start: let Chrome read them again.
            if version != setup::version() && !std::mem::replace(&mut self.line().renewed, true) {
                self.put(json!({"do": "renew"}));
            }
            return;
        }
        if let Some(news) = said["news"].as_str() {
            let what = match news {
                "front" => Browser::Front,
                "closed" => Browser::Closed,
                "cancelled" => Browser::Cancelled,
                _ => return,
            };
            self.news(&said, what);
            for part in self.parts() {
                part.news(&said, what);
            }
            return;
        }
        for part in self.parts() {
            if part.answered(&said) {
                return;
            }
        }
        self.answered(&said);
    }

    /// Only for the work it was said about.
    fn news(&self, said: &Value, what: Browser) {
        let work = self.lock().work;
        if let Some(work) = work.filter(|work| said["work"].as_u64() == Some(*work)) {
            self.guard.browser(work, what);
        }
    }

    /// Whether this was the answer that is waited for here.
    fn answered(&self, said: &Value) -> bool {
        let mut inner = self.lock();
        let ours = inner.waiting.is_some() && said["number"].as_u64() == inner.waiting;
        if ours {
            inner.waiting = None;
            inner.answer = Some(said.clone());
        }
        ours
    }

    pub fn ready(&self) -> bool {
        self.line().now.is_some()
    }

    fn put(&self, message: Value) {
        let line = self.line().now.clone();
        if let Some((_, send)) = line {
            send(message);
        }
    }

    /// Wait for the add-on, starting Chrome if it does not run.
    pub fn reach(&self, ticket: Ticket) -> Result<(), Trouble> {
        let system = self.guard.system();
        if !self.ready() {
            let _ = system.start_browser();
            let until = system.now() + REACH;
            while !self.ready() {
                if system.now() >= until {
                    self.guard.give_up(ticket, NOT_REACHED);
                    return Err(Trouble::Ended);
                }
                self.guard.wait(ticket, Duration::from_millis(100))?;
            }
        }
        Ok(())
    }

    /// Wait for the add-on, starting Chrome if it does not run, and begin
    /// this work in its window. True if a page is open there already.
    pub fn begin(&self, ticket: Ticket) -> Result<bool, Trouble> {
        self.reach(ticket)?;
        self.lock().work = Some(ticket);
        let why = match self.ask(ticket, "begin", json!({"lane": self.lane}))? {
            Reply::Ok(now) if now["front"] != true => return Ok(now["open"] == true),
            Reply::Ok(_) => YOURS,
            _ => NOT_REACHED,
        };
        self.end();
        self.guard.give_up(ticket, why);
        Err(Trouble::Ended)
    }

    /// The work is over: the add-on lets go of the page. The window stays.
    pub fn end(&self) {
        let work = self.lock().work.take();
        if let Some(work) = work {
            self.put(json!({"do": "end", "work": work}));
        }
    }

    /// Ask for one action and wait for its answer. Nothing is sent once the
    /// work is over, and the waiting ends with the work.
    pub fn ask(&self, ticket: Ticket, what: &str, mut parts: Value) -> Result<Reply, Trouble> {
        let number = {
            let number = {
                let mut line = self.line();
                line.number += 1;
                line.number
            };
            let mut inner = self.lock();
            inner.waiting = Some(number);
            inner.answer = None;
            number
        };
        parts["do"] = what.into();
        parts["number"] = number.into();
        parts["work"] = ticket.into();
        let done = self.ask_now(ticket, parts);
        self.lock().waiting = None;
        if matches!(done, Err(Trouble::Ended)) {
            self.end();
        }
        done
    }

    fn ask_now(&self, ticket: Ticket, message: Value) -> Result<Reply, Trouble> {
        let system = self.guard.system();
        self.guard.send_behind(ticket, || self.put(message))?;
        let until = system.now() + ACTION;
        loop {
            self.guard.check(ticket)?;
            let answer = self.lock().answer.take();
            if let Some(mut answer) = answer {
                return Ok(match answer["no"].as_str() {
                    None => Reply::Ok(answer["ok"].take()),
                    Some(why) => refusal(why).map_or(Reply::Unknown, Reply::No),
                });
            }
            if system.now() >= until {
                return Ok(Reply::Unknown);
            }
            system.sleep(Duration::from_millis(5));
        }
    }
}

/// Why the add-on did not do something, in words for a brain. None when it
/// cannot tell whether it was done.
fn refusal(why: &str) -> Option<String> {
    let words = match why {
        "none" => NO_PAGE,
        "other tab" => "The person opened another tab in Mikuda's window, so it is theirs now.",
        "not web" => "Only http and https pages can be used.",
        "changed" => "The page changed just before, so it was not done. Look again.",
        "unknown" => "The add-on does not know that action.",
        "no page" => "There is no page to go to in that direction.",
        "unreadable" => "The page could not be read. Look again.",
        other => {
            let why: String = other
                .strip_prefix("not opened: ")?
                .chars()
                .filter(|c| c.is_ascii_graphic())
                .take(60)
                .collect();
            return Some(format!("The page did not open: {why}."));
        }
    };
    Some(words.into())
}
