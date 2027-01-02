//! What the user chose, in one small file: `settings.toml` in Mikuda's folder.
//! See `docs/describe/program.md`, section 5.
//!
//! Only a small part of TOML is needed: one `name = value` to a line. A broken
//! file never stops Mikuda: the defaults are used, and it says so. Settings in
//! the environment, as `MIKUDA_` and the name in capitals, win over the file.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::system::System;

const FILE: &str = "settings.toml";
const BROKEN: &str = "settings.broken.toml";
/// The names there may be, in the order they are written.
pub const NAMES: [&str; 64] = [
    // The small brain watches, and may do small jobs alone: `small::watch`.
    "small_brain",
    "small_brain_acts",
    // A new version: see `news`.
    "new_version",
    "version_day",
    "version_told",
    "figma_code",
    "brain",
    "codex_model",
    "codex_effort",
    // Models the user connected, one a line: see `brain::link`.
    "links",
    "models_folder",
    "wake_word",
    "speak",
    "voice",
    "talk_key",
    // The id of the chosen microphone; none is the usual one.
    "microphone",
    // The model that turns speech into text: see `voice::models`.
    "hearing",
    // "en" or "bn" when "Small and fast" hears only that language.
    "hearing_language",
    "only_my_voice",
    "place",
    "theme",
    // The places pinned on the bar on the left of the window, with commas.
    "rail",
    // What the user said in the first setup, until its end: see `window::plan`.
    "setup_plan",
    // "notch" for the notch at the top of the screen; else floating.
    "style",
    // "mouse" for the notch on the screen the mouse is on; else the main one.
    "notch_screen",
    // "off" without the bar at the right edge: see `ui::side`.
    "side_bar",
    // The key that points: "control" or "off", else Option. See `life::marks`.
    "point_key",
    // "true" to hide the notch and the faces while an app fills the screen.
    "hide_full",
    "private",
    // More windows no brain may see, with commas: see `private`.
    "private_names",
    // "true" while Watch mode notes what the user works on: see `trail`.
    "watch",
    // "true" for the morning plan and the evening report: see `life::talk`.
    "morning",
    "evening",
    // "true" when a brain may get the last requests as the user speaks of
    // earlier work.
    "recall",
    // "bangla" for Mikuda's own words in Bangla: see `tongue`.
    "language",
    // What Mikuda calls the user.
    "my_name",
    "way",
    "shared",
    "setup",
    // Where the first setup goes on after Mikuda started again, and "true"
    // while the voice files are wanted, also after the setup.
    "setup_step",
    "setup_voice",
    // The connected apps, with commas, and those where Mikuda may also make
    // changes: see `apps`.
    "apps",
    "apps_change",
    // Apps the user added by an address: see `apps::list`.
    "apps_own",
    // "off" when sending and deleting wait for a click also when the user
    // said it: see `said`.
    "said_yes",
    "follow_ups",
    "follow_days",
    "second_look",
    // The user's own cloud: its address, its AIs, and what the user allowed.
    // See `cloud`.
    "cloud",
    "cloud_ais",
    "cloud_chats",
    "cloud_phone_jobs",
    // "true" when the linked phone may see this screen (`safety.md` 12zg).
    "cloud_screen",
    // "true" when it may also be the mouse and keyboard here (12zh).
    "cloud_control",
    // Files for the user's other devices: "folders" or "all", which folders,
    // and "true" when they may also change things (`safety.md` 12zj).
    "files_share",
    "files_folders",
    "files_full",
    // "true" once the user asked for the Chrome add-on.
    "add_on",
    // Which Photoshop script the user added: see `photoshop`.
    "photoshop_script",
    // "true" once the user let Mikuda press Yes when Photoshop asks about
    // that script (`safety.md` 12i, 12).
    "photoshop_yes",
    // "true" once the user saw that their hand stops Mikuda on this Mac.
    "control_checked",
    // "yes" once the user was told where the words of the PC's sound go.
    "sound_told",
    // The picture sizes `mikuda try sizes` measured best, per brain.
    "picture_claude",
    "picture_local",
];
const HEAD: &str = "# Mikuda's settings. Change them with Mikuda, or here while it is closed.\n";

/// One writer at a time, so two changes cannot lose each other.
static WRITING: Mutex<()> = Mutex::new(());

