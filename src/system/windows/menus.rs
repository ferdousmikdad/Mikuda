//! The commands in an app's menus, for "learn this app". Most apps give a
//! menu's names only while it is open, so each menu of the menu bar is opened
//! and closed again through UI Automation. Nothing in it is ever chosen: only
//! "expand" and "collapse" are used, never "invoke", no key is pressed and the
//! pointer does not move.
//!
//! It ends at once when it is told to, when another window comes to the
//! front, or when it takes too long; what is open is closed first.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::HWND,
    System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    UI::Accessibility::{
        CUIAutomation, ExpandCollapseState_Collapsed, IUIAutomation, IUIAutomationElement,
        IUIAutomationExpandCollapsePattern, TreeScope_Children, TreeScope_Descendants,
        UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId, UIA_MenuBarControlTypeId,
        UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::real_pixels;
use crate::{
    private::BROWSERS,
    system::{Command, Front},
};

/// All menus together may take this long.
const WAIT: Duration = Duration::from_secs(8);
/// How long one menu may take to show its commands.
const OPENS: Duration = Duration::from_millis(400);
const STEP: Duration = Duration::from_millis(20);
const MENUS_AT_MOST: usize = 20;
const COMMANDS_AT_MOST: usize = 600;

/// The name and the keys of a command. Older menus write both in the name,
/// with a tab between.
fn name_and_keys(name: &str, keys: &str) -> (String, Option<String>) {
    let (name, behind) = name.split_once('\t').unwrap_or((name, ""));
    let keys = [keys, behind]
        .into_iter()
        .map(str::trim)
        .find(|keys| !keys.is_empty())
        .map(Into::into);
    (name.trim().to_string(), keys)
}

/// The menu item can open more, and is closed now.
fn closed(element: &IUIAutomationElement) -> Option<IUIAutomationExpandCollapsePattern> {
    // SAFETY: plain reads on a live COM object.
    unsafe {
        let pattern: IUIAutomationExpandCollapsePattern = element
            .GetCurrentPatternAs(UIA_ExpandCollapsePatternId)
            .ok()?;
        let state = pattern.CurrentExpandCollapseState().ok()?;
        (state == ExpandCollapseState_Collapsed).then_some(pattern)
    }
}

/// An open menu. It is closed again whatever happens.
struct Open(IUIAutomationExpandCollapsePattern);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: a plain call on a live COM object. It only closes a menu.
        let _ = unsafe { self.0.Collapse() };
    }
}

struct Reader {
    automation: IUIAutomation,
    window: usize,
    until: Instant,
    stop: Arc<AtomicBool>,
    all: Vec<Command>,
}

impl Reader {
    fn over(&self) -> bool {
        // SAFETY: a plain question.
        let front = unsafe { GetForegroundWindow() } as usize;
        self.stop.load(Ordering::Relaxed)
            || Instant::now() >= self.until
            || front != self.window
            || self.all.len() >= COMMANDS_AT_MOST
    }

