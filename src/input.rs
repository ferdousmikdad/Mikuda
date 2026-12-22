//! What Mikuda can send to the computer: keys, buttons, scrolling and text.

#[allow(dead_code)] // Right and middle are first used in N4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Ctrl,
    Alt,
    Shift,
    Win,
    RightCtrl,
    RightAlt,
    Enter,
    Tab,
    Space,
    Esc,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    CapsLock,
    PrintScreen,
    /// F1 to F24.
    F(u8),
    /// A letter, digit or sign, in small form.
    Char(char),
}

/// One event sent to the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    KeyDown(Key),
    KeyUp(Key),
    /// One character, pressed and let go as text, in any language.
    Text(char),
    MoveTo(i32, i32),
    ButtonDown(Button),
    ButtonUp(Button),
    /// Up is positive.
    Scroll(i32),
}

impl Key {
    /// Its name, as `named` reads it back.
    #[allow(dead_code)] // Linux has no "Watch me" yet.
    pub fn word(self) -> String {
        match self {
            Self::Char(c) => c.to_uppercase().to_string(),
            Self::F(number) => format!("F{number}"),
            Self::Win => "Win".into(),
            other => format!("{other:?}"),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        let lower = name.to_lowercase();
        let mut chars = lower.chars();
        if let (Some(one), None) = (chars.next(), chars.next()) {
            return one.is_ascii_graphic().then_some(Self::Char(one));
        }
        if let Some(number) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            return (1..=24).contains(&number).then_some(Self::F(number));
        }
        Some(match lower.as_str() {
            "ctrl" | "control" => Self::Ctrl,
            "alt" | "option" => Self::Alt,
            "shift" => Self::Shift,
            "win" | "windows" | "cmd" | "meta" | "super" => Self::Win,
            "rightctrl" | "rctrl" => Self::RightCtrl,
            "rightalt" | "ralt" | "altgr" => Self::RightAlt,
            "enter" | "return" => Self::Enter,
            "tab" => Self::Tab,
            "space" | "spacebar" => Self::Space,
            "esc" | "escape" => Self::Esc,
            "backspace" => Self::Backspace,
            "delete" | "del" => Self::Delete,
            "insert" | "ins" => Self::Insert,
            "home" => Self::Home,
            "end" => Self::End,
            "pageup" | "page up" | "pgup" => Self::PageUp,
            "pagedown" | "page down" | "pgdn" => Self::PageDown,
            "up" | "arrowup" => Self::Up,
            "down" | "arrowdown" => Self::Down,
            "left" | "arrowleft" => Self::Left,
            "right" | "arrowright" => Self::Right,
            "capslock" | "caps lock" => Self::CapsLock,
            "printscreen" | "print screen" | "prtsc" => Self::PrintScreen,
            "plus" => Self::Char('+'),
            _ => return None,
        })
    }
}

/// Read a combination such as `Ctrl+Shift+T`, in the order given.
pub fn combination(text: &str) -> Result<Vec<Key>, String> {
    // A last "+" is the plus key itself, as in "Ctrl++".
    let (text, plus) = match text.strip_suffix("++") {
        Some(rest) => (rest, true),
        None if text == "+" => ("", true),
        None => (text, false),
    };
    let mut keys = Vec::new();
    for name in text.split('+').filter(|_| !text.is_empty()) {
        keys.push(Key::named(name.trim()).ok_or_else(|| format!("There is no key \"{name}\"."))?);
    }
    if plus {
        keys.push(Key::Char('+'));
    }
    if keys.is_empty() {
        return Err("No key was named.".into());
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_combinations_and_second_names() {
        assert_eq!(
            combination("Control+Return").unwrap(),
            [Key::Ctrl, Key::Enter]
        );
        assert_eq!(combination("ctrl++").unwrap(), [Key::Ctrl, Key::Char('+')]);
        assert_eq!(combination("F24").unwrap(), [Key::F(24)]);
        assert_eq!(combination("f").unwrap(), [Key::Char('f')]);
        for bad in ["", "Ctrl+", "F25", "Ctrl+Banana"] {
            assert!(combination(bad).is_err(), "{bad}");
        }
    }
}
