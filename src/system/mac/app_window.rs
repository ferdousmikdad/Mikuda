//! The app window: Chrome or Edge without an address bar, with a profile of
//! its own, so nothing from the user's browser can look into it. Without
//! either, the user's own browser.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

use super::{Mac, together};
use crate::system::System;

const BROWSERS: [&str; 2] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
];

/// The browser Mikuda's window runs in, and its app.
static OURS: Mutex<Option<(Child, PathBuf)>> = Mutex::new(None);
/// The browser and the address the window opened with, to open it again.
static OPENED: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

/// A click on Mikuda in the Dock: its window comes to the front, or opens
/// again if it was closed.
pub fn bring_back() {
    if show_running() {
        return;
    }
    let opened = OPENED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some((browser, address)) = opened {
        let _ = app(&browser, &address);
    }
}

/// Its process number and its app, while it runs.
pub fn ours() -> Option<(i32, PathBuf)> {
    let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
    let (child, app) = ours.as_mut()?;
    match child.try_wait() {
        Ok(None) => Some((child.id() as i32, app.clone())),
        _ => None,
    }
}

/// Always a browser window: false.
pub fn open(first: &str) -> Result<bool, String> {
    let own = BROWSERS
        .iter()
        .map(PathBuf::from)
        .find(|file| file.is_file());
    match own {
        Some(browser) => {
            app(&browser, first)?;
            *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some((browser, first.into()));
        }
        None => {
            let opened = Command::new("/usr/bin/open")
                .arg(first)
                .status()
                .is_ok_and(|status| status.success());
            if !opened {
                return Err("No browser opened my window.".into());
            }
        }
    }
    Ok(false)
}

fn app(browser: &Path, address: &str) -> Result<(), String> {
    let profile = Mac
        .big_folder()
        .ok_or("I have no place for my window's files.")?
        .join("window");
    let child = Command::new(browser)
        .arg(format!("--app={address}"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--hide-crash-restore-bubble",
            "--disable-extensions",
            "--disable-sync",
            "--disable-background-networking",
            // It must go on asking while it is behind other windows.
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
            "--window-size=1080,760",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The browser did not start, so I have no window.")?;
    note_window(child.id());
    // It closes with Mikuda.
    together::keep(&child);
    let bundle = browser.ancestors().nth(3).unwrap_or(browser).to_owned();
    *OURS.lock().unwrap_or_else(|e| e.into_inner()) = Some((child, bundle));
    Ok(())
}

/// The file that names the process of Mikuda's window, for a second start.
fn pid_file() -> Option<PathBuf> {
    Some(Mac.data_folder()?.join("window.pid"))
}

fn note_window(pid: u32) {
    if let Some(file) = pid_file() {
        let _ = crate::settings::write_safely(&file, &pid.to_string());
    }
}

/// Bring the window of the Mikuda that runs already to the front. Only a
/// running browser of ours is woken, never a program that took its number.
pub fn show_running() -> bool {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
    let Some(pid) = pid_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| text.trim().parse::<i32>().ok())
    else {
        return false;
    };
    let Some(running) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) else {
        return false;
    };
    let ours = running
        .executableURL()
        .and_then(|url| url.path())
        .is_some_and(|path| BROWSERS.contains(&path.to_string().as_str()));
    ours && running.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows)
}
