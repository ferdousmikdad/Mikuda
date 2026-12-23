//! The windows on the taskbar, asked straight from the system: no screenshot
//! and no model.

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindow,
        GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindow, IsWindowVisible, PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
        SetForegroundWindow, ShowWindow, SwitchToThisWindow, WM_CLOSE, WS_EX_APPWINDOW,
        WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    },
};

use super::input;
use crate::{
    input::{Input, Key},
    screen::Rect,
    sight::Layer,
    system::{OpenWindow, WindowAction},
};

/// The title of Mikuda's own window, which is never listed.
const OWN: &str = "Mikuda";

pub(super) fn program(window: HWND) -> String {
    let mut process = 0;
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffers are as long as the lengths passed with them.
    unsafe {
        GetWindowThreadProcessId(window, &mut process);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return String::new();
        }
        let found = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(handle);
        if found == 0 {
            return String::new();
        }
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    Path::new(&path)
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Whether the window belongs to Mikuda: its own app window ends with it.
pub fn ours(window: HWND) -> bool {
    let mut process = 0;
    // SAFETY: only reads from a window handle, which may have gone.
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process != 0 && (process == std::process::id() || super::job::holds(process))
}

/// Whether the window has a button on the taskbar.
fn on_taskbar(window: HWND) -> bool {
    // SAFETY: only reads from a window handle, which may have gone.
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        let mut cloaked = 0_u32;
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        // Cloaked windows are suspended or on another virtual desktop.
        IsWindowVisible(window) != 0
            && cloaked == 0
            && (style & WS_EX_APPWINDOW != 0
                || (style & WS_EX_TOOLWINDOW == 0 && GetWindow(window, GW_OWNER).is_null()))
    }
}

unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> i32 {
    // SAFETY: `found` is the vector passed to EnumWindows below.
    let found = unsafe { &mut *(found as *mut Vec<OpenWindow>) };
    if !on_taskbar(window) {
        return 1;
    }
    let mut title = [0_u16; 512];
    // SAFETY: the buffer is as long as the length passed with it.
    let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
    let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
    if title.is_empty() || title == OWN || title == "Program Manager" || ours(window) {
        return 1;
    }
    found.push(OpenWindow {
        id: (window as usize).to_string(),
        title,
        app: program(window),
        // SAFETY: only reads from the handle.
        minimized: unsafe { IsIconic(window) } != 0,
        front: false,
        elsewhere: false,
    });
    1
}

/// Everything that shows, also menus and boxes without a taskbar button.
unsafe extern "system" fn collect_layer(window: HWND, found: LPARAM) -> i32 {
    // SAFETY: `found` is the vector passed to EnumWindows below, and the rest
    // only reads from a window handle, which may have gone.
    unsafe {
        let found = &mut *(found as *mut Vec<Layer>);
        let mut cloaked = 0_u32;
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if IsWindowVisible(window) == 0 || cloaked != 0 || IsIconic(window) != 0 {
            return 1;
        }
        let mut program_id = 0;
        GetWindowThreadProcessId(window, &mut program_id);
        // Mikuda's own pieces are painted over in every picture.
        if program_id == std::process::id() {
            return 1;
        }
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        // An empty sheet over the whole screen that clicks go through, as
        // some recorders and graphics drivers keep.
        let through = WS_EX_TRANSPARENT | WS_EX_LAYERED;
        if style & through == through {
            return 1;
        }
        let mut area = RECT::default();
        // Without the see-through edge, where the window behind shows.
        let asked = DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut area).cast(),
            size_of::<RECT>() as u32,
        );
        if asked != 0 && GetWindowRect(window, &mut area) == 0 {
            return 1;
        }
        let area = Rect {
            x: area.left,
            y: area.top,
            width: area.right - area.left,
            height: area.bottom - area.top,
        };
        if area.width <= 0 || area.height <= 0 {
            return 1;
        }
        let mut title = [0_u16; 512];
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        let mut class = [0_u16; 64];
        let class_length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..class_length.max(0) as usize]);
        // The desktop is nobody's window.
        if matches!(class.as_str(), "Progman" | "WorkerW") {
            return 1;
        }
        let owner = GetWindow(window, GW_OWNER);
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        found.push(Layer {
            id: (window as usize).to_string(),
            program: program_id,
            app: program(window),
            // A menu, or a list or tip that hangs on no window.
            part: class == "#32768"
                || (title.is_empty() && owner.is_null() && style & WS_EX_TOOLWINDOW != 0),
            title,
            area,
            owner: (!owner.is_null()).then(|| (owner as usize).to_string()),
        });
    }
    1
}

