//! Gmail, Calendar and Drive, by Google's own doors. It reads, writes drafts
//! and entries, and sends what the user said yes to. Nothing here deletes.

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};

use super::wire::{Ask, Reply, Wire, escaped, query};
use crate::life::when;

const MAIL: &str = "https://gmail.googleapis.com/gmail/v1/users/me";
const DAYS: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
/// Google takes no bigger mail than 25 MB, with the file written longer.
const BIGGEST_FILE: usize = 17 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mail {
    pub id: String,
    pub thread: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub first: String,
    /// Seconds since 1970.
    pub at: u64,
    pub unread: bool,
    /// Sent by the user.
    pub mine: bool,
    /// Advertising, lists and machines.
    pub bulk: bool,
    pub important: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub what: String,
    pub day: i64,
    /// Minutes since midnight. None is all day.
    pub at: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub link: String,
    pub size: u64,
    pub changed: String,
}

impl File {
    pub fn is_doc(&self) -> bool {
        self.kind.starts_with("application/vnd.google-apps")
    }
}

/// A file as it is sent on.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub name: String,
    pub kind: String,
    pub bytes: Vec<u8>,
}

pub struct Google<'a> {
    wire: &'a dyn Wire,
    token: String,
}

/// No line breaks: a name or a subject must not begin a new part of a mail.
fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_control())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned()
}

/// An address and nothing else.
pub fn plain_address(text: &str) -> Option<&str> {
    let text = text.trim();
    let (name, site) = text.split_once('@')?;
    let good = |part: &str, more: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    (good(name, ".!#$%&'*+/=?^_`{|}~-")
        && good(site, ".-")
        && site.contains('.')
        && !site.starts_with('.')
        && !site.ends_with('.')
        && text.len() < 255)
        .then_some(text)
}

/// The address in "Rafi Khan <rafi@x.example>".
pub fn address_in(from: &str) -> Option<&str> {
    let inside = from
        .rsplit_once('<')
        .and_then(|(_, rest)| rest.split_once('>'))
        .map_or(from, |(inside, _)| inside);
    plain_address(inside)
}

/// The name in it, or else the address.
pub fn name_in(from: &str) -> String {
    let name = from.split('<').next().unwrap_or(from);
    match one_line(name).trim_matches(['"', ' ']) {
        "" => address_in(from).unwrap_or(from).to_owned(),
        name => name.to_owned(),
    }
}

fn wrapped(bytes: &[u8]) -> String {
    let text = STANDARD.encode(bytes);
    let lines: Vec<&str> = text
        .as_bytes()
        .chunks(76)
        .map(|line| std::str::from_utf8(line).unwrap_or_default())
        .collect();
    lines.join("\r\n")
}

fn said(text: &str) -> String {
    let text = one_line(text);
    if text.is_ascii() {
        text
    } else {
        // In pieces: one piece may be at most 75 letters long.
        let mut pieces = Vec::new();
        let mut piece = String::new();
        for c in text.chars() {
            if piece.len() + c.len_utf8() > 42 {
                pieces.push(std::mem::take(&mut piece));
            }
            piece.push(c);
        }
        pieces.push(piece);
        let coded = |piece: &String| format!("=?UTF-8?B?{}?=", STANDARD.encode(piece));
        pieces.iter().map(coded).collect::<Vec<_>>().join("\r\n ")
    }
}

/// A whole mail, as it goes out.
fn written(to: &str, subject: &str, body: &str, file: Option<&Whole>) -> Result<String, String> {
    let to = plain_address(to).ok_or("That is no mail address.")?;
    let head = format!(
        "To: {to}\r\nSubject: {}\r\nMIME-Version: 1.0\r\n",
        said(subject)
    );
    let words = format!(
        "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        wrapped(body.as_bytes())
    );
    let Some(file) = file else {
        return Ok(head + &words);
    };
    if file.bytes.len() > BIGGEST_FILE {
        return Err("That file is too big for a mail.".into());
    }
    let line = format!("mikuda-{}", crate::life::new_id());
    let name = escaped(&one_line(&file.name));
    let kind = if file.kind.chars().all(|c| c.is_ascii_graphic() && c != ';') {
        &*file.kind
    } else {
        "application/octet-stream"
    };
    Ok(format!(
        "{head}Content-Type: multipart/mixed; boundary=\"{line}\"\r\n\r\n--{line}\r\n{words}\
         --{line}\r\nContent-Type: {kind}\r\nContent-Transfer-Encoding: base64\r\n\
         Content-Disposition: attachment; filename*=UTF-8''{name}\r\n\r\n{}\r\n--{line}--\r\n",
        wrapped(&file.bytes)
    ))
}

