//! Finding and opening apps and websites. Nothing goes through a shell.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSString, NSURL};

use super::app_window;
use crate::system::Launch;

/// Names people say, and what the app is called here.
const ALSO: [(&str, &str); 3] = [
    ("settings", "System Settings"),
    ("file explorer", "Finder"),
    ("finder", "Finder"),
];

/// Apps in the usual folders, by their name in small letters.
pub fn list() -> Vec<(String, Launch)> {
    let mut found = Vec::new();
    for folder in ["/Applications", "/System/Applications"] {
        collect(Path::new(folder), 0, &mut found);
    }
    if let Some(home) = std::env::home_dir() {
        collect(&home.join("Applications"), 0, &mut found);
    }
    for (said, name) in ALSO {
        found.push((said.into(), Launch::App(name.into())));
    }
    found
}

fn collect(folder: &Path, depth: u8, found: &mut Vec<(String, Launch)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_some_and(|end| end == "app") {
            let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };
            let launch = Launch::App(name.into());
            if launch.check().is_ok() {
                found.push((name.to_lowercase(), launch));
            }
        } else if depth < 1 && path.is_dir() && !path.is_symlink() {
            // Adobe's apps are each in a folder of their own.
            collect(&path, depth + 1, found);
        }
    }
}

/// The browser that opens websites here.
fn browser_for(address: &str) -> Option<PathBuf> {
    let url = NSURL::URLWithString(&NSString::from_str(address))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url)?;
    Some(PathBuf::from(app.path()?.to_string()))
}

/// The words for `open`. `ours` is the browser app Mikuda's own window runs
/// in: macOS would hand it the user's page, or only bring it to the front, so
/// the user's own one is started beside it.
fn words(launch: &Launch, browser: Option<&Path>, ours: Option<&Path>) -> Vec<String> {
    let text = |words: &[&str]| words.iter().map(|word| (*word).to_string()).collect();
    match launch {
        Launch::Website(address) => match ours {
            Some(ours) if browser == Some(ours) => {
                text(&["-n", "-a", &ours.to_string_lossy(), "--args", address])
            }
            _ => text(&[address]),
        },
        Launch::App(name) | Launch::Entry(name) => {
            let same = ours
                .and_then(Path::file_stem)
                .is_some_and(|ours| ours.eq_ignore_ascii_case(name.as_str()));
            if same {
                text(&["-n", "-a", name])
            } else {
                text(&["-a", name])
            }
        }
    }
}

/// A window of the user's own copy of the browser Mikuda's window runs in,
/// never Mikuda's: asked to open that app, it only comes to the front.
fn users_own(name: &str, ours: i32) -> Option<(String, i32)> {
    super::screen::listed()
        .into_iter()
        .find(|window| window.pid != ours && window.app.eq_ignore_ascii_case(name))
        .map(|window| (window.number.to_string(), window.pid))
}

/// The installed app a said name means: the same name, else one whose name
/// has every word said, the fewest other words first, then the newest, as
/// "Adobe Photoshop 2027" before "Adobe Photoshop 2026".
fn best_name(said: &str, installed: impl Iterator<Item = String>) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(String::from)
            .collect()
    };
    let wanted = words(said);
    if wanted.is_empty() {
        return None;
    }
    let mut fitting: Vec<(usize, String)> = Vec::new();
    for name in installed {
        if name.eq_ignore_ascii_case(said.trim()) {
            return Some(name);
        }
        let has = words(&name);
        if wanted.iter().all(|word| has.contains(word)) {
            fitting.push((has.len() - wanted.len(), name));
        }
    }
    fitting.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    fitting.into_iter().next().map(|(_, name)| name)
}

#[cfg(test)]
mod named {
    use super::best_name;

    #[test]
    fn a_short_name_finds_the_newest_app_with_it() {
        let installed = || {
            [
                "Adobe Photoshop 2026",
                "Adobe Photoshop 2027",
                "Photos",
                "Adobe Illustrator 2027",
            ]
            .map(String::from)
            .into_iter()
        };
        let best = |said| best_name(said, installed());
        assert_eq!(best("photoshop").as_deref(), Some("Adobe Photoshop 2027"));
        assert_eq!(
            best("Adobe Photoshop").as_deref(),
            Some("Adobe Photoshop 2027")
        );
        assert_eq!(best("photos").as_deref(), Some("Photos"));
        assert_eq!(best("photo"), None);
        assert_eq!(
            best("illustrator").as_deref(),
            Some("Adobe Illustrator 2027")
        );
    }
}

