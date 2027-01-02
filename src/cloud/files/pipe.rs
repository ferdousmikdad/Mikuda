//! One errand between two devices: a line through the cloud, and a straight
//! one when both are in the same network. Both are locked with a key that
//! only the two have, and the giving side puts something new into it each
//! time, so an old errand played again opens nothing.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::super::{
    random,
    screen::{
        Line, Lock, bytes,
        near::{Door, Near},
    },
};
use crate::system::System;

/// One piece of a file, and what one message may have at most.
pub const PIECE: usize = 512 * 1024;
const MOST: usize = PIECE + 200;
pub const BROKE: &str = "The line between the two devices broke.";
/// How long the straight way may take to open. The other way is there.
const NEAR_TIME: Duration = Duration::from_millis(900);
const STRANGERS: u32 = 3;
const NEAR_SHAKE: Duration = Duration::from_secs(2);
/// While all goes straight, the cloud's line only waits. It is asked so
/// often, and kept awake so often.
const FAR_RESTS: Duration = Duration::from_millis(300);
const FAR_AWAKE: Duration = Duration::from_secs(20);

/// Which side this is: who asks, or who gives.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Ask,
    Give,
}

impl Side {
    /// The marks of what it says and of what it hears.
    fn marks(self, near: bool) -> (u8, u8) {
        match (self, near) {
            (Self::Ask, false) => (b'a', b'g'),
            (Self::Give, false) => (b'g', b'a'),
            (Self::Ask, true) => (b'A', b'G'),
            (Self::Give, true) => (b'G', b'A'),
        }
    }
}

#[derive(Debug)]
pub enum Said {
    Word(Value),
    /// A piece of a file, and where it begins.
    Piece(u64, Vec<u8>),
}

struct Way {
    line: Box<dyn Line + Send>,
    ours: Lock,
    theirs: Lock,
}

impl Way {
    fn new(line: Box<dyn Line + Send>, key: &[u8; 32], session: [u8; 16], from: (u8, u8)) -> Self {
        Self {
            line,
            ours: Lock::new(key, session, from.0),
            theirs: Lock::new(key, session, from.1),
        }
    }

    fn send(&mut self, plain: &[u8]) -> Result<(), String> {
        let locked = self.ours.close(plain).ok_or(BROKE)?;
        self.line.send(locked).map_err(|_| BROKE.to_string())
    }

    fn next(&mut self) -> Result<Option<Said>, String> {
        let Some(message) = self.line.next().map_err(|_| BROKE)? else {
            return Ok(None);
        };
        let plain = self.theirs.open(&message).ok_or(BROKE)?;
        let said = match plain.split_first() {
            Some((b'J', word)) => serde_json::from_slice(word).ok().map(Said::Word),
            Some((b'D', rest)) => rest
                .split_first_chunk::<8>()
                .map(|(at, piece)| Said::Piece(u64::from_be_bytes(*at), piece.to_vec())),
            _ => None,
        };
        said.map(Some).ok_or_else(|| BROKE.into())
    }

    /// The next one, within this time.
    fn within(&mut self, system: &dyn System, time: Duration) -> Option<Said> {
        let start = system.now();
        while system.now().saturating_sub(start) < time {
            match self.next() {
                Ok(Some(said)) => return Some(said),
                Ok(None) => system.sleep(Duration::from_millis(3)),
                Err(_) => return None,
            }
        }
        None
    }
}

pub struct Pipe {
    system: Arc<dyn System>,
    side: Side,
    key: [u8; 32],
    session: [u8; 16],
    far: Way,
    near: Option<Way>,
    door: Option<Door>,
    strangers: u32,
    asked: Duration,
    awake: Duration,
}

fn mixed(key: &[u8; 32], fresh: &str) -> [u8; 32] {
    let about = [b"mikuda files fresh 1 ".as_slice(), key, fresh.as_bytes()].concat();
    Sha256::digest(about).into()
}

impl Pipe {
    /// Both sides call this first. `wait`: how long the other may take.
    pub fn open(
        system: Arc<dyn System>,
        line: Box<dyn Line + Send>,
        side: Side,
        key: [u8; 32],
        session: [u8; 16],
        wait: Duration,
        stop: &dyn Fn() -> bool,
    ) -> Result<Self, String> {
        let mut far = Way::new(line, &key, session, side.marks(false));
        let fresh = match side {
            Side::Give => {
                let fresh = random(16);
                if fresh.len() != 32 {
                    return Err(BROKE.into());
                }
                far.send(format!("J{}", json!({"here": true, "fresh": fresh})).as_bytes())?;
                fresh
            }
            Side::Ask => {
                let start = system.now();
                loop {
                    if stop() {
                        return Err(super::STOPPED.into());
                    }
                    if system.now().saturating_sub(start) > wait {
                        return Err("The other computer did not answer.".into());
                    }
                    match far.next()? {
                        Some(Said::Word(word)) if word["here"] == true => {
                            let fresh = word["fresh"].as_str().filter(|fresh| fresh.len() == 32);
                            break fresh.ok_or(BROKE)?.to_owned();
                        }
                        Some(_) => return Err(BROKE.into()),
                        None => system.sleep(Duration::from_millis(5)),
                    }
                }
            }
        };
        let key = mixed(&key, &fresh);
        let marks = side.marks(false);
        (far.ours, far.theirs) = (
            Lock::new(&key, session, marks.0),
            Lock::new(&key, session, marks.1),
        );
        let now = system.now();
        Ok(Self {
            system,
            side,
            key,
            session,
            far,
            near: None,
            door: None,
            strangers: 0,
            asked: now,
            awake: now,
        })
    }

