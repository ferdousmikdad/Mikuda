//! The user's own apps, connected by the user: mail, calendar, files and work
//! apps. Off until one is connected. See `safety.md` 12y.

pub mod asks;
pub mod brief;
pub mod files;
pub mod follow;
pub mod google;
pub mod mail;
pub mod mcp;
pub mod outbox;
pub mod power;
pub mod sign;
pub mod wire;

use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use serde_json::{Value, json};

use crate::{
    brain::Choice,
    settings,
    system::{Launch, System},
};
use sign::{Door, Keys, Waiting};
use wire::Wire;

/// How an app is signed in to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Its page in the browser, and nothing to make before.
    Browser,
    /// A key the user makes in the app and pastes once.
    Key,
    /// Google's page, with the user's own Google project.
    Google,
}

#[derive(Debug)]
pub struct App {
    pub id: &'static str,
    pub title: &'static str,
    /// Its official server, when it has one.
    pub server: &'static str,
    pub sign: Sign,
    /// Said before it is connected.
    pub reads: &'static str,
    pub changes: &'static str,
    /// Google's words for what may be read, and what more when changing is on.
    scopes: (&'static str, &'static str),
    /// Where a key is made.
    pub help: &'static str,
}

pub const APPS: [App; 7] = [
    App {
        id: "gmail",
        title: "Gmail",
        server: "",
        sign: Sign::Google,
        reads: "Read your mail and say what matters.",
        changes: "Write drafts, and send what you say yes to.",
        scopes: (
            "https://www.googleapis.com/auth/gmail.readonly",
            "https://www.googleapis.com/auth/gmail.compose",
        ),
        help: "",
    },
    App {
        id: "calendar",
        title: "Google Calendar",
        server: "",
        sign: Sign::Google,
        reads: "See what is on your days.",
        changes: "Add entries for you, with a reminder. No guests.",
        scopes: (
            "https://www.googleapis.com/auth/calendar.events.readonly",
            "https://www.googleapis.com/auth/calendar.events",
        ),
        help: "",
    },
    App {
        id: "drive",
        title: "Google Drive and Docs",
        server: "",
        sign: Sign::Google,
        reads: "Find your files and read your documents.",
        changes: "Write new documents. It never changes or deletes yours.",
        scopes: (
            "https://www.googleapis.com/auth/drive.readonly",
            "https://www.googleapis.com/auth/drive.file",
        ),
        help: "",
    },
    App {
        id: "notion",
        title: "Notion",
        server: "https://mcp.notion.com/mcp",
        sign: Sign::Browser,
        reads: "Find and read your pages.",
        changes: "Add pages and change them. Comments wait for your yes.",
        scopes: ("", ""),
        help: "",
    },
    App {
        id: "linear",
        title: "Linear",
        server: "https://mcp.linear.app/mcp",
        sign: Sign::Browser,
        reads: "Find and read issues and projects.",
        changes: "Prepare issues and comments. Each waits for your yes.",
        scopes: ("", ""),
        help: "",
    },
    App {
        id: "github",
        title: "GitHub",
        server: "https://api.githubcopilot.com/mcp/",
        sign: Sign::Key,
        reads: "Find and read issues, pull requests and code.",
        changes: "Prepare issues and comments. Each waits for your yes.",
        scopes: ("", ""),
        help: "https://github.com/settings/personal-access-tokens/new",
    },
    // For apps with no door of their own. The user picks each action there.
    App {
        id: "zapier",
        title: "Zapier, for other apps",
        server: "https://mcp.zapier.com/api/v1/connect",
        sign: Sign::Key,
        reads: "Look things up in the apps you picked at Zapier. What is asked and found goes through Zapier.",
        changes: "Prepare what you ask in those apps. Each waits for your yes.",
        scopes: ("", ""),
        help: "https://mcp.zapier.com",
    },
];

pub fn app(id: &str) -> Option<&'static App> {
    APPS.iter().find(|one| one.id == id)
}

/// Google's own names for the user's project, both pasted once.
const GOOGLE_CLIENT: &str = "google-client";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Now {
    #[default]
    Off,
    /// The browser is open.
    Signing,
    On,
    Problem(String),
}

#[derive(Default)]
struct State {
    /// The app that signs in now, and why the last one failed.
    signing: Option<&'static str>,
    problem: Option<(&'static str, String)>,
}

pub struct Apps {
    system: Arc<dyn System>,
    wire: Arc<dyn Wire>,
    state: Mutex<State>,
    stop: Arc<AtomicBool>,
    pub powers: power::Powers,
    pub outbox: outbox::Outbox,
    pub follow: follow::Follow,
}

impl Apps {
    pub fn new(system: Arc<dyn System>) -> Self {
        Self::with(system, Arc::new(wire::Internet))
    }

