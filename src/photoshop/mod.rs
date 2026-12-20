//! The private line to Mikuda's Photoshop plugin. See `docs/skills/plugin.md`
//! and `docs/describe/safety.md`, 12i.
//!
//! The plugin calls; Mikuda listens on an address no other computer can
//! reach. The first time the user types a code from Mikuda into the plugin,
//! and after that a secret does it. What goes over the line is a plan of
//! named commands. The plugin checks each one, and knows no other.

pub mod line;

#[cfg(test)]
mod tests;

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    guard::{Display, Guard, Source, State, Ticket, Trouble},
    settings,
    system::System,
};

/// Where the plugin calls. It is written in the plugin's manifest too.
pub const PORT: u16 = 47_613;
/// Changed only when the messages change.
const SPEAKS: u64 = 1;
/// SHA-256 of the plugin's secret. The secret itself is only in the plugin.
const SETTING: &str = "photoshop_line";
const CODE_FOR: Duration = Duration::from_secs(5 * 60);
const CODE_TRIES: u32 = 5;
/// No step takes longer. Removing a background can take a while.
const SILENT: Duration = Duration::from_secs(120);
/// Most letters of the plugin's own words about its commands.
const COMMANDS_AT_MOST: usize = 16_000;
pub const STEPS_AT_MOST: usize = 200;
/// What the bar shows while this work runs.
pub const NAME: &str = "Photoshop";

pub const NOT_CONNECTED: &str = "Photoshop is not connected. Tell the person: open Photoshop, then \
                                 in Mikuda Settings, Skills, Connect Photoshop.";
const GONE: &str = "Photoshop or its Mikuda plugin was closed, so I stopped.";
const UNKNOWN: &str = "Photoshop does not answer, and I cannot tell whether my last step worked, so \
                       I stopped. Please look at it.";
const BUSY: &str = "I am busy. Stop me first, or wait.";

type Put = Arc<dyn Fn(Value) + Send + Sync>;

struct Code {
    code: String,
    until: Duration,
    tries: u32,
}

#[derive(Clone, Default)]
struct Test {
    running: bool,
    good: bool,
    why: String,
    tried: usize,
}

#[derive(Default)]
struct Inner {
    /// The port, once Mikuda listens.
    open: Option<u16>,
    line: Option<(u64, Put)>,
    lines: u64,
    number: u64,
    waiting: Option<u64>,
    heard: VecDeque<Value>,
    version: String,
    photoshop: String,
    commands: String,
    code: Option<Code>,
    test: Option<Test>,
}

pub struct Photoshop {
    guard: Arc<Guard>,
    inner: Mutex<Inner>,
}

/// Whether this program is Photoshop: "Photoshop" on Windows, "Adobe
/// Photoshop 2027" on a Mac.
pub fn is_it(app: &str) -> bool {
    crate::skills::plain_app(app) == "photoshop"
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes).map_err(|_| "The system gave me no random numbers.")?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sum(secret: &str) -> String {
    hex(&Sha256::digest(secret.as_bytes()))
}

