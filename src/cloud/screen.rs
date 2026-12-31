//! The live screen on the user's phone (`safety.md` 12zg): off until the
//! user switches it on here. Each picture is locked on this computer with a
//! key only the linked phone has, so the cloud between them cannot read it.
//! The phone looks and can say stop. It cannot click or type.

use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, client::IntoClientRequest, stream::MaybeTlsStream};

use super::{Cloud, SCREEN, mark, random};
use crate::{
    guard::{Guard, State},
    jpeg, settings,
    sight::{self, Eyes},
    system::System,
    window::story::{Story, Who},
};

const SECRET: &str = "own-cloud-screens";
/// Phones that were linked and never looked are forgotten after so many.
const KEYS_AT_MOST: usize = 20;
/// The longest side of a picture, and how good it is. The second is for a
/// picture that is too big for one message.
const LONGEST: u32 = 1440;
const QUALITIES: [u8; 2] = [60, 30];
const SHOT_MOST: usize = 850_000;
/// Between two pictures. The next one also waits until the phone has the last.
const EVERY: Duration = Duration::from_millis(500);
/// Something is said at least so often, so the phone knows the line is good.
const ALIVE: Duration = Duration::from_secs(5);
/// No word from the phone for so long: it is gone.
const QUIET: Duration = Duration::from_secs(20);
/// Then the user must look again, with their face, finger or code.
const LONGEST_LOOK: Duration = Duration::from_secs(15 * 60);
const CONNECT_TIME: Duration = Duration::from_secs(10);
const LISTEN: Duration = Duration::from_millis(50);

const FROM_PC: u8 = b'c';
const FROM_PHONE: u8 = b'p';
const NUMBER: usize = 8;
const ONCE: usize = 24;

const LOST: &str = "The line to your phone broke.";

/// Whether the phone may see this screen now.
pub fn allowed(system: &dyn System) -> bool {
    settings::on(system, SCREEN) == Some(true)
        && !settings::private(system)
        && system.abilities().see
}

/// A phone that asks to look.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    device: String,
    key: String,
    session: String,
}

impl Asked {
    pub fn read(view: &Value) -> Option<Self> {
        let hex = |name: &str, long: usize| {
            let text = view[name].as_str()?;
            let fine = text.len() == long && text.bytes().all(|b| b.is_ascii_hexdigit());
            fine.then(|| text.to_owned())
        };
        Some(Self {
            device: hex("device", 12)?,
            key: hex("key", 16)?,
            session: hex("session", 32)?,
        })
    }
}

// ---- The keys, one for each phone ----

fn keys(system: &dyn System) -> Vec<Value> {
    let kept = system.secret(SECRET).unwrap_or_default();
    serde_json::from_str(&kept).unwrap_or_default()
}

fn keep(system: &dyn System, all: &[Value]) -> Result<(), String> {
    let text = json!(all).to_string();
    system.keep_secret(SECRET, (!all.is_empty()).then_some(text.as_str()))
}

/// The name of a key, which the cloud may know.
fn name_of(key: &str) -> String {
    mark(key)[..16].into()
}

/// A key for the phone that is linked next.
pub fn new_key(system: &dyn System) -> Result<String, String> {
    let key = random(32);
    if key.len() != 64 {
        return Err("This computer could not make a key.".into());
    }
    let mut all = keys(system);
    all.push(json!({"key": key, "device": ""}));
    while all.len() > KEYS_AT_MOST {
        let oldest = all.iter().position(|one| one["device"] == "").unwrap_or(0);
        all.remove(oldest);
    }
    keep(system, &all)?;
    Ok(key)
}

/// The key this phone has. From its first look on it is only for that phone.
fn key_for(system: &dyn System, asked: &Asked) -> Option<[u8; 32]> {
    let mut all = keys(system);
    let one = all
        .iter_mut()
        .find(|one| name_of(one["key"].as_str().unwrap_or_default()) == asked.key)?;
    let key = bytes(one["key"].as_str()?)?;
    if one["device"] == "" {
        one["device"] = asked.device.as_str().into();
        keep(system, &all).ok()?;
    } else if one["device"] != asked.device.as_str() {
        return None;
    }
    Some(key)
}

