//! Photoshop Expert from our own repository, only after a click on Get. It is
//! one file at a fixed address, and Mikuda knows its size and SHA-256: any
//! other file is thrown away. See `docs/skills/install.md`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::{Map, Value, json};

use super::{ABOUT, GUIDE, RECIPES, SCRIPT, SOURCES, Skills, plain_id};
use crate::{
    photoshop,
    system::System,
    voice::models::{self, Progress},
};

/// Its name while it downloads.
const ID: &str = "photoshop-expert";
/// The address names a commit, so what is there can never change.
const PACK: &str = "https://raw.githubusercontent.com/ferdousmikdad/mikuda-skills/\
                    264eb54956574087d8d811e56f8c54af90caaccc/packs/photoshop-expert.json";
const SIZE: u64 = 110_701;
const SHA256: &str = "a0bbc871e640bd52367f3dc74ce98db3d0cad3970f0f79a20a20a926a1cf32e5";
/// The version of that pack.
const VERSION: &str = "0.2.0";
/// Kept in the skill's folder: the version it came as, so a newer pinned pack
/// is offered as an update, and an older one never is.
const MARK: &str = "version.txt";
const BROKEN: &str = "The skill file is broken. Try again.";
const NOT_WRITTEN: &str = "I cannot write my folder.";

/// A folder that is gone when this is dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Download, check and add it, beside everything else. It stays off until the
/// user turns it on.
pub fn get(system: Arc<dyn System>, skills: Arc<Skills>) -> Result<(), String> {
    if skills.has_expert() && !update(&skills) {
        return Err("Photoshop Expert is there already.".into());
    }
    let folder = system.data_folder().ok_or(super::NO_FOLDER)?;
    models::begin(ID, SIZE, move |stop, tell| {
        let scratch = Scratch(folder.join("skill-new"));
        let _ = fs::remove_dir_all(&scratch.0);
        fs::create_dir_all(&scratch.0).map_err(|_| NOT_WRITTEN)?;
        let file = scratch.0.join("pack.json");
        models::grab(PACK, &file, SIZE, SHA256, stop, tell)?;
        let pack = fs::read_to_string(&file).map_err(|_| BROKEN)?;
        add(&*system, &skills, &pack, &scratch.0.join("skill"))
    })
}

/// Whether the skill there is older than the pinned pack.
fn update(skills: &Skills) -> bool {
    let Some(folder) = &skills.folder else {
        return false;
    };
    let place = folder.join(ID);
    let there = fs::read_to_string(place.join(MARK)).unwrap_or_default();
    place.is_dir() && older(there.trim(), VERSION)
}

/// "0.2.0" is older than "0.3.0" and "0.10.0". Anything unreadable is oldest.
fn older(this: &str, than: &str) -> bool {
    let parts = |version: &str| -> Vec<u32> {
        version
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    parts(this) < parts(than)
}

/// Unpack it into `place`, then add it from there.
fn add(system: &dyn System, skills: &Skills, pack: &str, place: &Path) -> Result<(), String> {
    let pack: Value = serde_json::from_str(pack).map_err(|_| BROKEN)?;
    let files = pack["files"]
        .as_object()
        .filter(|_| pack["pack"] == 1)
        .ok_or(BROKEN)?;
    unpack(files, place)?;
    put(system, skills, place).map(|_| ())
}

/// `mikuda skill add <folder>`: Photoshop Expert replaces the one there, as
/// an update does; any other skill is added beside the rest. Its name.
pub fn add_folder(system: &dyn System, skills: &Skills, from: &Path) -> Result<String, String> {
    let name = fs::read_to_string(from.join(ABOUT))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|about| about["name"].as_str().map(super::id_of));
    if name.as_deref() == Some(ID) {
        return put(system, skills, from);
    }
    let (name, script) = skills.add_from(from)?;
    if let Some(script) = script {
        photoshop::trust(system, &script)?;
    }
    Ok(name)
}

