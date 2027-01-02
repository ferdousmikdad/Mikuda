//! This computer looks at another one of the user's, and is its mouse and
//! keyboard when that was allowed there (`safety.md` 12zk). It is the same
//! look as the phone's: the other computer checks each touch. Nothing of the
//! picture is kept here; it goes only to Mikuda's own window.

use std::{
    collections::VecDeque,
    net::SocketAddr,
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{
    super::{Cloud, bridge::Computer, random, ring},
    FROM_PC, FROM_PHONE, LISTEN, Line, Lock, NEAR_PC, NEAR_PHONE, NEAR_TIME, SHOT_MOST, Way, bytes,
    connect, for_computer, mixed,
    near::{Door, Near},
};
use crate::{settings, system::System, tongue::own};

const NO_ANSWER: &str = "That computer did not answer.";
const BROKE: &str = "The line to that computer broke.";
const OLD: &str = "Mikuda on that computer is older. Update it there.";
/// It comes within so long, and later says something every 5 seconds.
const ANSWERS: Duration = Duration::from_secs(30);
const QUIET: Duration = Duration::from_secs(15);
/// The page asks all the time. When it does not, it was closed.
const PAGE_GONE: Duration = Duration::from_secs(12);
/// One question of the page waits so long for something new.
const PAGE_WAITS: Duration = Duration::from_secs(3);
/// The door is asked for again so long after the straight way broke.
const AGAIN: Duration = Duration::from_secs(3);
/// When the other computer offers no door for so long, this one does. Who
/// comes there has so long to show the key.
const OFFERS: Duration = Duration::from_millis(1500);
const STRANGER: Duration = Duration::from_secs(5);
const FAR_RESTS: Duration = Duration::from_millis(250);
/// What the page may have waiting, and how long one word may be.
const WORDS_MOST: usize = 400;
const WORD_MOST: usize = 1500;

/// What the page may say, and nothing else.
const WORDS: [&str; 11] = [
    "tap", "down", "move", "up", "scroll", "text", "press", "away", "control", "screen", "stop",
];
/// These do something there. Only a real hand here may send them.
const DOES: [&str; 5] = ["tap", "down", "text", "press", "away"];

/// Something for the page.
#[derive(Debug, PartialEq)]
pub struct Came {
    /// `J` words, `P` a picture, `R` parts of one, `O` it is over, `N` nothing.
    pub kind: u8,
    /// The number of a picture, which each touch is about.
    pub number: u64,
    pub body: Vec<u8>,
}

struct Waits {
    near: bool,
    came: Came,
}

struct State {
    says: VecDeque<Value>,
    comes: VecDeque<Waits>,
    /// What the page got and has not shown yet.
    given: Option<(bool, u64)>,
    asked: Duration,
    over: Option<String>,
}

pub struct Visit {
    id: u32,
    state: Mutex<State>,
    bell: Condvar,
}

impl Visit {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn end(&self, why: &str) {
        let mut state = self.lock();
        if state.over.is_none() {
            state.over = Some(why.into());
            state.comes.clear();
            state.says.clear();
        }
        self.bell.notify_all();
    }
}

/// One look at a time.
#[derive(Default)]
pub struct Visits {
    now: Mutex<Option<Arc<Visit>>>,
    last: AtomicU32,
}

impl Visits {
    fn find(&self, id: u32) -> Option<Arc<Visit>> {
        let now = self.now.lock().unwrap_or_else(|e| e.into_inner());
        now.clone().filter(|visit| visit.id == id)
    }

    fn begin(&self, now: Duration) -> Arc<Visit> {
        let visit = Arc::new(Visit {
            id: self.last.fetch_add(1, Ordering::Relaxed) + 1,
            state: Mutex::new(State {
                says: VecDeque::new(),
                comes: VecDeque::new(),
                given: None,
                asked: now,
                over: None,
            }),
            bell: Condvar::new(),
        });
        let mut all = self.now.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(before) = all.replace(visit.clone()) {
            before.end("");
        }
        visit
    }
}

/// Whether these words need a real hand at this computer.
pub fn needs_hand(words: &Value) -> bool {
    let all = words.as_array().into_iter().flatten();
    let does = |word: &Value| DOES.iter().any(|name| !word[*name].is_null());
    all.into_iter()
        .any(|word| does(word) || word["control"] == true)
}

/// The two ways to the other computer.
struct There<'a> {
    system: &'a dyn System,
    visit: &'a Visit,
    key: [u8; 32],
    session: [u8; 16],
    far: Way<&'a mut dyn Line>,
    near: Option<Way<Near>>,
    /// Went to the door, and nothing was heard there yet.
    coming: Option<(Way<Near>, Duration)>,
    /// A door here, for a computer that may have none.
    door: Option<Door>,
    offer: Option<Duration>,
    again: Option<Duration>,
    heard: Duration,
}