impl<'a> Google<'a> {
    pub fn new(wire: &'a dyn Wire, token: String) -> Self {
        Self { wire, token }
    }

    fn send_it(&self, ask: Ask) -> Result<Reply, String> {
        let reply = self.wire.send(&ask.signed(&self.token))?;
        match reply.status {
            200..=299 => Ok(reply),
            400 => {
                Err("Google did not take that. The file may have changed: ask once more.".into())
            }
            401 => Err("Google signed you out. Connect it again in Settings, Apps.".into()),
            403 => Err("Google does not allow this. Is that API turned on in your project?".into()),
            404 => Err("Google does not find that.".into()),
            429 => Err("Google asks for a pause. Try again in a few minutes.".into()),
            _ => Err("Google does not answer well just now.".into()),
        }
    }

    pub(super) fn get(&self, url: String) -> Result<Value, String> {
        let reply = self.send_it(Ask::get(url))?;
        reply
            .json()
            .ok_or_else(|| "Google gave no clear answer.".into())
    }

    pub(super) fn put(&self, url: String, body: &Value) -> Result<Value, String> {
        let reply = self.send_it(Ask::json(url, body))?;
        reply
            .json()
            .ok_or_else(|| "Google gave no clear answer.".into())
    }

    /// Mails that fit Gmail's own search words, the newest first. Only who,
    /// subject and first lines.
    pub fn mails(&self, search: &str, most: usize) -> Result<Vec<Mail>, String> {
        let count = most.to_string();
        let list = self.get(format!(
            "{MAIL}/messages?{}",
            query(&[("q", search), ("maxResults", &count)])
        ))?;
        let ids = list["messages"].as_array().cloned().unwrap_or_default();
        ids.iter()
            .take(most)
            .filter_map(|one| one["id"].as_str())
            .map(|id| {
                let heads = "metadataHeaders=From&metadataHeaders=To&metadataHeaders=Subject\
                             &metadataHeaders=List-Unsubscribe&metadataHeaders=Auto-Submitted";
                let id = escaped(id);
                self.get(format!("{MAIL}/messages/{id}?format=metadata&{heads}"))
                    .map(|value| mail(&value))
            })
            .collect()
    }

    /// The mails of one talk, the oldest first.
    pub fn thread(&self, id: &str) -> Result<Vec<Mail>, String> {
        let id = escaped(id);
        let value = self.get(format!("{MAIL}/threads/{id}?format=metadata"))?;
        let all = value["messages"].as_array().into_iter().flatten();
        Ok(all.map(mail).collect())
    }

    /// The words of one mail.
    pub fn words(&self, id: &str) -> Result<String, String> {
        let id = escaped(id);
        let value = self.get(format!("{MAIL}/messages/{id}?format=full"))?;
        let text = part(&value["payload"], "text/plain")
            .or_else(|| part(&value["payload"], "text/html").map(|html| without_tags(&html)))
            .unwrap_or_else(|| value["snippet"].as_str().unwrap_or_default().into());
        Ok(text.chars().take(super::mcp::LETTERS).collect())
    }

    /// Goes out now. Only after a real yes or by a power.
    pub fn send(
        &self,
        to: &str,
        subject: &str,
        body: &str,
        thread: &str,
        file: Option<&Whole>,
    ) -> Result<(), String> {
        let mut message = json!({"raw": URL_SAFE_NO_PAD.encode(written(to, subject, body, file)?)});
        if !thread.is_empty() {
            message["threadId"] = thread.into();
        }
        self.put(format!("{MAIL}/messages/send"), &message)
            .map(drop)
    }

