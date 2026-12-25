//! The app window: Chrome, Chromium or Edge without an address bar, with a
//! profile of its own, so nothing from the user's browser can look into it.
//! Without one, the user's own browser through `xdg-open`.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::Linux;
use crate::system::System;

const BROWSERS: [&str; 5] = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
];

/// A program by name, in the folders of `PATH`.
pub fn find(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|folder| folder.join(name))
            .find(|file| file.is_file())
    })
}

/// Always a browser window: false.
pub fn open(first: &str) -> Result<bool, String> {
    match BROWSERS.iter().find_map(|name| find(name)) {
        Some(browser) => app(&browser, first)?,
        None => {
            if !xdg_open(first) {
                return Err("No browser opened my window.".into());
            }
        }
    }
    Ok(false)
}

/// No shell: the address is one argument.
pub fn xdg_open(what: &str) -> bool {
    find("xdg-open").is_some_and(|program| {
        Command::new(program)
            .arg(what)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    })
}

fn app(browser: &Path, address: &str) -> Result<(), String> {
    let profile = Linux
        .data_folder()
        .ok_or("I have no place for my window's files.")?
        .join("window");
    Command::new(browser)
        .arg(format!("--app={address}"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            // The first setup speaks at once.
            "--autoplay-policy=no-user-gesture-required",
            "--no-default-browser-check",
            "--hide-crash-restore-bubble",
            "--disable-extensions",
            "--disable-sync",
            "--disable-background-networking",
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
            "--window-size=1080,760",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The browser did not start, so I have no window.")?;
    Ok(())
}