impl There<'_> {
    fn say(&mut self, word: &Value) -> Result<(), String> {
        let plain = word.to_string();
        if let Some(near) = &mut self.near {
            if speak(near, &plain).is_ok() {
                return Ok(());
            }
            self.near_broke();
            return Ok(());
        }
        speak(&mut self.far, &plain).map_err(|why| self.why_over(why))
    }

    /// The line is closed: perhaps the other side had said why before.
    fn why_over(&mut self, broke: String) -> String {
        loop {
            match self.far.plain() {
                Ok(Some(plain)) => {
                    let word = plain
                        .strip_prefix(b"J")
                        .map(serde_json::from_slice::<Value>);
                    if let Some(Ok(word)) = word
                        && let Some(why) = word["over"].as_str()
                    {
                        return why.into();
                    }
                }
                Ok(None) => return broke,
                Err(why) if why == super::LOST => return broke,
                Err(why) => return for_computer(&why),
            }
        }
    }

    fn near_broke(&mut self) {
        self.near = None;
        self.straight(false);
        let now = self.system.now();
        (self.again, self.offer) = (Some(now + AGAIN), Some(now + AGAIN + OFFERS));
    }

    /// To the door of the other computer, if both are in the same network.
    fn go(&mut self, address: &str) {
        if self.near.is_some() || self.coming.is_some() {
            return;
        }
        let line = address
            .parse::<SocketAddr>()
            .ok()
            .and_then(|address| Near::to(address, NEAR_TIME));
        if let Some(line) = line {
            self.greet(line);
        }
    }

    /// Say hello on a straight line. It is used only when the answer shows
    /// that the other computer is there.
    fn greet(&mut self, line: Near) {
        let line = line.up_to(SHOT_MOST + 1000);
        let mut way = Way::new(line, &self.key, self.session, (NEAR_PHONE, NEAR_PC));
        if speak(&mut way, &json!({"hello": true, "parts": true}).to_string()).is_ok() {
            self.coming = Some((way, self.system.now()));
        }
    }

    /// Tell the other computer where the door here is, and see who came.
    fn open_door(&mut self, now: Duration) -> Result<(), String> {
        if self.near.is_some() || self.coming.is_some() {
            return Ok(());
        }
        if self.offer.is_some_and(|at| now >= at) {
            self.offer = None;
            self.door = self.system.near_address().and_then(Door::open);
            if let Some(door) = &self.door {
                let address = door.address.to_string();
                return self.say(&json!({ "at": address }));
            }
        }
        if let Some(line) = self.door.as_ref().and_then(Door::knock) {
            self.greet(line);
        }
        Ok(())
    }

    /// What the other computer sent. `near`: by which way.
    fn take(&mut self, plain: &[u8], near: bool) -> Result<(), String> {
        self.heard = self.system.now();
        let (kind, body) = plain.split_first().ok_or(BROKE)?;
        let number = match &self.near {
            Some(way) if near => way.theirs.last,
            _ => self.far.theirs.last,
        };
        // What was still on its way over the cloud is older.
        let old = near != self.near.is_some();
        if *kind != b'J' {
            if !old && matches!(kind, b'P' | b'R') {
                self.give(near, *kind, number, body.to_vec());
            }
            return Ok(());
        }
        let word: Value = serde_json::from_slice(body).map_err(|_| BROKE)?;
        if let Some(why) = word["over"].as_str() {
            return Err(why.into());
        }
        if old || word["still"] == true {
            return Ok(());
        }
        match word["near"].as_str() {
            Some(address) => self.go(address),
            None => self.give(near, b'J', number, body.to_vec()),
        }
        self.say(&json!({ "seen": number }))
    }

    /// The page says which way it goes.
    fn straight(&self, yes: bool) {
        let word = json!({ "straight": yes }).to_string();
        self.give(yes, b'J', 0, word.into_bytes());
    }

    fn give(&self, near: bool, kind: u8, number: u64, body: Vec<u8>) {
        let mut state = self.visit.lock();
        if state.over.is_none() {
            let came = Came { kind, number, body };
            state.comes.push_back(Waits { near, came });
            self.visit.bell.notify_all();
        }
    }

    /// Until one side ends it. The error says why.
    fn run(&mut self) -> Result<(), String> {
        let mut asked = self.system.now();
        let mut checked = asked;
        self.say(&json!({"hello": true, "parts": true}))?;
        loop {
            let now = self.system.now();
            let words: Vec<Value> = {
                let mut state = self.visit.lock();
                if state.over.is_some() || now.saturating_sub(state.asked) >= PAGE_GONE {
                    return Ok(());
                }
                state.says.drain(..).collect()
            };
            for mut word in words {
                // The page had it from the way that is open now, or it is old.
                let by = word.as_object_mut().and_then(|all| all.remove("by_near"));
                if by
                    .and_then(|near| near.as_bool())
                    .is_some_and(|near| near != self.near.is_some())
                {
                    continue;
                }
                self.say(&word)?;
            }
            if now.saturating_sub(checked) >= AGAIN {
                checked = now;
                if settings::private(self.system) {
                    return Err(settings::PRIVATE.into());
                }
            }
            if now.saturating_sub(self.heard) >= QUIET {
                return Err(BROKE.into());
            }
            if self.again.is_some_and(|at| now >= at) {
                self.again = None;
                self.say(&json!({"door": true}))?;
            }
            self.open_door(now)?;
            if let Some((way, came)) = &mut self.coming {
                match way.plain() {
                    Ok(None) if now.saturating_sub(*came) >= STRANGER => self.coming = None,
                    Ok(None) => {}
                    Ok(Some(plain)) => {
                        self.near = self.coming.take().map(|(way, _)| way);
                        self.door = None;
                        // All of it comes again by this way.
                        let mut state = self.visit.lock();
                        state.comes.retain(|one| one.came.kind == b'J');
                        drop(state);
                        self.straight(true);
                        self.take(&plain, true)?;
                    }
                    Err(_) => self.coming = None,
                }
            }
            if let Some(way) = &mut self.near {
                match way.plain() {
                    Ok(Some(plain)) => {
                        self.take(&plain, true)?;
                        continue;
                    }
                    Ok(None) => {}
                    Err(_) => self.near_broke(),
                }
            }
            // The cloud's line only waits while all goes straight.
            if self.near.is_none() || now.saturating_sub(asked) >= FAR_RESTS {
                asked = now;
                if let Some(plain) = self.far.plain().map_err(|why| for_computer(&why))? {
                    self.take(&plain, false)?;
                }
            } else {
                self.system.sleep(Duration::from_millis(3));
            }
        }
    }
}