/// All that shows, front to back.
pub fn layers() -> Vec<Layer> {
    super::real_pixels();
    let mut found: Vec<Layer> = Vec::new();
    // SAFETY: the callback runs only during this call.
    unsafe { EnumWindows(Some(collect_layer), (&raw mut found) as LPARAM) };
    found
}

/// Whether the Desktop was the last thing in use.
static ON_DESKTOP: AtomicBool = AtomicBool::new(false);

/// Remember whether the user is on the Desktop. Mikuda's own windows and
/// the taskbar do not count, so it is still known after typing to Mikuda.
pub fn note_front() {
    let mut class = [0_u16; 64];
    let mut title = [0_u16; 64];
    // SAFETY: the buffers are as long as the lengths passed with them.
    let (window, class_length, title_length) = unsafe {
        let window = GetForegroundWindow();
        (
            window,
            GetClassNameW(window, class.as_mut_ptr(), class.len() as i32),
            GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32),
        )
    };
    if window.is_null() {
        return;
    }
    match String::from_utf16_lossy(&class[..class_length.max(0) as usize]).as_str() {
        "Progman" | "WorkerW" => ON_DESKTOP.store(true, Ordering::Relaxed),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {}
        _ if String::from_utf16_lossy(&title[..title_length.max(0) as usize]) == OWN => {}
        _ if program(window).to_lowercase().starts_with("mikuda") || ours(window) => {}
        _ => ON_DESKTOP.store(false, Ordering::Relaxed),
    }
}

/// Front to back.
pub fn list() -> Vec<OpenWindow> {
    let mut found: Vec<OpenWindow> = Vec::new();
    // SAFETY: the callback runs only during this call.
    unsafe { EnumWindows(Some(collect), (&raw mut found) as LPARAM) };
    note_front();
    // On the Desktop no window is in front.
    if !ON_DESKTOP.load(Ordering::Relaxed)
        && let Some(first) = found.iter_mut().find(|window| !window.minimized)
    {
        first.front = true;
    }
    found
}

/// Windows lets a background program switch windows only just after input,
/// so Alt is held for the call. It carries our mark, so it is not taken for
/// the user. Returns whether the window really came to the front.
fn bring_forward(window: HWND) -> bool {
    // SAFETY: the caller checked the handle, and Alt is always released.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        if GetForegroundWindow() == window {
            return true;
        }
        let _ = input::send(Input::KeyDown(Key::Alt));
        SetForegroundWindow(window);
        let _ = input::send(Input::KeyUp(Key::Alt));
        for attempt in 0..20 {
            if GetForegroundWindow() == window {
                return true;
            }
            if attempt == 5 {
                SwitchToThisWindow(window, 1);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    false
}

/// Do something to a listed window. False if it could not.
pub fn act(action: WindowAction, id: &str) -> bool {
    let Ok(handle) = id.parse::<usize>() else {
        return false;
    };
    let window = handle as HWND;
    // SAFETY: the handle is checked, and a closed window is harmless.
    unsafe {
        if IsWindow(window) == 0 {
            return false;
        }
        match action {
            WindowAction::Minimize => {
                ShowWindow(window, SW_MINIMIZE);
                true
            }
            WindowAction::Maximize => {
                ShowWindow(window, SW_MAXIMIZE);
                bring_forward(window)
            }
            // The app may still ask about unsaved work.
            WindowAction::Close => PostMessageW(window, WM_CLOSE, 0, 0) != 0,
            WindowAction::Show => bring_forward(window),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_not_there_is_left_alone() {
        assert!(!act(WindowAction::Show, "not a handle"));
    }
}
