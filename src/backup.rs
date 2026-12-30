//! A private backup of what Mikuda knows about the user: one file, locked
//! with a password only they know (`safety.md` 12za). It stays on this
//! computer until the user takes it somewhere. It holds no keys, no history
//! and no powers.
//!
//! The file: a first line, then a salt, a number used once, and the rest
//! locked. Argon2id makes the key from the password, XChaCha20-Poly1305
//! locks and checks: one changed letter and it does not open.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use serde_json::{Value, json};

use crate::{settings, system::System};

const FIRST: &[u8] = b"MIKUDA BACKUP 1\n";
const SALT: usize = 16;
const ONCE: usize = 24;
/// 64 MB and 3 rounds for each guess at the password.
const MEMORY: u32 = 64 * 1024;
const ROUNDS: u32 = 3;
pub const SHORTEST: usize = 10;
/// All of it together, and one file.
const MOST: usize = 12 * 1024 * 1024;
const MOST_ONE: u64 = 1024 * 1024;
/// As the page sends it: in base64, in JSON.
pub const FILE_AT_MOST: usize = MOST * 2;

const FOLDER: &str = "backups";
/// Opened and checked, put in place at the next start.
const WAITING: &str = "backup-waiting";
/// What was here before, for the user to look at.
const BEFORE: &str = "before-backup";

/// Files that are the user's own and hold no key and no power. What is not
/// here is left out: settings, history, powers, the cloud, waiting mails.
const FILES: [&str; 17] = [
    "memory.md",
    "way-of-speaking.md",
    "you.json",
    "people.json",
    "tasks.json",
    "projects.json",
    "talks.json",
    "daily-jobs.json",
    "plan-projects.json",
    "workflows.json",
    "dashboard.json",
    "my-jobs.json",
    "helpers.json",
    "branches.json",
    "saved-steps.json",
    "small-brain/small-brain.jsonl",
    "small-brain/for-training.jsonl",
];
const FOLDERS: [&str; 2] = ["skills", "branches"];

const NO_FOLDER: &str = "There is no place to keep that on this computer.";
const NOT_OPENED: &str = "The password is wrong, or the file is broken. Nothing was changed.";

/// Whether a file with this name may be in a backup. Asked when one is made
/// and again when one is opened, so no name leads out of Mikuda's folder.
fn allowed(name: &str) -> bool {
    if FILES.contains(&name) {
        return true;
    }
    let mut parts = name.split('/');
    parts.next().is_some_and(|first| FOLDERS.contains(&first))
        && name.matches('/').count() >= 1
        && parts.all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with(['.', ' '])
                && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                && !part.chars().any(char::is_control)
        })
}

fn walk(folder: &Path, name: &str, found: &mut Vec<String>) {
    let Ok(inside) = fs::read_dir(folder.join(name)) else {
        return;
    };
    for one in inside.flatten() {
        let Ok(kind) = one.file_type() else { continue };
        let Some(own) = one.file_name().to_str().map(|own| format!("{name}/{own}")) else {
            continue;
        };
        // A link could lead anywhere, so it is never followed.
        if kind.is_dir() {
            walk(folder, &own, found);
        } else if kind.is_file() {
            found.push(own);
        }
    }
}

fn key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    const WHY: &str = "This computer has too little free memory for that.";
    let how = Params::new(MEMORY, ROUNDS, 1, Some(32)).map_err(|_| WHY)?;
    let mut key = [0_u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, how)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| WHY)?;
    Ok(key)
}

fn lock(password: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut fresh = [0_u8; SALT + ONCE];
    getrandom::fill(&mut fresh).map_err(|_| "This computer gave no random numbers.")?;
    let (salt, once) = fresh.split_at(SALT);
    let once = XNonce::try_from(once).map_err(|_| NOT_OPENED)?;
    let locked = XChaCha20Poly1305::new(&key(password, salt)?.into())
        .encrypt(
            &once,
            Payload {
                msg: plain,
                aad: FIRST,
            },
        )
        .map_err(|_| "The backup could not be locked.")?;
    Ok([FIRST, &fresh, &locked].concat())
}

fn unlock(password: &str, file: &[u8]) -> Result<Vec<u8>, String> {
    let rest = file
        .strip_prefix(FIRST)
        .filter(|rest| rest.len() > SALT + ONCE)
        .ok_or("That is not a backup of Mikuda.")?;
    let (salt, rest) = rest.split_at(SALT);
    let (once, locked) = rest.split_at(ONCE);
    let once = XNonce::try_from(once).map_err(|_| NOT_OPENED)?;
    XChaCha20Poly1305::new(&key(password, salt)?.into())
        .decrypt(
            &once,
            Payload {
                msg: locked,
                aad: FIRST,
            },
        )
        .map_err(|_| NOT_OPENED.to_owned())
}