    pub fn draft(&self, to: &str, subject: &str, body: &str, thread: &str) -> Result<(), String> {
        let mut message = json!({"raw": URL_SAFE_NO_PAD.encode(written(to, subject, body, None)?)});
        if !thread.is_empty() {
            message["threadId"] = thread.into();
        }
        self.put(format!("{MAIL}/drafts"), &json!({"message": message}))
            .map(drop)
    }

    /// What is on these days. `ahead`: how many minutes the local time is
    /// ahead of London.
    pub fn events(&self, from: i64, to: i64, ahead: i64) -> Result<Vec<Event>, String> {
        let (from, to) = (stamp(from, 0, ahead), stamp(to + 1, 0, ahead));
        let fields = [
            ("timeMin", &*from),
            ("timeMax", &*to),
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
            ("maxResults", "50"),
        ];
        let value = self.get(format!("{DAYS}?{}", query(&fields)))?;
        let all = value["items"].as_array().into_iter().flatten();
        Ok(all
            .filter(|one| one["status"] != "cancelled")
            .filter_map(|one| {
                let what = one["summary"].as_str().unwrap_or("(no name)");
                let what: String = one_line(what).chars().take(200).collect();
                let start = &one["start"];
                let (day, at) = match start["dateTime"].as_str() {
                    Some(text) => {
                        let (day, minute) = read_stamp(text, ahead)?;
                        (day, Some(minute))
                    }
                    None => (read_day(start["date"].as_str()?)?, None),
                };
                Some(Event { what, day, at })
            })
            .collect())
    }

    /// A new entry, with no guests, so nobody is told. The reminder rings on
    /// the user's phone too.
    pub fn add_event(&self, event: &Event, ahead: i64, before: u32) -> Result<(), String> {
        let (start, end) = match event.at {
            Some(minute) => (
                json!({"dateTime": stamp(event.day, minute, ahead)}),
                json!({"dateTime": stamp(event.day, minute + 60, ahead)}),
            ),
            None => (
                json!({"date": day_text(event.day)}),
                json!({"date": day_text(event.day + 1)}),
            ),
        };
        let body = json!({
            "summary": event.what,
            "start": start,
            "end": end,
            "reminders": {"useDefault": false,
                "overrides": [{"method": "popup", "minutes": before}]},
        });
        self.put(format!("{DAYS}?sendUpdates=none"), &body)
            .map(drop)
    }

    /// Files with these words in the name, or else inside, the newest first.
    pub fn files(&self, words: &[&str], picture: bool) -> Result<Vec<File>, String> {
        self.look(words, picture.then_some("mimeType contains 'image/'"))
    }

    /// The same, for one of Google's own kinds.
    pub fn files_of(&self, words: &[&str], kind: &str) -> Result<Vec<File>, String> {
        self.look(words, Some(&format!("mimeType = '{kind}'")))
    }

    fn look(&self, words: &[&str], more: Option<&str>) -> Result<Vec<File>, String> {
        let safe = |word: &&&str| word.replace('\\', "\\\\").replace('\'', "\\'");
        for place in ["name", "fullText"] {
            let mut parts: Vec<String> = words
                .iter()
                .map(|word| format!("{place} contains '{}'", safe(&word)))
                .collect();
            parts.push("trashed = false".into());
            parts.push("mimeType != 'application/vnd.google-apps.folder'".into());
            parts.extend(more.map(str::to_owned));
            let search = parts.join(" and ");
            // Google allows no order when it looks inside.
            let mut fields = vec![
                ("q", &*search),
                ("pageSize", "10"),
                (
                    "fields",
                    "files(id,name,mimeType,modifiedTime,webViewLink,size)",
                ),
            ];
            if place == "name" {
                fields.push(("orderBy", "modifiedTime desc"));
            }
            let value = self.get(format!("{FILES}?{}", query(&fields)))?;
            let found: Vec<File> = value["files"]
                .as_array()
                .into_iter()
                .flatten()
                .map(file)
                .collect();
            if !found.is_empty() {
                return Ok(found);
            }
        }
        Ok(Vec::new())
    }