/// The key of one unlinked phone goes, or all of them.
pub fn forget(system: &dyn System, device: Option<&str>) -> Result<(), String> {
    let mut all = keys(system);
    if all.is_empty() {
        return Ok(());
    }
    all.retain(|one| device.is_some_and(|device| one["device"] != device));
    keep(system, &all)
}

fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let mut all = [0; N];
    if hex.len() != N * 2 || !hex.is_ascii() {
        return None;
    }
    for (at, byte) in all.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).ok()?;
    }
    Some(all)
}

// ---- Locked words ----

/// One direction of one look. A message counts only in its own look, its own
/// direction, and once: an old one played again does not open.
struct Lock {
    cipher: XChaCha20Poly1305,
    session: [u8; 16],
    from: u8,
    last: u64,
}

impl Lock {
    fn new(key: &[u8; 32], session: [u8; 16], from: u8) -> Self {
        Self {
            cipher: XChaCha20Poly1305::new(&(*key).into()),
            session,
            from,
            last: 0,
        }
    }

    fn about(&self, number: u64) -> Vec<u8> {
        [
            b"mikuda screen 1".as_slice(),
            &[self.from],
            &self.session,
            &number.to_be_bytes(),
        ]
        .concat()
    }

    fn close(&mut self, plain: &[u8]) -> Option<Vec<u8>> {
        let mut once = [0; ONCE];
        getrandom::fill(&mut once).ok()?;
        self.last += 1;
        let aad = self.about(self.last);
        let payload = Payload {
            msg: plain,
            aad: &aad,
        };
        let locked = self.cipher.encrypt(&XNonce::from(once), payload).ok()?;
        Some([self.last.to_be_bytes().as_slice(), &once, &locked].concat())
    }

    fn open(&mut self, message: &[u8]) -> Option<Vec<u8>> {
        let (number, rest) = message.split_first_chunk::<NUMBER>()?;
        let (once, locked) = rest.split_first_chunk::<ONCE>()?;
        let number = u64::from_be_bytes(*number);
        if number <= self.last {
            return None;
        }
        let aad = self.about(number);
        let payload = Payload {
            msg: locked,
            aad: &aad,
        };
        let plain = self.cipher.decrypt(&XNonce::from(*once), payload).ok()?;
        self.last = number;
        Some(plain)
    }
}

// ---- The line ----

trait Line {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String>;
    /// The next message, or `None` after a short wait.
    fn next(&mut self) -> Result<Option<Vec<u8>>, String>;
    fn close(&mut self) {}
}

impl Line for WebSocket<MaybeTlsStream<TcpStream>> {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        WebSocket::send(self, Message::binary(message)).map_err(|_| LOST.into())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.read() {
            Ok(Message::Binary(message)) => Ok(Some(message.to_vec())),
            // Locked words are bytes. Plain ones are the cloud's: it is over.
            Ok(Message::Close(_) | Message::Text(_)) => Err("Your phone stopped looking.".into()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                Ok(None)
            }
            Err(_) => Err(LOST.into()),
        }
    }

    fn close(&mut self) {
        let _ = WebSocket::close(self, None);
        let _ = self.flush();
    }
}