/// Daily jobs come back switched off: only a click starts work that runs by
/// itself.
fn quieted(name: &str, text: Vec<u8>) -> Vec<u8> {
    if name != "daily-jobs.json" {
        return text;
    }
    let Ok(Value::Array(mut jobs)) = serde_json::from_slice(&text) else {
        return b"[]".to_vec();
    };
    for job in &mut jobs {
        if let Some(job) = job.as_object_mut() {
            job.insert("on".into(), json!(false));
        }
    }
    serde_json::to_vec_pretty(&jobs).unwrap_or_else(|_| b"[]".to_vec())
}

/// Seconds since 1970, so names sort by age.
fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// Make one. Gives the file, and how many things are in it and were too big.
pub fn make(system: &dyn System, password: &str) -> Result<(PathBuf, usize, usize), String> {
    if settings::private(system) {
        return Err("Not in private mode.".into());
    }
    if password.chars().count() < SHORTEST {
        return Err(format!("Use a password of {SHORTEST} letters or more."));
    }
    let home = system.data_folder().ok_or(NO_FOLDER)?;
    let mut names: Vec<String> = FILES.iter().map(|name| (*name).to_owned()).collect();
    for folder in FOLDERS {
        walk(&home, folder, &mut names);
    }
    let (mut files, mut all, mut left_out) = (serde_json::Map::new(), 0, 0);
    for name in names {
        let file = home.join(&name);
        let Ok(about) = fs::symlink_metadata(&file) else {
            continue;
        };
        if !about.is_file() || !allowed(&name) {
            continue;
        }
        if about.len() > MOST_ONE || all + about.len() as usize > MOST / 4 * 3 {
            left_out += 1;
            continue;
        }
        let bytes = fs::read(&file).map_err(|_| format!("I could not read {name}."))?;
        all += bytes.len();
        files.insert(name, Value::from(STANDARD.encode(bytes)));
    }
    if files.is_empty() {
        return Err("There is nothing of yours to back up yet.".into());
    }
    let count = files.len();
    let locked = lock(password, json!({"files": files}).to_string().as_bytes())?;
    let folder = home.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|_| NO_FOLDER)?;
    let file = folder.join(format!("mikuda-{}.backup", stamp()));
    let new = file.with_extension("new");
    fs::write(&new, &locked)
        .and_then(|()| fs::rename(&new, &file))
        .map_err(|_| "The backup could not be written.")?;
    Ok((file, count, left_out))
}

/// Open one and lay it ready. Nothing of the user's changes before the next
/// start, when Mikuda has read none of it yet.
pub fn open(system: &dyn System, password: &str, file: &[u8]) -> Result<usize, String> {
    if file.len() > FILE_AT_MOST {
        return Err("That file is too big for a backup of Mikuda.".into());
    }
    let plain = unlock(password, file)?;
    let inside: Value = serde_json::from_slice(&plain).map_err(|_| NOT_OPENED)?;
    let files = inside["files"].as_object().ok_or(NOT_OPENED)?;
    let mut ready = Vec::new();
    for (name, text) in files {
        if !allowed(name) {
            return Err(NOT_OPENED.into());
        }
        let bytes = text
            .as_str()
            .and_then(|text| STANDARD.decode(text).ok())
            .ok_or(NOT_OPENED)?;
        ready.push((name, quieted(name, bytes)));
    }
    let home = system.data_folder().ok_or(NO_FOLDER)?;
    let waiting = home.join(WAITING);
    drop_waiting(system);
    // The mark comes last: half a backup is never put in place.
    let lay = || -> std::io::Result<()> {
        for (name, bytes) in &ready {
            let to = waiting.join("files").join(name);
            fs::create_dir_all(to.parent().unwrap_or(&waiting))?;
            fs::write(to, bytes)?;
        }
        fs::write(waiting.join("whole"), "")
    };
    if ready.is_empty() || lay().is_err() {
        drop_waiting(system);
        return Err("The backup could not be written.".into());
    }
    Ok(ready.len())
}

/// The user thought again, before the restart.
pub fn drop_waiting(system: &dyn System) {
    if let Some(home) = system.data_folder() {
        let _ = fs::remove_dir_all(home.join(WAITING));
    }
}

pub fn waits(system: &dyn System) -> bool {
    system
        .data_folder()
        .is_some_and(|home| home.join(WAITING).join("whole").is_file())
}

