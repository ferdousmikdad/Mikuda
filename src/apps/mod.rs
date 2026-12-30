//! The user's own apps, connected by the user: mail, calendar, files and work
//! apps. Off until one is connected. See `safety.md` 12y.

pub mod asks;
pub mod brief;
pub mod files;
pub mod follow;
pub mod google;
pub mod list;
pub mod looks;
pub mod mail;
pub mod mcp;
pub mod office;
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
pub use list::{APPS, App, GROUPS, Sign};
use sign::{Door, Keys, Waiting};
use wire::Wire;

/// Google's own names for the user's project, both pasted once.
const GOOGLE_CLIENT: &str = "google-client";
/// One sign-in for all of Google.
const GOOGLE: &str = "google";
static ALL_OF_GOOGLE: App = App {
    title: "Google",
    ..list::google(GOOGLE, "Google", 0, ("", ""), ("", ""))
};

/// The names of Mikuda's own Google project, put in when the installer is
/// made (`installer/google.json`, which is never committed). Then nobody has
/// to make a project. Google does not count these as secret in a program on
/// the user's computer: a sign-in still needs the user's yes on its page.
fn built_in() -> Option<(String, String)> {
    let pair = (
        option_env!("MIKUDA_GOOGLE_CLIENT")?,
        option_env!("MIKUDA_GOOGLE_SECRET")?,
    );
    (!pair.0.is_empty() && !pair.1.is_empty()).then(|| (pair.0.into(), pair.1.into()))
}

/// Mikuda's name at Slack, put in when the installer is made
/// (`installer/slack.txt`). It is no secret: Slack asks a program on the
/// user's computer for none. Without it Slack is not on the list.
fn slack_name() -> Option<&'static str> {
    let name = if cfg!(test) {
        Some("12.34")
    } else {
        option_env!("MIKUDA_SLACK_CLIENT")
    };
    name.filter(|name| !name.is_empty())
}

/// Slack sends the browser back only to addresses it knows beforehand.
const SLACK_PORTS: [u16; 3] = [47318, 47319, 47320];

fn slack_door(client: &str, change: bool) -> Door {
    let app = APPS.iter().find(|app| app.id == list::SLACK);
    let (reads, more) = app.map_or(("", ""), |app| app.scopes);
    let all = if change {
        format!("{reads} {more}")
    } else {
        reads.to_owned()
    };
    Door {
        page: "https://slack.com/oauth/v2_user/authorize".into(),
        token_url: "https://slack.com/api/oauth.v2.user.access".into(),
        client: client.into(),
        // Slack writes them with commas.
        scopes: all.replace(' ', ","),
        reads_only: !change,
        ..Door::default()
    }
}

