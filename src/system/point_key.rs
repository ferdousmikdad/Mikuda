//! A key such as Option that is held alone, to point at something (`safety.md`
//! 12zf). Each watcher tells what the user's own hand does; which other key
//! was pressed is never kept, only that there was one.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

/// The keys that can point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKey {
    Option,
    Control,
}

/// What the pointing key does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pointing {
    #[default]
    Up,
    /// Held alone, since then.
    Held(PointKey, Duration),
    /// Something else was pressed with it: it is a shortcut or a letter.
    Spoiled,
}

/// A press longer than this was missed when it ended.
const LONGEST: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Hold {
    now: Pointing,
    escape: bool,
}

impl Hold {
    /// The keys held now changed: `alone` when only a pointing key is down,
    /// `any` when any such key is.
    pub fn keys(&mut self, alone: Option<PointKey>, any: bool, now: Duration) {
        self.now = match (self.now, alone) {
            _ if !any => Pointing::Up,
            (Pointing::Up, Some(key)) => Pointing::Held(key, now),
            (Pointing::Held(key, since), Some(still)) if key == still => Pointing::Held(key, since),
            _ => Pointing::Spoiled,
        };
    }

    /// The keyboard says that no such key is down: letting go was not seen, as
    /// while a password is typed. A press of just now may not be known there
    /// yet.
    pub fn up(&mut self, now: Duration) {
        const NEW: Duration = Duration::from_millis(250);
        if !matches!(self.now, Pointing::Held(_, since) if now.saturating_sub(since) < NEW) {
            self.now = Pointing::Up;
        }
    }

    /// Another key, a click or the wheel.
    pub fn other(&mut self) {
        if self.now != Pointing::Up {
            self.now = Pointing::Spoiled;
        }
    }

    pub fn escape(&mut self) {
        self.escape = true;
        self.other();
    }

    /// What it does now, and whether Esc was pressed since the last time.
    pub fn read(&mut self, now: Duration) -> (Pointing, bool) {
        if let Pointing::Held(_, since) = self.now
            && now.saturating_sub(since) > LONGEST
        {
            self.now = Pointing::Spoiled;
        }
        (self.now, std::mem::take(&mut self.escape))
    }
}

static HOLD: Mutex<Hold> = Mutex::new(Hold {
    now: Pointing::Up,
    escape: false,
});

pub fn hold() -> MutexGuard<'static, Hold> {
    HOLD.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Duration = Duration::from_secs(5);

    #[test]
    fn only_a_key_held_alone_points() {
        let option = Some(PointKey::Option);
        let mut hold = Hold::default();
        hold.keys(option, true, AT);
        assert_eq!(hold.read(AT), (Pointing::Held(PointKey::Option, AT), false));
        // Option and Space is the talk key; Option and a letter types.
        hold.other();
        hold.keys(option, true, AT);
        assert_eq!(hold.read(AT).0, Pointing::Spoiled);
        hold.keys(None, false, AT);
        assert_eq!(hold.read(AT).0, Pointing::Up);
        // With Shift or Command it is a shortcut, and stays one until all of
        // them are let go.
        hold.keys(option, true, AT);
        hold.keys(None, true, AT);
        hold.keys(option, true, AT);
        assert_eq!(hold.read(AT).0, Pointing::Spoiled);
        hold.keys(None, false, AT);
        // A letting go that was missed does not point for ever.
        hold.keys(option, true, AT);
        assert_eq!(hold.read(AT + LONGEST * 2).0, Pointing::Spoiled);
        // Esc is told once.
        hold.keys(None, false, AT);
        hold.escape();
        assert_eq!(hold.read(AT), (Pointing::Up, true));
        assert_eq!(hold.read(AT), (Pointing::Up, false));
    }
}