pub fn open(launch: &Launch) -> Result<(), String> {
    launch.check()?;
    // "Photoshop" is "Adobe Photoshop 2027" here. `open` also brings a
    // running app to the front, from a full screen app's space too.
    let named;
    let launch = match launch {
        Launch::App(name) => {
            let names = list().into_iter().filter_map(|(_, found)| match found {
                Launch::App(real) => Some(real),
                _ => None,
            });
            named = Launch::App(best_name(name, names).unwrap_or_else(|| name.clone()));
            &named
        }
        _ => launch,
    };
    // A second copy of it would start fresh, with its profile page.
    if let (Launch::App(name) | Launch::Entry(name), Some((pid, app))) =
        (launch, app_window::ours())
        && app
            .file_stem()
            .is_some_and(|stem| stem.eq_ignore_ascii_case(name.as_str()))
        && let Some((window, theirs)) = users_own(name, pid)
    {
        // Its own space first, when it is full screen.
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(theirs) {
            #[allow(deprecated)]
            app.activateWithOptions(
                objc2_app_kit::NSApplicationActivationOptions::ActivateAllWindows,
            );
        }
        if super::names::act(crate::system::WindowAction::Show, &window) {
            return Ok(());
        }
    }
    let ours = app_window::ours().map(|(_, app)| app);
    let browser = match launch {
        Launch::Website(address) if ours.is_some() => browser_for(address),
        _ => None,
    };
    let opened = Command::new("/usr/bin/open")
        .args(words(launch, browser.as_deref(), ours.as_deref()))
        .status();
    match opened {
        Ok(status) if status.success() => Ok(()),
        _ => Err(format!("I could not open \"{}\".", launch.target())),
    }
}

/// The Photoshop that runs, else the newest one: there may be several.
/// How long `open` is waited for.
const OPENS: Duration = Duration::from_secs(2);
const PHOTOSHOP: &str = "com.adobe.Photoshop";

/// The running Photoshop's number, by the id in its signature.
pub fn photoshop_pid() -> Option<i32> {
    let id = NSString::from_str(PHOTOSHOP);
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
    running.iter().next().map(|app| app.processIdentifier())
}

fn photoshop() -> Option<PathBuf> {
    let id = NSString::from_str(PHOTOSHOP);
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
    if let Some(app) = running.iter().next()
        && let Some(place) = app.bundleURL().and_then(|url| url.path())
    {
        return Some(PathBuf::from(place.to_string()));
    }
    newest_photoshop(
        std::fs::read_dir("/Applications")
            .ok()?
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok()),
    )
    .map(|name| {
        Path::new("/Applications")
            .join(&name)
            .join(format!("{name}.app"))
    })
    .filter(|app| app.exists())
}

/// "Adobe Photoshop 2027" from the names of folders.
fn newest_photoshop(names: impl Iterator<Item = String>) -> Option<String> {
    names
        .filter(|name| {
            name.strip_prefix("Adobe Photoshop ")
                .is_some_and(|year| year.len() == 4 && year.parse::<u16>().is_ok())
        })
        .max()
}

pub fn open_photoshop(script: &Path) -> Result<(), String> {
    let app = photoshop().ok_or("I found no Photoshop on this computer.")?;
    const NOT_OPENED: &str = "I could not open Photoshop.";
    let mut opening = Command::new("/usr/bin/open")
        .arg("-a")
        .args([&app, script])
        .spawn()
        .map_err(|_| NOT_OPENED)?;
    let until = Instant::now() + OPENS;
    while Instant::now() < until {
        match opening.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            _ => return Err(NOT_OPENED.into()),
        }
    }
    // It may wait until the user answers a question in Photoshop.
    thread::spawn(move || opening.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_photoshop_is_taken() {
        let names = |all: &[&str]| newest_photoshop(all.iter().map(|n| (*n).to_string()));
        assert_eq!(
            names(&["Adobe Photoshop 2025", "Adobe Photoshop 2027", "Safari.app"]).as_deref(),
            Some("Adobe Photoshop 2027")
        );
        assert_eq!(names(&["Adobe Photoshop Elements", "Photos.app"]), None);
    }

    #[test]
    fn the_users_own_browser_opens_not_mikudas_window() {
        let chrome = Path::new("/Applications/Google Chrome.app");
        let safari = Path::new("/Applications/Safari.app");
        let site = Launch::Website("https://example.com".into());
        let app = Launch::App("Google Chrome".into());
        assert_eq!(words(&site, None, None), ["https://example.com"]);
        assert_eq!(
            words(&site, Some(safari), Some(chrome)),
            ["https://example.com"]
        );
        assert_eq!(
            words(&site, Some(chrome), Some(chrome)),
            [
                "-n",
                "-a",
                "/Applications/Google Chrome.app",
                "--args",
                "https://example.com"
            ]
        );
        assert_eq!(
            words(&app, None, Some(chrome)),
            ["-n", "-a", "Google Chrome"]
        );
        assert_eq!(words(&app, None, None), ["-a", "Google Chrome"]);
    }

    #[test]
    fn apps_are_found_also_one_folder_down() {
        let dir = tempfile::tempdir().unwrap();
        for app in ["Figma.app", "Adobe/Photoshop.app", "a/b/Deep.app"] {
            fs::create_dir_all(dir.path().join(app)).unwrap();
        }
        let mut found = Vec::new();
        collect(dir.path(), 0, &mut found);
        let mut names: Vec<_> = found.into_iter().map(|(name, _)| name).collect();
        names.sort();
        assert_eq!(names, ["figma", "photoshop"]);
    }
}
