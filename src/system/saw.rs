//! What "Watch me" may see of the user's hands (`safety.md` 12f, rule 5):
//! shortcuts, keys that write nothing, and the places of clicks. That
//! something was typed is told, never what.
//!
//! The rule is here, once, for every system. The watchers only ask it.

use crate::input::Key;

/// One thing the user did, for "Watch me".
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saw {
    /// A shortcut, or a key that writes nothing, such as `Ctrl+E` or `Enter`.
    Keys(String),
    /// Something was typed or pasted. Never what.
    Typed,
    Click {
        button: &'static str,
        at: (i32, i32),
        /// Shift, Ctrl or the like was held.
        held: bool,
    },
    /// The main button came up here.
    Release { at: (i32, i32) },
}

/// The modifiers down now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The Windows key, or Command.
    pub win: bool,
}

impl Held {
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    pub fn any(self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }
}

/// What may be told of a key that went down. `None` for a modifier alone.
/// `mac`: Option writes signs there, and Command is the main key.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub fn key(key: Option<Key>, held: Held, mac: bool) -> Option<Saw> {
    let Some(key) = key else {
        // Not known, so it may write something.
        return Some(Saw::Typed);
    };
    match key {
        Key::Ctrl
        | Key::Alt
        | Key::Shift
        | Key::Win
        | Key::RightCtrl
        | Key::RightAlt
        | Key::CapsLock => return None,
        Key::Char(_) | Key::Space => {
            let shortcut = if mac {
                held.win || held.ctrl
            } else {
                // Ctrl and Alt together are AltGr, which writes signs.
                held.win || (held.ctrl != held.alt)
            };
            if !shortcut {
                return Some(Saw::Typed);
            }
            // The clipboard may hold anything, so a paste is typed text.
            if matches!(key, Key::Char('v')) && (held.win || held.ctrl) {
                return Some(Saw::Typed);
            }
        }
        // Another way to paste.
        Key::Insert if held.shift => return Some(Saw::Typed),
        _ => {}
    }
    Some(Saw::Keys(written(key, held, mac)))
}

/// A shortcut in Mikuda's words, as `input::combination` reads it.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub fn written(key: Key, held: Held, mac: bool) -> String {
    let mut words = Vec::new();
    for (down, word) in [
        (held.ctrl, "Ctrl"),
        (held.alt, if mac { "Option" } else { "Alt" }),
        (held.shift, "Shift"),
        (held.win, if mac { "Cmd" } else { "Win" }),
    ] {
        if down {
            words.push(word.to_string());
        }
    }
    words.push(key.word());
    words.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::combination;

    const NONE: Held = Held {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };

    #[test]
    fn typed_letters_are_never_told() {
        let shift = Held {
            shift: true,
            ..NONE
        };
        let alt = Held { alt: true, ..NONE };
        let altgr = Held {
            ctrl: true,
            alt: true,
            ..NONE
        };
        for c in ('a'..='z').chain('0'..='9').chain("-=[];',./`\\".chars()) {
            for mac in [true, false] {
                assert_eq!(key(Some(Key::Char(c)), NONE, mac), Some(Saw::Typed));
                assert_eq!(key(Some(Key::Char(c)), shift, mac), Some(Saw::Typed));
            }
            // Option writes signs on a Mac, AltGr on Windows.
            assert_eq!(key(Some(Key::Char(c)), alt, true), Some(Saw::Typed));
            assert_eq!(key(Some(Key::Char(c)), altgr, false), Some(Saw::Typed));
        }
        assert_eq!(key(Some(Key::Space), NONE, true), Some(Saw::Typed));
        assert_eq!(key(None, NONE, true), Some(Saw::Typed));
        assert_eq!(key(Some(Key::Shift), shift, true), None);
    }

    #[test]
    fn a_paste_counts_as_typed() {
        let win = Held { win: true, ..NONE };
        let ctrl = Held { ctrl: true, ..NONE };
        assert_eq!(key(Some(Key::Char('v')), win, true), Some(Saw::Typed));
        assert_eq!(key(Some(Key::Char('v')), ctrl, false), Some(Saw::Typed));
        let shift = Held {
            shift: true,
            ..NONE
        };
        assert_eq!(key(Some(Key::Insert), shift, false), Some(Saw::Typed));
    }

    #[test]
    fn shortcuts_are_told_so_that_they_can_be_pressed_again() {
        let held = Held {
            shift: true,
            win: true,
            ..NONE
        };
        assert_eq!(
            key(Some(Key::Char('e')), held, true),
            Some(Saw::Keys("Shift+Cmd+E".into()))
        );
        for one in [
            Key::Enter,
            Key::Tab,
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
            Key::F(5),
        ] {
            let Some(Saw::Keys(words)) = key(Some(one), NONE, false) else {
                panic!("{one:?}");
            };
            assert_eq!(combination(&words).unwrap(), [one]);
        }
        let ctrl = Held { ctrl: true, ..NONE };
        for one in [Key::Char('+'), Key::Char('-'), Key::Char('7'), Key::Space] {
            let Some(Saw::Keys(words)) = key(Some(one), ctrl, false) else {
                panic!("{one:?}");
            };
            assert_eq!(combination(&words).unwrap(), [Key::Ctrl, one]);
        }
    }
}
