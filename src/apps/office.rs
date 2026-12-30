//! Google Docs, Sheets and Slides, by Google's own doors. A brain says in
//! words what it wants; here it is checked against the file as it is now,
//! and every change waits for the user's click, whole (`safety.md` 12y).
//! Nothing here deletes a file or changes who may see it.

use serde_json::{Value, json};

use super::{
    google::{File, Google},
    mcp::{Kind, LETTERS, Tool},
    wire::escaped,
};

const DOCS: &str = "https://docs.googleapis.com/v1/documents";
const SHEETS: &str = "https://sheets.googleapis.com/v4/spreadsheets";
const SLIDES: &str = "https://slides.googleapis.com/v1/presentations";
const IDS: [&str; 3] = ["docs", "sheets", "slides"];
/// Most rows read of one table, and most letters or cells of one change.
const ROWS: usize = 300;
const LONGEST: usize = 10_000;
const CELLS: usize = 50;
const FIRST: &str = "Find the file first, and use its id.";

pub fn is(app: &str) -> bool {
    IDS.contains(&app)
}

/// What Google calls such a file, and how its link begins.
fn kind_of(app: &str) -> (&'static str, &'static str) {
    match app {
        "docs" => (
            "application/vnd.google-apps.document",
            "docs.google.com/document/d/",
        ),
        "sheets" => (
            "application/vnd.google-apps.spreadsheet",
            "docs.google.com/spreadsheets/d/",
        ),
        _ => (
            "application/vnd.google-apps.presentation",
            "docs.google.com/presentation/d/",
        ),
    }
}

/// The only steps there are.
pub fn tools(app: &str) -> Vec<Tool> {
    let tool = |name: &str, about: &str, takes: Value, kind| Tool::ours(name, about, takes, kind);
    let mut all = vec![tool(
        "find_file",
        "Find files by words of their name. Gives their ids.",
        json!({"name": "words of the name"}),
        Kind::Reads,
    )];
    let read = |takes| tool("read_file", "Read a file.", takes, Kind::Reads);
    let replace = tool(
        "replace_text",
        "Change words that are in the file exactly once.",
        json!({"id": "", "find": "the words as they are now", "put": "the new words"}),
        Kind::Tells,
    );
    match app {
        "docs" => {
            all.push(read(json!({"id": ""})));
            all.push(tool(
                "add_text",
                "Add text at the end of the document.",
                json!({"id": "", "text": ""}),
                Kind::Tells,
            ));
            all.push(replace);
        }
        "sheets" => {
            all.push(read(
                json!({"id": "", "sheet": "the tab, or empty for the first"}),
            ));
            all.push(tool(
                "add_row",
                "Add one row below the table. Read the file first, for the order of the columns.",
                json!({"id": "", "sheet": "", "cells": ["", ""]}),
                Kind::Tells,
            ));
            all.push(tool(
                "set_cell",
                "Put a value into one cell. No formulas.",
                json!({"id": "", "sheet": "", "cell": "B3", "value": ""}),
                Kind::Tells,
            ));
        }
        _ => {
            all.push(read(json!({"id": ""})));
            all.push(tool(
                "add_slide",
                "Add a slide at the end, with a title and text.",
                json!({"id": "", "title": "", "text": ""}),
                Kind::Tells,
            ));
            all.push(replace);
        }
    }
    all
}

/// A change that is ready to wait for the user.
#[derive(Debug, PartialEq)]
pub struct Ready {
    pub to: String,
    /// Every word of it, as shown.
    pub words: String,
    pub data: Value,
}

/// One piece of work in one of the three.
pub struct Office<'a> {
    app: &'a str,
    google: Google<'a>,
    /// Files are found by name through Drive.
    drive: Option<Google<'a>>,
    /// Found for this request, or linked in it: no other file is touched.
    seen: Vec<(String, String)>,
}

impl<'a> Office<'a> {
    pub fn new(app: &'a str, google: Google<'a>, drive: Option<Google<'a>>, request: &str) -> Self {
        let mut us = Self {
            app,
            google,
            drive,
            seen: Vec::new(),
        };
        if let Some(id) = linked(app, request) {
            let name = us.title(&id).unwrap_or_else(|_| "the linked file".into());
            us.seen.push((id, name));
        }
        us
    }

