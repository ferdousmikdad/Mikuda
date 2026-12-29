//! Timers and reminders. They are saved, so closing Mikuda does not lose them:
//! one that came due while it was closed is told at the next start.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use crate::{life::when, system::System};

/// A time on the clock, as said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    hour: u32,
    minute: u32,
    /// `Some(true)` after noon. Not said, it is whichever comes first.
    pm: Option<bool>,
    tomorrow: bool,
}

#[derive(Debug, PartialEq)]
pub enum Ask {
    Set {
        after: Duration,
        about: String,
    },
    At {
        clock: Clock,
        about: String,
    },
    Cancel,
    Left,
    /// Which reminders wait.
    List,
}

pub fn number(word: &str) -> Option<u64> {
    const WORDS: [&str; 20] = [
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    const TENS: [(&str, u64); 5] = [
        ("twenty", 20),
        ("thirty", 30),
        ("forty", 40),
        ("fifty", 50),
        ("sixty", 60),
    ];
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    if word == "a" || word == "an" {
        return Some(1);
    }
    let small = |w: &str| WORDS.iter().position(|x| *x == w).map(|i| i as u64 + 1);
    let (first, then) = word.split_once(['-', ' ']).unwrap_or((word, ""));
    if let Some((_, tens)) = TENS.iter().find(|(name, _)| *name == first) {
        return if then.is_empty() {
            Some(*tens)
        } else {
            small(then).filter(|n| *n < 10).map(|n| tens + n)
        };
    }
    small(word)
}

pub fn unit(word: &str) -> Option<u64> {
    match word.trim_end_matches('s') {
        "second" | "sec" => Some(1),
        "minute" | "min" => Some(60),
        "hour" => Some(3600),
        _ => None,
    }
}

/// "ten minutes", "half an hour", "1 hour and 30 minutes", "5 minute".
pub fn length(text: &str) -> Option<Duration> {
    let text = text.replace("half an hour", "30 minutes").replace('-', " ");
    let words: Vec<&str> = text.split(' ').filter(|w| *w != "and").collect();
    let mut total = 0_u64;
    let mut at = 0;
    while at < words.len() {
        // "twenty five minutes" is one number.
        let (count, used) = match words.get(at + 1) {
            Some(next) if unit(next).is_none() => (number(&format!("{} {next}", words[at]))?, 2),
            _ => (number(words[at])?, 1),
        };
        let size = unit(words.get(at + used)?)?;
        total = total.checked_add(count.checked_mul(size)?)?;
        at += used + 1;
    }
    (1..=86_400)
        .contains(&total)
        .then(|| Duration::from_secs(total))
}

/// "5 pm", "17:30", "five thirty p.m.", "noon", "9 tomorrow".
fn clock(text: &str) -> Option<Clock> {
    let text = text
        .replace("a.m", "am")
        .replace("p.m", "pm")
        .replace("o'clock", "")
        .replace('.', ":")
        .replace('-', " ");
    let mut words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let mut tomorrow = false;
    if words.first() == Some(&"tomorrow") {
        words.remove(0);
        tomorrow = true;
    } else if words.last() == Some(&"tomorrow") {
        words.pop();
        tomorrow = true;
    }
    if words.first() == Some(&"at") {
        words.remove(0);
    }
    let mut pm = None;
    if let Some(last) = words.last_mut() {
        for (ending, after_noon) in [("am", false), ("pm", true)] {
            if let Some(rest) = last.strip_suffix(ending)
                && (rest.is_empty() || rest.ends_with(|c: char| c.is_ascii_digit()))
            {
                pm = Some(after_noon);
                *last = rest;
                break;
            }
        }
    }
    words.retain(|w| !w.is_empty());
    let (hour, minute) = match words.as_slice() {
        ["noon"] if pm.is_none() => (12, 0),
        ["midnight"] if pm.is_none() => (0, 0),
        [one] => match one.split_once(':') {
            Some((hour, minute)) if minute.len() == 2 => (hour.parse().ok()?, minute.parse().ok()?),
            Some(_) => return None,
            None => (u32::try_from(number(one)?).ok()?, 0),
        },
        [hour, minutes @ ..] if minutes.len() <= 2 => (
            u32::try_from(number(hour)?).ok()?,
            u32::try_from(number(&minutes.join(" "))?).ok()?,
        ),
        _ => return None,
    };
    let named = matches!(words.as_slice(), ["noon" | "midnight"]);
    if named {
        pm = Some(hour == 12);
    }
    let fits = match pm {
        Some(_) if !named => (1..=12).contains(&hour),
        _ => hour < 24,
    };
    (fits && minute < 60).then_some(Clock {
        hour,
        minute,
        pm,
        tomorrow,
    })
}

/// Hour, minute, and whether it is after noon if that was said.
pub fn clock_parts(text: &str) -> Option<(u32, u32, Option<bool>)> {
    let clock = clock(text).filter(|clock| !clock.tomorrow)?;
    Some((clock.hour, clock.minute, clock.pm))
}

/// How long from `now`, in seconds since midnight, and the time it will be.
fn until(clock: Clock, now: u32) -> (Duration, String) {
    const DAY: u32 = 86_400;
    let at = |hour: u32| hour * 3600 + clock.minute * 60;
    let hours = match clock.pm {
        Some(pm) => vec![clock.hour % 12 + if pm { 12 } else { 0 }],
        // Tomorrow at 9 is in the morning.
        None if clock.tomorrow || clock.hour == 0 || clock.hour > 12 => vec![clock.hour],
        None => vec![clock.hour % 12, clock.hour % 12 + 12],
    };
    let (wait, second) = hours
        .into_iter()
        .map(|hour| {
            let wait = if clock.tomorrow {
                DAY + at(hour) - now
            } else {
                (at(hour) + DAY - now - 1) % DAY + 1
            };
            (wait, at(hour))
        })
        .min()
        .unwrap_or((DAY, now));
    let hour = second / 3600;
    let said = format!(
        "{}:{:02} {}{}",
        (hour + 11) % 12 + 1,
        clock.minute,
        if hour < 12 { "AM" } else { "PM" },
        if now + wait >= DAY { " tomorrow" } else { "" }
    );
    (Duration::from_secs(wait.into()), said)
}

/// "at 5 pm", "tomorrow at 9", "tonight at 8", "in ten minutes".
fn reminder(time: &str, about: &str) -> Option<Ask> {
    let mut about = about.trim();
    for start in [
        "i need to ",
        "i have to ",
        "i must ",
        "i should ",
        "i want to ",
    ] {
        about = about.strip_prefix(start).unwrap_or(about);
    }
    if about.is_empty() {
        return None;
    }
    let about = about.to_owned();
    if let Some(after) = time.strip_prefix("in ").and_then(length) {
        return Some(Ask::Set { after, about });
    }
    let part = |day: &str| {
        time.strip_prefix(&format!("{day} "))
            .or_else(|| time.strip_suffix(&format!(" {day}")))
    };
    let clock = if let Some(time) = part("tonight") {
        let mut clock = clock(time)?;
        clock.pm = clock.pm.or((1..12).contains(&clock.hour).then_some(true));
        clock
    } else {
        // A reminder is for the next such time, so "today" says nothing more.
        clock(part("today").unwrap_or(time))?
    };
    Some(Ask::At { clock, about })
}

/// What comes after "remind me": the time first or the thing first.
fn remind(rest: &str) -> Option<Ask> {
    const JOINTS: [&str; 4] = ["to ", "that ", "about ", "for "];
    let time_first = ["in ", "at ", "for ", "tomorrow ", "tonight ", "today "]
        .iter()
        .any(|start| rest.starts_with(start));
    if time_first {
        let time = rest.strip_prefix("for ").unwrap_or(rest);
        let found = time.match_indices(' ').find_map(|(at, _)| {
            let after = &time[at + 1..];
            let about = JOINTS.iter().find_map(|joint| after.strip_prefix(joint))?;
            reminder(&time[..at], about)
        });
        if found.is_some() {
            return found;
        }
    }
    let rest = JOINTS.iter().find_map(|joint| rest.strip_prefix(joint))?;
    if let Some((about, time)) = rest.rsplit_once(" in ")
        && let Some(ask) = reminder(&format!("in {time}"), about)
    {
        return Some(ask);
    }
    let (about, time) = rest.rsplit_once(" at ")?;
    for day in ["tomorrow", "tonight", "today"] {
        if let Some(about) = about.strip_suffix(day).and_then(|a| a.strip_suffix(' ')) {
            return reminder(&format!("{day} {time}"), about);
        }
    }
    reminder(time, about)
}

/// `words` are lowercase with no polite parts.
pub fn parse(words: &str) -> Option<Ask> {
    let set = |after, about: &str| {
        Some(Ask::Set {
            after,
            about: about.to_owned(),
        })
    };
    let at = |time: &str, about: &str| {
        Some(Ask::At {
            clock: clock(time)?,
            about: about.to_owned(),
        })
    };
    if let Some(rest) = words
        .strip_prefix("set a timer for ")
        .or_else(|| words.strip_prefix("set timer for "))
        .or_else(|| words.strip_prefix("set timer "))
        .or_else(|| words.strip_prefix("set a timer of "))
        .or_else(|| words.strip_prefix("timer for "))
        .or_else(|| words.strip_prefix("start a timer for "))
    {
        return set(length(rest)?, "");
    }
    if let Some(rest) = words
        .strip_prefix("set a ")
        .or_else(|| words.strip_prefix("start a "))
        .and_then(|w| w.strip_suffix(" timer"))
    {
        return set(length(rest)?, "");
    }
    // "timer 10 minutes", "10 minute timer".
    if let Some(after) = words
        .strip_prefix("timer ")
        .or_else(|| words.strip_suffix(" timer"))
        .and_then(length)
    {
        return set(after, "");
    }
    if let Some(time) = [
        "set an alarm for ",
        "set the alarm for ",
        "set alarm for ",
        "set an alarm at ",
        "alarm for ",
        "alarm at ",
        "wake me up at ",
        "wake me at ",
    ]
    .iter()
    .find_map(|start| words.strip_prefix(start))
    {
        let about = if words.starts_with("wake") {
            "wake up"
        } else {
            "your alarm"
        };
        // "Wake me up at 7" is the morning, also when asked after 7 AM.
        let morning = |ask| match ask {
            Ask::At { mut clock, about } if about == "wake up" => {
                clock.pm = clock.pm.or((1..12).contains(&clock.hour).then_some(false));
                Ask::At { clock, about }
            }
            ask => ask,
        };
        // "for 10 minutes" is a length, "for 7 am" a time.
        return at(time, about)
            .map(morning)
            .or_else(|| set(length(time)?, about));
    }
    if let Some(rest) = [
        "remind me ",
        "set a reminder ",
        "set reminder ",
        "add a reminder ",
        "create a reminder ",
        "make a reminder ",
    ]
    .iter()
    .find_map(|start| words.strip_prefix(start))
    {
        return remind(rest);
    }
    match words {
        "cancel the timer"
        | "cancel timer"
        | "stop the timer"
        | "cancel all timers"
        | "cancel the reminder"
        | "cancel my reminder"
        | "cancel my reminders"
        | "cancel all reminders"
        | "cancel all my reminders" => Some(Ask::Cancel),
        "show my reminders"
        | "show me my reminders"
        | "list my reminders"
        | "read my reminders"
        | "my reminders"
        | "what are my reminders"
        | "what reminders do i have"
        | "do i have any reminders"
        | "do i have reminders" => Some(Ask::List),
        "how much time is left" | "how long is left" | "how much time left" => Some(Ask::Left),
        _ => None,
    }
}

/// What a reminder's message starts with, as it is saved.
const REMINDER: &str = "Reminder: ";

/// How a reminder is said when its time has come: like a person who was asked.
/// Every other message stays as it is.
pub fn as_call(message: &str, in_bangla: bool) -> String {
    let Some((late, about)) = message.split_once(REMINDER) else {
        return message.to_owned();
    };
    // "Reminder: " inside other words is not ours.
    if !late.is_empty() && !late.starts_with("This is late") {
        return message.to_owned();
    }
    let about = about.trim_end_matches('.');
    match (in_bangla, late.is_empty()) {
        (false, true) => format!("Hey, you told me to remind you: {about}."),
        (false, false) => format!("Hey, sorry I am late. You told me to remind you: {about}."),
        (true, true) => format!("এই যে, তুমি মনে করিয়ে দিতে বলেছিলে: {about}।"),
        (true, false) => {
            format!("এই যে, দেরি হয়ে গেল। তুমি মনে করিয়ে দিতে বলেছিলে: {about}।")
        }
    }
}

pub fn spoken(time: Duration) -> String {
    let seconds = time.as_secs();
    let part = |n: u64, name: &str| {
        (n > 0).then(|| format!("{n} {name}{}", if n == 1 { "" } else { "s" }))
    };
    [
        part(seconds / 3600, "hour"),
        part(seconds / 60 % 60, "minute"),
        part(seconds % 60, "second"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

/// A ring this much late was missed: the computer slept or Mikuda was closed.
const LATE: u64 = 60;
const FILE: &str = "timers.txt";

struct Timer {
    /// Seconds since 1970, from the calendar, so sleep does not stop it.
    due: u64,
    message: String,
}

#[derive(Default)]
struct List {
    timers: Vec<Timer>,
    file: Option<PathBuf>,
}

impl List {
    /// One `seconds since 1970, tab, message` to a line.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let lines: String = self
            .timers
            .iter()
            .map(|t| {
                format!(
                    "{}\t{}\n",
                    t.due,
                    t.message.replace(['\t', '\n', '\r'], " ")
                )
            })
            .collect();
        // Not saved only means it is lost if Mikuda closes.
        let _ = crate::settings::write_safely(file, &lines);
    }
}

fn saved(file: &Path) -> Vec<(u64, String)> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (due, message) = line.split_once('\t')?;
            Some((due.parse().ok()?, message.to_owned()))
        })
        .collect()
}