/// Only a safe connection, except to this computer for the tests.
fn connect(url: &str, owner: &str) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, String> {
    let lost = || LOST.to_string();
    let (rest, port) = if let Some(rest) = url.strip_prefix("wss://") {
        (rest, 443)
    } else if let Some(rest) = url.strip_prefix("ws://").filter(|_| cfg!(test)) {
        (rest, 80)
    } else {
        return Err(lost());
    };
    let place = rest.split('/').next().unwrap_or_default();
    let place = if place.contains(':') {
        place.to_owned()
    } else {
        format!("{place}:{port}")
    };
    let mut found = place.to_socket_addrs().map_err(|_| lost())?;
    let stream = found
        .find_map(|address| TcpStream::connect_timeout(&address, CONNECT_TIME).ok())
        .ok_or_else(lost)?;
    let times = stream
        .set_read_timeout(Some(CONNECT_TIME))
        .and_then(|()| stream.set_write_timeout(Some(CONNECT_TIME)));
    times.map_err(|_| lost())?;
    let _ = stream.set_nodelay(true);
    let mut request = url.into_client_request().map_err(|_| lost())?;
    let signed = format!("Bearer {owner}").parse().map_err(|_| lost())?;
    request.headers_mut().insert("authorization", signed);
    let (socket, _) =
        tungstenite::client_tls_with_config(request, stream, None, None).map_err(|_| lost())?;
    let raw = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::NativeTls(stream) => stream.get_ref(),
        _ => return Err(lost()),
    };
    raw.set_read_timeout(Some(LISTEN)).map_err(|_| lost())?;
    Ok(socket)
}

// ---- One look ----

/// Shows the screen until one side ends it. Says why it ended.
fn show(
    system: &dyn System,
    guard: &Guard,
    key: &[u8; 32],
    session: [u8; 16],
    line: &mut dyn Line,
    may: &dyn Fn() -> bool,
) -> String {
    let mut ours = Lock::new(key, session, FROM_PC);
    let mut theirs = Lock::new(key, session, FROM_PHONE);
    let mut say = |line: &mut dyn Line, kind: u8, body: &[u8]| -> Result<u64, String> {
        let plain = [&[kind], body].concat();
        let locked = ours.close(&plain).ok_or(LOST)?;
        line.send(locked)?;
        Ok(ours.last)
    };
    // Its own, so it is not counted as shown to an AI.
    let eyes = Eyes::default();
    let began = system.now();
    let mut stops = guard.stops();
    let (mut heard, mut said, mut shot) = (began, began, None::<Duration>);
    // The phone proves that it has the key before it gets a picture.
    let mut greeted = false;
    let mut waits: Option<u64> = None;
    let (mut before, mut told) = (String::new(), Value::Null);
    let mut at = 0;
    if let Err(why) = say(line, b'J', br#"{"here":true}"#) {
        return why;
    }
    loop {
        let over = if !may() {
            Some("The live screen was switched off.")
        } else if guard.stops() != stops {
            Some("Stopped on your computer.")
        } else if system.now().saturating_sub(began) >= LONGEST_LOOK {
            Some("15 minutes are over.")
        } else {
            None
        };
        if let Some(why) = over {
            let _ = say(line, b'J', json!({ "over": why }).to_string().as_bytes());
            return why.into();
        }
        match line.next() {
            Err(why) => return why,
            Ok(Some(message)) => {
                let word = theirs.open(&message);
                let Some(word) = word.and_then(|word| serde_json::from_slice::<Value>(&word).ok())
                else {
                    return "What came from the phone could not be opened.".into();
                };
                heard = system.now();
                greeted |= word["hello"] == true;
                if let Some(number) = word["seen"].as_u64() {
                    waits = waits.filter(|last| *last > number);
                }
                if greeted && word["stop"] == true {
                    guard.stop();
                    stops = guard.stops();
                    if let Err(why) = say(line, b'J', br#"{"stopped":true}"#) {
                        return why;
                    }
                }
                if let Some(next) = word["screen"].as_u64() {
                    at = next as usize;
                    before.clear();
                    shot = None;
                }
                continue;
            }
            Ok(None) => {}
        }
        let now = system.now();
        if now.saturating_sub(heard) >= QUIET {
            return LOST.into();
        }
        if !greeted || waits.is_some() || shot.is_some_and(|shot| now.saturating_sub(shot) < EVERY)
        {
            continue;
        }
        shot = Some(now);
        let monitors = system.monitors().unwrap_or_default();
        at = if at < monitors.len() { at } else { 0 };
        let front = system.front();
        let seen = monitors
            .get(at)
            .and_then(|monitor| sight::see(system, &eyes, monitor, front.as_ref(), true).ok());
        let picture = seen
            .filter(|view| view.hidden.is_none())
            .and_then(|view| small(&view.picture));
        let private = picture.is_none()
            && front
                .as_ref()
                .is_some_and(|front| eyes.private(system, front).is_some());
        let state = json!({
            "screens": monitors.len(), "at": at, "hidden": picture.is_none(), "private": private,
            "works": matches!(guard.state(), State::Running | State::Asking),
            "asks": guard.state() == State::Asking,
        });
        // It may have been switched off while the picture was made.
        if !may() {
            continue;
        }
        if state != told || now.saturating_sub(said) >= ALIVE {
            match say(line, b'J', state.to_string().as_bytes()) {
                Ok(number) => waits = Some(number),
                Err(why) => return why,
            }
            (told, said) = (state, now);
        }
        if let Some(picture) = picture {
            let this = mark_of(&picture);
            if this != before {
                match say(line, b'P', &picture) {
                    Ok(number) => waits = Some(number),
                    Err(why) => return why,
                }
                (before, said) = (this, now);
            }
        } else {
            before.clear();
        }
    }
}

