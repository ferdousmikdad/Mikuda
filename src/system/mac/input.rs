//! Mouse and keyboard, sent as system events with our mark.

use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType, CGMouseButton, CGScrollEventUnit,
};

use super::{MARK, screen::Screens, watch};
use crate::{
    input::{Button, Input},
    system::mac_keys::{self, Modifier},
};

/// Two presses closer than this, at about the same place, make a double click.
const DOUBLE: Duration = Duration::from_millis(500);
/// In points.
const SAME_PLACE: f64 = 4.0;

/// What Mikuda holds down, so that moves become drags and keys get their
/// modifiers.
struct Held {
    buttons: [bool; 3],
    modifiers: Vec<(u16, Modifier)>,
    last_press: Option<(Instant, Button, (f64, f64), i64)>,
    clicks: i64,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    buttons: [false; 3],
    modifiers: Vec::new(),
    last_press: None,
    clicks: 1,
});

fn held() -> MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

impl Held {
    fn flags(&self) -> CGEventFlags {
        self.modifiers
            .iter()
            .fold(CGEventFlags::empty(), |all, (_, modifier)| {
                all | match modifier {
                    Modifier::Command => CGEventFlags::MaskCommand,
                    Modifier::Shift => CGEventFlags::MaskShift,
                    Modifier::Option => CGEventFlags::MaskAlternate,
                    Modifier::Control => CGEventFlags::MaskControl,
                }
            })
    }
}

fn index(button: Button) -> usize {
    match button {
        Button::Left => 0,
        Button::Right => 1,
        Button::Middle => 2,
    }
}

fn post(event: &CGEvent) {
    CGEvent::set_integer_value_field(Some(event), CGEventField::EventSourceUserData, MARK);
    watch::expect_ours();
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
}

fn no_event() -> String {
    "macOS did not take the input. Allow Mikuda in System Settings, Privacy & Security, \
     Accessibility."
        .into()
}

fn key(code: u16, down: bool, flags: CGEventFlags) -> Result<(), String> {
    let event = CGEvent::new_keyboard_event(None, code, down).ok_or_else(no_event)?;
    // A real arrow key comes with these two. Without them macOS does not take
    // Control and an arrow for its own shortcut.
    let flags = match code {
        123..=126 => flags | CGEventFlags::MaskSecondaryFn | CGEventFlags::MaskNumericPad,
        _ => flags,
    };
    CGEvent::set_flags(Some(&event), flags);
    post(&event);
    Ok(())
}

pub fn send(input: Input) -> Result<(), String> {
    let no_key = || "A Mac keyboard has no such key.".to_string();
    match input {
        Input::KeyDown(k) => {
            let (code, shift) = mac_keys::code(k).ok_or_else(no_key)?;
            let mut held = held();
            if let Some(modifier) = Modifier::of(code) {
                held.modifiers.push((code, modifier));
                return key(code, true, held.flags());
            }
            let mut flags = held.flags();
            if shift {
                flags |= CGEventFlags::MaskShift;
            }
            key(code, true, flags)
        }
        Input::KeyUp(k) => {
            let (code, shift) = mac_keys::code(k).ok_or_else(no_key)?;
            let mut held = held();
            if Modifier::of(code).is_some() {
                held.modifiers.retain(|(c, _)| *c != code);
                return key(code, false, held.flags());
            }
            let mut flags = held.flags();
            if shift {
                flags |= CGEventFlags::MaskShift;
            }
            key(code, false, flags)
        }
        Input::Text(letter) => {
            // As Unicode, so any language works. An emoji is two halves.
            let mut units = [0; 2];
            let units = letter.encode_utf16(&mut units);
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(None, 0, down).ok_or_else(no_event)?;
                CGEvent::set_flags(Some(&event), CGEventFlags::empty());
                // SAFETY: the length is that of the units passed.
                unsafe {
                    CGEvent::keyboard_set_unicode_string(
                        Some(&event),
                        units.len() as _,
                        units.as_ptr(),
                    );
                }
                post(&event);
            }
            Ok(())
        }
        Input::MoveTo(x, y) => {
            let place = Screens::now().to_points(x, y);
            let held = held();
            // With a button held, apps want a drag, or they ignore the move.
            let (kind, button) = match held.buttons {
                [true, ..] => (CGEventType::LeftMouseDragged, CGMouseButton::Left),
                [_, true, _] => (CGEventType::RightMouseDragged, CGMouseButton::Right),
                [.., true] => (CGEventType::OtherMouseDragged, CGMouseButton::Center),
                _ => (CGEventType::MouseMoved, CGMouseButton::Left),
            };
            let event = CGEvent::new_mouse_event(None, kind, place, button).ok_or_else(no_event)?;
            CGEvent::set_flags(Some(&event), held.flags());
            post(&event);
            Ok(())
        }
        Input::ButtonDown(b) | Input::ButtonUp(b) => {
            let down = matches!(input, Input::ButtonDown(_));
            let place = CGEvent::new(None)
                .map(|event| CGEvent::location(Some(&event)))
                .ok_or_else(no_event)?;
            let (kind, button) = match (b, down) {
                (Button::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
                (Button::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
                (Button::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
                (Button::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
                (Button::Middle, true) => (CGEventType::OtherMouseDown, CGMouseButton::Center),
                (Button::Middle, false) => (CGEventType::OtherMouseUp, CGMouseButton::Center),
            };
            let mut held = held();
            if down {
                held.clicks = clicks(held.last_press, b, (place.x, place.y));
                held.last_press = Some((Instant::now(), b, (place.x, place.y), held.clicks));
            }
            held.buttons[index(b)] = down;
            let event = CGEvent::new_mouse_event(None, kind, place, button).ok_or_else(no_event)?;
            // A double click needs its count on each event.
            CGEvent::set_integer_value_field(
                Some(&event),
                CGEventField::MouseEventClickState,
                held.clicks,
            );
            CGEvent::set_flags(Some(&event), held.flags());
            post(&event);
            Ok(())
        }
        Input::Scroll(steps) => {
            let event =
                CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, steps, 0, 0)
                    .ok_or_else(no_event)?;
            post(&event);
            Ok(())
        }
    }
}

/// Which click of a row this press is.
fn clicks(last: Option<(Instant, Button, (f64, f64), i64)>, button: Button, at: (f64, f64)) -> i64 {
    match last {
        Some((when, was, place, count))
            if was == button
                && when.elapsed() < DOUBLE
                && (place.0 - at.0).abs() <= SAME_PLACE
                && (place.1 - at.1).abs() <= SAME_PLACE =>
        {
            count + 1
        }
        _ => 1,
    }
}

/// Whether any key or button is down. It does not keep which.
pub fn anything_down() -> bool {
    let state = CGEventSourceStateID::HIDSystemState;
    (0..128).any(|code| CGEventSource::key_state(state, code))
        || (0..5).any(|button| CGEventSource::button_state(state, CGMouseButton(button)))
}
