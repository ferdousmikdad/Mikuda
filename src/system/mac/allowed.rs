//! What macOS allows Mikuda: pictures of the screen, sending input, and seeing
//! the user's own hands. Checking never causes a question; asking happens only
//! when the user presses a button.

use std::process::Command;

use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
use objc2_core_graphics::{CGPreflightListenEventAccess, CGRequestListenEventAccess};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const CFDictionary<CFString, CFType>) -> u8;
}

pub fn screen() -> bool {
    // SAFETY: a plain question.
    unsafe { CGPreflightScreenCaptureAccess() }
}

pub fn control() -> bool {
    // SAFETY: a plain question.
    unsafe { AXIsProcessTrusted() != 0 }
}

pub fn input() -> bool {
    CGPreflightListenEventAccess()
}

pub fn settings_are_in_front() -> bool {
    use objc2_app_kit::NSWorkspace;
    objc2::rc::autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication();
        app.and_then(|app| app.bundleIdentifier())
            .is_some_and(|id| id.to_string() == "com.apple.systempreferences")
    })
}

/// No shell: a fixed address given to `open`.
fn page(name: &str) -> Result<(), String> {
    let opened = Command::new("/usr/bin/open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{name}"
        ))
        .status();
    match opened {
        Ok(status) if status.success() => Ok(()),
        _ => Err("I could not open System Settings.".into()),
    }
}

// Asking first puts Mikuda in the list on that page.

pub fn open_screen() -> Result<(), String> {
    if !screen() {
        // SAFETY: a plain call; macOS shows its own question.
        unsafe { CGRequestScreenCaptureAccess() };
    }
    page("Privacy_ScreenCapture")
}

pub fn open_control() -> Result<(), String> {
    if !control() {
        let ask = CFString::from_static_str("AXTrustedCheckOptionPrompt");
        let yes: &CFType = CFBoolean::new(true);
        let options = CFDictionary::from_slices(&[&*ask], &[yes]);
        // SAFETY: the options live through the call.
        unsafe { AXIsProcessTrustedWithOptions(&*options) };
    }
    page("Privacy_Accessibility")
}

pub fn open_input() -> Result<(), String> {
    if !input() {
        CGRequestListenEventAccess();
    }
    page("Privacy_ListenEvent")
}