/// Write to a new file first and then swap, so a crash cannot leave half a file.
pub fn write_safely(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut new = file.as_os_str().to_owned();
    new.push(".new");
    fs::write(&new, text)?;
    fs::rename(&new, file)
}

type Values = BTreeMap<String, String>;

fn unquote(value: &str) -> Option<String> {
    if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return (!inner.contains('\'')).then(|| inner.to_owned());
    }
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut letters = inner.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => out.push(match letters.next()? {
                '\\' => '\\',
                '"' => '"',
                'n' => '\n',
                't' => '\t',
                _ => return None,
            }),
            '"' => return None,
            letter => out.push(letter),
        }
    }
    Some(out)
}

fn quote(value: &str) -> String {
    let mut out = String::from('"');
    for letter in value.chars() {
        match letter {
            '\\' => out += "\\\\",
            '"' => out += "\\\"",
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            letter if letter.is_control() => {}
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// `None` if the text is broken.
fn read(text: &str) -> Option<Values> {
    let mut values = Values::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=')?;
        let (name, value) = (name.trim(), value.trim());
        if !NAMES.contains(&name) {
            // A name from a newer Mikuda is kept, not lost.
            if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
        }
        let value = match value {
            "true" | "false" => value.to_owned(),
            value if value.parse::<i64>().is_ok() => value.to_owned(),
            value => unquote(value)?,
        };
        values.insert(name.to_owned(), value);
    }
    Some(values)
}

fn written(values: &Values) -> String {
    let mut text = String::from(HEAD);
    let known = NAMES.iter().map(|n| n.to_string());
    let others = values
        .keys()
        .filter(|k| !NAMES.contains(&k.as_str()))
        .cloned();
    for name in known.chain(others) {
        if let Some(value) = values.get(&name) {
            let shown = match value.as_str() {
                "true" | "false" => value.clone(),
                _ => quote(value),
            };
            text += &format!("{name} = {shown}\n");
        }
    }
    text
}

fn file(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join(FILE))
}

/// What the files of the first phases said, before there was one file.
fn older(folder: &Path) -> Values {
    let mut values = Values::new();
    let text = |name: &str| fs::read_to_string(folder.join(name)).ok();
    if let Some(brain) = text("brain.txt") {
        values.insert("brain".into(), brain.trim().to_owned());
    }
    if let Some(voice) = text("voice.txt") {
        for line in voice.lines() {
            match line.split_whitespace().collect::<Vec<_>>()[..] {
                ["wake", on] => drop(values.insert("wake_word".into(), (on == "on").to_string())),
                ["speak", on] => drop(values.insert("speak".into(), (on == "on").to_string())),
                [who @ ("girl" | "boy")] => drop(values.insert("voice".into(), who.into())),
                ["key", key] => drop(values.insert("talk_key".into(), key.into())),
                _ => {}
            }
        }
    }
    if let Some(place) = text("place.txt") {
        values.insert("place".into(), place.trim().to_owned());
    }
    values
}

/// What is saved, and a sentence if the file is broken.
fn saved(system: &dyn System) -> (Values, Option<&'static str>) {
    let Some(file) = file(system) else {
        return (Values::new(), None);
    };
    match fs::read_to_string(&file) {
        Ok(text) => match read(&text) {
            Some(values) => (values, None),
            None => (
                Values::new(),
                Some("My settings file is broken, so I use the defaults."),
            ),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let values = file.parent().map(older).unwrap_or_default();
            if !values.is_empty() {
                let _lock = WRITING.lock().unwrap_or_else(|e| e.into_inner());
                // Not writing it now only means it is read again next time.
                let _ = write_safely(&file, &written(&values));
            }
            (values, None)
        }
        Err(_) => (
            Values::new(),
            Some("I cannot read my settings file, so I use the defaults."),
        ),
    }
}

/// A sentence if the settings file is broken.
pub fn trouble(system: &dyn System) -> Option<&'static str> {
    saved(system).1
}

/// One setting. The environment wins over the file.
pub fn get(system: &dyn System, name: &str) -> Option<String> {
    debug_assert!(NAMES.contains(&name));
    let from_environment = std::env::var(format!("MIKUDA_{}", name.to_uppercase()));
    from_environment
        .ok()
        .or_else(|| saved(system).0.remove(name))
        .filter(|value| !value.is_empty())
}