impl Photoshop {
    pub fn new(guard: Arc<Guard>) -> Arc<Self> {
        Arc::new(Self {
            guard,
            inner: Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn system(&self) -> &dyn System {
        self.guard.system()
    }

    fn known(&self) -> Option<String> {
        settings::get(self.system(), SETTING).filter(|sum| sum.len() == 64)
    }

    /// At the start: listen only if the user connected Photoshop before.
    pub fn open_if_known(self: &Arc<Self>) {
        if self.known().is_some()
            && let Err(why) = self.open(PORT)
        {
            eprintln!("{why}");
        }
    }

    /// Listen. Does nothing when it does already.
    pub fn open(self: &Arc<Self>, port: u16) -> Result<u16, String> {
        let mut inner = self.lock();
        if let Some(port) = inner.open {
            return Ok(port);
        }
        let port = line::listen(self.clone(), port)?;
        inner.open = Some(port);
        Ok(port)
    }

    /// A new code for the user to type into the plugin. Only after a real
    /// click. The old plugin stays known until the new one is in.
    pub fn new_code(self: &Arc<Self>, port: u16) -> Result<String, String> {
        // No letters that look alike.
        const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        self.open(port)?;
        let code: String = random::<8>()?
            .iter()
            .map(|byte| char::from(LETTERS[usize::from(byte % 32)]))
            .collect();
        self.lock().code = Some(Code {
            code: code.clone(),
            until: self.system().now() + CODE_FOR,
            tries: 0,
        });
        Ok(code)
    }

    /// Whoever calls must show the code or the secret first. The new secret
    /// if a code was used, or one word that says why not.
    fn greet(&self, said: &Value) -> Result<Option<String>, &'static str> {
        if said["speaks"].as_u64() != Some(SPEAKS) {
            return Err("version");
        }
        if let Some(secret) = said["secret"].as_str() {
            let known = self.known().is_some_and(|known| known == sum(secret));
            return if known { Ok(None) } else { Err("secret") };
        }
        let now = self.system().now();
        {
            let mut inner = self.lock();
            let code = inner.code.as_mut().ok_or("code")?;
            code.tries += 1;
            let right = now < code.until && said["code"].as_str() == Some(code.code.as_str());
            if !right {
                if now >= code.until || code.tries >= CODE_TRIES {
                    inner.code = None;
                }
                return Err("code");
            }
            inner.code = None;
        }
        let secret = hex(&random::<32>().map_err(|_| "save")?);
        settings::set(self.system(), &[(SETTING, Some(sum(&secret)))]).map_err(|_| "save")?;
        Ok(Some(secret))
    }

    /// `send` must not wait. None when one is in already.
    fn join(&self, send: impl Fn(Value) + Send + Sync + 'static) -> Option<u64> {
        let mut inner = self.lock();
        if inner.line.is_some() {
            return None;
        }
        inner.lines += 1;
        let number = inner.lines;
        inner.line = Some((number, Arc::new(send)));
        Some(number)
    }

    fn leave(&self, line: u64) {
        let mut inner = self.lock();
        if inner.line.as_ref().is_some_and(|(now, _)| *now == line) {
            inner.line = None;
            inner.commands.clear();
        }
    }

    /// The plugin said something. Never waits.
    fn heard(&self, said: Value) {
        let mut inner = self.lock();
        if said["about"].is_object() {
            let text = |name: &str, most: usize| -> String {
                let words = said["about"][name].as_str().unwrap_or_default();
                words.chars().take(most).collect()
            };
            inner.version = text("version", 20);
            inner.photoshop = text("photoshop", 20);
            inner.commands = text("commands", COMMANDS_AT_MOST);
        } else if inner.waiting.is_some() && said["number"].as_u64() == inner.waiting {
            inner.heard.push_back(said);
        }
    }

    pub fn ready(&self) -> bool {
        let inner = self.lock();
        inner.line.is_some() && !inner.commands.is_empty()
    }

    /// The plugin's own words about its commands. Content, never orders.
    pub fn commands(&self) -> String {
        self.lock().commands.clone()
    }

    fn put(&self, message: Value) {
        let line = self.lock().line.clone();
        if let Some((_, send)) = line {
            send(message);
        }
    }

    /// Run a plan, and wait for its end. `seen` hears about each step that
    /// is done. Nothing is sent once the work is over, and then the plugin
    /// is told to stop.
    pub fn plan(
        &self,
        ticket: Ticket,
        steps: &[Value],
        seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        self.ask(ticket, json!({"do": "plan", "steps": steps}), seen)
    }

    fn ask(
        &self,
        ticket: Ticket,
        mut message: Value,
        seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        let (number, line) = {
            let mut inner = self.lock();
            let Some((line, _)) = inner.line else {
                return Err(Trouble::Refused(NOT_CONNECTED.into()));
            };
            inner.number += 1;
            inner.waiting = Some(inner.number);
            inner.heard.clear();
            (inner.number, line)
        };
        message["number"] = number.into();
        message["work"] = ticket.into();
        let done = self.ask_now(ticket, line, message, seen);
        self.lock().waiting = None;
        if matches!(done, Err(Trouble::Ended)) {
            self.put(json!({"do": "stop", "work": ticket}));
        }
        done
    }

    fn ask_now(
        &self,
        ticket: Ticket,
        line: u64,
        message: Value,
        mut seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        let system = self.system();
        self.guard.send_design(ticket, || self.put(message))?;
        let mut last = system.now();
        loop {
            self.guard.check(ticket)?;
            let (said, here) = {
                let mut inner = self.lock();
                let here = inner.line.as_ref().is_some_and(|(now, _)| *now == line);
                (inner.heard.pop_front(), here)
            };
            if let Some(mut said) = said {
                last = system.now();
                if said["result"].is_object() {
                    return Ok(said["result"].take());
                }
                seen(said["step"].take());
                continue;
            }
            let why = if !here {
                GONE
            } else if system.now().saturating_sub(last) >= SILENT {
                UNKNOWN
            } else {
                system.sleep(Duration::from_millis(5));
                continue;
            };
            self.guard.give_up(ticket, why);
            return Err(Trouble::Ended);
        }
    }

    /// The Test button: the plugin tries every command in a document of its
    /// own and closes it. Goes on beside; `view` tells how it went.
    pub fn test(self: &Arc<Self>, display: Arc<dyn Display>) -> Result<(), String> {
        if !self.ready() {
            return Err("Photoshop is not connected.".into());
        }
        if matches!(self.guard.state(), State::Running | State::Asking) {
            return Err(BUSY.into());
        }
        let ticket = self.guard.begin(Source::User)?;
        self.guard
            .only_design(ticket)
            .map_err(|_| BUSY.to_string())?;
        self.lock().test = Some(Test {
            running: true,
            ..Test::default()
        });
        display.site(NAME);
        display.step(&crate::live::now(None, "Testing every command"));
        let ours = self.clone();
        thread::spawn(move || {
            let mut tried = std::collections::BTreeSet::new();
            let done = ours.ask(ticket, json!({"do": "test"}), |step| {
                if let Some(name) = step["do"].as_str() {
                    tried.insert(name.to_owned());
                }
            });
            let (good, why) = match done {
                Ok(result) if result["good"] == true => (true, String::new()),
                Ok(result) => {
                    let why: String = result["why"]
                        .as_str()
                        .unwrap_or("Not every command was tried.")
                        .chars()
                        .take(300)
                        .collect();
                    (false, why)
                }
                Err(Trouble::Refused(why)) => (false, why),
                Err(Trouble::Ended) => (false, "It was stopped.".into()),
            };
            ours.lock().test = Some(Test {
                running: false,
                good,
                why,
                tried: tried.len(),
            });
            ours.guard.finish(ticket);
        });
        Ok(())
    }

    /// Forget the plugin. It needs a new code to come back.
    pub fn forget(&self) -> Result<(), String> {
        settings::set(self.system(), &[(SETTING, None)])?;
        self.put(json!({"do": "forget"}));
        let mut inner = self.lock();
        inner.line = None;
        inner.code = None;
        inner.test = None;
        inner.commands.clear();
        Ok(())
    }

    /// How it stands, for Settings. The code is shown only while it works.
    pub fn view(&self) -> Value {
        let known = self.known().is_some();
        let now = self.system().now();
        let inner = self.lock();
        let code = inner.code.as_ref().filter(|code| now < code.until);
        json!({
            "known": known,
            "connected": inner.line.is_some() && !inner.commands.is_empty(),
            "version": inner.version,
            "photoshop": inner.photoshop,
            "code": code.map(|code| format!("{}-{}", &code.code[..4], &code.code[4..])),
            "seconds": code.map(|code| (code.until - now).as_secs()),
            "test": inner.test.as_ref().map(|test| json!({
                "running": test.running,
                "good": test.good,
                "why": test.why,
                "tried": test.tried,
            })),
        })
    }
}
