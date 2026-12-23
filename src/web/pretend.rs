//! A pretend add-on with a pretend page, for tests. No Chrome, no window and
//! no network.

use std::sync::{Arc, Mutex, MutexGuard};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use super::Web;

/// Something on the pretend page.
#[derive(Clone)]
pub struct Part {
    pub kind: &'static str,
    pub names: Vec<String>,
    pub at: (i32, i32, i32, i32),
    /// Its type, names and labels, as the page writes them.
    pub hints: String,
    pub address: Option<String>,
    pub frame: bool,
}

pub fn part(kind: &'static str, name: &str, at: (i32, i32, i32, i32)) -> Part {
    Part {
        kind,
        names: vec![name.to_string()],
        at,
        hints: "type=text".into(),
        address: None,
        frame: false,
    }
}

pub struct Chrome {
    pub open: bool,
    pub front: bool,
    pub url: String,
    pub title: String,
    pub parts: Vec<Part>,
    /// The part that has the keyboard.
    pub focus: Option<usize>,
    pub shade: u8,
    pub said: Vec<Value>,
    /// The words of a page by its address, and where a search leads.
    pub words: std::collections::HashMap<String, String>,
    pub results: Vec<String>,
    /// Everything that was asked, in order.
    pub asked: Vec<Value>,
    /// Only what changes something.
    pub done: Vec<Value>,
    /// Never answers this one.
    pub hangs_at: Option<&'static str>,
    /// Answers this one with words nobody knows, after doing it.
    pub breaks_at: Option<&'static str>,
    /// Runs when this is asked, before it is done.
    #[allow(clippy::type_complexity)]
    pub when: Option<(&'static str, Box<dyn FnOnce(&mut Chrome) + Send>)>,
    work: u64,
}

pub struct AddOn {
    pub web: Arc<Web>,
    chrome: Mutex<Chrome>,
    pub line: Mutex<u64>,
}

impl AddOn {
    /// Connected, with a page open that has these parts.
    pub fn new(web: &Arc<Web>, parts: Vec<Part>) -> Arc<Self> {
        let add_on = Arc::new(Self {
            web: web.clone(),
            chrome: Mutex::new(Chrome {
                open: true,
                front: false,
                url: "https://mail.example.com/inbox".into(),
                title: "Example".into(),
                parts,
                focus: None,
                shade: 100,
                said: Vec::new(),
                words: Default::default(),
                results: Vec::new(),
                asked: Vec::new(),
                done: Vec::new(),
                hangs_at: None,
                breaks_at: None,
                when: None,
                work: 0,
            }),
            line: Mutex::new(0),
        });
        add_on.come_in();
        add_on
    }

    pub fn come_in(self: &Arc<Self>) {
        let us = self.clone();
        *self.line.lock().unwrap() = self.web.join(move |message| us.hear(message)).unwrap();
    }

    pub fn chrome(&self) -> MutexGuard<'_, Chrome> {
        self.chrome.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What it was asked to do, without looking.
    pub fn did(&self) -> Vec<String> {
        self.chrome()
            .done
            .iter()
            .map(|one| one["do"].as_str().unwrap().to_string())
            .collect()
    }

    /// The add-on tells something about its window.
    pub fn news(&self, what: &str) {
        let work = self.chrome().work;
        self.web.heard(json!({"news": what, "work": work}));
    }

