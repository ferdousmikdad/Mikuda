//! The live screen on the user's phone (`safety.md` 12zg): off until the
//! user switches it on here. Each picture is locked on this computer with a
//! key only the linked phone has, so the cloud between them cannot read it.
//! With a second switch the phone is the user's mouse and keyboard too
//! (12zh, `hand`). In the same network it comes straight here (`near`).
//! Another computer of the user's may do the same with two switches of its
//! own (12zk); how this one looks at another is in `visit`.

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
use sha2::{Digest, Sha256};
use tungstenite::{Message, WebSocket, client::IntoClientRequest, stream::MaybeTlsStream};

use super::{CONTROL, Cloud, PC_CONTROL, PC_SCREEN, SCREEN, mark, random, ring};
use crate::{
    guard::{Guard, State},
    jpeg,
    screen::{Picture, Rect},
    settings,
    sight::{self, Eyes},
    system::System,
    tongue::{chosen, finish, own, shown},
    window::story::{Story, Who},
};
use frames::{Frames, News};
use hand::Hand;
use near::{Door, Near};

mod frames;
mod hand;
pub(super) mod near;
pub mod visit;

const SECRET: &str = "own-cloud-screens";
/// Phones that were linked and never looked are forgotten after so many.
const KEYS_AT_MOST: usize = 20;
/// The longest side of a picture, over the cloud and straight, and how good
/// it is. The second is for a picture that is too big for one message.
const LONGEST: u32 = 1440;
const LONGEST_NEAR: u32 = 1920;
const QUALITIES: [u8; 2] = [60, 30];
const SHOT_MOST: usize = 850_000;
/// Between two pictures: while the phone only looks; while it controls or is
/// near; and then while something moves.
const EVERY: Duration = Duration::from_millis(500);
const OFTEN: Duration = Duration::from_millis(250);
const FAST: Duration = Duration::from_millis(70);
/// Something moved so lately.
const LIVELY: Duration = Duration::from_secs(2);
/// So many messages may be on their way, and so many bytes go in a second.
/// Small changes stay quick, and a film does not eat the user's mobile data.
const ON_THE_WAY: usize = 3;
const FAR_BYTES: f64 = 500_000.0;
const NEAR_BYTES: f64 = 8_000_000.0;
/// Something is said at least so often, so the phone knows the line is good.
const ALIVE: Duration = Duration::from_secs(5);
/// No word from the phone for so long: it is gone.
const QUIET: Duration = Duration::from_secs(20);
/// Then the user must look again, with their face, finger or code. What the
/// phone does as the mouse and keyboard starts it anew.
const LONGEST_LOOK: Duration = Duration::from_secs(15 * 60);
const CONNECT_TIME: Duration = Duration::from_secs(10);
const LISTEN: Duration = Duration::from_millis(10);
/// The settings are read so often.
const CHECK: Duration = Duration::from_millis(50);
/// While the phone comes straight, the cloud's line only waits: it is asked
/// so often, and kept awake so often.
const FAR_RESTS: Duration = Duration::from_millis(250);
const FAR_AWAKE: Duration = Duration::from_secs(20);
/// How long a stranger at the door may take to show the key, how many may
/// stand there, and how often the phone is told where the door is.
const STRANGER: Duration = Duration::from_secs(5);
const STRANGERS: usize = 4;
const OFFERS: u32 = 5;
/// How long the way to a door may take.
const NEAR_TIME: Duration = Duration::from_millis(900);

const FROM_PC: u8 = b'c';
const FROM_PHONE: u8 = b'p';
/// The same two, straight. Each way counts its own messages.
const NEAR_PC: u8 = b'C';
const NEAR_PHONE: u8 = b'P';
const NUMBER: usize = 8;
const ONCE: usize = 24;

pub(super) const LOST: &str = "The line to your phone broke.";
const NOT_OPENED: &str =
    "What came from the phone could not be opened. Mikuda there may need an update.";

/// Whether the phone may see this screen now.
pub fn allowed(system: &dyn System) -> bool {
    shows(system, SCREEN)
}

/// Whether the user's other computers may.
pub fn allowed_to_computers(system: &dyn System) -> bool {
    shows(system, PC_SCREEN)
}

