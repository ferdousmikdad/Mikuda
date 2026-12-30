//! The watcher for the user's own mouse and keys: a tap that only listens, on
//! a thread that does nothing else. If macOS switches it off, that is "I
//! cannot see your hands", and Mikuda stops. A second, small tap only keeps a
//! Tab that answers a question: macOS switches a tap that may keep events off
//! when the Mac is busy (Photoshop removing a background), so that one is
//! only turned on again, and the watching is never in it.
//!
//! For keys only "Esc" or "some other key" is kept. Never which key. The one
//! exception is Tab, and only while a question waits for it.
//!
//! "Watch me", which the user starts, gets a little more, and only what
//! `saw::key` allows: shortcuts and the places of clicks, never what is typed.

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use objc2_core_foundation::{CFMachPort, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventMask, CGEventSource, CGEventSourceStateID,
    CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};

use super::{MARK, Mac, screen::Screens};
use crate::{
    guard::{Event, Hand, Inbox, Whose},
    screen::Rect,
    system::{
        System, Touch, mac_keys,
        point_key::{PointKey, hold},
        saw::{self, Saw},
        tab::{Tabbed, tab},
    },
};

/// We sent something and saw none of it for this long: the watcher is gone.
const DEAF: Duration = Duration::from_millis(500);

static INBOX: OnceLock<Inbox> = OnceLock::new();
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static UNSEEN: Mutex<Option<Instant>> = Mutex::new(None);
/// macOS switched the tap off.
static OFF: AtomicBool = AtomicBool::new(false);

/// The tap may keep events from apps, so Tab can answer a question.
static KEEPS_KEYS: AtomicBool = AtomicBool::new(false);
/// The tap for Tab, to turn it on again. It lives as long as the program.
static TAB_TAP: std::sync::atomic::AtomicPtr<CFMachPort> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

/// A real hand was seen, and known as one.
static HAND: AtomicBool = AtomicBool::new(false);

/// Where Mikuda's own windows are, in pixels, set by them.
static OURS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());
/// Clicks on Mikuda, for its own windows.
static TOUCHES: Mutex<Vec<Touch>> = Mutex::new(Vec::new());

fn lock<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_ours(places: Vec<Rect>) {
    *lock(&OURS) = places;
}

pub fn touches() -> Vec<Touch> {
    std::mem::take(&mut *lock(&TOUCHES))
}

fn on_mikuda(x: i32, y: i32) -> bool {
    lock(&OURS).iter().any(|rect| rect.contains(x, y))
}

/// Called before we send, so that not seeing it can be noticed.
pub fn expect_ours() {
    lock(&UNSEEN).get_or_insert_with(Instant::now);
}

pub fn hand_seen() -> bool {
    HAND.load(Ordering::Relaxed)
}

pub fn alive() -> bool {
    let running = lock(&THREAD)
        .as_ref()
        .is_some_and(|thread| !thread.is_finished());
    running
        && !OFF.load(Ordering::Relaxed)
        && lock(&UNSEEN).is_none_or(|since| since.elapsed() < DEAF)
}

/// Where "Watch me" gets what the user does, while it runs.
static LEARNER: Mutex<Option<SyncSender<Saw>>> = Mutex::new(None);

pub fn watch_me(out: Option<SyncSender<Saw>>) -> bool {
    *lock(&LEARNER) = out;
    alive()
}

/// Tell "Watch me", if it runs. Never waits.
fn teach(saw: impl FnOnce() -> Option<Saw>) {
    if let Some(out) = &*lock(&LEARNER)
        && let Some(saw) = saw()
    {
        let _ = out.try_send(saw);
    }
}

fn held(event: &CGEvent) -> saw::Held {
    let flags = CGEvent::flags(Some(event));
    saw::Held {
        ctrl: flags.contains(CGEventFlags::MaskControl),
        alt: flags.contains(CGEventFlags::MaskAlternate),
        shift: flags.contains(CGEventFlags::MaskShift),
        win: flags.contains(CGEventFlags::MaskCommand),
    }
}