    pub fn with(system: Arc<dyn System>, wire: Arc<dyn Wire>) -> Self {
        Self {
            powers: power::Powers::new(&*system),
            outbox: outbox::Outbox::new(&*system),
            follow: follow::Follow::new(&*system),
            system,
            wire,
            state: Mutex::default(),
            stop: Arc::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The apps that are connected, as the settings say: the safe store is
    /// not asked each time.
    fn listed(&self, which: &str) -> Vec<String> {
        settings::get(&*self.system, which)
            .map(|text| text.split(',').map(str::to_owned).collect())
            .unwrap_or_default()
    }

    fn list(&self, which: &str, id: &str, on: bool) -> Result<(), String> {
        let mut all = self.listed(which);
        all.retain(|one| one != id && app(one).is_some());
        if on {
            all.push(id.into());
        }
        let text = (!all.is_empty()).then(|| all.join(","));
        settings::set(&*self.system, &[(which, text)])
    }

    pub fn connected(&self, id: &str) -> bool {
        self.listed("apps").iter().any(|one| one == id)
    }

    pub fn any(&self) -> bool {
        !self.listed("apps").is_empty()
    }

    pub fn may_change(&self, id: &str) -> bool {
        self.connected(id) && self.listed("apps_change").iter().any(|one| one == id)
    }

    pub fn now(&self, id: &str) -> Now {
        let state = self.lock();
        if state.signing.is_some_and(|one| one == id) {
            Now::Signing
        } else if let Some((_, why)) = state.problem.as_ref().filter(|one| one.0 == id) {
            Now::Problem(why.clone())
        } else {
            drop(state);
            if self.connected(id) {
                Now::On
            } else {
                Now::Off
            }
        }
    }

    /// The user's own Google project: its two names.
    pub fn keep_google(&self, client: &str, secret: &str) -> Result<(), String> {
        let (client, secret) = (client.trim(), secret.trim());
        let plain = |text: &str| {
            (8..300).contains(&text.len()) && text.chars().all(|c| c.is_ascii_graphic())
        };
        if !client.ends_with(".apps.googleusercontent.com") || !plain(client) || !plain(secret) {
            return Err("That does not look like the two names Google gives.".into());
        }
        let both = json!({"client": client, "secret": secret}).to_string();
        self.system.keep_secret(GOOGLE_CLIENT, Some(&both))
    }

    fn google(&self) -> Option<(String, String)> {
        let both: Value = serde_json::from_str(&self.system.secret(GOOGLE_CLIENT)?).ok()?;
        let text = |name: &str| Some(both[name].as_str()?.to_owned());
        Some((text("client")?, text("secret")?))
    }

    pub fn has_google(&self) -> bool {
        self.google().is_some()
    }

    /// Open the app's own page and wait for the user there, beside
    /// everything else. A real click began it.
    pub fn connect(self: &Arc<Self>, id: &str, change: bool) -> Result<(), String> {
        let app = app(id).ok_or("I do not know that app.")?;
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        if app.sign == Sign::Key {
            return Err("This app needs a key: paste it below.".into());
        }
        if app.sign == Sign::Google && !self.has_google() {
            return Err("First the two names of your Google project.".into());
        }
        {
            let mut state = self.lock();
            if state.signing.is_some() {
                return Err("Another sign-in waits in your browser.".into());
            }
            state.signing = Some(app.id);
            state.problem = None;
        }
        self.stop.store(false, Ordering::Relaxed);
        let us = self.clone();
        thread::spawn(move || {
            let how = us.sign_in(app, change, &|page| {
                us.system.open(&Launch::Website(page.to_owned()))
            });
            let mut state = us.lock();
            state.signing = None;
            state.problem = how.err().map(|why| (app.id, why));
        });
        Ok(())
    }

    fn sign_in(
        &self,
        app: &'static App,
        change: bool,
        open: &dyn Fn(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let waiting = Waiting::new()?;
        let door = match app.sign {
            Sign::Google => {
                let (client, client_secret) = self.google().ok_or("No Google project yet.")?;
                Door {
                    page: "https://accounts.google.com/o/oauth2/v2/auth".into(),
                    token_url: "https://oauth2.googleapis.com/token".into(),
                    client,
                    client_secret,
                    scopes: if change {
                        format!("{} {}", app.scopes.0, app.scopes.1)
                    } else {
                        app.scopes.0.into()
                    },
                    resource: String::new(),
                    extra: vec![("access_type", "offline"), ("prompt", "consent")],
                }
            }
            _ => sign::find_door(&*self.wire, app.server, &waiting.back)?,
        };
        open(&waiting.page(&door))?;
        let code = waiting.code(&self.stop)?;
        let keys = waiting.keys(&*self.wire, &door, &code, self.system.calendar())?;
        self.keep(app, &keys, change)
    }

    /// Kept, and only then on. It is tried first.
    fn keep(&self, app: &'static App, keys: &Keys, change: bool) -> Result<(), String> {
        if !app.server.is_empty() {
            mcp::Talk::new(&*self.wire, app.server, &keys.access).map_err(|why| {
                if why == mcp::SIGNED_OUT {
                    format!("{} does not accept that key.", app.title)
                } else {
                    why
                }
            })?;
        }
        keys.keep(&*self.system, app.id)?;
        self.list("apps", app.id, true)?;
        self.list("apps_change", app.id, change)
    }

    /// A key the user made in the app.
    pub fn connect_with(&self, id: &str, key: &str, change: bool) -> Result<(), String> {
        let app = app(id)
            .filter(|app| app.sign == Sign::Key)
            .ok_or("That app needs no key.")?;
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let key = key.trim();
        if !(20..400).contains(&key.len()) || !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err("That does not look like a key.".into());
        }
        self.lock().problem = None;
        let keys = Keys {
            access: key.into(),
            ..Keys::default()
        };
        self.keep(app, &keys, change)
    }

    /// Stop waiting for the browser.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Changing on or off. For Google more needs a new sign-in, as Google
    /// itself must allow it.
    pub fn let_change(self: &Arc<Self>, id: &str, on: bool) -> Result<(), String> {
        let app = app(id).filter(|_| self.connected(id));
        let app = app.ok_or("That app is not connected.")?;
        if on && app.sign == Sign::Google {
            return self.connect(id, true);
        }
        self.list("apps_change", id, on)
    }

    pub fn disconnect(&self, id: &str) -> Result<(), String> {
        let app = app(id).ok_or("I do not know that app.")?;
        // Off first: with a store that fails, it is not used any more.
        self.list("apps", app.id, false)?;
        self.list("apps_change", app.id, false)?;
        let _ = self.powers.end(Some(app.id));
        if app.id == "gmail" {
            self.follow.clear();
        }
        self.lock().problem = None;
        Keys::forget(&*self.system, app.id)
    }

    /// The key of an app, renewed when it is old.
    fn token(&self, id: &str, anyway: bool) -> Result<String, String> {
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let title = app(id).map_or(id, |app| app.title);
        let not = || format!("{title} is not connected. Connect it in Settings, Connections.");
        if !self.connected(id) {
            return Err(not());
        }
        let mut keys = Keys::kept(&*self.system, id).ok_or_else(not)?;
        if keys.renew(&*self.wire, self.system.calendar(), anyway)? {
            keys.keep(&*self.system, id)?;
        }
        Ok(keys.access)
    }

    /// Do something with an app's official server. A key that ended in the
    /// middle is renewed once.
    pub fn talk<T>(
        &self,
        id: &str,
        what: impl Fn(&mut mcp::Talk) -> Result<T, String>,
    ) -> Result<T, String> {
        let server = app(id).map_or("", |app| app.server);
        if server.is_empty() {
            return Err("That app has no such door.".into());
        }
        let once = |anyway: bool| {
            let token = self.token(id, anyway)?;
            what(&mut mcp::Talk::new(&*self.wire, server, &token)?)
        };
        match once(false) {
            Err(why) if why == mcp::SIGNED_OUT => once(true).map_err(|why| {
                if why == mcp::SIGNED_OUT {
                    "The sign-in has ended. Connect it again in Settings, Connections.".into()
                } else {
                    why
                }
            }),
            other => other,
        }
    }

    pub fn google_for(&self, id: &str) -> Result<google::Google<'_>, String> {
        Ok(google::Google::new(&*self.wire, self.token(id, false)?))
    }

    /// Send one that waits. A real click, or a power, came before this.
    pub fn send(&self, id: &str) -> Result<outbox::Item, String> {
        let item = self.outbox.take(id)?;
        let how = self.send_now(&item);
        self.outbox.ended(id, how.clone());
        how.map(|()| item)
    }

    fn send_now(&self, item: &outbox::Item) -> Result<(), String> {
        let text = |name: &str| item.data[name].as_str().unwrap_or_default();
        match item.app.as_str() {
            "gmail" => {
                if !self.may_change("gmail") {
                    return Err("Gmail may only read. Allow changes in Settings.".into());
                }
                let file = match text("file") {
                    "" => None,
                    file => Some(self.google_for("drive")?.fetch(file)?),
                };
                self.google_for("gmail")?.send(
                    text("to"),
                    text("subject"),
                    text("body"),
                    text("thread"),
                    file.as_ref(),
                )
            }
            "whatsapp" => {
                // WhatsApp's own way in: the chat opens with the words in it,
                // and the user presses Send there.
                let page = files::whatsapp(text("phone"), text("body"))?;
                self.system.open(&Launch::Website(page))
            }
            id if app(id).is_some() => {
                if !self.may_change(id) {
                    return Err("That app may only read. Allow changes in Settings.".into());
                }
                let tool = text("tool");
                if mcp::kind(id, tool) != mcp::Kind::Tells {
                    return Err("That step is not one I may do.".into());
                }
                self.talk(id, |talk| talk.call(tool, &item.data["with"]).map(drop))
            }
            _ => Err("I do not know that app.".into()),
        }
    }

    /// A friendly question after a mail that got no answer, or about what was
    /// promised. It only waits: the user reads it, changes it and sends it.
    pub fn reminder(&self, id: &str, day: i64) -> Result<outbox::Item, String> {
        let one = self.follow.find(id).ok_or("That is gone.")?;
        if !self.may_change("gmail") {
            return Err("Gmail may only read. Allow changes in Settings, Connections.".into());
        }
        let bangla = crate::instant::bangla::is_bangla(&format!("{} {}", one.subject, one.words));
        let who = &one.who;
        let body = match (one.about, bangla) {
            (follow::About::NoAnswer, false) => format!(
                "Hi {who},\n\nDid you have time to look at my mail \"{}\"? I am waiting for \
                 your answer.\n\nThank you.",
                one.subject
            ),
            (follow::About::NoAnswer, true) => format!(
                "{who},\n\nআমার \"{}\" মেইলটা কি দেখার সময় হয়েছে? আপনার উত্তরের অপেক্ষায় আছি।\n\nধন্যবাদ।",
                one.subject
            ),
            (follow::About::Promise, false) => {
                format!("Hi {who},\n\nI wrote: \"{}\". [ ]\n\nThank you.", one.words)
            }
            (follow::About::Promise, true) => {
                format!("{who},\n\nআমি লিখেছিলাম: \"{}\"। [ ]\n\nধন্যবাদ।", one.words)
            }
        };
        let data = json!({"to": one.address, "subject": format!("Re: {}", one.subject),
                          "body": body, "thread": one.thread(), "file": "", "file_name": ""});
        let to = format!("{who} <{}>", one.address);
        self.outbox.put("gmail", (&to, ""), &body, data, day)
    }

    /// For the settings page. Never a key.
    pub fn view(&self) -> Value {
        let apps: Vec<Value> = APPS
            .iter()
            .map(|app| {
                let now = self.now(app.id);
                json!({
                    "id": app.id,
                    "title": app.title,
                    "sign": match app.sign {
                        Sign::Browser => "browser",
                        Sign::Key => "key",
                        Sign::Google => "google",
                    },
                    "reads": app.reads,
                    "help": !app.help.is_empty(),
                    "changes": app.changes,
                    "on": self.connected(app.id),
                    "change": self.may_change(app.id),
                    "signing": now == Now::Signing,
                    "problem": match now { Now::Problem(why) => Some(why), _ => None },
                })
            })
            .collect();
        let powers: Vec<Value> = self
            .powers
            .all()
            .into_iter()
            .map(|one| json!({"app": one.app, "people": one.people, "a_day": one.a_day}))
            .collect();
        let out: Vec<Value> = self
            .outbox
            .all()
            .iter()
            .map(crate::window::apps::shown)
            .collect();
        json!({"apps": apps, "google": self.has_google(), "powers": powers, "out": out,
               "private": settings::private(&*self.system)})
    }
}

/// Whether this brain may read mail, calendar and files (`safety.md` 12y, 8).
pub fn may_read(system: &dyn System, choice: &Choice) -> Result<(), String> {
    if !choice.cloud() {
        return Ok(());
    }
    if settings::private(system) {
        return Err(settings::PRIVATE.into());
    }
    // Also when another service passes it on to DeepSeek.
    if choice.written().to_lowercase().contains("deepseek") {
        return Err(NOT_DEEPSEEK.into());
    }
    Ok(())
}

const NOT_DEEPSEEK: &str = "I do not give your mail, calendar or files to DeepSeek. Choose \
                            another AI for this.";