/// Timers ring only while Mikuda runs. Ask [`Timers::due`] often.
pub struct Timers {
    system: Arc<dyn System>,
    list: Mutex<List>,
}

impl Timers {
    /// With the saved ones, if the system has a place for them.
    pub fn new(system: Arc<dyn System>) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let timers = file
            .as_deref()
            .map(saved)
            .unwrap_or_default()
            .into_iter()
            .map(|(due, message)| Timer { due, message })
            .collect();
        Self {
            system,
            list: Mutex::new(List { timers, file }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The messages of the timers that ended, once each.
    pub fn due(&self) -> Vec<String> {
        let now = self.system.calendar();
        let mut list = self.lock();
        let (rung, kept): (Vec<Timer>, Vec<Timer>) =
            list.timers.drain(..).partition(|t| t.due <= now);
        list.timers = kept;
        if !rung.is_empty() {
            list.save();
        }
        rung.into_iter()
            .map(|t| {
                if now - t.due > LATE {
                    format!("This is late, I was closed or the PC slept. {}", t.message)
                } else {
                    t.message
                }
            })
            .collect()
    }

    fn start(&self, after: Duration, message: String) {
        let due = self.system.calendar() + after.as_secs();
        let mut list = self.lock();
        list.timers.push(Timer { due, message });
        list.save();
    }

    /// Remind the user of `about` after this long, also days from now.
    pub fn remind(&self, after: Duration, about: &str) {
        self.start(after, format!("{REMINDER}{about}."));
    }

    /// The reminders that wait, in one sentence.
    fn told(&self) -> String {
        let Some(now) = when::Moment::now(&*self.system) else {
            return "Clock times are not built on this system yet.".into();
        };
        let start = self.system.calendar().saturating_sub(now.secs.into());
        let all: Vec<String> = self
            .waiting()
            .iter()
            .filter_map(|(due, message)| {
                let about = message.strip_prefix(REMINDER)?.trim_end_matches('.');
                let from = due.saturating_sub(start);
                let day = now.day + i64::try_from(from / 86_400).ok()?;
                let minute = u32::try_from(from % 86_400 / 60).ok()?;
                Some(format!(
                    "{about}, {} at {}",
                    when::say_day(day, now.day),
                    when::say_time(minute)
                ))
            })
            .collect();
        if all.is_empty() {
            "You have no reminders.".into()
        } else {
            format!("{}.", all.join("; "))
        }
    }

    /// The timers still to ring, the soonest first: when, and their message.
    pub fn waiting(&self) -> Vec<(u64, String)> {
        let mut waiting: Vec<(u64, String)> = self
            .lock()
            .timers
            .iter()
            .map(|t| (t.due, t.message.clone()))
            .collect();
        waiting.sort();
        waiting
    }

    /// Cancel one timer. False if it is not there any more.
    pub fn cancel(&self, due: u64, message: &str) -> bool {
        let mut list = self.lock();
        let before = list.timers.len();
        list.timers
            .retain(|t| !(t.due == due && t.message == message));
        let gone = list.timers.len() < before;
        if gone {
            list.save();
        }
        gone
    }

    /// Do what was asked and say what happened.
    pub fn handle(&self, ask: Ask) -> String {
        match ask {
            Ask::Set { after, about } => {
                let (message, reply) = if about.is_empty() {
                    (
                        format!("Your {} timer is done.", spoken(after)),
                        format!("Timer set for {}.", spoken(after)),
                    )
                } else {
                    (
                        format!("{REMINDER}{about}."),
                        format!("I will remind you in {}.", spoken(after)),
                    )
                };
                self.start(after, message);
                reply
            }
            Ask::At { clock, about } => {
                let Some(time) = self.system.local_time() else {
                    return "Clock times are not built on this system yet.".into();
                };
                let (after, said) = until(clock, time);
                self.remind(after, &about);
                format!("I will remind you at {said}.")
            }
            Ask::Cancel => {
                let mut list = self.lock();
                let count = list.timers.len();
                list.timers.clear();
                list.save();
                match count {
                    0 => "There is no timer.".into(),
                    1 => "Cancelled the timer.".into(),
                    n => format!("Cancelled {n} timers."),
                }
            }
            Ask::List => self.told(),
            Ask::Left => {
                let now = self.system.calendar();
                match self.lock().timers.iter().map(|t| t.due).min() {
                    Some(due) => format!(
                        "{} left.",
                        spoken(Duration::from_secs(due.saturating_sub(now).max(1)))
                    ),
                    None => "There is no timer.".into(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn a_reminder_is_understood_in_other_words_too() {
        let about = |words: &str| match parse(words) {
            Some(Ask::At { clock, about }) => (until(clock, 10 * 3600).1, about),
            Some(Ask::Set { after, about }) => (spoken(after), about),
            other => panic!("{words}: {other:?}"),
        };
        for (words, time, what) in [
            (
                "remind me at 8 pm that i need to do arabic calligraphy",
                "8:00 PM",
                "do arabic calligraphy",
            ),
            (
                "remind me at 8 about the web page",
                "8:00 PM",
                "the web page",
            ),
            (
                "remind me about the web page at 8 pm",
                "8:00 PM",
                "the web page",
            ),
            ("remind me tonight at 8 to call mom", "8:00 PM", "call mom"),
            (
                "remind me to call mom tonight at 11",
                "11:00 PM",
                "call mom",
            ),
            ("remind me at 8 tonight to call mom", "8:00 PM", "call mom"),
            ("remind me today at 5 pm to call mom", "5:00 PM", "call mom"),
            ("set a reminder for 5 pm to call mom", "5:00 PM", "call mom"),
            ("set a reminder to call mom at 5 pm", "5:00 PM", "call mom"),
            (
                "add a reminder for the meeting at 5 pm",
                "5:00 PM",
                "the meeting",
            ),
            (
                "create a reminder for tomorrow at 9 to pay rent",
                "9:00 AM tomorrow",
                "pay rent",
            ),
            (
                "remind me in ten minutes that i have to go",
                "10 minutes",
                "go",
            ),
        ] {
            assert_eq!(about(words), (time.into(), what.into()), "{words}");
        }
        for no in [
            "remind me at 7 or 8 pm that i need to go",
            "remind me that rahim is at home",
            "set a reminder",
            "remind me at 8",
        ] {
            assert_eq!(parse(no), None, "{no}");
        }
    }

    #[test]
    fn a_reminder_calls_like_a_person_and_a_timer_does_not() {
        assert_eq!(
            as_call("Reminder: call mom.", false),
            "Hey, you told me to remind you: call mom."
        );
        let late = "This is late, I was closed or the PC slept. Reminder: call mom.";
        assert_eq!(
            as_call(late, false),
            "Hey, sorry I am late. You told me to remind you: call mom."
        );
        assert!(as_call("Reminder: call mom.", true).contains("বলেছিলে: call mom"));
        for same in ["Your 5 minutes timer is done.", "Mail. Reminder: pay."] {
            assert_eq!(as_call(same, false), same);
        }
    }

    #[test]
    fn times_are_understood_however_they_are_said() {
        let after = |words: &str| match parse(words) {
            Some(Ask::Set { after, .. }) => after.as_secs(),
            _ => 0,
        };
        for (words, seconds) in [
            ("set a timer for 10 minutes", 600),
            ("set a timer for ten minutes", 600),
            ("set a 5 minute timer", 300),
            ("set a timer for twenty five seconds", 25),
            ("set a timer for an hour and 30 minutes", 5400),
            ("set a timer for half an hour", 1800),
            ("remind me in two minutes to call mom", 120),
            ("remind me to drink water in 1 hour", 3600),
        ] {
            assert_eq!(after(words), seconds, "{words}");
        }
        for unclear in [
            "set a timer for later",
            "remind me to call mom",
            "set a timer for 0 minutes",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
        assert_eq!(
            spoken(Duration::from_secs(3661)),
            "1 hour 1 minute 1 second"
        );
    }

    fn timers() -> (Arc<Pretend>, Timers, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(dir.path().to_owned());
        let timers = Timers::new(desk.clone());
        (desk, timers, dir)
    }

    #[test]
    fn a_timer_rings_once_and_can_be_cancelled() {
        let (desk, timers, _dir) = timers();
        let set = |about: &str| Ask::Set {
            after: Duration::from_secs(60),
            about: about.into(),
        };
        assert_eq!(timers.handle(set("tea")), "I will remind you in 1 minute.");
        assert_eq!(timers.handle(Ask::Left), "1 minute left.");
        desk.world().calendar += 59;
        assert!(timers.due().is_empty());
        desk.world().calendar += 1;
        assert_eq!(timers.due(), ["Reminder: tea."]);
        assert!(timers.due().is_empty());
        timers.handle(set(""));
        assert_eq!(timers.handle(Ask::Cancel), "Cancelled the timer.");
        desk.world().calendar += 600;
        assert!(timers.due().is_empty());
    }

    #[test]
    fn sleep_does_not_stop_a_timer_and_late_ones_say_so() {
        let (desk, timers, _dir) = timers();
        timers.handle(Ask::Set {
            after: Duration::from_secs(600),
            about: "stretch".into(),
        });
        // The PC sleeps for an hour: the calendar goes on.
        desk.world().calendar += 3600;
        let rung = timers.due();
        assert!(rung[0].starts_with("This is late"), "{rung:?}");
        assert!(rung[0].ends_with("Reminder: stretch."));
    }

    #[test]
    fn clock_times_are_understood() {
        let at = |words: &str, now: u32| match parse(words) {
            Some(Ask::At { clock, about }) => Some((until(clock, now * 3600).1, about)),
            _ => None,
        };
        for (words, hour, wanted) in [
            ("remind me at 5 pm to call mom", 10, "5:00 PM"),
            ("remind me to call mom at 5 p.m", 18, "5:00 PM tomorrow"),
            ("remind me to call mom at 17:30", 10, "5:30 PM"),
            ("remind me to call mom at five thirty pm", 10, "5:30 PM"),
            ("remind me to call mom at 5.30pm", 10, "5:30 PM"),
            ("remind me to call mom at 9", 10, "9:00 PM"),
            ("remind me to call mom at 9", 22, "9:00 AM tomorrow"),
            ("remind me tomorrow at 9 to call mom", 8, "9:00 AM tomorrow"),
            (
                "remind me to call mom tomorrow at 9 am",
                8,
                "9:00 AM tomorrow",
            ),
            ("remind me to call mom at noon", 10, "12:00 PM"),
            ("remind me to call mom at midnight", 10, "12:00 AM tomorrow"),
            ("remind me to call mom at 12 am", 10, "12:00 AM tomorrow"),
        ] {
            assert_eq!(
                at(words, hour),
                Some((wanted.into(), "call mom".into())),
                "{words}"
            );
        }
        for unclear in [
            "remind me to look at the report",
            "remind me to call mom at 25:00",
            "remind me to call mom at 13 pm",
            "remind me at lunch to call mom",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
        assert_eq!(
            until(clock("5 pm").unwrap(), 16 * 3600 + 59 * 60).0,
            Duration::from_secs(60)
        );
    }

    #[test]
    fn timers_outlive_a_restart_and_missed_ones_are_told() {
        let (desk, timers, dir) = timers();
        timers.handle(Ask::Set {
            after: Duration::from_secs(60),
            about: "new".into(),
        });
        drop(timers);
        let file = dir.path().join(FILE);
        let now = desk.world().calendar;
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.insert_str(0, &format!("{}\tReminder: old.\n", now - 7200));
        std::fs::write(&file, text).unwrap();
        let timers = Timers::new(desk.clone());
        let rung = timers.due();
        assert_eq!(rung.len(), 1);
        assert!(rung[0].ends_with("Reminder: old."));
        assert_eq!(saved(&file).len(), 1);
        desk.world().calendar += 60;
        assert_eq!(timers.due(), ["Reminder: new."]);
        assert!(saved(&file).is_empty());
    }
}