/// Tell the pointing key what the user's own hand did.
fn pointed(kind: CGEventType, event: &CGEvent) {
    let mut hold = hold();
    match kind {
        CGEventType::FlagsChanged => {
            let held = held(event);
            let alone = match (held.alt, held.ctrl, held.shift || held.win) {
                (true, false, false) => Some(PointKey::Option),
                (false, true, false) => Some(PointKey::Control),
                _ => None,
            };
            hold.keys(alone, held.any() || held.shift, Mac.now());
        }
        CGEventType::KeyDown
            if CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode)
                == i64::from(mac_keys::ESC) =>
        {
            hold.escape();
        }
        CGEventType::KeyDown
        | CGEventType::LeftMouseDown
        | CGEventType::RightMouseDown
        | CGEventType::OtherMouseDown
        | CGEventType::ScrollWheel => hold.other(),
        _ => {}
    }
}

/// Whether a key that points is down now, as the keyboard itself says.
pub fn pointing_key_down() -> bool {
    CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState)
        .intersects(CGEventFlags::MaskAlternate | CGEventFlags::MaskControl)
}

fn tell(what: Hand, from: Whose) {
    if let Some(inbox) = INBOX.get() {
        inbox.push(Event::Hand {
            from,
            what,
            at: Mac.now(),
        });
    }
}

fn bit(kind: CGEventType) -> CGEventMask {
    1 << kind.0
}

/// What the user did, from one event.
fn heard(kind: CGEventType, event: &CGEvent) {
    let field = |name| CGEvent::integer_value_field(Some(event), name);
    if field(CGEventField::EventSourceUserData) == MARK {
        *lock(&UNSEEN) = None;
        return;
    }
    // A real hand's events come from no program.
    let from = if field(CGEventField::EventSourceUnixProcessID) == 0 {
        HAND.store(true, Ordering::Relaxed);
        pointed(kind, event);
        Whose::User
    } else {
        Whose::Program
    };
    let place = CGEvent::location(Some(event));
    let screens = Screens::now();
    let (x, y) = screens.to_pixels(place);
    let what = match kind {
        CGEventType::KeyDown => {
            if from == Whose::User {
                teach(|| {
                    let code = u16::try_from(field(CGEventField::KeyboardEventKeycode)).ok()?;
                    saw::key(mac_keys::key(code), held(event), true)
                });
            }
            if field(CGEventField::KeyboardEventKeycode) == i64::from(mac_keys::ESC) {
                Hand::EscDown
            } else {
                Hand::Key
            }
        }
        CGEventType::KeyUp => {
            if field(CGEventField::KeyboardEventKeycode) != i64::from(mac_keys::ESC) {
                return;
            }
            Hand::EscUp
        }
        // Command, Shift, Option or Control.
        CGEventType::FlagsChanged => Hand::Key,
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => {
            let scale = screens.scale_at(place);
            let along = |name| (field(name) as f64 * scale).round() as i32;
            Hand::Move {
                dx: along(CGEventField::MouseEventDeltaX),
                dy: along(CGEventField::MouseEventDeltaY),
            }
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            let mikuda = on_mikuda(x, y);
            if kind == CGEventType::LeftMouseDown && mikuda {
                touch(true, x, y, from);
            }
            if from == Whose::User && !mikuda {
                teach(|| {
                    Some(Saw::Click {
                        button: match kind {
                            CGEventType::RightMouseDown => "right",
                            CGEventType::OtherMouseDown => "middle",
                            _ => "left",
                        },
                        at: (x, y),
                        held: held(event).any(),
                    })
                });
            }
            Hand::Press {
                on_mikuda: mikuda,
                at: (x, y),
            }
        }
        CGEventType::LeftMouseUp => {
            touch(false, x, y, from);
            if from == Whose::User {
                teach(|| Some(Saw::Release { at: (x, y) }));
            }
            return;
        }
        CGEventType::ScrollWheel => Hand::Scroll,
        _ => return,
    };
    tell(what, from);
}

fn touch(down: bool, x: i32, y: i32, from: Whose) {
    let mut list = lock(&TOUCHES);
    if list.len() < 64 {
        list.push(Touch { down, x, y, from });
    }
}

pub fn watch_tab(when: Option<(Duration, Duration)>) -> bool {
    tab().when = when;
    KEEPS_KEYS.load(Ordering::Relaxed) && alive()
}