/// A setting that is on or off.
pub fn on(system: &dyn System, name: &str) -> Option<bool> {
    match get(system, name)?.to_lowercase().as_str() {
        "true" | "on" | "1" | "yes" => Some(true),
        "false" | "off" | "0" | "no" => Some(false),
        _ => None,
    }
}

/// Private mode: the screen and voice never leave this PC.
pub fn private(system: &dyn System) -> bool {
    on(system, "private") == Some(true)
}

/// Said when private mode keeps something on this PC.
pub const PRIVATE: &str = "Private mode is on, so nothing may leave this PC. Use the local model, or turn private mode off.";

/// Change some settings and keep the rest. A broken file is kept beside it.
pub fn set(system: &dyn System, changes: &[(&str, Option<String>)]) -> Result<(), String> {
    const WHY: &str = "I could not remember that choice.";
    let file = file(system).ok_or(WHY)?;
    let _lock = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let (mut values, broken) = saved(system);
    if broken.is_some() {
        let _ = fs::rename(&file, file.with_file_name(BROKEN));
    }
    for (name, value) in changes {
        debug_assert!(NAMES.contains(name));
        match value {
            Some(value) => values.insert((*name).to_owned(), value.clone()),
            None => values.remove(*name),
        };
    }
    write_safely(&file, &written(&values)).map_err(|_| WHY.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn desk() -> (Pretend, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        (desk, dir)
    }

    #[test]
    fn values_are_read_back_as_written() {
        let (desk, dir) = desk();
        assert_eq!(get(&desk, "brain"), None);
        let path = r#"C:\AI Models\It's "big""#;
        set(
            &desk,
            &[
                ("brain", Some(format!("local {path}"))),
                ("wake_word", Some("true".into())),
            ],
        )
        .unwrap();
        assert_eq!(get(&desk, "brain").unwrap(), format!("local {path}"));
        assert_eq!(on(&desk, "wake_word"), Some(true));
        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.contains("wake_word = true"), "{text}");
        set(&desk, &[("wake_word", None)]).unwrap();
        assert_eq!(on(&desk, "wake_word"), None);
        assert!(get(&desk, "brain").is_some(), "the rest is kept");
        assert!(!dir.path().join("settings.toml.new").exists());
    }

    #[test]
    fn a_broken_file_gives_the_defaults_and_is_kept() {
        let (desk, dir) = desk();
        let file = dir.path().join(FILE);
        for broken in [
            "brain = \"open",
            "just words",
            "brain = \"a\\q\"",
            "a b = 1",
        ] {
            fs::write(&file, broken).unwrap();
            assert!(trouble(&desk).is_some(), "{broken}");
            assert_eq!(get(&desk, "brain"), None);
        }
        set(&desk, &[("speak", Some("false".into()))]).unwrap();
        assert_eq!(trouble(&desk), None);
        assert_eq!(on(&desk, "speak"), Some(false));
        assert!(dir.path().join(BROKEN).exists());
        fs::write(&file, "# fine\n\nbrain = 'claude'\nfuture_thing = 3\n").unwrap();
        assert_eq!(get(&desk, "brain").as_deref(), Some("claude"));
        set(&desk, &[("speak", Some("true".into()))]).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("future_thing"));
    }

    #[test]
    fn the_files_of_the_first_phases_are_taken_over() {
        let (desk, dir) = desk();
        fs::write(dir.path().join("brain.txt"), "claude-code").unwrap();
        fs::write(
            dir.path().join("voice.txt"),
            "wake on\nspeak off\nboy\nkey alt+m\n",
        )
        .unwrap();
        fs::write(dir.path().join("place.txt"), "10 20").unwrap();
        assert_eq!(get(&desk, "brain").as_deref(), Some("claude-code"));
        assert_eq!(on(&desk, "wake_word"), Some(true));
        assert_eq!(on(&desk, "speak"), Some(false));
        assert_eq!(get(&desk, "voice").as_deref(), Some("boy"));
        assert_eq!(get(&desk, "talk_key").as_deref(), Some("alt+m"));
        assert_eq!(get(&desk, "place").as_deref(), Some("10 20"));
        assert!(dir.path().join(FILE).exists());
    }
}
