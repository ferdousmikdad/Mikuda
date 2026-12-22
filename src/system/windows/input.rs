//! Mouse and keyboard, all sent with `SendInput` and our mark.

use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_CHAR,
        MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT,
        MapVirtualKeyW, SendInput, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
        VK_ESCAPE, VK_F1, VK_HOME, VK_INSERT, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PACKET,
        VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN, VK_SHIFT, VK_SNAPSHOT,
        VK_SPACE, VK_TAB, VK_UP, VkKeyScanW,
    },
    WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    },
};

use super::{MARK, real_pixels, watch};
use crate::{
    input::{Button, Input, Key},
    screen::absolute,
    system::saw::Held,
};

/// The modifiers down now.
pub fn held() -> Held {
    // SAFETY: a plain query.
    let down = |code: u16| unsafe { GetAsyncKeyState(i32::from(code)) } as u16 & 0x8000 != 0;
    Held {
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
        win: down(VK_LWIN) || down(VK_RWIN),
    }
}

/// The key with this number, for "Watch me". `None` when it may write a sign
/// we do not know.
pub fn key(code: u32) -> Option<Key> {
    let code = u16::try_from(code).ok()?;
    // The left and right ones have numbers of their own.
    match code {
        0xA0 | 0xA1 => return Some(Key::Shift),
        0xA2 | 0xA3 => return Some(Key::Ctrl),
        0xA4 | 0xA5 => return Some(Key::Alt),
        0x5B | 0x5C => return Some(Key::Win),
        _ => {}
    }
    let named = [
        Key::Enter,
        Key::Tab,
        Key::Space,
        Key::Esc,
        Key::Backspace,
        Key::Delete,
        Key::Insert,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::CapsLock,
        Key::PrintScreen,
    ];
    if let Some(key) = named
        .into_iter()
        .chain((1..=24).map(Key::F))
        .find(|key| codes(*key).is_some_and(|codes| codes == [code]))
    {
        return Some(key);
    }
    // SAFETY: a plain lookup. The high bit marks a key that waits for the
    // next one, such as an accent.
    let sign = unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_CHAR) };
    char::from_u32(sign)
        .filter(char::is_ascii_graphic)
        .map(|sign| Key::Char(sign.to_ascii_lowercase()))
}

fn keyboard(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARK,
            },
        },
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARK,
            },
        },
    }
}

/// The keys to press for one key: a sign may need Shift or AltGr with it.
fn codes(key: Key) -> Option<Vec<u16>> {
    let code = match key {
        Key::Ctrl => VK_CONTROL,
        Key::Alt => VK_MENU,
        Key::Shift => VK_SHIFT,
        Key::Win => VK_LWIN,
        Key::RightCtrl => VK_RCONTROL,
        Key::RightAlt => VK_RMENU,
        Key::Enter => VK_RETURN,
        Key::Tab => VK_TAB,
        Key::Space => VK_SPACE,
        Key::Esc => VK_ESCAPE,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Insert => VK_INSERT,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::CapsLock => VK_CAPITAL,
        Key::PrintScreen => VK_SNAPSHOT,
        Key::F(number) => VK_F1 + u16::from(number) - 1,
        Key::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u16,
        Key::Char(c) => {
            let mut unit = [0; 2];
            // SAFETY: a plain lookup.
            let found = unsafe { VkKeyScanW(c.encode_utf16(&mut unit)[0]) };
            if found == -1 {
                return None;
            }
            let [code, state] = (found as u16).to_le_bytes();
            let mut codes = Vec::new();
            for (bit, extra) in [(2, VK_CONTROL), (4, VK_MENU), (1, VK_SHIFT)] {
                if state & bit != 0 {
                    codes.push(extra);
                }
            }
            codes.push(u16::from(code));
            return Some(codes);
        }
    };
    Some(vec![code])
}

/// Without this flag the number pad answers.
fn extended(code: u16) -> bool {
    [
        VK_DELETE,
        VK_INSERT,
        VK_HOME,
        VK_END,
        VK_PRIOR,
        VK_NEXT,
        VK_UP,
        VK_DOWN,
        VK_LEFT,
        VK_RIGHT,
        VK_RCONTROL,
        VK_RMENU,
        VK_LWIN,
        VK_SNAPSHOT,
    ]
    .contains(&code)
}