fn mark_of(picture: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let sum = Sha256::digest(picture);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn small(picture: &crate::screen::Picture) -> Option<Vec<u8>> {
    QUALITIES
        .iter()
        .filter_map(|quality| jpeg::shrink_as(picture, LONGEST, *quality))
        .find(|file| file.len() <= SHOT_MOST)
}

/// While it lives, the bar says that the phone sees this screen.
struct Seen<'a>(&'a AtomicBool);

impl Drop for Seen<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

impl Cloud {
    /// What the last look at the cloud brought: a phone that wants to see.
    pub fn show_if_asked(
        self: &Arc<Self>,
        story: &Arc<Story>,
        guard: &Arc<Guard>,
        over: &Arc<AtomicBool>,
    ) {
        let asked = self.lock().host.view.take();
        if let Some(asked) = asked {
            self.show(asked, story, guard, over);
        }
    }

    /// Show the screen to the phone that asks, beside everything else.
    fn show(
        self: &Arc<Self>,
        asked: Asked,
        story: &Arc<Story>,
        guard: &Arc<Guard>,
        over: &Arc<AtomicBool>,
    ) {
        let busy = self.seen.swap(true, Ordering::Relaxed);
        if busy {
            return;
        }
        let (cloud, story, guard) = (self.clone(), story.clone(), guard.clone());
        let over = over.clone();
        thread::spawn(move || {
            let _seen = Seen(&cloud.seen);
            let why = cloud.one_look(&asked, &guard, &story, &over);
            if let Some(why) = why {
                let said = format!("Your phone no longer sees this screen. {why}");
                story.add(Who::Note, &said, None);
            }
        });
    }

    /// `None` when nothing was shown at all.
    fn one_look(
        &self,
        asked: &Asked,
        guard: &Guard,
        story: &Story,
        over: &AtomicBool,
    ) -> Option<String> {
        let system = &*self.system;
        let may = || allowed(system) && !over.load(Ordering::Relaxed);
        if !may() {
            return None;
        }
        let key = key_for(system, asked)?;
        let session = bytes(&asked.session)?;
        let (owner, _) = self.keys()?;
        let address = self.address()?.replacen("https://", "wss://", 1);
        #[cfg(test)]
        let address = match std::env::var("MIKUDA_NEAR") {
            Ok(near) => near.replacen("http://", "ws://", 1),
            Err(_) => address,
        };
        let url = format!("{address}/screen?session={}", asked.session);
        let mut line = connect(&url, &owner).ok()?;
        story.add(Who::Note, "Your phone sees this screen now.", None);
        let why = show(system, guard, &key, session, &mut line, &may);
        Line::close(&mut line);
        Some(why)
    }
}

#[cfg(test)]
mod tests;