/// At the start, before anything of the user's is read: put an opened backup
/// in place. What was there goes to a folder of its own and is not deleted.
pub fn put_in_place(system: &dyn System) -> Option<usize> {
    let home = system.data_folder()?;
    if !waits(system) {
        return None;
    }
    let from = home.join(WAITING).join("files");
    let old = home.join(BEFORE).join(stamp().to_string());
    let mut names: Vec<String> = FILES
        .iter()
        .filter(|name| from.join(name).is_file())
        .map(|name| (*name).to_owned())
        .collect();
    for folder in FOLDERS {
        walk(&from, folder, &mut names);
    }
    let mut count = 0;
    for name in names.iter().filter(|name| allowed(name)) {
        let (new, place, kept) = (from.join(name), home.join(name), old.join(name));
        let put = || -> std::io::Result<()> {
            if place.exists() {
                fs::create_dir_all(kept.parent().unwrap_or(&old))?;
                fs::rename(&place, &kept)?;
            }
            fs::create_dir_all(place.parent().unwrap_or(&home))?;
            fs::rename(&new, &place).inspect_err(|_| {
                // Its own file back, rather than none.
                let _ = fs::rename(&kept, &place);
            })
        };
        count += usize::from(put().is_ok());
    }
    drop_waiting(system);
    Some(count)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::pretend::Pretend;

    const PASSWORD: &str = "green cows 42";

    fn desk() -> (tempfile::TempDir, Arc<Pretend>) {
        let home = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(home.path().into());
        (home, desk)
    }

    fn put(home: &tempfile::TempDir, name: &str, text: &str) {
        let file = home.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn read(home: &tempfile::TempDir, name: &str) -> String {
        fs::read_to_string(home.path().join(name)).unwrap_or_default()
    }

    #[test]
    fn it_goes_to_another_computer_and_leaves_keys_powers_and_history_out() {
        let (home, desk) = desk();
        put(&home, "memory.md", "- My farm is in Bogura.\n");
        put(&home, "skills/figma/guide.md", "My way");
        put(&home, "daily-jobs.json", r#"[{"id":"a","on":true}]"#);
        for (name, text) in [
            ("settings.toml", "figma_code = 'SECRET-ONE'"),
            ("powers.json", "SECRET-TWO"),
            ("cloud.json", "SECRET-THREE"),
            ("history.jsonl", "SECRET-FOUR"),
        ] {
            put(&home, name, text);
        }
        let (file, count, left_out) = make(&*desk, PASSWORD).unwrap();
        assert_eq!((count, left_out), (3, 0));
        let bytes = fs::read(file).unwrap();
        let plain = String::from_utf8(unlock(PASSWORD, &bytes).unwrap()).unwrap();
        for name in ["settings", "powers", "cloud", "history"] {
            assert!(!plain.contains(name), "{name}");
        }
        let locked = String::from_utf8_lossy(&bytes);
        assert!(!locked.contains("Bogura") && !locked.contains("memory.md"));

        let (other, there) = self::desk();
        put(&other, "memory.md", "- Old.\n");
        assert_eq!(open(&*there, PASSWORD, &bytes), Ok(3));
        assert_eq!(read(&other, "memory.md"), "- Old.\n", "not before a start");
        assert_eq!(put_in_place(&*there), Some(3));
        assert_eq!(read(&other, "memory.md"), "- My farm is in Bogura.\n");
        assert_eq!(read(&other, "skills/figma/guide.md"), "My way");
        assert!(read(&other, "daily-jobs.json").contains("false"), "off");
        let before = fs::read_dir(other.path().join(BEFORE)).unwrap();
        let before = before.flatten().next().unwrap().path();
        assert_eq!(
            fs::read_to_string(before.join("memory.md")).unwrap(),
            "- Old.\n"
        );
        assert_eq!(put_in_place(&*there), None, "only once");
    }

    #[test]
    fn a_wrong_password_or_a_changed_letter_opens_nothing() {
        let (home, desk) = desk();
        put(&home, "memory.md", "- One.\n");
        assert!(make(&*desk, "short").is_err());
        let mut bytes = fs::read(make(&*desk, PASSWORD).unwrap().0).unwrap();
        assert!(open(&*desk, "green cows 43", &bytes).is_err());
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert!(open(&*desk, PASSWORD, &bytes).is_err());
        assert!(open(&*desk, PASSWORD, b"something else").is_err());
        assert!(!waits(&*desk));
    }

    #[test]
    fn a_name_that_leads_out_is_refused() {
        for name in [
            "../memory.md",
            "skills/../settings.toml",
            "skills",
            "skills/",
            "/etc/passwd",
            "skills/a\\b",
            "settings.toml",
            "powers.json",
            "skills//a",
            "skills/c:x",
            "skills/.hidden",
            "branches/a/../../b",
        ] {
            assert!(!allowed(name), "{name}");
        }
        let (home, desk) = desk();
        let files = json!({"files": {"memory.md": "b2s=", "../out.txt": "b2s="}});
        let bad = lock(PASSWORD, files.to_string().as_bytes()).unwrap();
        assert!(open(&*desk, PASSWORD, &bad).is_err());
        assert!(!waits(&*desk));
        assert!(!home.path().join("../out.txt").exists());
    }

    #[test]
    fn half_an_opened_backup_is_never_put_in_place() {
        let (home, desk) = desk();
        put(&home, "memory.md", "- Mine.\n");
        put(&home, "backup-waiting/files/memory.md", "- Half.\n");
        assert_eq!(put_in_place(&*desk), None);
        assert_eq!(read(&home, "memory.md"), "- Mine.\n");
    }
}