    pub fn is_near(&self) -> bool {
        self.near.is_some()
    }

    // ---- The straight way ----

    /// The address of a door for the other side, where this system may have
    /// one.
    pub fn door(&mut self) -> Option<String> {
        self.door = self.system.near_address().and_then(Door::open);
        self.door.as_ref().map(|door| door.address.to_string())
    }

    fn near_way(&self, line: Near) -> Way {
        let marks = self.side.marks(true);
        Way::new(Box::new(line.up_to(MOST)), &self.key, self.session, marks)
    }

    /// Go to the door of the other side. It knows the key, or nothing is
    /// said there.
    pub fn go(&mut self, address: &str) -> bool {
        let line = address
            .parse::<SocketAddr>()
            .ok()
            .and_then(|address| Near::to(address, NEAR_TIME));
        let Some(mut way) = line.map(|line| self.near_way(line)) else {
            return false;
        };
        let asked = way.send(format!("J{}", json!({"near": true})).as_bytes());
        let knows = asked.is_ok()
            && matches!(way.within(&*self.system, NEAR_SHAKE),
                        Some(Said::Word(word)) if word["near"] == true);
        if knows {
            self.near = Some(way);
        }
        knows
    }

    /// Somebody at the door: let in when it shows the key.
    fn greet(&mut self) {
        let Some(line) = self.door.as_ref().and_then(Door::knock) else {
            return;
        };
        self.strangers += 1;
        let mut way = self.near_way(line);
        // A stranger can hold this up only for a moment.
        if let Some(Said::Word(word)) = way.within(&*self.system, NEAR_TIME)
            && word["near"] == true
            && way
                .send(format!("J{}", json!({"near": true})).as_bytes())
                .is_ok()
        {
            self.near = Some(way);
            self.door = None;
        } else if self.strangers >= STRANGERS {
            self.door = None;
        }
    }

    /// Nobody else comes in.
    pub fn shut(&mut self) {
        self.door = None;
    }

    // ---- Words and pieces ----

    fn send(&mut self, plain: &[u8]) -> Result<(), String> {
        self.near.as_mut().unwrap_or(&mut self.far).send(plain)
    }

    pub fn say(&mut self, word: &Value) -> Result<(), String> {
        self.send(format!("J{word}").as_bytes())
    }

    pub fn piece(&mut self, at: u64, piece: &[u8]) -> Result<(), String> {
        self.send(&[b"D".as_slice(), &at.to_be_bytes(), piece].concat())
    }

    /// What came, or nothing after a short while.
    pub fn next(&mut self) -> Result<Option<Said>, String> {
        let now = self.system.now();
        if self.near.is_none() && self.door.is_some() {
            self.greet();
        }
        let Some(near) = &mut self.near else {
            let said = self.far.next()?;
            if said.is_none() {
                self.system.sleep(Duration::from_millis(1));
            }
            return Ok(said);
        };
        if now.saturating_sub(self.awake) >= FAR_AWAKE {
            self.awake = now;
            self.far
                .send(format!("J{}", json!({"still": true})).as_bytes())?;
        }
        // It ends with the cloud's line too: so a removed device is out.
        if now.saturating_sub(self.asked) >= FAR_RESTS {
            self.asked = now;
            match self.far.next()? {
                Some(Said::Word(word)) if word["still"] == true => {}
                // The other side did not get through the door, or it is over.
                Some(said) => {
                    self.near = None;
                    return Ok(Some(said));
                }
                None => {}
            }
        }
        let said = near.next()?;
        if said.is_none() {
            self.system.sleep(Duration::from_millis(1));
        }
        Ok(said)
    }

    pub fn close(&mut self) {
        self.near = None;
        self.door = None;
        self.far.line.close();
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.close();
    }
}

/// The key of this errand, and its name as bytes.
pub fn named(session: &str) -> Result<[u8; 16], String> {
    bytes(session).ok_or_else(|| BROKE.into())
}
