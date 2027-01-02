//! The keys of the bridge (`safety.md` 12zj): what goes from one device to
//! another is locked with them, and the cloud between never gets them. A new
//! computer gets them locked with the half of the typed line that the cloud
//! does not see. When a device comes or goes there are new keys, locked with
//! the ones before, so one that was removed cannot follow.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use serde_json::{Value, json};

use super::{Cloud, mark, random, screen};
use crate::system::System;

const SECRET: &str = "own-cloud-ring";
const ONCE: usize = 24;
const PHONES_MOST: usize = 20;
const TRIES: u32 = 4;
pub const NO_KEYS: &str = "This computer has no keys of the bridge yet. Remove it from the list on \
     the other computer, and add it again.";
const NOT_OURS: &str = "The keys of the bridge could not be opened here.";

#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub n: u64,
    /// Between computers.
    pub key: String,
    /// One for each phone: it came with the picture that linked it.
    phones: Vec<String>,
}

fn is_key(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Ring {
    fn json(&self) -> String {
        json!({"n": self.n, "key": self.key, "phones": self.phones}).to_string()
    }

    fn read(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let phones = value["phones"].as_array()?.iter();
        let phones = phones.filter_map(Value::as_str).filter(|key| is_key(key));
        let key = value["key"].as_str().filter(|key| is_key(key))?;
        Some(Self {
            n: value["n"].as_u64()?,
            key: key.into(),
            phones: phones.map(str::to_owned).collect(),
        })
    }

    /// The key a phone says it has, by its name.
    pub fn phone(&self, name: &str) -> Option<&str> {
        let mut all = self.phones.iter();
        all.find(|key| screen::name_of(key) == name)
            .map(String::as_str)
    }
}

fn seal(key: &[u8; 32], about: &str, plain: &str) -> Result<String, String> {
    let mut once = [0; ONCE];
    getrandom::fill(&mut once).map_err(|_| "This computer gave no random numbers.")?;
    let payload = Payload {
        msg: plain.as_bytes(),
        aad: about.as_bytes(),
    };
    let locked = XChaCha20Poly1305::new(&(*key).into()).encrypt(&XNonce::from(once), payload);
    let locked = locked.map_err(|_| NOT_OURS)?;
    Ok(STANDARD.encode([once.as_slice(), &locked].concat()))
}

fn unseal(key: &[u8; 32], about: &str, sealed: &str) -> Option<String> {
    let all = STANDARD.decode(sealed).ok()?;
    let (once, locked) = all.split_first_chunk::<ONCE>()?;
    let payload = Payload {
        msg: locked,
        aad: about.as_bytes(),
    };
    let plain = XChaCha20Poly1305::new(&(*key).into()).decrypt(&XNonce::from(*once), payload);
    String::from_utf8(plain.ok()?).ok()
}

/// From the typed half. Slow on purpose, as it is short.
fn typed_key(secret: &str, code: &str) -> Result<[u8; 32], String> {
    let mut key = [0; 32];
    let how = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|_| NOT_OURS)?;
    let salt = format!("mikuda bridge 1 {code}");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, how)
        .hash_password_into(secret.as_bytes(), salt.as_bytes(), &mut key)
        .map_err(|_| NOT_OURS)?;
    Ok(key)
}

pub fn for_typed(ring: &Ring, secret: &str, code: &str) -> Result<String, String> {
    seal(&typed_key(secret, code)?, "typed", &ring.json())
}

/// None when what came is not from the computer the user typed the line of.
pub fn from_typed(sealed: &str, secret: &str, code: &str) -> Option<Ring> {
    Ring::read(&unseal(&typed_key(secret, code).ok()?, "typed", sealed)?)
}

fn after(before: &Ring, next: &Ring) -> Result<String, String> {
    let key = screen::bytes(&before.key).ok_or(NOT_OURS)?;
    seal(&key, &format!("ring {}", next.n), &next.json())
}

fn follow(before: &Ring, n: u64, sealed: &str) -> Option<Ring> {
    let key = screen::bytes(&before.key)?;
    let next = Ring::read(&unseal(&key, &format!("ring {n}"), sealed)?)?;
    (next.n == n && n == before.n + 1).then_some(next)
}

pub fn kept(system: &dyn System) -> Option<Ring> {
    Ring::read(&system.secret(SECRET)?)
}

pub fn keep(system: &dyn System, ring: Option<&Ring>) -> Result<(), String> {
    system.keep_secret(SECRET, ring.map(Ring::json).as_deref())
}

/// The key of one errand, from the long one. Each has its own.
pub fn errand(key: &str, session: &str) -> Option<[u8; 32]> {
    screen::bytes(&mark(&format!("mikuda files 1 {key} {session}")))
}