    /// Files the user linked in the request, for the brain.
    pub fn linked(&self) -> Option<String> {
        let all: Vec<String> = self
            .seen
            .iter()
            .map(|(id, name)| format!("id {id}: {name}"))
            .collect();
        (!all.is_empty()).then(|| all.join("\n"))
    }

    fn whole(&self, id: &str) -> Result<Value, String> {
        let id = escaped(id);
        self.google.get(match self.app {
            "docs" => format!("{DOCS}/{id}?includeTabsContent=true"),
            "sheets" => format!("{SHEETS}/{id}?fields=properties.title,sheets.properties.title"),
            _ => format!("{SLIDES}/{id}"),
        })
    }

    fn title(&self, id: &str) -> Result<String, String> {
        let whole = self.whole(id)?;
        let title = whole["title"]
            .as_str()
            .or_else(|| whole["properties"]["title"].as_str());
        Ok(title.unwrap_or("the file").chars().take(100).collect())
    }

    fn known(&self, with: &Value) -> Result<(&str, &str), String> {
        let id = with["id"].as_str().unwrap_or_default();
        let one = self.seen.iter().find(|one| one.0 == id).ok_or(FIRST)?;
        Ok((&one.0, &one.1))
    }

    /// Looks, and changes nothing.
    pub fn read(&mut self, tool: &str, with: &Value) -> Result<String, String> {
        if tool == "find_file" {
            return self.find(with["name"].as_str().unwrap_or_default());
        }
        let (id, _) = self.known(with)?;
        let text = match self.app {
            "docs" => doc_words(&self.whole(id)?),
            "sheets" => {
                let tab = self.tab(id, with)?;
                let rows = self.rows(id, &format!("{}!A1:ZZ{ROWS}", quoted(&tab)))?;
                let lines: Vec<String> = rows
                    .iter()
                    .enumerate()
                    .map(|(at, row)| format!("row {}: {}", at + 1, row.join(" | ")))
                    .collect();
                format!("Tab {tab}, columns from A:\n{}", lines.join("\n"))
            }
            _ => {
                let all = slides(&self.whole(id)?);
                let all = all.iter().enumerate();
                all.map(|(at, (_, words))| format!("Slide {}:\n{words}", at + 1))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            }
        };
        Ok(text.chars().take(LETTERS).collect())
    }

