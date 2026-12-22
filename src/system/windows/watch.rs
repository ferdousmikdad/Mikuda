//! The two watchers for the user's own mouse and keys, on a thread that does
//! nothing else: Windows quietly removes a slow one.
//!
//! For keys only "Esc" or "some other key" is kept. Never which key. The one
//! exception is Tab, and only while a question waits for it.
//!
//! "Watch me", which the user starts, gets a little more, and only what
//! `saw::key` allows: shortcuts and the places of clicks, never what is typed.

use std::{
    sync::{
        Mutex, MutexGuard, OnceLock,
        mpsc::{self, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount,
        Threading::GetCurrentProcessId,
    },
    UI::{
        Input::KeyboardAndMouse::{VK_ESCAPE, VK_TAB},
        WindowsAndMessaging::{
            CallNextHookEx, GA_ROOT, GetAncestor, GetCursorPos, GetMessageW, GetSystemMetrics,
            GetWindowThreadProcessId, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_INJECTED,
            LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, SM_SWAPBUTTON, SetWindowsHookExW, WH_KEYBOARD_LL,
            WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
            WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
            WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WindowFromPoint,
        },
    },
};

use super::{MARK, Windows, input, real_pixels};
use crate::system::saw::{self, Saw};
use crate::system::tab::{Tabbed, tab};
use crate::{
    guard::{Event, Hand, Inbox, Whose},
    system::{System, Touch},
};

/// An event older than this means the watcher cannot keep up.
const BEHIND: u32 = 1000;
/// We sent something and saw none of it for this long: the watcher is gone.
const DEAF: Duration = Duration::from_millis(500);

pub fn watch_tab(when: Option<(Duration, Duration)>) -> bool {
    tab().when = when;
    alive()
}

static INBOX: OnceLock<Inbox> = OnceLock::new();
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static UNSEEN: Mutex<Option<Instant>> = Mutex::new(None);

/// Clicks on Mikuda, for its own windows. Taken from here and not from window
/// messages, which any program can fake.
static TOUCHES: Mutex<Vec<Touch>> = Mutex::new(Vec::new());

pub fn touches() -> Vec<Touch> {
    std::mem::take(&mut *TOUCHES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Where "Watch me" gets what the user does, while it runs.
static LEARNER: Mutex<Option<SyncSender<Saw>>> = Mutex::new(None);

pub fn watch_me(out: Option<SyncSender<Saw>>) -> bool {
    *LEARNER.lock().unwrap_or_else(|e| e.into_inner()) = out;
    alive()
}

/// Tell "Watch me", if it runs. Never waits.
fn teach(saw: impl FnOnce() -> Option<Saw>) {
    if let Some(out) = &*LEARNER.lock().unwrap_or_else(|e| e.into_inner())
        && let Some(saw) = saw()
    {
        let _ = out.try_send(saw);
    }
}

/// A click of the user's own hand that is not on Mikuda, or its end.
fn teach_click(message: u32, info: &MSLLHOOKSTRUCT) {
    // SAFETY: a plain query, as for `touch`.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let at = (info.pt.x, info.pt.y);
    let button = match message {
        WM_LBUTTONUP | WM_RBUTTONUP => {
            if (message == WM_RBUTTONUP) == swapped {
                teach(|| Some(Saw::Release { at }));
            }
            return;
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN if (message == WM_RBUTTONDOWN) == swapped => "left",
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => "right",
        WM_MBUTTONDOWN | WM_XBUTTONDOWN => "middle",
        _ => return,
    };
    teach(|| {
        (!on_mikuda(info.pt)).then(|| Saw::Click {
            button,
            at,
            held: input::held().any(),
        })
    });
}

fn touch(message: u32, info: &MSLLHOOKSTRUCT) {
    // SAFETY: a plain query. A left-handed mouse reports its buttons as they
    // are built, not as they are used.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (press, release) = if swapped {
        (WM_RBUTTONDOWN, WM_RBUTTONUP)
    } else {
        (WM_LBUTTONDOWN, WM_LBUTTONUP)
    };
    let down = message == press;
    if !(down && on_mikuda(info.pt) || message == release) {
        return;
    }
    let mut list = TOUCHES.lock().unwrap_or_else(|e| e.into_inner());
    if list.len() < 64 {
        list.push(Touch {
            down,
            x: info.pt.x,
            y: info.pt.y,
            from: if info.flags & LLMHF_INJECTED != 0 {
                Whose::Program
            } else {
                Whose::User
            },
        });
    }
}

fn unseen() -> MutexGuard<'static, Option<Instant>> {
    UNSEEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Called before we send, so that not seeing it can be noticed.
pub fn expect_ours() {
    unseen().get_or_insert_with(Instant::now);
}

pub fn alive() -> bool {
    let running = THREAD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|thread| !thread.is_finished());
    running && unseen().is_none_or(|since| since.elapsed() < DEAF)
}

fn tell(what: Hand, injected: bool, time: u32) {
    let Some(inbox) = INBOX.get() else { return };
    let from = if injected {
        Whose::Program
    } else {
        Whose::User
    };
    // SAFETY: a plain query.
    let age = unsafe { GetTickCount() }.wrapping_sub(time);
    // Half the range up means the event is newer than the clock, not old.
    if !injected && age > BEHIND && age < u32::MAX / 2 {
        inbox.push(Event::Lost);
    }
    inbox.push(Event::Hand {
        from,
        what,
        at: Windows.now(),
    });
}

fn on_mikuda(point: POINT) -> bool {
    let mut process = 0;
    // SAFETY: plain queries with an owned out value.
    unsafe {
        let window = GetAncestor(WindowFromPoint(point), GA_ROOT);
        !window.is_null() && {
            GetWindowThreadProcessId(window, &mut process);
            process == GetCurrentProcessId()
        }
    }
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for this hook `data` points to this structure.
        let info = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        if info.dwExtraInfo == MARK {
            *unseen() = None;
        } else {
            touch(message as u32, info);
            if info.flags & LLMHF_INJECTED == 0 {
                teach_click(message as u32, info);
            }
            let what = match message as u32 {
                WM_MOUSEMOVE => {
                    let mut now = POINT::default();
                    // SAFETY: an owned out value. Still the place before the move.
                    unsafe { GetCursorPos(&mut now) };
                    Some(Hand::Move {
                        dx: info.pt.x - now.x,
                        dy: info.pt.y - now.y,
                    })
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
                    Some(Hand::Press {
                        on_mikuda: on_mikuda(info.pt),
                        at: (info.pt.x, info.pt.y),
                    })
                }
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Some(Hand::Scroll),
                _ => None,
            };
            if let Some(what) = what {
                tell(what, info.flags & LLMHF_INJECTED != 0, info.time);
            }
        }
    }
    // SAFETY: passing on what we were given.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, message, data) }
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for this hook `data` points to this structure.
        let info = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo == MARK {
            *unseen() = None;
        } else {
            let esc = info.vkCode == u32::from(VK_ESCAPE);
            let injected = info.flags & LLKHF_INJECTED != 0;
            if info.vkCode == u32::from(VK_TAB) {
                // A key that just goes down does not count as down yet, so
                // Tab itself shows here only when it is held.
                let alone = || info.flags & LLKHF_ALTDOWN == 0 && !input::anything_down();
                let down = matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let tabbed = tab().key(down, !injected, alone, Windows.now());
                if tabbed == Tabbed::Counts {
                    tell(Hand::Tab, false, info.time);
                }
                if tabbed != Tabbed::Pass {
                    return 1;
                }
            }
            if !injected && matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
                teach(|| saw::key(input::key(info.vkCode), input::held(), false));
            }
            let what = match message as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN if esc => Some(Hand::EscDown),
                WM_KEYDOWN | WM_SYSKEYDOWN => Some(Hand::Key),
                WM_KEYUP | WM_SYSKEYUP if esc => Some(Hand::EscUp),
                _ => None,
            };
            if let Some(what) = what {
                tell(what, injected, info.time);
            }
        }
    }
    // SAFETY: passing on what we were given.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, message, data) }
}

/// Returns only once both watchers really run.
pub fn start(inbox: Inbox) -> Result<(), String> {
    let failed = || "I could not start watching your mouse and keyboard.".to_string();
    INBOX.set(inbox).map_err(|_| failed())?;
    let (ready, started) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("watchers".into())
        .spawn(move || {
            real_pixels();
            // SAFETY: the callbacks live as long as the program, and the
            // message loop keeps this thread ready to run them.
            unsafe {
                let module = GetModuleHandleW(std::ptr::null());
                let both = !SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0).is_null()
                    && !SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0).is_null();
                let _ = ready.send(both);
                if both {
                    let mut message = MSG::default();
                    while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
                }
            }
        })
        .map_err(|_| failed())?;
    *THREAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread);
    match started.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Ok(()),
        _ => Err(failed()),
    }
}