fn speak<L: Line>(way: &mut Way<L>, plain: &str) -> Result<(), String> {
    let locked = way.ours.close(plain.as_bytes()).ok_or(BROKE)?;
    way.line.send(locked).map_err(|_| BROKE.into())
}

/// One look, from the first word of the other computer to its end.
fn look<'a>(
    system: &'a dyn System,
    visit: &'a Visit,
    key: &[u8; 32],
    session: [u8; 16],
    line: &'a mut dyn Line,
) -> Result<(), String> {
    let mut far = Way::new(line, key, session, (FROM_PHONE, FROM_PC));
    let began = system.now();
    let here = loop {
        if visit.lock().over.is_some() {
            return Ok(());
        }
        if system.now().saturating_sub(began) >= ANSWERS {
            return Err(NO_ANSWER.into());
        }
        match far.plain().map_err(|why| for_computer(&why))? {
            Some(plain) => break plain,
            None => system.sleep(LISTEN),
        }
    };
    let word: Value = here
        .strip_prefix(b"J")
        .and_then(|word| serde_json::from_slice(word).ok())
        .ok_or(BROKE)?;
    let fresh = word["fresh"].as_str().filter(|fresh| fresh.len() == 32);
    let key = mixed(key, fresh.ok_or(OLD)?);
    far.ours = Lock::new(&key, session, FROM_PHONE);
    far.theirs = Lock::new(&key, session, FROM_PC);
    There {
        system,
        visit,
        key,
        session,
        far,
        near: None,
        coming: None,
        door: None,
        offer: Some(system.now() + OFFERS),
        again: None,
        heard: system.now(),
    }
    .run()
}