    /// The whole file, to send it on. A document goes as a PDF.
    pub fn fetch(&self, id: &str) -> Result<Whole, String> {
        let id = escaped(id);
        let about = file(&self.get(format!("{FILES}/{id}?fields=id,name,mimeType,size"))?);
        if about.size > BIGGEST_FILE as u64 {
            return Err("That file is too big to send. Share its link instead.".into());
        }
        let (url, name, kind) = if about.is_doc() {
            let pdf = "application/pdf";
            let url = format!("{FILES}/{id}/export?mimeType={}", escaped(pdf));
            (url, format!("{}.pdf", about.name), pdf.to_owned())
        } else {
            (format!("{FILES}/{id}?alt=media"), about.name, about.kind)
        };
        let bytes = self.send_it(Ask::get(url))?.body;
        Ok(Whole { name, kind, bytes })
    }

    /// The words of a document or a text file.
    pub fn read(&self, file: &File) -> Result<String, String> {
        let id = escaped(&file.id);
        let url = if file.kind == "application/vnd.google-apps.spreadsheet" {
            format!("{FILES}/{id}/export?mimeType=text%2Fcsv")
        } else if file.is_doc() {
            format!("{FILES}/{id}/export?mimeType=text%2Fplain")
        } else if file.kind.starts_with("text/") {
            format!("{FILES}/{id}?alt=media")
        } else {
            return Err("I can read Google documents and text files so far.".into());
        };
        let bytes = self.send_it(Ask::get(url))?.body;
        let text = String::from_utf8_lossy(&bytes);
        Ok(text.chars().take(super::mcp::LETTERS).collect())
    }

    /// A new Google document with these words. Gives its page.
    pub fn write_doc(&self, name: &str, words: &str) -> Result<String, String> {
        let line = format!("mikuda-{}", crate::life::new_id());
        let about = json!({"name": one_line(name),
                           "mimeType": "application/vnd.google-apps.document"});
        let body = format!(
            "--{line}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{about}\r\n\
             --{line}\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n{words}\r\n--{line}--\r\n"
        );
        let ask = Ask {
            method: "POST",
            url: format!("{UPLOAD}?uploadType=multipart&fields=webViewLink"),
            headers: vec![(
                "Content-Type",
                format!("multipart/related; boundary={line}"),
            )],
            body: body.into_bytes(),
        };
        let value = self.send_it(ask)?.json().unwrap_or_default();
        Ok(value["webViewLink"].as_str().unwrap_or_default().into())
    }
}

fn file(value: &Value) -> File {
    let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
    File {
        id: text("id"),
        name: one_line(&text("name")),
        kind: text("mimeType"),
        link: text("webViewLink"),
        size: text("size").parse().unwrap_or(0),
        changed: text("modifiedTime").chars().take(10).collect(),
    }
}

fn mail(value: &Value) -> Mail {
    let head = |name: &str| {
        value["payload"]["headers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .and_then(|one| one["value"].as_str())
            .map(one_line)
    };
    let label = |name: &str| {
        value["labelIds"]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one == name))
    };
    let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
    let from = head("From").unwrap_or_default();
    let machine = address_in(&from).is_some_and(|address| {
        let name = address.split('@').next().unwrap_or_default().to_lowercase();
        [
            "noreply",
            "no-reply",
            "donotreply",
            "do-not-reply",
            "mailer-daemon",
            "notifications",
        ]
        .iter()
        .any(|one| name.contains(one))
    });
    Mail {
        id: text("id"),
        thread: text("threadId"),
        bulk: machine
            || head("List-Unsubscribe").is_some()
            || head("Auto-Submitted").is_some_and(|how| how != "no")
            || label("CATEGORY_PROMOTIONS")
            || label("CATEGORY_SOCIAL")
            || label("CATEGORY_FORUMS"),
        to: head("To").unwrap_or_default(),
        subject: head("Subject").unwrap_or_default(),
        first: one_line(&text("snippet")),
        at: text("internalDate").parse::<u64>().unwrap_or(0) / 1000,
        unread: label("UNREAD"),
        mine: label("SENT"),
        important: label("IMPORTANT") || label("STARRED"),
        from,
    }
}

