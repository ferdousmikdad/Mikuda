//! Free questions about the user's mail, calendar and files: a brain looks
//! things up with these few steps, and none of them can change or send
//! anything (`safety.md` 12y).

use serde_json::{Value, json};

use super::{
    google::{File, Google, name_in},
    mcp::{Kind, Tool},
};
use crate::life::when;

const IDS: [&str; 3] = ["gmail", "calendar", "drive"];
const MAILS: usize = 12;
/// The longest time looked at in a calendar at once.
const DAYS: i64 = 62;
const FIRST: &str = "Find it first, and use its id.";

pub fn is(app: &str) -> bool {
    IDS.contains(&app)
}

pub fn tools(app: &str) -> Vec<Tool> {
    let tool = |name: &str, about: &str, takes: Value| Tool::ours(name, about, takes, Kind::Reads);
    match app {
        "gmail" => vec![
            tool(
                "find_mail",
                "Find mails, the newest first: who, subject, day and the first words.",
                json!({"search": "Gmail's own search words, like from:rafi newer_than:7d is:unread"}),
            ),
            tool("read_mail", "Read one whole mail.", json!({"id": ""})),
        ],
        "calendar" => vec![tool(
            "events",
            "What is in the calendar from one day to another.",
            json!({"from": "2026-12-28", "to": "2026-12-31"}),
        )],
        _ => vec![
            tool(
                "find_file",
                "Find files by words of the name, or else inside them.",
                json!({"name": ""}),
            ),
            tool("read_file", "Read one file.", json!({"id": ""})),
        ],
    }
}

pub struct Looks<'a> {
    app: &'a str,
    google: Google<'a>,
    /// Minutes the local time is ahead of London.
    ahead: i64,
    mails: Vec<String>,
    files: Vec<File>,
}

impl<'a> Looks<'a> {
    pub fn new(app: &'a str, google: Google<'a>, ahead: i64) -> Self {
        Self {
            app,
            google,
            ahead,
            mails: Vec::new(),
            files: Vec::new(),
        }
    }

    pub fn read(&mut self, tool: &str, with: &Value) -> Result<String, String> {
        let text = |key: &str| with[key].as_str().unwrap_or_default().trim();
        match (self.app, tool) {
            ("gmail", "find_mail") => {
                let found = self.google.mails(text("search"), MAILS)?;
                let lines: Vec<String> = found
                    .iter()
                    .map(|one| {
                        let day = (one.at as i64 + self.ahead * 60).div_euclid(86_400);
                        format!(
                            "id {}: {}{} | {} | {} | {}",
                            one.id,
                            name_in(&one.from),
                            if one.unread { " (not read)" } else { "" },
                            one.subject,
                            when::say_date(day),
                            one.first
                        )
                    })
                    .collect();
                self.mails.extend(found.into_iter().map(|one| one.id));
                Ok(or_none(lines, "No such mail."))
            }
            ("gmail", "read_mail") => {
                let id = self.mails.iter().find(|one| *one == text("id"));
                self.google.words(id.ok_or(FIRST)?)
            }
            ("calendar", "events") => {
                let day = |key: &str| {
                    super::google::read_day(text(key)).ok_or("Give each day like 2026-12-28.")
                };
                let from = day("from")?;
                let to = day("to")?.clamp(from, from + DAYS);
                let all = self.google.events(from, to, self.ahead)?;
                let lines: Vec<String> = all
                    .iter()
                    .map(|one| {
                        let at = one.at.map_or("all day".into(), |at| {
                            format!("{:02}:{:02}", at / 60, at % 60)
                        });
                        format!("{}, {at}: {}", when::say_date(one.day), one.what)
                    })
                    .collect();
                Ok(or_none(lines, "Nothing in these days."))
            }
            ("drive", "find_file") => {
                let words: Vec<&str> = text("name").split_whitespace().collect();
                if words.is_empty() {
                    return Err("Say words of the name.".into());
                }
                let found = self.google.files(&words, false)?;
                let lines: Vec<String> = found
                    .iter()
                    .map(|one| format!("id {}: {}, changed {}", one.id, one.name, one.changed))
                    .collect();
                self.files.extend(found);
                Ok(or_none(lines, "No such file."))
            }
            ("drive", "read_file") => {
                let file = self.files.iter().find(|one| one.id == text("id"));
                self.google.read(file.ok_or(FIRST)?)
            }
            _ => Err("You may not use that.".into()),
        }
    }
}

fn or_none(lines: Vec<String>, none: &str) -> String {
    if lines.is_empty() {
        none.into()
    } else {
        lines.join("\n")
    }
}
