//! Mikuda's windows: see-through, always on top, and they never take the
//! keyboard except for the text box.

use std::{
    cell::{Cell, RefCell},
    mem::zeroed,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        ReleaseDC, SelectObject,
    },
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::{
        Input::{
            GetCurrentInputMessageSource, INPUT_MESSAGE_SOURCE,
            KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN},
        },
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE,
            GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW, LoadCursorW,
            MA_NOACTIVATE, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE,
            SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
            SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
            UpdateLayeredWindow, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_MOUSEACTIVATE,
            WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
};

use super::{input, real_pixels, wide};
use crate::{
    input::{Input, Key},
    screen::Picture,
    system::{Piece, Stage, Typed, covers},
};

/// Lowest first.
const PIECES: [Piece; 8] = [
    Piece::Drawing,
    Piece::Outline,
    Piece::Side,
    Piece::Bar,
    Piece::Character,
    Piece::Cursor,
    Piece::Pill,
    Piece::Mark,
];
const CF_UNICODETEXT: u32 = 13;
/// `IMO_HARDWARE`: a real device, not a program.
const HARDWARE: i32 = 1;
const LONGEST_PASTE: usize = 8000;

thread_local! {
    static TYPED: RefCell<Vec<Typed>> = const { RefCell::new(Vec::new()) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
}

fn say(typed: Typed) {
    TYPED.with_borrow_mut(|list| list.push(typed));
}

fn real() -> bool {
    // SAFETY: an owned out value.
    unsafe {
        let mut source: INPUT_MESSAGE_SOURCE = zeroed();
        GetCurrentInputMessageSource(&mut source) != 0 && source.originId == HARDWARE
    }
}

fn clipboard() -> Option<String> {
    // SAFETY: the data is read only while the clipboard is open and locked,
    // and never past its size.
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let mut text = None;
        let data = GetClipboardData(CF_UNICODETEXT);
        if !data.is_null() {
            let start = GlobalLock(data).cast::<u16>();
            if !start.is_null() {
                let most = (GlobalSize(data) / 2).min(LONGEST_PASTE);
                let units = std::slice::from_raw_parts(start, most);
                let end = units.iter().position(|u| *u == 0).unwrap_or(most);
                text = Some(String::from_utf16_lossy(&units[..end]));
                GlobalUnlock(data);
            }
        }
        CloseClipboard();
        text
    }
}

/// Put text on the clipboard.
pub fn copy(text: &str) -> Result<(), String> {
    const WHY: &str = "Windows did not let me use the clipboard.";
    let units = wide(text);
    // Another program may hold the clipboard for a moment.
    // SAFETY: plain calls, and every open is closed below.
    let open = (0..10).any(|_| unsafe {
        let open = OpenClipboard(null_mut()) != 0;
        if !open {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        open
    });
    if !open {
        return Err(WHY.into());
    }
    // SAFETY: the memory is as large as what is copied into it. Windows owns
    // it once it was taken, and it is freed here if it was not.
    unsafe {
        let mut done = false;
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        if !memory.is_null() {
            let start = GlobalLock(memory).cast::<u16>();
            if !start.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
                GlobalUnlock(memory);
                done = !SetClipboardData(CF_UNICODETEXT, memory).is_null();
            }
            if !done {
                GlobalFree(memory);
            }
        }
        CloseClipboard();
        if done { Ok(()) } else { Err(WHY.into()) }
    }
}

fn character(unit: u16) {
    match unit {
        0x08 | 0x7F => say(Typed::Backspace),
        // Ctrl+V.
        0x16 => {
            if let Some(text) = clipboard() {
                say(Typed::Text(text));
            }
        }
        0..0x20 => {}
        0xD800..0xDC00 => HIGH.set(unit),
        _ => {
            // An emoji arrives in two halves.
            let units = [HIGH.replace(0), unit];
            let units = if (0xDC00..0xE000).contains(&unit) {
                &units[..]
            } else {
                &units[1..]
            };
            say(Typed::Text(String::from_utf16_lossy(units)));
        }
    }
}