/// The first part of this kind, however deep.
fn part(value: &Value, kind: &str) -> Option<String> {
    if value["mimeType"] == kind
        && let Some(data) = value["body"]["data"].as_str()
    {
        let bytes = URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()?;
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
    value["parts"]
        .as_array()?
        .iter()
        .find_map(|one| part(one, kind))
}

/// Only the words of a page, roughly.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out += &rest[..at];
        let tag = rest[at..].to_lowercase();
        let end = ["style", "script", "head"]
            .iter()
            .find(|name| tag.starts_with(&format!("<{name}")))
            .and_then(|name| {
                let close = format!("</{name}>");
                tag.find(&close).map(|to| to + close.len())
            })
            .or_else(|| tag.find('>').map(|to| to + 1));
        out.push(' ');
        // Small letters can be longer or shorter in some languages.
        rest = end.and_then(|end| rest.get(at + end..)).unwrap_or_default();
    }
    out += rest;
    let plain = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn day_text(day: i64) -> String {
    let (year, month, date) = when::date(day);
    format!("{year:04}-{month:02}-{date:02}")
}

/// "2026-12-28T10:00:00+06:00".
fn stamp(day: i64, minute: u32, ahead: i64) -> String {
    let (day, minute) = (day + i64::from(minute / 1440), minute % 1440);
    let sign = if ahead < 0 { '-' } else { '+' };
    format!(
        "{}T{:02}:{:02}:00{sign}{:02}:{:02}",
        day_text(day),
        minute / 60,
        minute % 60,
        ahead.abs() / 60,
        ahead.abs() % 60
    )
}

pub(super) fn read_day(text: &str) -> Option<i64> {
    let mut parts = text.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, date) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    when::day_of(year, month.try_into().ok()?, date.try_into().ok()?)
}

