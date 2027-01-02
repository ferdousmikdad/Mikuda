//! The user's own cloud and phone: off until the user sets it up
//! (`safety.md` 12z). The program that runs there is `cloud/worker.js`.

pub mod bridge;
pub mod deploy;
pub mod files;
pub mod host;
mod ring;
pub mod screen;

use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    apps::wire::{self, Ask, Wire},
    brain::link::{self, Service},
    keys::{self, Key},
    settings,
    system::System,
};
use deploy::Account;

/// The address of the cloud, when there is one.
pub const ON: &str = "cloud";
/// "false" when the chat is not shared.
pub const CHATS: &str = "cloud_chats";
/// "true" when jobs from the phone that need this computer begin by
/// themselves while nobody uses it.
pub const PHONE_JOBS: &str = "cloud_phone_jobs";
/// "true" when the linked phone may see this screen.
pub const SCREEN: &str = "cloud_screen";
/// Whether it may also be the user's mouse and keyboard here (12zh).
pub const CONTROL: &str = "cloud_control";
/// The same two, for the user's other computers (12zk).
pub const PC_SCREEN: &str = "cloud_pc_screen";
pub const PC_CONTROL: &str = "cloud_pc_control";
/// The AIs there, with commas.
const THERE: &str = "cloud_ais";
/// AI answers a day until the user says otherwise.
const A_DAY: u32 = 100;
const SECRET: &str = "own-cloud";
/// A new address needs a moment until the whole internet knows it.
const FIRST_LOOKS: u32 = 40;

/// An AI that can work in the cloud, with a key the user has here already.
pub struct Ai {
    pub id: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    /// When the user connected no model of it in Settings, Brain. Empty: one
    /// must be connected first.
    pub model: &'static str,
    pub service: Option<Service>,
    pub form: &'static str,
    pub key: Key,
}

pub const AIS: [Ai; 5] = [
    Ai {
        id: "DEEPSEEK",
        title: "DeepSeek",
        url: "https://api.deepseek.com/chat/completions",
        model: "deepseek-flash",
        service: Some(Service::DeepSeek),
        form: "openai",
        key: Key::DeepSeek,
    },
    Ai {
        id: "OPENROUTER",
        title: "OpenRouter",
        url: "https://openrouter.ai/api/v1/chat/completions",
        model: "openrouter/auto",
        service: Some(Service::OpenRouter),
        form: "openai",
        key: Key::OpenRouter,
    },
    Ai {
        id: "CLAUDE",
        title: "Claude",
        url: "https://api.anthropic.com/v1/messages",
        model: "claude-haiku-5-5",
        service: None,
        form: "claude",
        key: Key::Claude,
    },
    Ai {
        id: "OPENAI",
        title: "ChatGPT",
        url: "https://api.openai.com/v1/chat/completions",
        model: "",
        service: Some(Service::OpenAi),
        form: "gpt",
        key: Key::OpenAi,
    },
    Ai {
        id: "GEMINI",
        title: "Gemini",
        url: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        model: "gemini-flash-latest",
        service: Some(Service::Gemini),
        form: "openai",
        key: Key::Gemini,
    },
];

impl Ai {
    /// The model the user connected, else the usual small one.
    pub fn model(&self, system: &dyn System) -> String {
        link::kept(system)
            .into_iter()
            .find(|link| Some(link.service) == self.service)
            .map_or_else(|| self.model.into(), |link| link.model)
    }

    /// Whether it can work there: its key is here, and a model is known.
    fn ready(&self, system: &dyn System) -> bool {
        keys::found(system, self.key).is_some() && !self.model(system).is_empty()
    }
}

