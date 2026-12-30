//! One line per task in a file on this PC, so speed is measured, not guessed.

use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::system::System;

pub const FILE: &str = "task-times.csv";
/// "Finished" does not mean correct: the user fills in the last column.
/// The picture is the longest side sent; the list is how long Windows took,
/// on average, to name the things in the front window.
pub const HEAD: &str = "time (UTC),brain,request,first action (s),all (s),replies,ended,\
                        picture,list (ms),tokens read,tokens written,model,tokens kept,correct\n";

/// How many tokens an AI read and wrote, as its service counted them. What it
/// read again from its own store counts too. 0 means it did not say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    pub read: u64,
    pub written: u64,
    /// The part of `read` that came again from the service's own store, which
    /// costs less.
    pub kept: u64,
}

impl Used {
    pub fn add(&mut self, read: u64, written: u64) {
        self.read = self.read.saturating_add(read);
        self.written = self.written.saturating_add(written);
    }

    pub fn more(&mut self, other: Self) {
        self.add(other.read, other.written);
        self.kept = self.kept.saturating_add(other.kept);
    }

    /// For the user: "AI: 3 replies · 84k tokens", or "no AI".
    pub fn in_words(self, replies: u32) -> String {
        let all = self.read.saturating_add(self.written);
        let replies = match replies {
            0 => return "no AI".into(),
            1 => "AI: 1 reply".to_string(),
            n => format!("AI: {n} replies"),
        };
        match all {
            0 => replies,
            1..1_000 => format!("{replies} · {all} tokens"),
            1_000..1_000_000 => format!("{replies} · {}k tokens", (all + 500) / 1000),
            _ => format!("{replies} · {:.1}M tokens", all as f64 / 1e6),
        }
    }
}

pub struct Task<'a> {
    pub brain: &'a str,
    pub request: &'a str,
    /// Looking and waiting are not a first action.
    pub first: Option<Duration>,
    pub all: Duration,
    pub replies: u32,
    pub how: &'a str,
    /// The longest side of the pictures, if any could be sent.
    pub picture: Option<u32>,
    /// How long one list of things took, if there was one.
    pub listing: Option<Duration>,
    pub used: Used,
    /// Which model answered. Empty where it is not known.
    pub model: String,
}

impl<'a> Task<'a> {
    /// How much AI it used. Empty where nobody counted, as for a job.
    pub fn ai_in_words(&self) -> String {
        const FREE: [&str; 6] = [
            "instant",
            "direct",
            "saved steps",
            "settings",
            "fun",
            "memory",
        ];
        if self.replies == 0 && !FREE.contains(&self.brain) {
            return String::new();
        }
        self.used.in_words(self.replies)
    }

    /// A task that needed no picture.
    pub fn plain(brain: &'a str, request: &'a str, all: Duration, how: &'a str) -> Self {
        Self {
            brain,
            request,
            first: None,
            all,
            replies: 0,
            how,
            picture: None,
            listing: None,
            used: Used::default(),
            model: String::new(),
        }
    }
}

fn line(now: Duration, task: &Task) -> String {
    let count = |tokens: u64| match tokens {
        0 => String::new(),
        tokens => tokens.to_string(),
    };
    let seconds = |time: Duration| format!("{:.1}", time.as_secs_f32());
    // A spreadsheet must not take a request for a formula.
    let formula = task.request.starts_with(['=', '+', '-', '@']);
    let model: String = task
        .model
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ',' | '"'))
        .collect();
    let request = format!("{}{}", if formula { "'" } else { "" }, task.request)
        .replace(['\r', '\n'], " ")
        .replace('"', "\"\"");
    format!(
        "{},{},\"{request}\",{},{},{},{},{},{},{},{},{model},{},\n",
        date(now.as_secs()),
        task.brain,
        task.first.map(seconds).unwrap_or_default(),
        seconds(task.all),
        task.replies,
        task.how,
        task.picture
            .map(|size| size.to_string())
            .unwrap_or_default(),
        task.listing
            .map(|took| took.as_millis().to_string())
            .unwrap_or_default(),
        count(task.used.read),
        count(task.used.written),
        count(task.used.kept),
    )
}