fn shows(system: &dyn System, switch: &str) -> bool {
    settings::on(system, switch) == Some(true)
        && !settings::private(system)
        && system.abilities().see
}

/// A phone or a computer that asks to look.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    device: String,
    /// The name of a phone's key.
    key: String,
    session: String,
    /// The name of a computer. A phone has none.
    computer: Option<String>,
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
            computer: None,
        })
    }

    /// The first of the computers that ask.
    pub fn computer(looks: &Value) -> Option<Self> {
        let one = &looks[0];
        let session = one["session"].as_str()?;
        let fine = session.len() == 32 && session.bytes().all(|b| b.is_ascii_hexdigit());
        let name = one["name"].as_str().unwrap_or("A computer");
        (fine && one["kind"] != "phone").then(|| Self {
            device: one["device"].as_str().unwrap_or_default().into(),
            key: String::new(),
            session: session.into(),
            computer: Some(name.chars().take(40).collect()),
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
pub(super) fn name_of(key: &str) -> String {
    mark(key)[..16].into()
}

/// The keys of all phones that were linked here.
pub(super) fn all_keys(system: &dyn System) -> Vec<String> {
    let all = keys(system).into_iter();
    all.filter_map(|one| one["key"].as_str().map(str::to_owned))
        .collect()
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

/// Only the keys of these phones stay, and those no phone has used yet.
pub fn keep_only(system: &dyn System, devices: &[&str]) {
    let mut all = keys(system);
    let before = all.len();
    all.retain(|one| {
        let device = one["device"].as_str().unwrap_or_default();
        device.is_empty() || devices.contains(&device)
    });
    if all.len() != before {
        let _ = keep(system, &all);
    }
}

pub(super) fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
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
pub(super) struct Lock {
    cipher: XChaCha20Poly1305,
    session: [u8; 16],
    from: u8,
    last: u64,
}

impl Lock {
    pub(super) fn new(key: &[u8; 32], session: [u8; 16], from: u8) -> Self {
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

    pub(super) fn close(&mut self, plain: &[u8]) -> Option<Vec<u8>> {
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

    pub(super) fn open(&mut self, message: &[u8]) -> Option<Vec<u8>> {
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

/// The key of one look. The computer that shows puts a new word into it each
/// time, so an old look played again opens nothing and does nothing.
fn mixed(key: &[u8; 32], fresh: &str) -> [u8; 32] {
    let about = [b"mikuda screen fresh 1 ".as_slice(), key, fresh.as_bytes()].concat();
    Sha256::digest(about).into()
}

// ---- The line ----

pub(super) trait Line {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String>;
    /// The next message, or `None` after a short wait or at once.
    fn next(&mut self) -> Result<Option<Vec<u8>>, String>;
    fn close(&mut self) {}
}

impl Line for &mut dyn Line {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        (**self).send(message)
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        (**self).next()
    }
}

/// A line with its locks, and the messages the phone has not seen yet.
struct Way<L> {
    line: L,
    ours: Lock,
    theirs: Lock,
    waits: Vec<u64>,
}

impl<L: Line> Way<L> {
    fn new(line: L, key: &[u8; 32], session: [u8; 16], from: (u8, u8)) -> Self {
        Self {
            line,
            ours: Lock::new(key, session, from.0),
            theirs: Lock::new(key, session, from.1),
            waits: Vec::new(),
        }
    }

    fn say(&mut self, kind: u8, body: &[u8]) -> Result<u64, String> {
        let plain = [&[kind], body].concat();
        let locked = self.ours.close(&plain).ok_or(LOST)?;
        self.line.send(locked)?;
        Ok(self.ours.last)
    }

    fn word(&mut self, word: &Value) -> Result<u64, String> {
        self.say(b'J', word.to_string().as_bytes())
    }

    /// What came, opened, if it is ours.
    fn plain(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some(message) = self.line.next()? else {
            return Ok(None);
        };
        let plain = self.theirs.open(&message);
        plain.map(Some).ok_or_else(|| NOT_OPENED.into())
    }

    /// What the phone said.
    fn next(&mut self) -> Result<Option<Value>, String> {
        let Some(word) = self.plain()? else {
            return Ok(None);
        };
        let word = serde_json::from_slice::<Value>(&word).map_err(|_| NOT_OPENED)?;
        if let Some(number) = word["seen"].as_u64() {
            self.waits.retain(|last| *last > number);
        }
        Ok(Some(word))
    }
}

impl Line for WebSocket<MaybeTlsStream<TcpStream>> {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        WebSocket::send(self, Message::binary(message)).map_err(|_| LOST.into())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.read() {
            Ok(Message::Binary(message)) => Ok(Some(message.to_vec())),
            // Locked words are bytes. Plain ones are the cloud's: it is over.
            Ok(Message::Text(why)) => Err(why.chars().take(80).collect()),
            Ok(Message::Close(_)) => Err("It was closed there.".into()),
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
pub(super) fn connect(
    url: &str,
    owner: &str,
) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, String> {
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

/// What one look needs from the rest of Mikuda.
struct Room<'a> {
    system: &'a dyn System,
    guard: &'a Guard,
    may: &'a dyn Fn() -> bool,
    /// The computer that looks. `None`: the phone does.
    computer: Option<&'a str>,
    /// Tell the user, in the chat.
    note: &'a dyn Fn(&str),
}

impl Room<'_> {
    /// Whether who looks may also be the user's mouse and keyboard.
    fn may_control(&self) -> bool {
        let switch = match self.computer {
            Some(_) => PC_CONTROL,
            None => CONTROL,
        };
        (self.may)() && settings::on(self.system, switch) == Some(true) && self.guard.may_act()
    }

    /// Tell the user what the phone or the computer does.
    fn tell(&self, does: &str) {
        (self.note)(&told(self.system, self.computer, does, ""));
    }
}

/// A line for the chat: who, what it does, and why.
fn told(system: &dyn System, computer: Option<&str>, does: &str, why: &str) -> String {
    let end = if why.is_empty() { "" } else { " " };
    let Some(name) = computer else {
        return format!("Your phone {does}{end}{why}");
    };
    let said = finish(&format!("{} {does}", own(name)), chosen(system));
    format!("{said}{end}{}", shown(&for_computer(why)))
}

/// The same reasons, when it is a computer and not the phone.
fn for_computer(why: &str) -> String {
    let why = why.replace("so your phone", "so your other computer");
    let why = why.replace("Your phone", "Your other computer");
    why.replace("The line to your phone", "The line to your other computer")
        .replace("from the phone", "from the other computer")
}

const TOOK: &str = "controls this computer now.";
const LET_GO: &str = "no longer controls this computer.";

struct Look<'a> {
    room: Room<'a>,
    key: [u8; 32],
    session: [u8; 16],
    /// Its own, so it is not counted as shown to an AI.
    eyes: &'a Eyes,
    hand: Hand<'a>,
    frames: Frames,
    far: Way<&'a mut dyn Line>,
    near: Option<Way<Near>>,
    door: Option<Door>,
    strangers: Vec<(Way<Near>, Duration)>,
    offers: u32,
    /// How often it went to a door of the other computer.
    visits: u32,
    /// The phone proved that it has the key. Before that it gets no picture.
    greeted: bool,
    /// It can put parts into its picture.
    parts: bool,
    /// Which screen.
    at: usize,
    /// When it last heard, spoke, saw something move, and made a picture.
    heard: Duration,
    said: Duration,
    moved: Duration,
    shot: Option<Duration>,
    /// Not before this, for the sake of the user's data.
    rests: Duration,
    told: Value,
    stops: u64,
}

/// Shows the screen until one side ends it. Says why it ended.
fn show(room: Room, key: &[u8; 32], session: [u8; 16], line: &mut dyn Line) -> String {
    let eyes = Eyes::default();
    let now = room.system.now();
    let mut look = Look {
        key: *key,
        session,
        eyes: &eyes,
        hand: Hand::new(room.system, room.guard, &eyes),
        frames: Frames::default(),
        far: Way::new(line, key, session, (FROM_PC, FROM_PHONE)),
        near: None,
        door: None,
        strangers: Vec::new(),
        offers: 0,
        visits: 0,
        greeted: false,
        parts: false,
        at: 0,
        heard: now,
        said: now,
        moved: now,
        shot: None,
        rests: now,
        told: Value::Null,
        stops: room.guard.stops(),
        room,
    };
    let why = look.run().unwrap_or_else(|why| why);
    if look.hand.has() {
        look.room.tell(LET_GO);
    }
    why
}

impl Look<'_> {
    /// The reason it ended: `Ok` when it was decided here, and the phone was
    /// told; an error when the line broke.
    fn run(&mut self) -> Result<String, String> {
        let (system, guard) = (self.room.system, self.room.guard);
        let began = system.now();
        let (mut checked, mut asked, mut awake) = (None::<Duration>, began, began);
        let fresh = random(16);
        if fresh.len() != 32 {
            return Err("This computer gave no random numbers.".into());
        }
        self.far.word(&json!({"here": true, "fresh": fresh}))?;
        // From here on both use the new key, also straight.
        self.key = mixed(&self.key, &fresh);
        self.far.ours = Lock::new(&self.key, self.session, FROM_PC);
        self.far.theirs = Lock::new(&self.key, self.session, FROM_PHONE);
        loop {
            let now = system.now();
            let mut over = None;
            if checked.is_none_or(|at| now.saturating_sub(at) >= CHECK) {
                checked = Some(now);
                let last = self
                    .hand
                    .touched
                    .map_or(began, |touched| touched.max(began));
                if !(self.room.may)() {
                    over = Some("The live screen was switched off.");
                } else if now.saturating_sub(last) >= LONGEST_LOOK {
                    over = Some("15 minutes are over.");
                } else if self.hand.has() && !self.room.may_control() {
                    self.hand.give_back();
                    self.took_away("It was switched off on your computer.")?;
                }
            }
            if guard.stops() != self.stops {
                over = Some("Stopped on your computer.");
            }
            if let Some(why) = over {
                let why = &self.to_them(why);
                let word = json!({ "over": why });
                if let Some(near) = &mut self.near {
                    let _ = near.word(&word);
                }
                let _ = self.far.word(&word);
                return Ok(why.clone());
            }
            if let Some(why) = self.hand.lost() {
                self.took_away(why)?;
            }
            self.hand.check_hold();
            self.greet();
            // The straight way first. The cloud's line only waits then.
            let mut word = None;
            if let Some(near) = &mut self.near {
                match near.next() {
                    Ok(Some(said)) => word = Some((said, true)),
                    Ok(None) => {}
                    Err(_) => self.near_broke(),
                }
            }
            let rests = self.near.is_some();
            if word.is_none() && (!rests || now.saturating_sub(asked) >= FAR_RESTS) {
                asked = now;
                word = self.far.next()?.map(|said| (said, false));
            } else if word.is_none() {
                system.sleep(Duration::from_millis(5));
            }
            if rests && now.saturating_sub(awake) >= FAR_AWAKE {
                awake = now;
                self.far.word(&json!({"still": true}))?;
            }
            if let Some((word, near)) = word {
                self.answer(&word, near)?;
                // A finger that moves all the time must not keep the pictures.
                if !self.late() {
                    continue;
                }
            }
            if system.now().saturating_sub(self.heard) >= QUIET {
                return Err(LOST.into());
            }
            if self.due() {
                self.picture()?;
            }
        }
    }

    /// To the phone, by the way that is open now. The straight one may break:
    /// then the cloud's goes on.
    fn say(&mut self, kind: u8, body: &[u8]) -> Result<Option<u64>, String> {
        if let Some(near) = &mut self.near {
            match near.say(kind, body) {
                Ok(number) => {
                    near.waits.push(number);
                    return Ok(Some(number));
                }
                Err(_) => {
                    self.near_broke();
                    return Ok(None);
                }
            }
        }
        let number = self.far.say(kind, body)?;
        self.far.waits.push(number);
        Ok(Some(number))
    }

    fn word(&mut self, word: &Value) -> Result<(), String> {
        self.say(b'J', word.to_string().as_bytes()).map(drop)
    }

    /// The phone gets all of it again, by the other way.
    fn anew(&mut self) {
        self.frames.forget();
        self.told = Value::Null;
        self.far.waits.clear();
        (self.shot, self.rests) = (None, self.room.system.now());
    }

    fn near_broke(&mut self) {
        self.near = None;
        self.hand.let_go();
        self.anew();
    }

    fn took_away(&mut self, why: &str) -> Result<(), String> {
        let note = told(self.room.system, self.room.computer, LET_GO, why);
        (self.room.note)(&note);
        self.word(&json!({ "lost": self.to_them(why) }))
    }

    /// A reason, as it is read on the other side.
    fn to_them(&self, why: &str) -> String {
        match self.room.computer {
            Some(_) => for_computer(&why.replace("your computer", "that computer")),
            None => why.into(),
        }
    }

    /// Whoever comes to the door must show the key first.
    fn greet(&mut self) {
        let now = self.room.system.now();
        if self.near.is_none()
            && self.strangers.len() < STRANGERS
            && let Some(line) = self.door.as_ref().and_then(Door::knock)
        {
            let way = Way::new(line, &self.key, self.session, (NEAR_PC, NEAR_PHONE));
            self.strangers.push((way, now));
        }
        let mut known = None;
        self.strangers.retain_mut(|(way, came)| match way.next() {
            Ok(None) => now.saturating_sub(*came) < STRANGER,
            Ok(Some(word)) if word["hello"] == true && known.is_none() => {
                // Moved out below. What stays here is an empty line.
                known = Some(());
                true
            }
            _ => false,
        });
        if known.is_some()
            && let Some(at) = self
                .strangers
                .iter()
                .position(|(way, _)| way.theirs.last > 0)
        {
            let (way, _) = self.strangers.swap_remove(at);
            self.strangers.clear();
            self.hand.let_go();
            self.anew();
            (self.near, self.heard) = (Some(way), now);
        }
    }

    /// What the phone said.
    fn answer(&mut self, word: &Value, near: bool) -> Result<(), String> {
        let (system, guard) = (self.room.system, self.room.guard);
        self.heard = system.now();
        if word["hello"] == true && !self.greeted {
            self.greeted = true;
            self.parts = word["parts"] == true;
            if self.parts {
                self.door = system.near_address().and_then(Door::open);
            }
        }
        if !self.greeted {
            return Ok(());
        }
        if self.parts
            && !near
            && self.near.is_none()
            && self.strangers.is_empty()
            && self.offers < OFFERS
            && (word["hello"] == true || word["door"] == true)
            && let Some(door) = &self.door
        {
            self.offers += 1;
            let address = door.address.to_string();
            self.word(&json!({ "near": address }))?;
        }
        // Where this computer may have no door, the other one has one. Who
        // is there still has to show the key, like anyone at ours.
        if self.room.computer.is_some()
            && !near
            && self.near.is_none()
            && self.strangers.len() < STRANGERS
            && self.visits < OFFERS
            && let Some(address) = word["at"].as_str()
        {
            self.visits += 1;
            if let Some(line) = address
                .parse()
                .ok()
                .and_then(|address| Near::to(address, NEAR_TIME))
            {
                let way = Way::new(line, &self.key, self.session, (NEAR_PC, NEAR_PHONE));
                self.strangers.push((way, system.now()));
            }
        }
        if word["stop"] == true {
            guard.stop_from_phone();
            self.stops = guard.stops();
            self.word(&json!({"stopped": true}))?;
        }
        if let Some(next) = word["screen"].as_u64() {
            self.at = next as usize;
            self.frames.forget();
            self.shot = None;
        }
        match word["control"].as_bool() {
            Some(true) if !self.room.may_control() => {
                let why = self.to_them("Switch it on at your computer first.");
                self.word(&json!({ "no": why }))?;
            }
            Some(true) if !self.hand.has() => match self.hand.take() {
                Ok(()) => self.room.tell(TOOK),
                Err(why) => self.word(&json!({ "no": self.to_them(&why) }))?,
            },
            Some(false) if self.hand.has() => {
                self.hand.give_back();
                self.room.tell(LET_GO);
            }
            _ => {}
        }
        // What the finger did comes by one way only, so nothing overtakes.
        if near == self.near.is_some() {
            let monitors = system.monitors().unwrap_or_default();
            let monitor = monitors.get(self.at).or(monitors.first());
            match self.hand.does(word, &self.frames, monitor) {
                Some(Ok(())) => self.moved = system.now(),
                Some(Err(why)) if self.hand.has() => match self.hand.lost() {
                    Some(why) => self.took_away(why)?,
                    None => self.word(&json!({ "no": self.to_them(&why) }))?,
                },
                _ => {}
            }
        }
        Ok(())
    }

    fn every(&self) -> Duration {
        let now = self.room.system.now();
        let quick = self.parts && (self.near.is_some() || self.hand.has());
        match quick {
            true if now.saturating_sub(self.moved) < LIVELY => FAST,
            true => OFTEN,
            false => EVERY,
        }
    }

    fn due(&self) -> bool {
        let now = self.room.system.now();
        let quick = self.parts && (self.near.is_some() || self.hand.has());
        let waits = self
            .near
            .as_ref()
            .map_or(&self.far.waits, |near| &near.waits);
        self.greeted
            && now >= self.rests
            && waits.len() < if quick { ON_THE_WAY } else { 1 }
            && self
                .shot
                .is_none_or(|shot| now.saturating_sub(shot) >= self.every())
    }

    fn late(&self) -> bool {
        let now = self.room.system.now();
        let shot = self.shot.unwrap_or(now);
        self.due() && now.saturating_sub(shot) >= self.every() * 2
    }

    /// Look at the screen, and send what is new.
    fn picture(&mut self) -> Result<(), String> {
        let (system, guard) = (self.room.system, self.room.guard);
        let now = system.now();
        self.shot = Some(now);
        let monitors = system.monitors().unwrap_or_default();
        self.at = if self.at < monitors.len() { self.at } else { 0 };
        let monitor = monitors.get(self.at);
        let front = system.front();
        let longest = match self.near {
            Some(_) => LONGEST_NEAR,
            None => LONGEST,
        };
        let seen = monitor.and_then(|monitor| {
            sight::see_small(system, self.eyes, monitor, front.as_ref(), longest).ok()
        });
        let seen = seen.filter(|view| view.hidden.is_none());
        let private = seen.is_none()
            && front
                .as_ref()
                .is_some_and(|front| self.eyes.private(system, front).is_some());
        let state = guard.state();
        let mut state = json!({
            "screens": monitors.len(), "at": self.at, "hidden": seen.is_none(),
            "private": private, "works": matches!(state, State::Running | State::Asking),
            "asks": state == State::Asking,
        });
        if self.parts {
            state["may"] = self.room.may_control().into();
            state["control"] = self.hand.has().into();
            state["cmd"] = system.main_key().into();
            let pointer = system.pointer();
            if self.hand.has()
                && let Some(monitor) = monitor.filter(|one| one.area.contains(pointer.0, pointer.1))
            {
                let (x, y) = monitor.part(pointer.0, pointer.1);
                state["pointer"] = json!([x, y]);
            }
        }
        // It may have been switched off while the picture was made.
        if !(self.room.may)() {
            return Ok(());
        }
        if state != self.told || now.saturating_sub(self.said) >= ALIVE {
            self.word(&state)?;
            (self.told, self.said) = (state, now);
        }
        let (Some(view), Some(monitor)) = (seen, monitor) else {
            self.frames.forget();
            return Ok(());
        };
        let file = match self.frames.news(&view, monitor, now) {
            News::Nothing => return Ok(()),
            News::Parts(parts) if self.parts => {
                some(&view.picture, &parts).map(|file| (b'R', file))
            }
            _ => None,
        };
        let file = file.or_else(|| whole(&view.picture).map(|file| (b'P', file)));
        let Some((kind, file)) = file else {
            return Ok(());
        };
        let bytes = match self.near {
            Some(_) => NEAR_BYTES,
            None if self.parts => FAR_BYTES,
            None => f64::INFINITY,
        };
        self.rests = now + Duration::from_secs_f64(file.len() as f64 / bytes);
        let front = front.map(|front| front.id);
        if let Some(number) = self.say(kind, &file)? {
            let few = self.hand.has();
            self.frames
                .sent(number, view, monitor, front.as_deref(), few);
            (self.said, self.moved) = (now, now);
        }
        Ok(())
    }
}

/// The whole picture as one file, small enough for one message.
fn whole(picture: &Picture) -> Option<Vec<u8>> {
    QUALITIES
        .iter()
        .filter_map(|quality| jpeg::file(picture, *quality))
        .find(|file| file.len() <= SHOT_MOST)
}

/// The parts that changed: for each its place and size, two bytes each, how
/// long its file is, four, and the file. `None` when that is too much.
fn some(picture: &Picture, parts: &[Rect]) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    for part in parts {
        let file = jpeg::file(&picture.part(*part), QUALITIES[0])?;
        for number in [part.x, part.y, part.width, part.height] {
            all.extend(u16::try_from(number).ok()?.to_be_bytes());
        }
        all.extend(u32::try_from(file.len()).ok()?.to_be_bytes());
        all.extend(file);
    }
    (all.len() <= SHOT_MOST).then_some(all)
}

/// How quickly this computer makes pictures for the phone. Nothing is kept or
/// sent.
pub fn try_speed(system: &dyn System) -> Result<(), String> {
    const TURNS: u32 = 20;
    let eyes = Eyes::default();
    let monitors = system.monitors()?;
    let monitor = monitors.first().ok_or("There is no screen.")?;
    for longest in [LONGEST, LONGEST_NEAR] {
        let mut frames = Frames::default();
        let (mut see, mut compare, mut pack) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        let mut bytes = 0;
        for number in 0..TURNS {
            let front = system.front();
            let began = system.now();
            let view = sight::see_small(system, &eyes, monitor, front.as_ref(), longest)?;
            if let Some(why) = view.hidden {
                return Err(why);
            }
            let seen = system.now();
            frames.news(&view, monitor, seen);
            let compared = system.now();
            bytes = whole(&view.picture).map_or(0, |file| file.len());
            see += seen - began;
            compare += compared - seen;
            pack += system.now() - compared;
            frames.sent(number.into(), view, monitor, None, true);
        }
        println!(
            "{longest} dots: seen in {:?}, compared in {:?}, packed in {:?} ({} KB)",
            see / TURNS,
            compare / TURNS,
            pack / TURNS,
            bytes / 1000
        );
    }
    Ok(())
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
        *self.seen_by.lock().unwrap_or_else(|e| e.into_inner()) = asked.computer.clone();
        let (cloud, story, guard) = (self.clone(), story.clone(), guard.clone());
        let over = over.clone();
        thread::spawn(move || {
            let _seen = Seen(&cloud.seen);
            let why = cloud.one_look(&asked, &guard, &story, &over);
            if let Some(why) = why {
                let computer = asked.computer.as_deref();
                let said = told(
                    &*cloud.system,
                    computer,
                    "no longer sees this screen.",
                    &why,
                );
                story.add(Who::Note, &said, None);
            }
        });
    }

    /// Where the lines through the cloud begin.
    pub(super) fn socket_address(&self) -> Option<String> {
        let address = self.address()?.replacen("https://", "wss://", 1);
        #[cfg(test)]
        let address = match std::env::var("MIKUDA_NEAR") {
            Ok(near) => near.replacen("http://", "ws://", 1),
            Err(_) => address,
        };
        Some(address)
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
        let computer = asked.computer.as_deref();
        let switch = computer.map_or(SCREEN, |_| PC_SCREEN);
        let may = || shows(system, switch) && !over.load(Ordering::Relaxed);
        if !may() {
            return None;
        }
        let key = match computer {
            Some(_) => ring::look(&self.ring().ok()?.key, &asked.session),
            None => key_for(system, asked),
        }?;
        let session = bytes(&asked.session)?;
        let (owner, _) = self.keys()?;
        let address = self.socket_address()?;
        let url = match computer {
            Some(_) => format!("{address}/files?for=screen&session={}", asked.session),
            None => format!("{address}/screen?session={}", asked.session),
        };
        let mut line = connect(&url, &owner).ok()?;
        let room = Room {
            system,
            guard,
            may: &may,
            computer,
            note: &|words| story.add(Who::Note, words, None),
        };
        room.tell("sees this screen now.");
        let why = show(room, &key, session, &mut line);
        Line::close(&mut line);
        Some(why)
    }
}

#[cfg(test)]
mod tests;