fn stroke(code: u16, up: bool) -> INPUT {
    // SAFETY: a plain lookup.
    let scan = unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_VSC) } as u16;
    let mut flags = if extended(code) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    };
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    keyboard(code, scan, flags)
}

fn button(button: Button, up: bool) -> INPUT {
    // Left-handed settings swap the buttons after us, so swap them first.
    // SAFETY: a plain query.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let button = match button {
        Button::Left if swapped => Button::Right,
        Button::Right if swapped => Button::Left,
        other => other,
    };
    let flags = match (button, up) {
        (Button::Left, false) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, true) => MOUSEEVENTF_LEFTUP,
        (Button::Right, false) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, true) => MOUSEEVENTF_RIGHTUP,
        (Button::Middle, false) => MOUSEEVENTF_MIDDLEDOWN,
        (Button::Middle, true) => MOUSEEVENTF_MIDDLEUP,
    };
    mouse(0, 0, 0, flags)
}

/// Returns how many Windows took.
fn put(events: &[INPUT]) -> usize {
    watch::expect_ours();
    // SAFETY: the slice and the size of one item match.
    unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            size_of::<INPUT>() as i32,
        ) as usize
    }
}

pub fn send(input: Input) -> Result<(), String> {
    real_pixels();
    let no_key = || "This keyboard has no such key.".to_string();
    // What to press, and what undoes it if only some was taken.
    let (events, undo): (Vec<INPUT>, Vec<INPUT>) = match input {
        Input::KeyDown(key) => {
            let codes = codes(key).ok_or_else(no_key)?;
            (
                codes.iter().map(|c| stroke(*c, false)).collect(),
                codes.iter().rev().map(|c| stroke(*c, true)).collect(),
            )
        }
        Input::KeyUp(key) => {
            let codes = codes(key).ok_or_else(no_key)?;
            (
                codes.iter().rev().map(|c| stroke(*c, true)).collect(),
                Vec::new(),
            )
        }
        Input::Text(letter) => {
            // Sent as Unicode, so any language works. An emoji is two halves.
            let mut units = [0; 2];
            let units = letter.encode_utf16(&mut units);
            let up = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
            (
                units
                    .iter()
                    .flat_map(|u| [keyboard(0, *u, KEYEVENTF_UNICODE), keyboard(0, *u, up)])
                    .collect(),
                units.iter().map(|u| keyboard(0, *u, up)).collect(),
            )
        }
        Input::MoveTo(x, y) => {
            // SAFETY: plain queries.
            let (left, top, width, height) = unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            };
            let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
            let (x, y) = (absolute(x, left, width), absolute(y, top, height));
            (vec![mouse(x, y, 0, flags)], Vec::new())
        }
        Input::ButtonDown(b) => (vec![button(b, false)], Vec::new()),
        Input::ButtonUp(b) => (vec![button(b, true)], Vec::new()),
        Input::Scroll(steps) => (
            vec![mouse(0, 0, steps * 120, MOUSEEVENTF_WHEEL)],
            Vec::new(),
        ),
    };
    let taken = put(&events);
    if taken == events.len() {
        return Ok(());
    }
    if taken > 0 && !undo.is_empty() {
        put(&undo);
    }
    Err("Windows did not take the input.".into())
}

/// Whether any key or button is down. It does not keep which.
pub fn anything_down() -> bool {
    // SAFETY: a plain query.
    any_down(|code| unsafe { GetAsyncKeyState(code) } as u16 & 0x8000 != 0)
}

/// Typed text (Unicode) comes as this code. It is no key a hand holds, and
/// Windows can leave it "down" for good after a program typed, which made
/// Mikuda wait 2.5 s before every action.
const TEXT: i32 = VK_PACKET as i32;

fn any_down(down: impl Fn(i32) -> bool) -> bool {
    (1..255).filter(|code| *code != TEXT).any(down)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_left_down_is_no_hand() {
        assert!(!any_down(|code| code == TEXT));
        assert!(any_down(|code| code == TEXT || code == i32::from(VK_SHIFT)));
        assert!(!any_down(|_| false));
    }
}