/// The two names in the file Google gives, or in what the user pasted.
fn two_names(client: &str, secret: &str) -> (String, String) {
    let whole = [client, secret]
        .iter()
        .find_map(|text| serde_json::from_str::<Value>(text.trim()).ok());
    let part = whole.as_ref().map(|all| &all["installed"]);
    let text = |name: &str| Some(part?[name].as_str()?.trim().to_owned());
    match (text("client_id"), text("client_secret")) {
        (Some(client), Some(secret)) => (client, secret),
        _ => (client.trim().into(), secret.trim().into()),
    }
}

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
    /// Its page, for a browser that did not open.
    page: Option<String>,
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

    /// Every app there is: those of the list, then the user's own.
    pub fn all(&self) -> Vec<&'static App> {
        let here = |app: &&App| app.id != list::SLACK || slack_name().is_some();
        let listed = APPS.iter().filter(here);
        listed.chain(list::own(&*self.system)).collect()
    }

    pub fn app(&self, id: &str) -> Option<&'static App> {
        self.all().into_iter().find(|one| one.id == id)
    }

    pub fn title(&self, id: &str) -> String {
        self.app(id).map_or(id, |app| app.title).to_owned()
    }

    /// The connected apps a request may name.
    pub fn with_tools(&self) -> Vec<&'static App> {
        let on = self.listed("apps");
        let mut all = self.all();
        all.retain(|app| {
            (!app.server.is_empty() || office::is(app.id)) && on.iter().any(|one| one == app.id)
        });
        all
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
        let known = self.all();
        all.retain(|one| one != id && known.iter().any(|app| app.id == one));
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
        self.connected(id)
            && self.listed("apps_change").iter().any(|one| one == id)
            && !self.app(id).is_some_and(|app| app.only_reads)
    }

    pub fn now(&self, id: &str, connected: bool) -> Now {
        let state = self.lock();
        let whole = |one: &str| one == GOOGLE && list::is_google(id);
        if state.signing.is_some_and(|one| one == id || whole(one)) {
            Now::Signing
        } else if let Some((_, why)) = state
            .problem
            .as_ref()
            .filter(|one| one.0 == id || whole(one.0) && !connected)
        {
            Now::Problem(why.clone())
        } else {
            if connected { Now::On } else { Now::Off }
        }
    }

    /// The user's own Google project: its two names.
    pub fn keep_google(&self, client: &str, secret: &str) -> Result<(), String> {
        let (client, secret) = &two_names(client, secret);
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
        self.own_google().or_else(built_in)
    }

    fn own_google(&self) -> Option<(String, String)> {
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
        let app = if id == GOOGLE {
            &ALL_OF_GOOGLE
        } else {
            self.app(id)
                .filter(|app| !list::needs_nothing(app))
                .ok_or("I do not know that app.")?
        };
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
            state.page = None;
            state.problem = None;
        }
        self.stop.store(false, Ordering::Relaxed);
        let us = self.clone();
        thread::spawn(move || {
            let how = us.sign_in(app, change, &|page| {
                us.lock().page = Some(page.to_owned());
                // With no browser the user can still copy the page's address.
                let _ = us.system.open(&Launch::Website(page.to_owned()));
                Ok(())
            });
            let mut state = us.lock();
            state.signing = None;
            state.page = None;
            // Who pressed Cancel knows why.
            let stopped = us.stop.load(Ordering::Relaxed);
            state.problem = how.err().filter(|_| !stopped).map(|why| (app.id, why));
        });
        Ok(())
    }

    fn sign_in(
        &self,
        app: &'static App,
        change: bool,
        open: &dyn Fn(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let waiting = if app.id == list::SLACK {
            Waiting::at(&SLACK_PORTS)?
        } else {
            Waiting::new()?
        };
        let door = match app.sign {
            _ if app.id == list::SLACK => {
                slack_door(slack_name().ok_or("I do not know that app.")?, change)
            }
            Sign::Google => {
                let (client, client_secret) = self.google().ok_or("No Google project yet.")?;
                Door {
                    page: "https://accounts.google.com/o/oauth2/v2/auth".into(),
                    token_url: "https://oauth2.googleapis.com/token".into(),
                    client,
                    client_secret,
                    scopes: self.google_scopes(app, change),
                    resource: String::new(),
                    extra: vec![("access_type", "offline"), ("prompt", "consent")],
                    ..Door::default()
                }
            }
            _ => sign::find_door(&*self.wire, app.server, &waiting.back, change)?,
        };
        open(&waiting.page(&door))?;
        let code = waiting.code(&self.stop)?;
        let keys = waiting.keys(&*self.wire, &door, &code, self.system.calendar())?;
        if app.sign == Sign::Google {
            return self.keep_all_of_google(app, &keys, change);
        }
        self.keep(app, &keys, change)
    }

    /// The parts of Google a sign-in is for. Docs, Sheets and Slides find
    /// files by name through Drive, so it comes with them.
    fn parts_of(&self, app: &App) -> Vec<&'static App> {
        let drive = office::is(app.id) && !self.connected("drive");
        let all = APPS.iter().filter(|one| one.sign == Sign::Google);
        all.filter(|one| app.id == GOOGLE || app.id == one.id || drive && one.id == "drive")
            .collect()
    }

    /// Changing is asked for only where the user switched it on: not for
    /// Drive when it only comes with another.
    fn wants_change(&self, app: &App, part: &App, change: bool) -> bool {
        change && (app.id == GOOGLE || app.id == part.id) || self.may_change(part.id)
    }

    /// What to ask Google for: reading, and changing only where the user
    /// allowed it.
    fn google_scopes(&self, app: &App, change: bool) -> String {
        let mut all = Vec::new();
        for part in self.parts_of(app) {
            all.push(part.scopes.0);
            if self.wants_change(app, part, change) {
                all.push(part.scopes.1);
            }
        }
        all.join(" ")
    }

    /// Each part is on only when the user left its box ticked at Google.
    fn keep_all_of_google(&self, app: &App, keys: &Keys, change: bool) -> Result<(), String> {
        let gave =
            |scope: &str| keys.gave.is_empty() || keys.gave.split(' ').any(|one| one == scope);
        let mut any = false;
        for part in self.parts_of(app) {
            if !gave(part.scopes.0) {
                continue;
            }
            any |= app.id == GOOGLE || app.id == part.id;
            let changes = self.wants_change(app, part, change) && gave(part.scopes.1);
            self.keep(part, keys, changes)?;
        }
        if any {
            Ok(())
        } else {
            Err("Google gave no permission. Sign in again, and tick the boxes there.".into())
        }
    }

    /// The page of the sign-in that waits, once more in the browser.
    pub fn open_again(&self) -> Result<(), String> {
        let page = self.lock().page.clone();
        let page = page.ok_or("No sign-in waits.")?;
        self.system.open(&Launch::Website(page))
    }

    /// An app of the user's own, by its address. It is connected after this.
    pub fn add_own(&self, title: &str, server: &str) -> Result<(), String> {
        list::add_own(&*self.system, title, server).map(drop)
    }

    pub fn drop_own(&self, id: &str) -> Result<(), String> {
        if self.lock().signing.is_some_and(|one| one == id) {
            return Err("Its sign-in still waits in your browser.".into());
        }
        self.disconnect(id)?;
        list::drop_own(&*self.system, id)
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
        self.list("apps_change", app.id, change && !app.only_reads)
    }

    /// A key the user made in the app.
    pub fn connect_with(&self, id: &str, key: &str, change: bool) -> Result<(), String> {
        let app = self
            .app(id)
            .filter(|app| matches!(app.sign, Sign::Key | Sign::Own))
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
        let app = self.app(id).filter(|_| self.connected(id));
        let app = app.ok_or("That app is not connected.")?;
        if on && app.only_reads {
            return Err("Mikuda only looks there. That cannot be changed.".into());
        }
        let less = || Keys::kept(&*self.system, id).is_some_and(|keys| keys.reads_only);
        if on && (app.sign == Sign::Google || less()) {
            return self.connect(id, true);
        }
        self.list("apps_change", id, on)
    }

    pub fn disconnect(&self, id: &str) -> Result<(), String> {
        let app = self.app(id).ok_or("I do not know that app.")?;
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
        let title = self.title(id);
        let not = || format!("{title} is not connected. Connect it in Settings, Apps.");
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
        let server = self.app(id).map_or("", |app| app.server);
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
                    "The sign-in has ended. Connect it again in Settings, Apps.".into()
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

    /// A piece of work in Google Docs, Sheets or Slides.
    pub fn office<'a>(&'a self, id: &'a str, request: &str) -> Result<office::Office<'a>, String> {
        let drive = self.google_for("drive").ok();
        Ok(office::Office::new(
            id,
            self.google_for(id)?,
            drive,
            request,
        ))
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
            id if office::is(id) => {
                if !self.may_change(id) {
                    return Err("That app may only read. Allow changes in Settings.".into());
                }
                self.office(id, "")?.finish(&item.data)
            }
            id if self.app(id).is_some() => {
                if !self.may_change(id) {
                    return Err("That app may only read. Allow changes in Settings.".into());
                }
                let tool = text("tool");
                if mcp::kind(id, tool) == mcp::Kind::Never {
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
            return Err("Gmail may only read. Allow changes in Settings, Apps.".into());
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
        // The settings are read once, not for each of the many apps.
        let (all_on, all_change) = (self.listed("apps"), self.listed("apps_change"));
        let apps: Vec<Value> = self
            .all()
            .into_iter()
            .map(|app| {
                let among = |all: &[String]| all.iter().any(|one| one == app.id);
                let on = among(&all_on);
                let now = self.now(app.id, on);
                json!({
                    "id": app.id,
                    "title": app.title,
                    "group": app.group,
                    "sign": app.sign.word(),
                    "free": list::needs_nothing(app),
                    "server": if app.sign == Sign::Own { app.server } else { "" },
                    "reads": app.reads,
                    "help": !app.help.is_empty(),
                    "changes": app.changes,
                    "looks": app.only_reads,
                    "on": on,
                    "change": on && among(&all_change) && !app.only_reads,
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
        json!({"apps": apps, "groups": GROUPS, "page": self.lock().page, "google": self.has_google(), "google_own": self.own_google().is_some(), "powers": powers, "out": out,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        apps::wire::pretend::{Pretended, json as says},
        pretend::Pretend,
    };

    fn rig(wire: Pretended) -> (Arc<Pretend>, Arc<Pretended>, Arc<Apps>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(dir.path().to_owned());
        let wire = Arc::new(wire);
        let apps = Arc::new(Apps::with(desk.clone(), wire.clone()));
        (desk, wire, apps, dir)
    }

    #[test]
    fn all_of_google_is_one_sign_in_and_only_what_was_ticked_is_on() {
        let (desk, _, apps, _dir) = rig(Pretended::new(|_| says(404, json!({}))));
        let file = r#"{"installed":{"client_id":"12345-a.apps.googleusercontent.com","client_secret":"GOCSPX-12345678"}}"#;
        assert!(apps.keep_google("nonsense", "").is_err());
        apps.keep_google(file, "").unwrap();
        assert_eq!(apps.google().unwrap().1, "GOCSPX-12345678");

        let asked = apps.google_scopes(&ALL_OF_GOOGLE, false);
        assert_eq!(asked.split(' ').count(), 6);
        assert!(asked.split(' ').all(|one| one.ends_with("readonly")));
        // The box of the calendar was not ticked.
        let gave = ["gmail", "drive"].map(|id| apps.app(id).unwrap().scopes.0);
        let keys = Keys {
            access: "good".into(),
            gave: gave.join(" "),
            ..Keys::default()
        };
        apps.keep_all_of_google(&ALL_OF_GOOGLE, &keys, false)
            .unwrap();
        let on = ["gmail", "calendar", "drive"].map(|id| apps.connected(id));
        assert_eq!(on, [true, false, true]);
        assert!(!apps.may_change("gmail"));
        // Signing in again keeps what the user had allowed.
        apps.list("apps_change", "gmail", true).unwrap();
        assert_eq!(
            apps.google_scopes(&ALL_OF_GOOGLE, false).split(' ').count(),
            7
        );
        // Drive comes with Docs, and only for reading.
        apps.disconnect("drive").unwrap();
        let docs = apps.app("docs").unwrap();
        let asked = apps.google_scopes(docs, true);
        assert!(asked.ends_with("/auth/documents") && asked.contains("drive.readonly"));
        assert!(!asked.contains("drive.file"));
        let only_drive = Keys {
            access: "good".into(),
            gave: apps.app("drive").unwrap().scopes.0.into(),
            ..Keys::default()
        };
        assert!(apps.keep_all_of_google(docs, &only_drive, true).is_err());
        assert!(!apps.connected("docs") && !apps.may_change("drive"));
        let none = Keys {
            access: "good".into(),
            gave: "openid".into(),
            ..Keys::default()
        };
        assert!(
            apps.keep_all_of_google(&ALL_OF_GOOGLE, &none, false)
                .is_err()
        );
        assert!(Keys::kept(&*desk, "calendar").is_none());
    }

    #[test]
    fn money_is_only_looked_at_and_changing_may_need_a_new_sign_in() {
        let (desk, wire, apps, _dir) = rig(Pretended::new(|ask| mcp::pretend::server(ask, "")));
        let keys = Keys {
            access: "good".into(),
            reads_only: true,
            ..Keys::default()
        };
        for id in ["stripe", "linear"] {
            apps.keep(apps.app(id).unwrap(), &keys, true).unwrap();
        }
        assert!(apps.may_change("linear") && !apps.may_change("stripe"));
        assert!(apps.let_change("stripe", true).is_err());
        settings::set(&*desk, &[("apps_change", Some("stripe".into()))]).unwrap();
        assert!(
            !apps.may_change("stripe"),
            "also with a changed settings file"
        );
        // Signed in for reading: more goes over the app's own page.
        let before = wire.urls().len();
        let _ = apps.let_change("linear", true);
        for _ in 0..100 {
            if wire.urls().len() > before {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(wire.urls().last().unwrap().contains(".well-known"));
        assert!(!apps.may_change("linear"));
        // Nothing to connect, and nothing that is not there.
        assert!(apps.connect("whatsapp", false).is_err());
        assert!(apps.connect("elsewhere", false).is_err());
    }

    #[test]
    fn slack_is_asked_only_for_reading_and_comes_back_to_a_known_address() {
        let door = slack_door("12.34", false);
        assert!(door.reads_only && door.client_secret.is_empty());
        assert!(door.scopes.split(',').all(|one| !one.contains("write")));
        assert!(slack_door("12.34", true).scopes.ends_with(",chat:write"));

        let (desk, wire, apps, _dir) = rig(Pretended::new(|ask| {
            let sent = String::from_utf8_lossy(&ask.body).into_owned();
            match ask.url.as_str() {
                "https://slack.com/api/oauth.v2.user.access" if sent.contains("code=good") => {
                    assert!(sent.contains("code_verifier=") && !sent.contains("client_secret"));
                    says(
                        200,
                        json!({"ok": true, "access_token": "first", "refresh_token": "old",
                               "expires_in": 43200, "scope": "users:read"}),
                    )
                }
                // Slack says no with a 200.
                "https://slack.com/api/oauth.v2.user.access" => {
                    says(200, json!({"ok": false, "error": "invalid_refresh_token"}))
                }
                "https://mcp.slack.com/mcp" => {
                    says(200, json!({"jsonrpc": "2.0", "id": 1, "result": {}}))
                }
                _ => says(404, json!({})),
            }
        }));
        let slack = apps.app("slack").unwrap();
        let browser = |page: &str| {
            assert!(page.starts_with("https://slack.com/oauth/v2_user/authorize?"));
            let fields = wire::read_query(page.split_once('?').unwrap().1);
            let get = |name: &str| fields.iter().find(|one| one.0 == name).unwrap().1.clone();
            let back = get("redirect_uri");
            let rest = back.strip_prefix("http://localhost:").unwrap();
            let port: u16 = rest.strip_suffix("/connected").unwrap().parse().unwrap();
            assert!(SLACK_PORTS.contains(&port));
            let state = get("state");
            thread::spawn(move || {
                use std::io::{Read, Write};
                let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(
                    stream,
                    "GET /connected?code=good&state={state} HTTP/1.1\r\n\r\n"
                )
                .unwrap();
                let _ = stream.read_to_string(&mut String::new());
            });
            Ok(())
        };
        apps.sign_in(slack, false, &browser).unwrap();
        assert!(apps.connected("slack") && !apps.may_change("slack"));
        assert!(!wire.urls().iter().any(|url| url.contains("well-known")));
        let mut keys = Keys::kept(&*desk, "slack").unwrap();
        assert!(keys.reads_only);
        let why = keys.renew(&*wire, 0, true).unwrap_err();
        assert!(why.contains("Connect it again"), "{why}");
    }

    #[test]
    fn an_own_app_is_connected_with_a_key_and_leaves_nothing_behind() {
        let (desk, _, apps, _dir) = rig(Pretended::new(|ask| mcp::pretend::server(ask, "")));
        apps.add_own("My shop", "https://mcp.shop.example/mcp")
            .unwrap();
        assert!(apps.connect_with("own-1", "good", false).is_err());
        apps.keep(
            apps.app("own-1").unwrap(),
            &Keys {
                access: "good".into(),
                ..Keys::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(apps.with_tools()[0].title, "My shop");
        let ask = asks::in_an_app("find red shirts in My shop", &apps.with_tools());
        assert_eq!(ask, Some(asks::Ask::Work { app: "own-1" }));
        apps.drop_own("own-1").unwrap();
        assert!(apps.app("own-1").is_none() && !apps.any());
        assert!(Keys::kept(&*desk, "own-1").is_none());
    }
}