/// The local day and minute of such a time, wherever it was written.
fn read_stamp(text: &str, ahead: i64) -> Option<(i64, u32)> {
    let day = read_day(text.get(..10)?)?;
    let number = |from: usize| text.get(from..from + 2)?.parse::<i64>().ok();
    let minute = number(11)? * 60 + number(14)?;
    let zone = text
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let theirs = match zone.chars().next() {
        Some('Z') | None => 0,
        Some(sign) => {
            let hours = zone.get(1..3)?.parse::<i64>().ok()?;
            let minutes = zone.get(4..6)?.parse::<i64>().ok()?;
            (hours * 60 + minutes) * if sign == '-' { -1 } else { 1 }
        }
    };
    let all = day * 1440 + minute - theirs + ahead;
    Some((all.div_euclid(1440), all.rem_euclid(1440) as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::wire::pretend::{Pretended, json as says};

    #[test]
    fn a_mail_is_written_whole_and_no_line_can_be_slipped_in() {
        let text = written("rafi@x.example", "Hi\r\nBcc: spy@x.example", "Hello", None).unwrap();
        assert!(text.contains("Subject: Hi Bcc: spy@x.example\r\n"));
        assert!(!text.contains("\r\nBcc:"));
        assert!(text.ends_with(&format!("{}\r\n", STANDARD.encode("Hello"))));
        for bad in [
            "rafi",
            "a@b",
            "a@x.example, b@x.example",
            "a@x.example\r\nBcc: b@x.example",
            "<a@x.example>",
        ] {
            assert!(written(bad, "s", "b", None).is_err(), "{bad}");
        }
        let file = Whole {
            name: "ছবি \"1\".png".into(),
            kind: "image/png".into(),
            bytes: vec![1, 2, 3],
        };
        let text = written("rafi@x.example", "বাংলা", "b", Some(&file)).unwrap();
        assert!(text.contains("=?UTF-8?B?") && text.contains("filename*=UTF-8''%E0%A6%9B"));
        assert!(text.contains(&STANDARD.encode([1, 2, 3])));
        let long = said(&"দীর্ঘ".repeat(30));
        assert!(long.split("\r\n ").all(|piece| piece.len() <= 75));
        assert_eq!(
            address_in("\"Rafi, K\" <rafi@x.example>"),
            Some("rafi@x.example")
        );
        assert_eq!(name_in("\"Rafi K\" <rafi@x.example>"), "Rafi K");
    }

    #[test]
    fn times_go_out_and_come_back_in_the_users_own_place() {
        let day = when::day_of(2026, 12, 28).unwrap();
        assert_eq!(stamp(day, 600, 360), "2026-12-28T10:00:00+06:00");
        assert_eq!(stamp(day, 1470, -210), "2026-12-29T00:30:00-03:30");
        assert_eq!(read_stamp("2026-12-28T04:00:00Z", 360), Some((day, 600)));
        assert_eq!(
            read_stamp("2026-12-28T04:00:00.000Z", 360),
            Some((day, 600))
        );
        assert_eq!(
            read_stamp("2026-12-27T23:00:00-05:00", 360),
            Some((day, 600))
        );
        assert_eq!(read_stamp("rubbish", 0), None);
    }

    #[test]
    fn mails_are_read_with_what_they_are() {
        let wire = Pretended::new(|ask| {
            if ask.url.contains("/messages?") {
                return says(200, json!({"messages": [{"id": "1"}, {"id": "2"}]}));
            }
            if ask.url.contains("format=full") {
                let data =
                    URL_SAFE_NO_PAD.encode("<style>x{}</style><p>Price&nbsp;is <b>5</b></p>");
                return says(
                    200,
                    json!({"payload": {"mimeType": "multipart/mixed", "parts": [
                    {"mimeType": "text/html", "body": {"data": data}}]}}),
                );
            }
            let shop = ask.url.contains("/2?");
            says(
                200,
                json!({
                    "id": if shop { "2" } else { "1" }, "threadId": "t", "internalDate": "5000",
                    "labelIds": if shop { json!(["UNREAD", "CATEGORY_PROMOTIONS"]) } else { json!(["UNREAD", "IMPORTANT"]) },
                    "snippet": "Can you\ncall?",
                    "payload": {"headers": [{"name": "from", "value": "Rafi <rafi@x.example>"},
                        {"name": "Subject", "value": "Call"}]}
                }),
            )
        });
        let google = Google::new(&wire, "key".into());
        let mails = google.mails("is:unread", 5).unwrap();
        assert_eq!(
            (mails[0].bulk, mails[0].important, mails[0].at),
            (false, true, 5)
        );
        assert_eq!(mails[0].first, "Can you call?");
        assert!(mails[1].bulk);
        assert_eq!(google.words("1").unwrap(), "Price is 5");
        let asked = wire.asked.lock().unwrap();
        assert_eq!(asked[0].header("authorization"), Some("Bearer key"));
        assert!(asked.iter().all(|ask| !ask.url.contains("key")));
    }

    #[test]
    fn an_entry_has_no_guests_and_files_are_looked_for_by_name_then_inside() {
        let wire = Pretended::new(|ask| {
            if ask.url.contains("fullText") {
                says(
                    200,
                    json!({"files": [{"id": "f", "name": "logo.png", "mimeType": "image/png", "size": "3"}]}),
                )
            } else if ask.url.contains("dateTime") || ask.url.contains("timeMin") {
                says(
                    200,
                    json!({"items": [
                    {"summary": "Call", "start": {"dateTime": "2026-12-28T10:00:00+06:00"}},
                    {"summary": "Trip", "start": {"date": "2026-12-28"}},
                    {"status": "cancelled", "start": {"date": "2026-12-28"}}]}),
                )
            } else {
                says(200, json!({"files": []}))
            }
        });
        let google = Google::new(&wire, "key".into());
        let day = when::day_of(2026, 12, 28).unwrap();
        let events = google.events(day, day, 360).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!((events[0].at, events[1].at), (Some(600), None));
        google.add_event(&events[0], 360, 10).unwrap();
        let sent: Value =
            serde_json::from_slice(&wire.asked.lock().unwrap().last().unwrap().body).unwrap();
        assert_eq!(sent["end"]["dateTime"], "2026-12-28T11:00:00+06:00");
        assert_eq!(sent["reminders"]["overrides"][0]["minutes"], 10);
        assert!(sent.get("attendees").is_none());
        let found = google.files(&["o'logo"], true).unwrap();
        assert_eq!(found[0].name, "logo.png");
        assert!(
            wire.urls()
                .iter()
                .any(|url| url.contains(&escaped("o\\'logo")))
        );
    }
}
