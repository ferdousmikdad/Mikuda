//! Mac key numbers. They name places on the keyboard, as on an American one.
//!
//! Plain numbers only, so the tests run on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::input::Key;

pub const ESC: u16 = 53;
pub const TAB: u16 = 48;
pub const COMMAND: u16 = 55;
pub const SHIFT: u16 = 56;
pub const OPTION: u16 = 58;
pub const CONTROL: u16 = 59;
pub const RIGHT_OPTION: u16 = 61;
pub const RIGHT_CONTROL: u16 = 62;

/// What a modifier key adds to an event while it is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Command,
    Shift,
    Option,
    Control,
}

impl Modifier {
    pub fn of(code: u16) -> Option<Self> {
        Some(match code {
            COMMAND => Self::Command,
            SHIFT => Self::Shift,
            OPTION | RIGHT_OPTION => Self::Option,
            CONTROL | RIGHT_CONTROL => Self::Control,
            _ => return None,
        })
    }
}

/// The key to press, and whether Shift goes with it. `None` when a Mac has
/// no such key.
pub fn code(key: Key) -> Option<(u16, bool)> {
    let plain = |code| Some((code, false));
    match key {
        Key::Ctrl => plain(CONTROL),
        Key::Alt => plain(OPTION),
        Key::Shift => plain(SHIFT),
        // The Windows key is the Command key here.
        Key::Win => plain(COMMAND),
        Key::RightCtrl => plain(RIGHT_CONTROL),
        Key::RightAlt => plain(RIGHT_OPTION),
        Key::Enter => plain(36),
        Key::Tab => plain(TAB),
        Key::Space => plain(49),
        Key::Esc => plain(ESC),
        // The key that says "delete" on a Mac.
        Key::Backspace => plain(51),
        // Forward delete.
        Key::Delete => plain(117),
        Key::Home => plain(115),
        Key::End => plain(119),
        Key::PageUp => plain(116),
        Key::PageDown => plain(121),
        Key::Up => plain(126),
        Key::Down => plain(125),
        Key::Left => plain(123),
        Key::Right => plain(124),
        Key::CapsLock => plain(57),
        Key::Insert | Key::PrintScreen => None,
        Key::F(number) => function(number).map(|code| (code, false)),
        Key::Char(c) => sign(c),
    }
}

/// The key with this number, as `code` would press it with no Shift.
pub fn key(number: u16) -> Option<Key> {
    const NAMED: [Key; 23] = [
        Key::Ctrl,
        Key::Alt,
        Key::Shift,
        Key::Win,
        Key::RightCtrl,
        Key::RightAlt,
        Key::Enter,
        Key::Tab,
        Key::Space,
        Key::Esc,
        Key::Backspace,
        Key::Delete,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::CapsLock,
        Key::Insert,
        Key::PrintScreen,
    ];
    // The right Shift and Command have numbers of their own.
    match number {
        54 => return Some(Key::Win),
        60 => return Some(Key::Shift),
        _ => {}
    }
    NAMED
        .into_iter()
        .chain((1..=20).map(Key::F))
        .chain(
            (' '..='~')
                .filter(|c| !c.is_ascii_uppercase())
                .map(Key::Char),
        )
        .find(|key| code(*key) == Some((number, false)))
}

fn function(number: u8) -> Option<u16> {
    const CODES: [u16; 20] = [
        122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90,
    ];
    CODES.get(usize::from(number).checked_sub(1)?).copied()
}

fn sign(c: char) -> Option<(u16, bool)> {
    const PLAIN: &str = "asdfhgzxcv\0bqweryt123465=97-80]ou[ip\rlj'k;\\,/nm.\0\0`";
    const SHIFTED: &str = "~!@#$%^&*()_+{}|:\"<>?";
    const UNDER: &str = "`1234567890-=[]\\;',./";
    let c = c.to_ascii_lowercase();
    if let Some(at) = PLAIN.chars().position(|p| p == c && c != '\0' && c != '\r') {
        return Some((at as u16, false));
    }
    let at = SHIFTED.chars().position(|s| s == c)?;
    let under = UNDER.chars().nth(at)?;
    let (code, _) = sign(under)?;
    Some((code, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_signs_have_their_places() {
        assert_eq!(code(Key::Char('a')), Some((0, false)));
        assert_eq!(code(Key::Char('Z')), Some((6, false)));
        assert_eq!(code(Key::Char('c')), Some((8, false)));
        assert_eq!(code(Key::Char('v')), Some((9, false)));
        assert_eq!(code(Key::Char('t')), Some((17, false)));
        assert_eq!(code(Key::Char('1')), Some((18, false)));
        assert_eq!(code(Key::Char('0')), Some((29, false)));
        assert_eq!(code(Key::Char('/')), Some((44, false)));
        assert_eq!(code(Key::Char('`')), Some((50, false)));
        assert_eq!(code(Key::Char('l')), Some((37, false)));
        // Signs that need Shift.
        assert_eq!(code(Key::Char('+')), Some((24, true)));
        assert_eq!(code(Key::Char('?')), Some((44, true)));
        assert_eq!(code(Key::Char('~')), Some((50, true)));
        assert_eq!(code(Key::Char('é')), None);
    }

    #[test]
    fn a_number_gives_its_key_back() {
        for one in ('a'..='z').chain('0'..='9').map(Key::Char) {
            assert_eq!(key(code(one).unwrap().0), Some(one));
        }
        for one in [Key::Enter, Key::Backspace, Key::F(5), Key::Down, Key::Space] {
            assert_eq!(key(code(one).unwrap().0), Some(one));
        }
        assert_eq!(key(54), Some(Key::Win));
        assert_eq!(key(500), None);
    }

    #[test]
    fn every_named_key_and_both_deletes() {
        assert_eq!(code(Key::Backspace), Some((51, false)));
        assert_eq!(code(Key::Delete), Some((117, false)));
        assert_eq!(code(Key::Win), Some((COMMAND, false)));
        assert_eq!(code(Key::F(1)), Some((122, false)));
        assert_eq!(code(Key::F(20)), Some((90, false)));
        assert_eq!(code(Key::F(21)), None);
        assert_eq!(code(Key::Insert), None);
        for number in 1..=20 {
            assert!(code(Key::F(number)).is_some());
        }
        // No two letters share a key.
        let mut seen = std::collections::HashSet::new();
        for c in 'a'..='z' {
            assert!(seen.insert(code(Key::Char(c)).unwrap().0), "{c}");
        }
    }
}