/// Seconds since 1970 as a date. Counts in blocks of 400 years that start in
/// March, so that the day a leap year adds is the last one.
fn date(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let (block, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!(
        "{:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        block * 400 + year + next,
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

pub fn add(system: &dyn System, task: &Task) {
    let Some(folder) = system.data_folder() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Not writing a time down is no reason to stop.
    let _ = fs::create_dir_all(&folder);
    let file = folder.join(FILE);
    // A file from before these columns is kept beside, under its own head,
    // so no line ends up under the wrong column.
    let first = fs::File::open(&file).ok().and_then(|opened| {
        let mut head = String::new();
        BufReader::new(opened).read_line(&mut head).ok()?;
        Some(head)
    });
    if let Some(head) = &first
        && head.trim_end() != HEAD.trim_end()
    {
        let stamp = date(now.as_secs()).replace([' ', ':'], "-");
        let _ = fs::rename(&file, folder.join(format!("task-times-before-{stamp}.csv")));
    }
    let new = !file.exists();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(file) {
        let head = if new { HEAD } else { "" };
        let _ = file.write_all(format!("{head}{}", line(now, task)).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_lines_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00:00");
        assert_eq!(date(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(date(1_798_761_599), "2026-12-31 23:59:59");
        let task = Task {
            brain: "claude",
            request: "=say \"hi\"\nnow",
            first: None,
            all: Duration::from_millis(2340),
            replies: 2,
            how: "finished",
            picture: Some(1024),
            listing: Some(Duration::from_millis(183)),
            used: Used {
                read: 42_005,
                written: 310,
                kept: 40_000,
            },
            model: "claude-sonnet-5-5".into(),
        };
        assert_eq!(
            line(Duration::ZERO, &task),
            "1970-01-01 00:00:00,claude,\"'=say \"\"hi\"\" now\",,2.3,2,finished,1024,183,42005,310,claude-sonnet-5-5,40000,\n"
        );
        let plain = Task::plain(
            "instant",
            "scroll down",
            Duration::from_millis(400),
            "finished",
        );
        assert_eq!(
            line(Duration::ZERO, &plain),
            "1970-01-01 00:00:00,instant,\"scroll down\",,0.4,0,finished,,,,,,,\n"
        );
    }

    #[test]
    fn the_use_of_ai_is_said_in_a_few_words() {
        let used = |read, written| Used {
            read,
            written,
            kept: 0,
        };
        assert_eq!(used(0, 0).in_words(0), "no AI");
        assert_eq!(used(0, 0).in_words(1), "AI: 1 reply");
        assert_eq!(used(500, 40).in_words(2), "AI: 2 replies · 540 tokens");
        assert_eq!(used(83_000, 900).in_words(3), "AI: 3 replies · 84k tokens");
        assert_eq!(
            used(1_200_000, 0).in_words(9),
            "AI: 9 replies · 1.2M tokens"
        );
    }

    #[test]
    fn an_older_file_is_kept_beside_and_a_new_one_begins() {
        let dir = tempfile::tempdir().unwrap();
        let desk = crate::pretend::Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let old = "time (UTC),brain,request,first action (s),all (s),replies,ended,correct\n\
                   2026-12-18 10:00:00,claude-code,\"open youtube.com\",1.0,3.0,1,finished,yes\n";
        fs::write(dir.path().join(FILE), old).unwrap();
        add(
            &desk,
            &Task::plain("instant", "scroll down", Duration::ZERO, "finished"),
        );
        add(
            &desk,
            &Task::plain("instant", "scroll up", Duration::ZERO, "finished"),
        );
        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.starts_with(HEAD), "{text}");
        assert_eq!(text.lines().count(), 3, "{text}");
        let kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("task-times-before-")
            })
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].path()).unwrap(), old);
    }
}