/// That many bytes nobody can guess, as letters.
pub fn random(count: usize) -> String {
    let mut bytes = vec![0; count];
    if getrandom::fill(&mut bytes).is_err() {
        return String::new();
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn mark(text: &str) -> String {
    let sum = Sha256::digest(text.as_bytes());
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Default)]
struct State {
    /// What the page shows while it is set up.
    doing: bool,
    problem: String,
    /// The last word from the cloud.
    now: Value,
    devices: Value,
    /// Another computer that asks to come in, with its number.
    asks: Value,
    host: host::Host,
    /// This computer's name in the cloud, and the computers there.
    me: String,
    computers: Vec<bridge::Computer>,
    joining: Option<bridge::Joining>,
    turns: u32,
    /// The half of the typed line that the cloud does not see, and the code.
    offered: Option<(String, String)>,
    /// A device was removed and the new keys are not there yet: its lock.
    turn_due: Option<String>,
    /// Removed from another computer, and whether it was at work for it.
    left: Option<bool>,
}

pub struct Cloud {
    system: Arc<dyn System>,
    wire: Arc<dyn Wire>,
    state: Mutex<State>,
    /// A phone sees this screen now.
    seen: AtomicBool,
    /// The name of the computer that does. `None`: the phone.
    seen_by: Mutex<Option<String>>,
    pub visits: screen::visit::Visits,
    /// One change of the keys at a time.
    rings: Mutex<()>,
    pub files: files::Desk,
}

impl Cloud {
    pub fn new(system: Arc<dyn System>) -> Self {
        Self::with(system, Arc::new(wire::Internet))
    }

    pub fn with(system: Arc<dyn System>, wire: Arc<dyn Wire>) -> Self {
        let host = host::Host::new(&*system);
        Self {
            system,
            wire,
            state: Mutex::new(State {
                host,
                ..State::default()
            }),
            seen: AtomicBool::new(false),
            seen_by: Mutex::default(),
            visits: screen::visit::Visits::default(),
            rings: Mutex::default(),
            files: files::Desk::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn address(&self) -> Option<String> {
        settings::get(&*self.system, ON).filter(|url| url.starts_with("https://"))
    }

    pub fn is_on(&self) -> bool {
        self.address().is_some()
    }

    /// The two keys: this computer's own, and the account's.
    fn keys(&self) -> Option<(String, String)> {
        let kept: Value = serde_json::from_str(&self.system.secret(SECRET)?).ok()?;
        Some((
            kept["owner"].as_str()?.into(),
            kept["token"].as_str().unwrap_or_default().into(),
        ))
    }

    /// One word with the cloud: with a body it is told, without it is asked.
    fn call(&self, what: &str, body: Option<Value>) -> Result<Value, String> {
        let address = self.address().ok_or("There is no cloud yet.")?;
        let (owner, _) = self
            .keys()
            .ok_or("The key of your cloud is gone. Set it up again.")?;
        let url = format!("{address}/{what}");
        let ask = match body {
            Some(body) => Ask::json(url, &body),
            None => Ask::get(url),
        };
        let reply = self
            .wire
            .send(&ask.signed(&owner))
            .map_err(|_| "Your cloud did not answer. Is the internet on?")?;
        let body = reply.json().unwrap_or_default();
        if reply.ok() {
            return Ok(body);
        }
        if reply.status == 401 && body["removed"] == true {
            self.was_removed();
            return Err(bridge::REMOVED.into());
        }
        let why = body["why"]
            .as_str()
            .unwrap_or("Your cloud does not answer well just now.");
        Err(why.chars().filter(|c| !c.is_control()).take(200).collect())
    }

    // ---- Setting it up ----

    /// Put it into the user's account, beside everything else. `again` takes
    /// over one that is there, with what it keeps.
    pub fn begin(self: &Arc<Self>, token: &str, ai: &str, again: bool) -> Result<(), String> {
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let mut state = self.lock();
        if state.doing {
            return Err("I am at it already.".into());
        }
        (state.doing, state.problem) = (true, String::new());
        drop(state);
        let (cloud, token, ai) = (self.clone(), token.trim().to_owned(), ai.to_owned());
        std::thread::spawn(move || {
            let done = cloud.set_up(&token, &ai, again);
            let mut state = cloud.lock();
            state.doing = false;
            state.problem = done.err().unwrap_or_default();
        });
        Ok(())
    }

    fn set_up(&self, token: &str, ai: &str, again: bool) -> Result<(), String> {
        let account = Account::new(&*self.wire, token)?;
        let there = account.there()?;
        if there && !again {
            return Err(deploy::THERE.into());
        }
        // This computer is in a bridge and takes the care of its cloud: not
        // of another one.
        let before = self.system.secret(SECRET).filter(|_| self.is_on());
        if before.is_some() && !there {
            return Err("Your cloud is not in that Cloudflare account.".into());
        }
        let owner = random(32);
        if owner.len() != 64 {
            return Err("This computer could not make a key.".into());
        }
        let chosen = AIS
            .iter()
            .find(|one| one.id == ai && one.ready(&*self.system));
        let key = chosen.and_then(|one| keys::get(&*self.system, one.key));
        let ais: Vec<&str> = chosen
            .filter(|_| key.is_some())
            .map(|one| one.id)
            .into_iter()
            .collect();
        let secret = ais
            .first()
            .copied()
            .zip(key.as_ref().map(|key| key.reveal()));
        // Kept before it is used, so nothing there is ever without its key.
        let kept = json!({"owner": owner, "token": token});
        self.system.keep_secret(SECRET, Some(&kept.to_string()))?;
        if let Err(why) = account.put(!there, &mark(&owner), &self.listed(&ais), secret) {
            // Nothing changed there, so the key from before is still right.
            self.system.keep_secret(SECRET, before.as_deref())?;
            return Err(why);
        }
        let address = account.open()?;
        for look in 0.. {
            let reply = self.wire.send(&Ask::get(format!("{address}/hello")));
            let here = reply.is_ok_and(|reply| {
                reply.ok() && reply.json().is_some_and(|body| body["mikuda"].is_u64())
            });
            if here {
                break;
            }
            if look >= FIRST_LOOKS {
                return Err(
                    "It is there, but it does not answer yet. Try again in some minutes, \
                            with \"Use the one that is there\"."
                        .into(),
                );
            }
            self.system.sleep(Duration::from_secs(3));
        }
        let mut state = self.lock();
        state.host = host::Host::default();
        state.me = bridge::FIRST.into();
        drop(state);
        settings::set(
            &*self.system,
            &[(ON, Some(address)), (THERE, Some(ais.join(",")))],
        )?;
        self.call("limit", Some(json!({"a_day": A_DAY})))?;
        // The place it had before as one of several.
        let old: Value = before
            .and_then(|kept| serde_json::from_str(&kept).ok())
            .unwrap_or_default();
        if let Some(id) = old["id"].as_str() {
            self.call("devices/drop", Some(json!({ "id": id })))?;
        }
        Ok(())
    }

    /// Another AI works there too, with the key that is here.
    pub fn add_ai(&self, id: &str) -> Result<(), String> {
        let one = AIS
            .iter()
            .find(|one| one.id == id)
            .ok_or("I do not know that AI.")?;
        let key =
            keys::get(&*self.system, one.key).ok_or("Add its key in Settings, Brain first.")?;
        if one.model(&*self.system).is_empty() {
            return Err("Connect a model of it in Settings, Brain first.".into());
        }
        let (owner, token) = self.keys().ok_or("There is no cloud yet.")?;
        let mut all = self.ais();
        all.retain(|ai| *ai != one.id);
        // The newest is the first choice.
        all.insert(0, one.id);
        let account = Account::new(&*self.wire, &token)?;
        account.put(
            false,
            &mark(&owner),
            &self.listed(&all),
            Some((one.id, key.reveal())),
        )?;
        settings::set(&*self.system, &[(THERE, Some(all.join(",")))])
    }

    /// The newest program in place of the one that is there. What it keeps,
    /// its keys and the phones stay.
    pub fn renew(&self) -> Result<(), String> {
        let (owner, token) = self.keys().ok_or("There is no cloud yet.")?;
        let account = Account::new(&*self.wire, &token)?;
        account.put(false, &mark(&owner), &self.listed(&self.ais()), None)?;
        self.look();
        Ok(())
    }

    /// The AIs as the cloud needs them, the first choice first.
    fn listed(&self, ids: &[&str]) -> Value {
        let known = |id: &&str| AIS.iter().find(|one| one.id == *id);
        ids.iter()
            .filter_map(known)
            .map(|ai| {
                json!({"id": ai.id, "name": ai.title, "url": ai.url, "form": ai.form,
                       "model": ai.model(&*self.system)})
            })
            .collect()
    }

    fn ais(&self) -> Vec<&'static str> {
        let text = settings::get(&*self.system, THERE).unwrap_or_default();
        let known = |id: &str| AIS.iter().find(|one| one.id == id).map(|one| one.id);
        text.split(',').filter_map(known).collect()
    }

    /// All of it there goes, after a real click.
    pub fn remove(&self) -> Result<(), String> {
        let (_, token) = self.keys().ok_or("There is no cloud yet.")?;
        // Both, so that nothing is left if the second one fails.
        let wiped = self.call("wipe", Some(json!({})));
        let gone = Account::new(&*self.wire, &token).and_then(|account| account.remove());
        if gone.is_err() && wiped.is_err() {
            return gone;
        }
        let left = gone.is_err();
        self.forget_all()?;
        if left {
            return Err(
                "All that was kept there is deleted. The empty program is still in your \
                        Cloudflare account: delete \"mikuda-home\" there."
                    .into(),
            );
        }
        Ok(())
    }

    /// Nothing of the cloud stays on this computer, but what it shared.
    fn forget_all(&self) -> Result<(), String> {
        host::Host::forget(&*self.system);
        let mut state = self.lock();
        state.host = host::Host::default();
        (state.now, state.devices, state.asks) = Default::default();
        state.me.clear();
        state.computers.clear();
        drop(state);
        settings::set(
            &*self.system,
            &[
                (ON, None),
                (THERE, None),
                (PHONE_JOBS, None),
                (SCREEN, None),
                (CONTROL, None),
                (PC_SCREEN, None),
                (PC_CONTROL, None),
                (files::SHARE, None),
                (files::FULL, None),
            ],
        )?;
        self.system.keep_secret(SECRET, None)?;
        ring::keep(&*self.system, None)?;
        self.files.forget(&*self.system);
        screen::forget(&*self.system, None)
    }

    /// The computer that sees this screen now, when it is not the phone.
    pub fn seen_by(&self) -> Option<String> {
        let by = self.seen_by.lock().unwrap_or_else(|e| e.into_inner());
        by.clone().filter(|_| self.seen())
    }

    /// Whether a phone or another computer sees this screen now.
    pub fn seen(&self) -> bool {
        self.seen.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub fn pretend_seen(&self, on: bool) {
        self.seen.store(on, Ordering::Relaxed);
    }

    // ---- Devices ----

    /// A code for one phone, once and for 10 minutes, as a picture too.
    pub fn link(&self) -> Result<Value, String> {
        // The key of the live screen and of files goes only through this
        // picture, from screen to camera. The cloud gets its name, never it.
        let key = screen::new_key(&*self.system)?;
        let lock = json!({"lock": screen::name_of(&key)});
        let made = self.call("link/new", Some(lock))?;
        let code = made["code"].as_str().filter(|code| code.len() == 32);
        let code = code.ok_or("Your cloud gave no code.")?;
        let address = self.address().unwrap_or_default();
        // Files need it on every computer. Without that the rest works.
        let _ = self.ring_with(&key);
        let link = format!(
            "mikuda://link?u={}&c={code}&k={key}",
            wire::escaped(&address)
        );
        let (wide, path) = deploy::qr(&link)?;
        Ok(json!({"wide": wide, "path": path, "link": link, "minutes": made["minutes"]}))
    }

    pub fn unlink(&self, id: &str) -> Result<(), String> {
        let lock = {
            let state = self.lock();
            let all = state.devices.as_array().into_iter().flatten();
            let mut its = all.filter(|one| one["id"] == id);
            its.next()
                .and_then(|one| one["lock"].as_str())
                .unwrap_or_default()
                .to_owned()
        };
        self.call("devices/drop", Some(json!({"id": id})))?;
        screen::forget(&*self.system, Some(id))?;
        // It is out already. New keys, so that it also could not read on.
        if ring::kept(&*self.system).is_some() && self.ring_without(&lock).is_err() {
            self.lock().turn_due = Some(lock);
        }
        self.look();
        Ok(())
    }

    pub fn limit(&self, a_day: u32) -> Result<(), String> {
        self.call("limit", Some(json!({"a_day": a_day})))?;
        self.look();
        Ok(())
    }

    /// Ends all work there. It works also while this computer is stopped.
    pub fn stop_all(&self) -> Result<(), String> {
        self.call("stop", Some(json!({}))).map(drop)
    }

    /// Ask how it is, for the page.
    pub fn look(&self) {
        if !self.is_on() || settings::private(&*self.system) {
            return;
        }
        let (now, devices) = (self.call("now", None), self.call("devices", None));
        if !self.is_on() {
            return; // Removed just now.
        }
        let mut devices = devices.unwrap_or_default();
        self.tidy_keys(&devices["devices"]);
        let mut state = self.lock();
        state.problem = now.as_ref().err().cloned().unwrap_or_default();
        state.now = now.unwrap_or_default();
        let heard = state.now.clone();
        state.hears(&heard);
        state.devices = devices["devices"].take();
        state.asks = devices["asks"].take();
    }

    pub fn view(&self) -> Value {
        let system = &*self.system;
        let (ours, sets_up) = (self.ais(), self.sets_up());
        let ais: Vec<Value> = AIS
            .iter()
            .map(|one| {
                json!({"id": one.id, "title": one.title, "there": ours.contains(&one.id),
                       "key": one.ready(system)})
            })
            .collect();
        let state = self.lock();
        json!({
            "on": self.is_on(), "doing": state.doing, "problem": state.problem,
            "there": state.problem == deploy::THERE, "now": state.now, "ais": ais,
            "devices": state.devices, "asks": state.asks, "sets_up": sets_up,
            "joining": Self::joining_number(&state), "private": settings::private(system),
            "chats": settings::on(system, CHATS) != Some(false),
            "phone_jobs": settings::on(system, PHONE_JOBS) == Some(true),
            "screen": settings::on(system, SCREEN) == Some(true),
            "control": settings::on(system, CONTROL) == Some(true),
            "pc_screen": settings::on(system, PC_SCREEN) == Some(true),
            "pc_control": settings::on(system, PC_CONTROL) == Some(true),
            "asks_you": system.can_ask_you(),
            "seen": self.seen(), "files": self.files_view(&state),
            "old": state.now["version"].as_u64().is_some_and(|there| there < deploy::VERSION),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn a_model_the_user_connected_is_the_one_that_works_there() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(dir.path().to_owned());
        let cloud = Cloud::new(desk.clone());
        let gpt = AIS.iter().find(|one| one.id == "OPENAI").unwrap();
        keys::keep(&*desk, Key::OpenAi, Some("sk-test-123456")).unwrap();
        // With no model of it, it is not guessed.
        assert!(!gpt.ready(&*desk));
        assert!(
            cloud
                .add_ai("OPENAI")
                .unwrap_err()
                .contains("Connect a model")
        );
        let links = "openai sees gpt-x\ndeepseek blind deep-y".to_string();
        settings::set(&*desk, &[("links", Some(links))]).unwrap();
        assert!(gpt.ready(&*desk));
        let listed = cloud.listed(&["DEEPSEEK", "OPENAI", "CLAUDE"]);
        assert_eq!(listed[0]["model"], "deep-y");
        assert_eq!(listed[1]["model"], "gpt-x");
        assert_eq!(listed[1]["form"], "gpt");
        assert!(listed[2]["model"].as_str().unwrap().starts_with("claude"));
    }
}