    fn found(
        &self,
        from: &IUIAutomationElement,
        deep: bool,
        kind: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
    ) -> Vec<IUIAutomationElement> {
        let scope = if deep {
            TreeScope_Descendants
        } else {
            TreeScope_Children
        };
        // SAFETY: plain calls on live COM objects.
        unsafe {
            let Ok(condition) = self
                .automation
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &kind.0.into())
            else {
                return Vec::new();
            };
            let Ok(found) = from.FindAll(scope, &condition) else {
                return Vec::new();
            };
            (0..found.Length().unwrap_or(0))
                .filter_map(|i| found.GetElement(i).ok())
                .collect()
        }
    }

    /// The commands of the menu that was just opened: under its own item, or
    /// in a menu window of the same program.
    fn inside(&self, item: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
        let under = self.found(item, true, UIA_MenuItemControlTypeId);
        if !under.is_empty() {
            return under;
        }
        // SAFETY: plain reads on live COM objects.
        let (own, desktop) = unsafe {
            (
                item.CurrentProcessId().unwrap_or(0),
                self.automation.GetRootElement().ok(),
            )
        };
        let window = unsafe {
            self.automation
                .ElementFromHandle(HWND(self.window as *mut _))
                .ok()
        };
        window
            .into_iter()
            .chain(desktop)
            .flat_map(|from| self.found(&from, false, UIA_MenuControlTypeId))
            .filter(|menu| unsafe { menu.CurrentProcessId() }.is_ok_and(|id| id == own))
            .flat_map(|menu| self.found(&menu, false, UIA_MenuItemControlTypeId))
            .collect()
    }

    fn name(item: &IUIAutomationElement) -> (String, Option<String>) {
        // SAFETY: plain reads on a live COM object.
        let (name, keys) = unsafe {
            (
                item.CurrentName()
                    .map(|name| String::from_utf16_lossy(&name))
                    .unwrap_or_default(),
                item.CurrentAcceleratorKey()
                    .map(|keys| String::from_utf16_lossy(&keys))
                    .unwrap_or_default(),
            )
        };
        name_and_keys(&name, &keys)
    }

    /// Open one menu, note its commands, and close it.
    fn menu(&mut self, item: &IUIAutomationElement) {
        let (menu, _) = Self::name(item);
        let Some(pattern) = closed(item).filter(|_| !menu.is_empty()) else {
            return;
        };
        if self.over() {
            return;
        }
        // SAFETY: a plain call on a live COM object. It only opens a menu.
        if unsafe { pattern.Expand() }.is_err() {
            return;
        }
        let _open = Open(pattern);
        let start = Instant::now();
        let commands = loop {
            let commands = self.inside(item);
            if !commands.is_empty() || start.elapsed() >= OPENS || self.over() {
                break commands;
            }
            thread::sleep(STEP);
        };
        for command in commands {
            if self.over() {
                return;
            }
            let (name, keys) = Self::name(&command);
            if !name.is_empty() && name != menu {
                self.all.push(Command {
                    path: vec![menu.clone(), name],
                    keys,
                });
            }
        }
    }

    fn read(mut self) -> Option<Vec<Command>> {
        // SAFETY: a plain call; the window id came from Windows.
        let root = unsafe {
            self.automation
                .ElementFromHandle(HWND(self.window as *mut _))
                .ok()?
        };
        // Only a real menu bar: a page or a toolbar may have menu items that
        // do something else. The window's own "System" bar is left out.
        let bars = self.found(&root, true, UIA_MenuBarControlTypeId);
        let items: Vec<IUIAutomationElement> = bars
            .iter()
            .filter(|bar| {
                // SAFETY: a plain read on a live COM object.
                let id = unsafe { bar.CurrentAutomationId() }
                    .map(|id| String::from_utf16_lossy(&id))
                    .unwrap_or_default();
                id != "SystemMenuBar"
            })
            .flat_map(|bar| self.found(bar, false, UIA_MenuItemControlTypeId))
            .take(MENUS_AT_MOST)
            .collect();
        for item in &items {
            if self.over() {
                break;
            }
            self.menu(item);
        }
        (!self.all.is_empty()).then_some(self.all)
    }
}

/// `None` if there is no menu bar, or it does not answer. Never in a browser:
/// a page's own menus would come with it.
pub fn read(front: &Front, stop: &dyn Fn() -> bool) -> Option<Vec<Command>> {
    if BROWSERS.contains(&front.app.to_lowercase().as_str()) {
        return None;
    }
    let window: usize = front.id.parse().ok().filter(|&window| window != 0)?;
    let ended = Arc::new(AtomicBool::new(false));
    let (answer, wait) = mpsc::channel();
    let theirs = ended.clone();
    // A thread of its own: an app that hangs holds up nothing else.
    thread::spawn(move || {
        real_pixels();
        // SAFETY: COM is started on this thread before it is used on it.
        let automation: Option<IUIAutomation> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        let read = automation.and_then(|automation| {
            Reader {
                automation,
                window,
                until: Instant::now() + WAIT,
                stop: theirs,
                all: Vec::new(),
            }
            .read()
        });
        let _ = answer.send(read);
    });
    let start = Instant::now();
    loop {
        match wait.recv_timeout(STEP) {
            Ok(read) => return read,
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stop() {
                    ended.store(true, Ordering::Relaxed);
                    return None;
                }
                if start.elapsed() > WAIT + OPENS {
                    ended.store(true, Ordering::Relaxed);
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_told_from_the_name() {
        for (name, keys, want) in [
            ("Save\tCtrl+S", "", ("Save", Some("Ctrl+S"))),
            ("Save", "Ctrl+S", ("Save", Some("Ctrl+S"))),
            ("Save as", " ", ("Save as", None)),
        ] {
            let (got, got_keys) = name_and_keys(name, keys);
            assert_eq!((got.as_str(), got_keys.as_deref()), want);
        }
    }
}