unsafe extern "system" fn handle(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    match message {
        WM_CHAR => character(first as u16),
        // Enter and Esc are read here, where Windows can say who pressed.
        WM_KEYDOWN if first == usize::from(VK_RETURN) => say(Typed::Enter { real: real() }),
        WM_KEYDOWN if first == usize::from(VK_ESCAPE) => say(Typed::Escape),
        WM_ACTIVATE if first & 0xFFFF == 0 => say(Typed::Left),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // Only the X closes Mikuda.
        WM_CLOSE => {}
        // SAFETY: passing on what we were given.
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    0
}

struct Window {
    handle: HWND,
    visible: bool,
}

pub struct Windows {
    windows: [Window; 8],
    /// Paint over these windows in Mikuda's own pictures.
    cover: bool,
    /// The app in front before the text box.
    before: HWND,
}

fn style(window: HWND, bit: u32, on: bool) {
    // SAFETY: our own live window.
    unsafe {
        let old = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let new = if on {
            old | bit as isize
        } else {
            old & !(bit as isize)
        };
        if new != old {
            SetWindowLongPtrW(window, GWL_EXSTYLE, new);
        }
    }
}

pub fn make(hidden: bool) -> Result<Box<dyn Stage>, String> {
    real_pixels();
    let class = wide("Mikuda");
    let mut windows = PIECES.map(|_| Window {
        handle: null_mut(),
        visible: false,
    });
    // SAFETY: the class name outlives the calls, and the handler is a plain
    // function that lives as long as the program.
    unsafe {
        let module = GetModuleHandleW(null());
        let mut about: WNDCLASSW = zeroed();
        about.lpfnWndProc = Some(handle);
        about.hInstance = module;
        about.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        about.lpszClassName = class.as_ptr();
        // Fails only when it is already there.
        RegisterClassW(&about);
        for (piece, window) in PIECES.iter().zip(&mut windows) {
            let mut extra = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if matches!(piece, Piece::Cursor | Piece::Outline | Piece::Drawing) {
                extra |= WS_EX_TRANSPARENT;
            }
            window.handle = CreateWindowExW(
                extra,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if window.handle.is_null() {
                return Err("I could not make my window.".into());
            }
        }
    }
    Ok(Box::new(Windows {
        windows,
        cover: hidden,
        before: null_mut(),
    }))
}

/// Windows can refuse, so look at what is really in front.
fn bring_forward(window: HWND) -> bool {
    // SAFETY: plain calls on our own window.
    unsafe {
        SetForegroundWindow(window);
        SetFocus(window);
        GetForegroundWindow() == window
    }
}

impl Windows {
    fn window(&mut self, piece: Piece) -> &mut Window {
        let at = PIECES.iter().position(|p| *p == piece).unwrap_or(0);
        &mut self.windows[at]
    }

    /// Each one goes above the one before.
    fn stack(&self) {
        for window in self.windows.iter().filter(|w| w.visible) {
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            // SAFETY: our own live window.
            unsafe { SetWindowPos(window.handle, HWND_TOPMOST, 0, 0, 0, 0, keep) };
        }
    }
}

/// Put a picture in a see-through window.
///
/// # Safety
/// `window` must be a live layered window of ours.
unsafe fn draw(window: HWND, at: (i32, i32), picture: &Picture) -> bool {
    let Picture {
        width,
        height,
        ref pixels,
        ..
    } = *picture;
    // SAFETY: the bitmap is as large as what is copied into it, and everything
    // made here is freed here.
    unsafe {
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut drawn = false;
        if !bitmap.is_null() && !bits.is_null() {
            let target = std::slice::from_raw_parts_mut(bits.cast::<u8>(), pixels.len());
            // Windows wants blue first.
            let from = pixels.as_chunks::<4>().0;
            for (to, [r, g, b, a]) in target.as_chunks_mut::<4>().0.iter_mut().zip(from) {
                *to = [*b, *g, *r, *a];
            }
            let old = SelectObject(memory, bitmap);
            let place = POINT { x: at.0, y: at.1 };
            let size = SIZE {
                cx: width,
                cy: height,
            };
            let zero = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            drawn = UpdateLayeredWindow(
                window,
                null_mut(),
                &place,
                &size,
                memory,
                &zero,
                0,
                &blend,
                ULW_ALPHA,
            ) != 0;
            SelectObject(memory, old);
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        drawn
    }
}

impl Stage for Windows {
    fn show(&mut self, piece: Piece, at: (i32, i32), picture: &Picture) -> bool {
        real_pixels();
        let window = self.window(piece);
        let (handle, was) = (window.handle, window.visible);
        // SAFETY: our own live window.
        let drawn = unsafe { draw(handle, at, picture) };
        if drawn && self.cover {
            covers::show(piece, at, picture);
        }
        if drawn && !was {
            // SAFETY: our own live window.
            unsafe { ShowWindow(handle, SW_SHOWNOACTIVATE) };
            self.window(piece).visible = true;
            self.stack();
        }
        drawn
    }

    fn hide(&mut self, piece: Piece) {
        covers::hide(piece);
        let window = self.window(piece);
        if window.visible {
            // SAFETY: our own live window.
            unsafe { ShowWindow(window.handle, SW_HIDE) };
            window.visible = false;
        }
    }

    fn pass_through(&mut self, piece: Piece, on: bool) {
        style(self.window(piece).handle, WS_EX_TRANSPARENT, on);
    }

    fn pump(&mut self) -> Vec<Typed> {
        // SAFETY: an owned message, handled on the thread that made the windows.
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        TYPED.take()
    }

    fn take_keyboard(&mut self) -> bool {
        // The character is always there; the bar may not be yet.
        let window = self.window(Piece::Character).handle;
        // SAFETY: a plain query.
        let before = unsafe { GetForegroundWindow() };
        if before != window {
            self.before = before;
        }
        style(window, WS_EX_NOACTIVATE, false);
        let mut ours = bring_forward(window);
        if !ours {
            // Holding Alt for a moment lets a background app come forward.
            let _ = input::send(Input::KeyDown(Key::Alt));
            ours = bring_forward(window);
            let _ = input::send(Input::KeyUp(Key::Alt));
        }
        if !ours {
            style(window, WS_EX_NOACTIVATE, true);
        }
        // Anything typed before now was not meant for the box.
        TYPED.take();
        ours
    }

    fn give_keyboard_back(&mut self) {
        let window = self.window(Piece::Character).handle;
        // SAFETY: plain calls; an old handle is simply refused.
        unsafe {
            // Only if the user has not switched apps.
            if GetForegroundWindow() == window && !self.before.is_null() {
                SetForegroundWindow(self.before);
            }
        }
        style(window, WS_EX_NOACTIVATE, true);
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        for piece in PIECES {
            covers::hide(piece);
        }
        for window in &self.windows {
            // SAFETY: our own window, destroyed on the thread that made it.
            unsafe { DestroyWindow(window.handle) };
        }
    }
}