/// Tab, while a question may wait for it. True when the app in front must
/// not get this event.
fn tabbed(kind: CGEventType, event: &CGEvent) -> bool {
    let down = match kind {
        CGEventType::KeyDown => true,
        CGEventType::KeyUp => false,
        _ => return false,
    };
    let field = |name| CGEvent::integer_value_field(Some(event), name);
    if !KEEPS_KEYS.load(Ordering::Relaxed)
        || field(CGEventField::KeyboardEventKeycode) != i64::from(mac_keys::TAB)
        || field(CGEventField::EventSourceUserData) == MARK
    {
        return false;
    }
    let real = field(CGEventField::EventSourceUnixProcessID) == 0;
    let held = CGEventFlags::MaskCommand
        | CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate;
    let alone = || !CGEvent::flags(Some(event)).intersects(held);
    match tab().key(down, real, alone, Mac.now()) {
        Tabbed::Pass => false,
        Tabbed::Counts => {
            tell(Hand::Tab, Whose::User);
            true
        }
        Tabbed::Swallow => true,
    }
}

unsafe extern "C-unwind" fn callback(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _: *mut c_void,
) -> *mut CGEvent {
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        OFF.store(true, Ordering::Relaxed);
        if let Some(inbox) = INBOX.get() {
            inbox.push(Event::Lost);
        }
    } else {
        // SAFETY: the system passes a valid event for this call.
        heard(kind, unsafe { event.as_ref() });
    }
    event.as_ptr()
}

/// The small tap in front of the watcher: only keys, only to keep a Tab that
/// answers a question. A kept Tab never reaches the watcher.
unsafe extern "C-unwind" fn tab_callback(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _: *mut c_void,
) -> *mut CGEvent {
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        let tap = TAB_TAP.load(Ordering::Relaxed);
        // SAFETY: set once to the tap, which is never freed.
        if let Some(tap) = unsafe { tap.as_ref() } {
            CGEvent::tap_enable(tap, true);
        }
        return event.as_ptr();
    }
    // SAFETY: the system passes a valid event for this call.
    if tabbed(kind, unsafe { event.as_ref() }) {
        // The app in front never gets it.
        return std::ptr::null_mut();
    }
    event.as_ptr()
}

/// Returns only once the watcher really runs.
pub fn start(inbox: Inbox) -> Result<(), String> {
    let failed = || {
        "I could not start watching your mouse and keyboard. Allow Mikuda in System \
         Settings, Privacy & Security, Input Monitoring."
            .to_string()
    };
    INBOX.set(inbox).map_err(|_| failed())?;
    let mask = [
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
        CGEventType::LeftMouseDragged,
        CGEventType::RightMouseDown,
        CGEventType::RightMouseUp,
        CGEventType::RightMouseDragged,
        CGEventType::OtherMouseDown,
        CGEventType::OtherMouseUp,
        CGEventType::OtherMouseDragged,
        CGEventType::ScrollWheel,
    ]
    .into_iter()
    .fold(0, |all, kind| all | bit(kind));
    let (ready, started) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("watchers".into())
        .spawn(move || {
            // SAFETY: the callback lives as long as the program and takes no
            // data of ours.
            let make = |options, mask, call| unsafe {
                CGEvent::tap_create(
                    CGEventTapLocation::HIDEventTap,
                    CGEventTapPlacement::HeadInsertEventTap,
                    options,
                    mask,
                    call,
                    std::ptr::null_mut(),
                )
            };
            let Some(tap) = make(CGEventTapOptions::ListenOnly, mask, Some(callback)) else {
                let _ = ready.send(false);
                return;
            };
            let Some(run_loop) = CFRunLoop::current() else {
                let _ = ready.send(false);
                return;
            };
            let add = |tap: &CFMachPort| {
                let source = CFMachPort::new_run_loop_source(None, Some(tap), 0);
                // SAFETY: a constant of the system.
                run_loop.add_source(source.as_deref(), unsafe { kCFRunLoopCommonModes });
                CGEvent::tap_enable(tap, true);
            };
            add(&tap);
            // Made after the watcher, so it is in front of it. Keeping a Tab
            // needs Accessibility too; without it, Tab answers nothing.
            let keys = bit(CGEventType::KeyDown) | bit(CGEventType::KeyUp);
            if let Some(keeper) = make(CGEventTapOptions::Default, keys, Some(tab_callback)) {
                add(&keeper);
                TAB_TAP.store(
                    objc2_core_foundation::CFRetained::into_raw(keeper).as_ptr(),
                    Ordering::Relaxed,
                );
                KEEPS_KEYS.store(true, Ordering::Relaxed);
            }
            let _ = ready.send(true);
            CFRunLoop::run();
        })
        .map_err(|_| failed())?;
    *lock(&THREAD) = Some(thread);
    match started.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Ok(()),
        _ => Err(failed()),
    }
}
