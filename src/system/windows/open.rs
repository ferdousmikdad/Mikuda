//! Opening websites and apps. Nothing goes through a command line.

use std::{
    env, fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

use super::{files, wide};
use crate::system::Launch;

/// Apps that come with Windows and may have no Start menu file. A short list on
/// purpose: that folder also holds programs that act as soon as they start.
const WITH_WINDOWS: &[&str] = &["calc", "explorer", "mspaint", "notepad"];

fn shortcut(folder: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 4
                && let Some(found) = shortcut(&path, name, depth + 1)
            {
                return Some(found);
            }
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            && path
                .file_stem()
                .is_some_and(|stem| stem.to_string_lossy().to_lowercase() == name)
        {
            return Some(path);
        }
    }
    None
}

fn app(name: &str) -> Option<PathBuf> {
    let name = name.to_lowercase();
    let menus = ["APPDATA", "PROGRAMDATA"].into_iter().filter_map(|root| {
        let root = PathBuf::from(env::var_os(root)?);
        Some(root.join(r"Microsoft\Windows\Start Menu\Programs"))
    });
    for menu in menus {
        if let Some(found) = shortcut(&menu, &name, 0) {
            return Some(found);
        }
    }
    if !WITH_WINDOWS.contains(&name.as_str()) {
        return None;
    }
    let mut folder = PathBuf::from(env::var_os("SystemRoot")?);
    if name != "explorer" {
        folder.push("System32");
    }
    Some(folder.join(format!("{name}.exe"))).filter(|path| path.exists())
}

pub fn open(launch: &Launch) -> Result<(), String> {
    launch.check()?;
    let target = match launch {
        Launch::Website(address) => address.clone(),
        Launch::App(name) => match (app(name), files::entry) {
            (Some(path), _) => path.to_string_lossy().into_owned(),
            (None, entry) => {
                let found = entry(name).ok_or("I found no app with that name.")?;
                format!("shell:AppsFolder\\{}", found.target())
            }
        },
        // Checked: no path, no option, no quotes.
        Launch::Entry(id) => format!("shell:AppsFolder\\{id}"),
    };
    let (verb, file) = (wide("open"), wide(&target));
    // SAFETY: both strings end in zero and live through the call.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // File Explorer reports an error even when it opened the folder.
    if result as usize > 32 || target.ends_with("explorer.exe") {
        Ok(())
    } else {
        Err("Windows could not open that.".into())
    }
}

/// Windows finds Photoshop by its name, as the Run box does.
pub fn open_photoshop(script: &Path) -> Result<(), String> {
    let script = script.to_string_lossy();
    if script.contains('"') {
        return Err("I could not open Photoshop.".into());
    }
    let (verb, program) = (wide("open"), wide("Photoshop.exe"));
    let file = wide(&format!("\"{script}\""));
    // SAFETY: all strings end in zero and live through the call.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            program.as_ptr(),
            file.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize > 32 {
        Ok(())
    } else {
        Err("I found no Photoshop on this computer.".into())
    }
}