    fn hear(&self, message: Value) {
        let mut chrome = self.chrome();
        let what = message["do"].as_str().unwrap().to_string();
        chrome.asked.push(message.clone());
        if chrome.when.as_ref().is_some_and(|(at, _)| *at == what)
            && let Some((_, then)) = chrome.when.take()
        {
            then(&mut chrome);
        }
        if chrome.hangs_at.is_some_and(|at| at == what) || what == "end" {
            return;
        }
        let mut answer = json!({"number": message["number"]});
        match chrome.answer(&what, &message) {
            Ok(_) if chrome.breaks_at.is_some_and(|at| at == what) => {
                answer["no"] = "Detached while handling command.".into();
            }
            Ok(done) => answer["ok"] = done,
            Err(why) => answer["no"] = why.into(),
        }
        drop(chrome);
        self.web.heard(answer);
    }
}

impl Chrome {
    fn found(&self, at: Option<usize>) -> Value {
        let Some(part) = at.map(|at| &self.parts[at]) else {
            return json!({"names": [], "kind": null, "frame": false, "field": false,
                          "file": false, "top": true, "hints": ""});
        };
        json!({
            "names": part.names, "kind": part.kind, "address": part.address, "frame": part.frame,
            "field": part.kind == "field", "file": part.kind == "file", "top": false,
            "hints": part.hints,
        })
    }

    fn at(&self, message: &Value) -> Option<usize> {
        let (x, y) = (message["x"].as_i64()? as i32, message["y"].as_i64()? as i32);
        self.parts.iter().position(|part| {
            let (left, top, width, height) = part.at;
            x >= left && y >= top && x < left + width && y < top + height
        })
    }

    fn answer(&mut self, what: &str, message: &Value) -> Result<Value, String> {
        if what == "begin" {
            self.work = message["work"].as_u64().unwrap();
            return Ok(json!({"open": self.open, "front": self.front}));
        }
        if message["work"].as_u64() != Some(self.work) {
            return Err("over".into());
        }
        if what == "open" {
            self.open = true;
            self.url = message["url"].as_str().unwrap().into();
            self.done.push(message.clone());
            return Ok(json!({}));
        }
        if !self.open {
            return Err("none".into());
        }
        let changed = |now: Value, chrome: &Self| {
            message["url"].as_str() != Some(&chrome.url) || message["found"] != now
        };
        match what {
            "see" => {
                let things: Vec<Value> = self
                    .parts
                    .iter()
                    .map(|part| {
                        json!({
                            "kind": part.kind, "name": part.names.first(),
                            "address": part.address, "x": part.at.0, "y": part.at.1,
                            "w": part.at.2, "h": part.at.3,
                        })
                    })
                    .collect();
                return Ok(json!({
                    "url": self.url, "title": self.title, "width": 1000, "height": 800,
                    "said": std::mem::take(&mut self.said), "things": things,
                    "picture": message["longest"].is_number()
                        .then(|| BASE64_STANDARD.encode([0xFF, 0xD8, 0xFF])),
                }));
            }
            "read" => {
                let search = self.url.contains("duckduckgo");
                return Ok(json!({
                    "url": self.url, "title": self.title,
                    "words": self.words.get(&self.url),
                    "results": if search { self.results.clone() } else { Vec::new() },
                }));
            }
            "exact" => {
                let shade = self.shade;
                let picture = image::RgbaImage::from_pixel(20, 10, image::Rgba([shade; 4]));
                let mut file = std::io::Cursor::new(Vec::new());
                picture
                    .write_to(&mut file, image::ImageFormat::Png)
                    .unwrap();
                let file = BASE64_STANDARD.encode(file.into_inner());
                return Ok(json!({"url": self.url, "picture": file}));
            }
            "at" => return Ok(json!({"url": self.url, "found": self.found(self.at(message))})),
            "focus" => return Ok(json!({"url": self.url, "found": self.found(self.focus)})),
            "click" => {
                let at = self.at(message);
                if changed(self.found(at), self) {
                    return Err("changed".into());
                }
                self.focus = at.filter(|at| self.parts[*at].kind == "field");
            }
            "type" | "key" if changed(self.found(self.focus), self) => {
                return Err("changed".into());
            }
            "type" | "key" | "scroll" | "hover" | "history" | "reload" => {}
            _ => return Err("unknown".into()),
        }
        self.done.push(message.clone());
        Ok(json!({}))
    }
}