impl Cloud {
    /// The other computer, if it shows its screen now.
    fn shows(&self, to: &str) -> Result<Computer, String> {
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let now = self.call("now", None)?;
        self.lock().hears(&now);
        let me = self.me();
        let found = {
            let state = self.lock();
            let mut all = state.computers.iter();
            all.find(|one| one.id == to && one.id != me).cloned()
        };
        let found = found.ok_or("That computer is not in your bridge.")?;
        let name = own(&found.name);
        if !found.on {
            return Err(format!("{name} is off."));
        }
        if !found.seen {
            return Err(format!(
                "{name} does not show its screen. Switch it on there: Settings, Phone and \
                 cloud, \"My other computers may see this screen\"."
            ));
        }
        Ok(found)
    }

    /// Open another computer's screen in Mikuda's window. Each time the
    /// system asks for the password or finger first. Gives its number.
    pub fn visit(self: &Arc<Self>, to: &str) -> Result<u32, String> {
        let there = self.shows(to)?;
        self.system
            .is_it_you(&format!("open your computer \"{}\" here", there.name))?;
        let ring = self.ring()?;
        let session = random(16);
        let key = ring::look(&ring.key, &session).ok_or(BROKE)?;
        let named = bytes(&session).ok_or(BROKE)?;
        let (owner, _) = self.keys().ok_or(BROKE)?;
        let address = self.socket_address().ok_or(BROKE)?;
        let url = format!("{address}/files?for=screen&session={session}&to={to}");
        let mut line = connect(&url, &owner)
            .map_err(|_| "That computer could not be reached just now. Try again.")?;
        let visit = self.visits.begin(self.system.now());
        let (cloud, id) = (self.clone(), visit.id);
        thread::spawn(move || {
            let why = look(&*cloud.system, &visit, &key, named, &mut line);
            Line::close(&mut line);
            visit.end(&why.err().unwrap_or_default());
        });
        Ok(id)
    }

    /// The next thing for the page. Asking again says that the last one is
    /// shown, so a slow page never gets more than it can draw.
    pub fn visit_next(&self, id: u32) -> Came {
        let over = |why: &str| Came {
            kind: b'O',
            number: 0,
            body: why.into(),
        };
        let Some(visit) = self.visits.find(id) else {
            return over("");
        };
        let until = Instant::now() + PAGE_WAITS;
        let mut state = visit.lock();
        if let Some((near, number)) = state.given.take() {
            let seen = json!({"seen": number, "by_near": near});
            state.says.push_back(seen);
        }
        loop {
            state.asked = self.system.now();
            if let Some(why) = &state.over {
                return over(why);
            }
            if let Some(one) = state.comes.pop_front() {
                if one.came.kind != b'J' {
                    state.given = Some((one.near, one.came.number));
                }
                return one.came;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Came {
                    kind: b'N',
                    number: 0,
                    body: Vec::new(),
                };
            }
            let woken = visit.bell.wait_timeout(state, left);
            state = woken.unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// What the user's mouse and keys did on the picture.
    pub fn visit_says(&self, id: u32, words: &Value) -> Result<(), String> {
        let visit = self.visits.find(id).ok_or("It is closed.")?;
        let words = words.as_array().ok_or("Broken request.")?;
        let fine = |word: &Value| {
            word.to_string().len() <= WORD_MOST
                && WORDS.iter().filter(|name| !word[**name].is_null()).count() == 1
                && word.as_object().is_some_and(|all| {
                    all.keys().all(|name| {
                        WORDS.contains(&name.as_str())
                            || ["on", "button", "at"].contains(&name.as_str())
                    })
                })
        };
        let mut state = visit.lock();
        if !words.iter().all(fine) || state.says.len() + words.len() > WORDS_MOST {
            return Err("Broken request.".into());
        }
        state.says.extend(words.iter().cloned());
        Ok(())
    }

    pub fn visit_end(&self, id: u32) {
        if let Some(visit) = self.visits.find(id) {
            visit.end("");
        }
    }
}

#[cfg(test)]
mod tests;