/// Add Photoshop Expert from a folder and trust its script. One that is there
/// already is replaced, keeping whether it was on and its taste; if the new
/// one cannot be added, the old one comes back. Its name.
fn put(system: &dyn System, skills: &Skills, from: &Path) -> Result<String, String> {
    let version = fs::read_to_string(from.join(ABOUT))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|about| about["version"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let folder = skills.folder.as_ref().ok_or(super::NO_FOLDER)?;
    let old = folder.join(ID);
    let before = skills.all().into_iter().find(|skill| skill.id == ID);
    // Outside the skills, so it is never read as one.
    let kept = folder.with_file_name("skill-old");
    let _ = fs::remove_dir_all(&kept);
    if before.is_some() {
        fs::rename(&old, &kept).map_err(|_| NOT_WRITTEN)?;
    }
    let put_back = |why: String| {
        if before.is_some() {
            let _ = fs::remove_dir_all(&old);
            let _ = fs::rename(&kept, &old);
        }
        why
    };
    let (name, script) = skills.add_from(from).map_err(put_back)?;
    let script = script.ok_or(BROKEN.to_string()).map_err(put_back)?;
    photoshop::trust(system, &script).map_err(put_back)?;
    if let Some(before) = before {
        if !before.taste.is_empty() {
            let _ = skills.write(ID, None, Some(&before.taste));
        }
        if before.on {
            let _ = skills.turn(ID, true);
        }
    }
    let _ = fs::remove_dir_all(&kept);
    let _ = fs::write(old.join(MARK), version);
    Ok(name)
}

fn unpack(files: &Map<String, Value>, place: &Path) -> Result<(), String> {
    fs::create_dir_all(place.join(RECIPES)).map_err(|_| NOT_WRITTEN)?;
    for (name, text) in files {
        let known = [ABOUT, GUIDE, SOURCES, SCRIPT].contains(&name.as_str())
            || name
                .strip_prefix("recipes/")
                .and_then(|name| name.strip_suffix(".md"))
                .is_some_and(plain_id);
        let text = text.as_str().filter(|_| known).ok_or(BROKEN)?;
        fs::write(place.join(name), text).map_err(|_| NOT_WRITTEN)?;
    }
    Ok(())
}

pub fn stop() {
    models::stop(ID);
}

/// How it stands, for Settings.
pub fn view(skills: &Skills) -> Value {
    let going = models::progress(ID)
        .map(|Progress { got, problem, .. }| json!({"got": got, "problem": problem}));
    json!({
        "here": skills.has_expert(),
        "update": skills.has_expert() && update(skills),
        "size": SIZE,
        "download": going,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn rig() -> (Arc<Pretend>, Arc<Skills>, tempfile::TempDir) {
        let home = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(home.path().to_path_buf());
        let skills = Arc::new(Skills::new(&*desk));
        (desk, skills, home)
    }

    fn pack(extra: &[(&str, &str)]) -> String {
        let mut files = json!({
            "skill.json": format!(r#"{{"name":"Photoshop Expert","apps":["photoshop"],"design":true,"version":"{VERSION}"}}"#),
            "guide.md": "Study first.",
            "recipes/label-box.md": "A filled box.",
            "script.js": "ours",
        });
        for (name, text) in extra {
            files[*name] = json!(text);
        }
        json!({"pack": 1, "files": files}).to_string()
    }

    #[test]
    fn a_pack_is_added_off_and_its_script_is_trusted() {
        let (desk, skills, home) = rig();
        assert_eq!(view(&skills)["here"], false);
        add(&*desk, &skills, &pack(&[]), &home.path().join("new")).unwrap();
        assert_eq!(view(&skills)["here"], true);
        assert!(
            skills.designer().is_none(),
            "off until the user turns it on"
        );
        skills.turn("photoshop-expert", true).unwrap();
        assert_eq!(skills.designer().unwrap().1, "ours");
        assert!(photoshop::trusted(&*desk, "ours"));
        assert!(get(desk, skills).is_err(), "never twice");
    }

    #[test]
    fn an_older_pack_is_replaced_keeping_on_and_taste_and_a_broken_one_keeps_the_old() {
        let (desk, skills, home) = rig();
        let old = r#"{"name":"Photoshop Expert","apps":["photoshop"],"version":"0.1.0"}"#;
        add(
            &*desk,
            &skills,
            &pack(&[("skill.json", old)]),
            &home.path().join("a"),
        )
        .unwrap();
        assert_eq!(
            view(&skills)["update"],
            true,
            "another pack than the pinned one"
        );
        skills.turn(ID, true).unwrap();
        skills.write(ID, None, Some("Calm colours.")).unwrap();
        // A broken new one: the old one stays, on, with its taste.
        let odd = json!({"pack": 1, "files": {"guide.md": "no name"}}).to_string();
        assert!(add(&*desk, &skills, &odd, &home.path().join("b")).is_err());
        let there = || {
            skills
                .all()
                .into_iter()
                .find(|skill| skill.id == ID)
                .unwrap()
        };
        assert!(there().on && there().taste == "Calm colours.");
        assert_eq!(view(&skills)["update"], true);
        let new = pack(&[("script.js", "newer"), ("guide.md", "Study twice.")]);
        add(&*desk, &skills, &new, &home.path().join("c")).unwrap();
        assert!(there().on && there().taste == "Calm colours.");
        assert_eq!(there().guide, "Study twice.");
        assert_eq!(skills.designer().unwrap().1, "newer");
        assert!(photoshop::trusted(&*desk, "newer"));
        assert_eq!(view(&skills)["update"], false);
        assert!(get(desk, skills).is_err(), "never twice");
    }

    #[test]
    fn a_newer_skill_from_a_folder_is_never_offered_the_older_pack() {
        let (desk, skills, home) = rig();
        let from = home.path().join("repo");
        fs::create_dir_all(&from).unwrap();
        let about = r#"{"name":"Photoshop Expert","apps":["photoshop"],"version":"0.3.0"}"#;
        fs::write(from.join(ABOUT), about).unwrap();
        fs::write(from.join(SCRIPT), "newest").unwrap();
        assert_eq!(
            add_folder(&*desk, &skills, &from).unwrap(),
            "Photoshop Expert"
        );
        assert_eq!(view(&skills)["update"], false);
        // Again from the folder: it replaces itself, as an update.
        assert!(add_folder(&*desk, &skills, &from).is_ok());
        assert!(photoshop::trusted(&*desk, "newest"));
        assert!(older("0.2.0", "0.3.0") && older("0.9.0", "0.10.0") && older("", "0.2.0"));
        assert!(!older("0.3.0", "0.2.0") && !older("0.2.0", "0.2.0"));
    }

    #[test]
    fn a_pack_with_anything_else_in_it_is_refused() {
        for name in ["../evil.md", "recipes/../../evil.md", "run.sh", "/tmp/x"] {
            let (desk, skills, home) = rig();
            let odd = pack(&[(name, "x")]);
            assert!(add(&*desk, &skills, &odd, &home.path().join("new")).is_err());
            assert!(!skills.has_expert() && !home.path().join("evil.md").exists());
        }
        let (desk, skills, home) = rig();
        for odd in ["", "{}", r#"{"pack":2,"files":{}}"#] {
            assert!(add(&*desk, &skills, odd, &home.path().join("new")).is_err());
        }
    }

    /// `cargo test the_pack_beside -- --ignored`, before its sum goes in here.
    #[test]
    #[ignore = "needs the mikuda-skills repository beside this one"]
    fn the_pack_beside_this_repository_is_the_known_one() {
        use sha2::{Digest, Sha256};
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../mikuda-skills/packs/photoshop-expert.json");
        let pack = fs::read_to_string(file).unwrap();
        let sum: String = Sha256::digest(pack.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!((pack.len() as u64, sum.as_str()), (SIZE, SHA256));
        let (desk, skills, home) = rig();
        add(&*desk, &skills, &pack, &home.path().join("new")).unwrap();
        assert!(skills.recipes("photoshop-expert").len() >= 9);
    }

    /// `cargo test the_real_pack -- --ignored`
    #[test]
    #[ignore = "asks GitHub for the real skill"]
    fn the_real_pack_is_got_checked_and_added() {
        let (desk, skills, home) = rig();
        get(desk.clone(), skills.clone()).unwrap();
        while models::is_going(ID) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(view(&skills)["download"], Value::Null);
        skills.turn("photoshop-expert", true).unwrap();
        let (skill, script) = skills.designer().unwrap();
        assert!(photoshop::trusted(&*desk, &script));
        assert!(skills.recipes(&skill.id).len() >= 9);
        assert!(!home.path().join("skill-new").exists());
    }
}