/// The key of one look from computer to computer, never the one of an errand.
pub fn look(key: &str, session: &str) -> Option<[u8; 32]> {
    screen::bytes(&mark(&format!("mikuda look 1 {key} {session}")))
}

impl Cloud {
    /// The keys as they are now. Made by the computer that set up the cloud,
    /// the first time they are needed.
    pub fn ring(&self) -> Result<Ring, String> {
        let _one = self.rings.lock().unwrap_or_else(|e| e.into_inner());
        self.ring_now()
    }

    fn ring_now(&self) -> Result<Ring, String> {
        let system = &*self.system;
        let now = self.call("now", None)?;
        let there = now["ring"]
            .as_u64()
            .ok_or("Your cloud has an older program. Press \"Update my cloud\" first.")?;
        let Some(mut ring) = kept(system) else {
            if there > 0 || !self.sets_up() {
                return Err(NO_KEYS.into());
            }
            let ring = Ring {
                n: 1,
                key: random(32),
                phones: screen::all_keys(system),
            };
            if !is_key(&ring.key) {
                return Err("This computer could not make a key.".into());
            }
            self.call("ring", Some(json!({"n": 1, "sealed": ""})))?;
            keep(system, Some(&ring))?;
            return Ok(ring);
        };
        if ring.n < there {
            let got = self.call(&format!("ring?since={}", ring.n), None)?;
            for one in got["rings"].as_array().into_iter().flatten() {
                let n = one["n"].as_u64().unwrap_or(0);
                let sealed = one["sealed"].as_str().unwrap_or_default();
                ring = follow(&ring, n, sealed).ok_or(NO_KEYS)?;
            }
            keep(system, Some(&ring))?;
        }
        Ok(ring)
    }

    /// New keys for everybody that is still in it.
    fn turn(&self, change: impl Fn(&mut Vec<String>)) -> Result<(), String> {
        let _one = self.rings.lock().unwrap_or_else(|e| e.into_inner());
        let mut why = String::new();
        for _ in 0..TRIES {
            let ring = self.ring_now()?;
            let mut next = Ring {
                n: ring.n + 1,
                key: random(32),
                ..ring.clone()
            };
            change(&mut next.phones);
            let over = next.phones.len().saturating_sub(PHONES_MOST);
            next.phones.drain(..over);
            let sealed = after(&ring, &next)?;
            match self.call("ring", Some(json!({"n": next.n, "sealed": sealed}))) {
                Ok(_) => return keep(&*self.system, Some(&next)),
                // Another computer was quicker: after its keys, then.
                Err(said) => why = said,
            }
        }
        Err(why)
    }

    /// A phone is linked with this key.
    pub(super) fn ring_with(&self, phone: &str) -> Result<(), String> {
        self.turn(|phones| phones.push(phone.to_owned()))
    }

    /// A device was removed: it cannot follow. `lock` names a phone's key.
    pub(super) fn ring_without(&self, lock: &str) -> Result<(), String> {
        self.turn(|phones| phones.retain(|key| screen::name_of(key) != lock))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(n: u64) -> Ring {
        Ring {
            n,
            key: random(32),
            phones: vec![random(32)],
        }
    }

    #[test]
    fn only_the_typed_half_opens_the_first_keys() {
        let ring = one(4);
        let sealed = for_typed(&ring, "abcdefgh2345", "code").unwrap();
        assert_eq!(
            from_typed(&sealed, "abcdefgh2345", "code"),
            Some(ring.clone())
        );
        assert_eq!(from_typed(&sealed, "abcdefgh2346", "code"), None);
        assert_eq!(from_typed(&sealed, "abcdefgh2345", "other"), None);
        assert_eq!(from_typed("", "abcdefgh2345", "code"), None);
        assert!(!sealed.contains(&ring.key));
        let name = screen::name_of(&ring.phones[0]);
        assert_eq!(ring.phone(&name), Some(&*ring.phones[0]));
        assert_eq!(ring.phone("other"), None);
    }

    #[test]
    fn each_keys_open_only_the_next_ones() {
        let (first, second, third) = (one(1), one(2), one(3));
        let (to_second, to_third) = (
            after(&first, &second).unwrap(),
            after(&second, &third).unwrap(),
        );
        assert_eq!(follow(&first, 2, &to_second), Some(second.clone()));
        assert_eq!(follow(&second, 3, &to_third), Some(third));
        assert_eq!(follow(&first, 3, &to_third), None, "none is left out");
        assert_eq!(follow(&second, 2, &to_second), None, "never back");
        assert_ne!(errand(&first.key, "a"), errand(&first.key, "b"));
        assert_ne!(errand(&first.key, "a"), look(&first.key, "a"));
    }
}