    fn find(&mut self, name: &str) -> Result<String, String> {
        let drive = self.drive.as_ref().ok_or(
            "Google Drive is not connected, so files cannot be found by name. A link to the file \
             works too.",
        )?;
        let words: Vec<&str> = name
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | ',' | '/'))
            .filter(|word| !word.is_empty())
            .collect();
        if words.is_empty() {
            return Err("Say words of the name.".into());
        }
        let found: Vec<File> = drive.files_of(&words, kind_of(self.app).0)?;
        if found.is_empty() {
            return Ok("No such file.".into());
        }
        let lines: Vec<String> = found
            .iter()
            .map(|one| format!("id {}: {}, changed {}", one.id, one.name, one.changed))
            .collect();
        for one in found {
            if !self.seen.iter().any(|(id, _)| *id == one.id) {
                self.seen.push((one.id, one.name));
            }
        }
        Ok(lines.join("\n"))
    }

    /// The tab that was named, or the first.
    fn tab(&self, id: &str, with: &Value) -> Result<String, String> {
        let whole = self.whole(id)?;
        let all: Vec<&str> = whole["sheets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["properties"]["title"].as_str())
            .collect();
        let wanted = with["sheet"].as_str().unwrap_or_default().trim();
        let found = if wanted.is_empty() {
            all.first()
        } else {
            all.iter()
                .find(|one| one.to_lowercase() == wanted.to_lowercase())
        };
        found
            .map(|one| (*one).to_owned())
            .ok_or_else(|| format!("There is no such tab. The tabs are: {}.", all.join(", ")))
    }

    fn rows(&self, id: &str, range: &str) -> Result<Vec<Vec<String>>, String> {
        let url = format!("{SHEETS}/{}/values/{}", escaped(id), escaped(range));
        let value = self.google.get(url)?;
        let rows = value["values"].as_array().into_iter().flatten();
        Ok(rows
            .map(|row| {
                let cells = row.as_array().into_iter().flatten();
                cells.map(plain).collect()
            })
            .collect())
    }

    /// Check a change against the file as it is now. Nothing is done yet.
    pub fn prepare(&self, tool: &str, with: &Value) -> Result<Ready, String> {
        let (id, name) = self.known(with)?;
        let text = |key: &str| {
            let text = with[key].as_str().unwrap_or_default().trim();
            if text.len() > LONGEST {
                return Err("That is too long for one change.".to_owned());
            }
            Ok(text)
        };
        let some = |key: &str| {
            text(key).and_then(|text| {
                (!text.is_empty())
                    .then_some(text)
                    .ok_or(format!("Nothing was given for {key}."))
            })
        };
        let (words, mut data) = match (self.app, tool) {
            ("docs", "add_text") => {
                let text = some("text")?;
                (format!("Add at the end:\n{text}"), json!({"text": text}))
            }
            ("docs" | "slides", "replace_text") => {
                let (find, put) = (some("find")?, text("put")?);
                let whole = self.whole(id)?;
                let page = self.once(&whole, find)?;
                let revision = whole["revisionId"]
                    .as_str()
                    .ok_or("Google lets you only read that file.")?;
                (
                    format!("Change:\n{find}\n\nTo:\n{put}"),
                    json!({"find": find, "put": put, "revision": revision, "page": page}),
                )
            }
            ("slides", "add_slide") => {
                let (title, text) = (some("title")?, text("text")?);
                (
                    format!("A new slide at the end:\n{title}\n\n{text}"),
                    json!({"title": title, "text": text}),
                )
            }
            ("sheets", "add_row") => {
                let cells: Vec<String> = with["cells"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(plain)
                    .collect();
                if cells.iter().all(|one| one.trim().is_empty()) || cells.len() > CELLS {
                    return Err("Give the cells of one row.".into());
                }
                if cells.iter().map(String::len).sum::<usize>() > LONGEST {
                    return Err("That is too long for one change.".into());
                }
                let tab = self.tab(id, with)?;
                (
                    format!("A new row in {tab}:\n{}", cells.join(" | ")),
                    json!({"tab": tab, "cells": cells}),
                )
            }
            ("sheets", "set_cell") => {
                let cell = with["cell"].as_str().unwrap_or_default().to_uppercase();
                if !is_cell(&cell) {
                    return Err("Name one cell, like B3.".into());
                }
                let value = plain(&with["value"]);
                if value.len() > LONGEST {
                    return Err("That is too long for one change.".into());
                }
                let tab = self.tab(id, with)?;
                let old = self.cell(id, &tab, &cell)?;
                let shown = |text: &str| match text {
                    "" => "(empty)".to_owned(),
                    text => text.to_owned(),
                };
                (
                    format!("{tab}, {cell}:\n{} → {}", shown(&old), shown(&value)),
                    json!({"tab": tab, "cell": cell, "value": value, "old": old}),
                )
            }
            _ => return Err("You may not use that.".into()),
        };
        data["tool"] = tool.into();
        data["id"] = id.into();
        let title = match self.app {
            "docs" => "Google Docs",
            "sheets" => "Google Sheets",
            _ => "Google Slides",
        };
        Ok(Ready {
            to: format!("{title}: {name}"),
            words,
            data,
        })
    }

    fn cell(&self, id: &str, tab: &str, cell: &str) -> Result<String, String> {
        let rows = self.rows(id, &format!("{}!{cell}", quoted(tab)))?;
        let first = rows.into_iter().flatten().next();
        Ok(first.unwrap_or_default())
    }

    /// The words must be there once, so it is clear which are meant. For
    /// slides it says on which.
    fn once(&self, whole: &Value, find: &str) -> Result<String, String> {
        let pages = if self.app == "docs" {
            vec![(String::new(), doc_words(whole))]
        } else {
            slides(whole)
        };
        let count: usize = pages.iter().map(|one| one.1.matches(find).count()).sum();
        let page = pages.into_iter().find(|one| one.1.contains(find));
        match (count, page) {
            (1, Some((page, _))) => Ok(page),
            (0, _) | (_, None) => Err("Those words are not in the file exactly like that.".into()),
            (many, _) => Err(format!(
                "Those words are there {many} times. Take more of the words around them."
            )),
        }
    }

    /// Do one that waited. The user's click came before this.
    pub fn finish(&self, data: &Value) -> Result<(), String> {
        let text = |key: &str| data[key].as_str().unwrap_or_default();
        let id = escaped(text("id"));
        if id.is_empty() {
            return Err("I do not know that file.".into());
        }
        let (url, body) = match (self.app, text("tool")) {
            ("docs", "add_text") => (
                format!("{DOCS}/{id}:batchUpdate"),
                json!({"requests": [{"insertText": {
                    "endOfSegmentLocation": {}, "text": format!("\n{}", text("text"))}}]}),
            ),
            (app @ ("docs" | "slides"), "replace_text") => {
                let mut change = json!({
                    "containsText": {"text": text("find"), "matchCase": true},
                    "replaceText": text("put"),
                });
                if app == "slides" {
                    change["pageObjectIds"] = json!([text("page")]);
                }
                let place = if app == "docs" { DOCS } else { SLIDES };
                // Changed since it was read: Google refuses, and nothing is done.
                (
                    format!("{place}/{id}:batchUpdate"),
                    json!({"requests": [{"replaceAllText": change}],
                           "writeControl": {"requiredRevisionId": text("revision")}}),
                )
            }
            ("slides", "add_slide") => {
                let new = crate::life::new_id();
                let [slide, title, body] =
                    ["slide", "title", "body"].map(|part| format!("mikuda_{part}_{new}"));
                let place = |kind: &str, id: &str| json!({"layoutPlaceholder": {"type": kind, "index": 0}, "objectId": id});
                let mut all = vec![
                    json!({"createSlide": {
                        "objectId": slide,
                        "slideLayoutReference": {"predefinedLayout": "TITLE_AND_BODY"},
                        "placeholderIdMappings": [place("TITLE", &title), place("BODY", &body)]}}),
                    json!({"insertText": {"objectId": title, "text": text("title")}}),
                ];
                if !text("text").is_empty() {
                    all.push(json!({"insertText": {"objectId": body, "text": text("text")}}));
                }
                (
                    format!("{SLIDES}/{id}:batchUpdate"),
                    json!({ "requests": all }),
                )
            }
            ("sheets", "add_row") => {
                let cells: Vec<String> = data["cells"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|one| typed(&plain(one)))
                    .collect();
                let range = escaped(&quoted(text("tab")));
                (
                    format!(
                        "{SHEETS}/{id}/values/{range}:append?valueInputOption=USER_ENTERED\
                         &insertDataOption=INSERT_ROWS"
                    ),
                    json!({"values": [cells]}),
                )
            }
            ("sheets", "set_cell") => {
                let (tab, cell) = (text("tab"), text("cell"));
                if !is_cell(cell) || self.cell(text("id"), tab, cell)? != text("old") {
                    return Err("That cell has changed since. Ask once more.".into());
                }
                (
                    format!("{SHEETS}/{id}/values:batchUpdate"),
                    json!({"valueInputOption": "USER_ENTERED", "data": [{
                        "range": format!("{}!{cell}", quoted(tab)),
                        "values": [[typed(text("value"))]]}]}),
                )
            }
            _ => return Err("That step is not one I may do.".into()),
        };
        self.google.put(url, &body).map(drop)
    }
}

/// The file a link in the request is for.
fn linked(app: &str, request: &str) -> Option<String> {
    let start = kind_of(app).1;
    let rest = &request[request.find(start)? + start.len()..];
    let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let id: String = rest.chars().take_while(|c| good(*c)).collect();
    (id.len() >= 20).then_some(id)
}

fn is_cell(text: &str) -> bool {
    let letters = text.chars().take_while(char::is_ascii_uppercase).count();
    let number = &text[letters..];
    (1..=3).contains(&letters)
        && (1..=7).contains(&number.len())
        && !number.starts_with('0')
        && number.chars().all(|c| c.is_ascii_digit())
}

fn quoted(tab: &str) -> String {
    format!("'{}'", tab.replace('\'', "''"))
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// As the user would type it: a number is a number and a date a date. But
/// never a formula, as one can send what is in the table elsewhere, and a
/// phone number keeps its first 0.
fn typed(text: &str) -> String {
    let start = text.trim_start();
    let number = start.replace(',', "").trim().parse::<f64>().is_ok();
    let sign = start.starts_with(['=', '@']) || start.starts_with(['+', '-']) && !number;
    let zero = start.len() > 1
        && start.starts_with('0')
        && start.chars().all(|c| c.is_ascii_digit() || c == ' ');
    let phone = start.starts_with('+') && number;
    if sign || zero || phone || start.starts_with('\'') {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

/// Every run of words in it, in its order.
fn runs(value: &Value, out: &mut String) {
    match value {
        Value::Array(all) => all.iter().for_each(|one| runs(one, out)),
        Value::Object(all) => {
            if let Some(text) = all.get("textRun").and_then(|run| run["content"].as_str()) {
                *out += text;
                return;
            }
            all.values().for_each(|one| runs(one, out));
        }
        _ => {}
    }
}

fn doc_words(whole: &Value) -> String {
    let mut out = String::new();
    if whole["tabs"].is_array() {
        runs(&whole["tabs"], &mut out);
    } else {
        runs(&whole["body"], &mut out);
    }
    out
}

/// The id and the words of each slide.
fn slides(whole: &Value) -> Vec<(String, String)> {
    let all = whole["slides"].as_array().into_iter().flatten();
    all.map(|slide| {
        let mut words = String::new();
        runs(&slide["pageElements"], &mut words);
        let id = slide["objectId"].as_str().unwrap_or_default().to_owned();
        (id, words.trim().to_owned())
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::wire::{
        Ask, Reply,
        pretend::{Pretended, json as says},
    };

    fn google(ask: &Ask) -> Reply {
        let url = ask.url.as_str();
        let run = |text: &str| json!({"paragraph": {"elements": [{"textRun": {"content": text}}]}});
        if url.contains("/drive/v3/files") {
            says(200, json!({"files": [{"id": "f1", "name": "Plan"}]}))
        } else if ask.method == "POST" {
            says(200, json!({}))
        } else if url.contains("/documents/") {
            says(
                200,
                json!({"title": "Plan", "revisionId": "r1", "tabs": [{"documentTab": {"body": {
                    "content": [run("Price is 500.\n"), run("Milk and milk\n")]}}}]}),
            )
        } else if url.contains("/presentations/") {
            let slide = |id: &str, text: &str| json!({"objectId": id, "pageElements": [{"shape": {"text": {"textElements": [{"textRun": {"content": text}}]}}}]});
            says(
                200,
                json!({"title": "Pitch", "revisionId": "r2", "slides": [slide("p1", "Hello"), slide("p2", "Bye")]}),
            )
        } else if url.contains("/values/") {
            says(200, json!({"values": [["Milk", 60]]}))
        } else {
            says(
                200,
                json!({"properties": {"title": "Shop"}, "sheets": [{"properties": {"title": "Rina's"}}]}),
            )
        }
    }

    fn office<'a>(app: &'a str, wire: &'a Pretended) -> Office<'a> {
        let new = || Google::new(wire, "key".into());
        let mut one = Office::new(app, new(), Some(new()), "");
        assert!(one.prepare("add_text", &json!({"id": "f1"})).is_err());
        assert!(one.read("read_file", &json!({"id": "f1"})).is_err());
        one.read("find_file", &json!({"name": "plan"})).unwrap();
        one
    }

    #[test]
    fn a_document_is_read_and_a_change_must_be_clear() {
        let wire = Pretended::new(google);
        let mut one = office("docs", &wire);
        let words = one.read("read_file", &json!({"id": "f1"})).unwrap();
        assert_eq!(words, "Price is 500.\nMilk and milk\n");
        let change = |find: &str| {
            one.prepare(
                "replace_text",
                &json!({"id": "f1", "find": find, "put": "600"}),
            )
        };
        assert!(change("il").unwrap_err().contains("2 times"));
        assert!(change("price").is_err(), "written otherwise there");
        let ready = change("500").unwrap();
        assert_eq!(ready.to, "Google Docs: Plan");
        assert_eq!(ready.words, "Change:\n500\n\nTo:\n600");
        assert!(wire.urls().iter().all(|url| url.starts_with("GET")));
        one.finish(&ready.data).unwrap();
        // Only for the file as it was read.
        let asked = wire.asked.lock().unwrap();
        let sent: Value = serde_json::from_slice(&asked.last().unwrap().body).unwrap();
        assert_eq!(sent["writeControl"]["requiredRevisionId"], "r1");
        assert_eq!(sent["requests"][0]["replaceAllText"]["replaceText"], "600");
    }

    #[test]
    fn a_table_gets_rows_and_cells_and_never_a_formula() {
        for (given, put) in [
            ("60", "60"),
            ("-5", "-5"),
            ("2026-12-30", "2026-12-30"),
            (
                "=IMAGE(\"https://bad.example\")",
                "'=IMAGE(\"https://bad.example\")",
            ),
            ("+A1", "'+A1"),
            ("-A1", "'-A1"),
            ("01711000000", "'01711000000"),
            ("+8801711000000", "'+8801711000000"),
            ("0", "0"),
            ("0.5", "0.5"),
        ] {
            assert_eq!(typed(given), put);
        }
        let wire = Pretended::new(google);
        let mut one = office("sheets", &wire);
        let words = one.read("read_file", &json!({"id": "f1"})).unwrap();
        assert!(words.ends_with("row 1: Milk | 60"), "{words}");
        let bad = json!({"id": "f1", "cell": "A1:B9", "value": "1"});
        assert!(one.prepare("set_cell", &bad).is_err());
        let other = json!({"id": "f1", "sheet": "No", "cells": ["1"]});
        assert!(one.prepare("add_row", &other).unwrap_err().contains("Rina"));
        let row = json!({"id": "f1", "cells": ["Eggs", 12]});
        let ready = one.prepare("add_row", &row).unwrap();
        assert_eq!(ready.words, "A new row in Rina's:\nEggs | 12");
        one.finish(&ready.data).unwrap();
        assert!(wire.urls().last().unwrap().contains("Rina%27%27s"));
        let cell = json!({"id": "f1", "cell": "b1", "value": 70});
        let mut ready = one.prepare("set_cell", &cell).unwrap();
        assert_eq!(ready.data["cell"], "B1");
        one.finish(&ready.data).unwrap();
        // Somebody else changed it before the click.
        ready.data["old"] = "50".into();
        assert!(one.finish(&ready.data).unwrap_err().contains("changed"));
    }

    #[test]
    fn slides_are_added_and_changed_on_one_page_only() {
        let wire = Pretended::new(google);
        let one = office("slides", &wire);
        let with = json!({"id": "f1", "find": "Bye", "put": "Thank you"});
        let ready = one.prepare("replace_text", &with).unwrap();
        assert_eq!(ready.data["page"], "p2");
        let with = json!({"id": "f1", "title": "Prices", "text": "Milk 60"});
        let ready = one.prepare("add_slide", &with).unwrap();
        one.finish(&ready.data).unwrap();
        assert!(one.prepare("delete_slide", &with).is_err());
        assert!(one.finish(&json!({"id": "f1", "tool": "delete"})).is_err());
    }

    #[test]
    fn a_link_in_the_request_names_the_file() {
        let link = "read https://docs.google.com/document/d/1AbC_defGhIjKlMnOpQrSt/edit?tab=t.0";
        assert_eq!(linked("docs", link).unwrap(), "1AbC_defGhIjKlMnOpQrSt");
        assert_eq!(linked("sheets", link), None);
        for bad in ["", "A", "1", "A0", "A1:B2", "a1", "ABCD1"] {
            assert!(!is_cell(bad), "{bad}");
        }
        for app in IDS {
            for tool in tools(app) {
                assert!(matches!(tool.kind, Kind::Reads | Kind::Tells));
            }
        }
    }
}
