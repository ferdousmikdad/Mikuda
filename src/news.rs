//! A new version (`safety.md` 12u): at most once a day Mikuda asks GitHub for
//! the newest one. Nothing about the user is sent. It is fetched and opened
//! only by clicks, and only when its size and SHA-256 are right.

use std::{
    fs,
    io::Read,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{brain::messages::tls, settings, system::System, voice::models};

const NEWEST: &str = "https://api.github.com/repos/ferdousmikdad/Mikuda/releases/latest";
/// Only files from here are ever fetched.
const FROM: &str = "https://github.com/ferdousmikdad/Mikuda/releases/download/";
/// "off" when the user does not want to be told.
pub const ON: &str = "new_version";
/// The day it last asked, and the version it last told of.
const DAY: &str = "version_day";
const TOLD: &str = "version_told";
/// Its name among the downloads.
const ID: &str = "new-version";
const BIGGEST: u64 = 400 * 1024 * 1024;
const HERE: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
struct Found {
    version: String,
    file: &'static str,
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Default)]
pub struct News(Mutex<Option<Found>>);

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let all = [next()?, next()?, next()?];
    parts.next().is_none().then_some(all)
}

/// A newer version in GitHub's answer, with a file for this computer whose
/// check number is known.
fn newer(answer: &Value, here: &str, file: &'static str) -> Option<Found> {
    if answer["draft"] == true || answer["prerelease"] == true {
        return None;
    }
    let version = numbers(answer["tag_name"].as_str()?)?;
    if version <= numbers(here)? {
        return None;
    }
    let asset = answer["assets"]
        .as_array()?
        .iter()
        .find(|asset| asset["name"].as_str() == Some(file))?;
    let url = asset["browser_download_url"].as_str()?;
    let size = asset["size"].as_u64()?;
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    let good = url.starts_with(FROM)
        && !url.contains("..")
        && (1..=BIGGEST).contains(&size)
        && sha256.len() == 64
        && sha256.chars().all(|c| c.is_ascii_hexdigit());
    good.then(|| Found {
        version: version.map(|part| part.to_string()).join("."),
        file,
        url: url.into(),
        size,
        sha256: sha256.to_ascii_lowercase(),
    })
}

fn ask() -> Option<Value> {
    let agent = ureq::Agent::config_builder()
        .tls_config(tls())
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("Mikuda")
        .build()
        .new_agent();
    let mut text = String::new();
    let answer = agent.get(NEWEST).call().ok()?;
    let body = answer.into_body().into_reader();
    body.take(1024 * 1024).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn on(system: &dyn System) -> bool {
    settings::get(system, ON).as_deref() != Some("off")
}

/// Whether it may ask now: wanted, not private, not today yet, and only after
/// the first setup, which tells the user about it.
fn may_ask(system: &dyn System, day: i64) -> bool {
    on(system)
        && !settings::private(system)
        && settings::get(system, "setup").as_deref() == Some("done")
        && settings::get(system, DAY).as_deref() != Some(&*day.to_string())
}

impl News {
    fn lock(&self) -> MutexGuard<'_, Option<Found>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ask, when it is time. Gives what to tell the user, once for each
    /// version.
    pub fn look(&self, system: &dyn System, day: i64) -> Option<String> {
        self.look_with(system, day, ask)
    }

    fn look_with(
        &self,
        system: &dyn System,
        day: i64,
        ask: impl FnOnce() -> Option<Value>,
    ) -> Option<String> {
        let file = system.update_file()?;
        if !may_ask(system, day) {
            return None;
        }
        // Noted first: with no internet it is not asked again and again.
        settings::set(system, &[(DAY, Some(day.to_string()))]).ok()?;
        let found = newer(&ask()?, HERE, file)?;
        let version = found.version.clone();
        *self.lock() = Some(found);
        if settings::get(system, TOLD).as_deref() == Some(&*version) {
            return None;
        }
        let _ = settings::set(system, &[(TOLD, Some(version.clone()))]);
        Some(format!(
            "Mikuda {version} is here. You can get it in Settings, About."
        ))
    }

    fn place(system: &dyn System, found: &Found) -> Option<PathBuf> {
        let folder = system.data_folder()?.join("new-version");
        Some(folder.join(&found.version).join(found.file))
    }

    pub fn view(&self, system: &dyn System) -> Value {
        let found = self.lock().clone();
        json!({
            "here": HERE,
            "on": on(system),
            "offered": system.update_file().is_some(),
            "new": found.map(|found| json!({
                "version": found.version,
                "size": format!("{} MB", found.size.div_ceil(1024 * 1024)),
                "ready": Self::place(system, &found).is_some_and(|file| file.is_file()),
                "download": models::progress(ID).map(|down| json!({
                    "got": down.got, "total": down.total, "problem": down.problem,
                })),
            })),
        })
    }

    /// The user clicked Get it.
    pub fn get(&self, system: &Arc<dyn System>) -> Result<(), String> {
        if settings::private(&**system) {
            return Err(settings::PRIVATE.into());
        }
        let found = self.lock().clone().ok_or("There is no newer version.")?;
        let to = Self::place(&**system, &found).ok_or("There is no folder for it here.")?;
        if to.is_file() {
            return Ok(());
        }
        models::begin(ID, found.size, move |stop, tell| {
            models::grab(&found.url, &to, found.size, &found.sha256, stop, tell)
        })
    }

    pub fn stop(&self) {
        models::stop(ID);
    }

    /// The user clicked Install: the file is checked once more and opened.
    pub fn install(&self, system: &dyn System) -> Result<(), String> {
        let found = self.lock().clone().ok_or("There is no newer version.")?;
        let file = Self::place(system, &found).ok_or("There is no folder for it here.")?;
        let bytes = fs::read(&file).map_err(|_| "Get it first.")?;
        let sum: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if sum != found.sha256 {
            let _ = fs::remove_file(&file);
            return Err(
                "The file is not the right one any more, so I deleted it. Get it again.".into(),
            );
        }
        system
            .files()
            .ok_or("Opening files is not built on this system yet.")?
            .open(&file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    const FILE: &str = "Mikuda-Setup.exe";

    fn release(version: &str, bytes: &[u8]) -> Value {
        let sum: String = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        json!({"tag_name": version, "draft": false, "prerelease": false, "assets": [
            {"name": "other.zip"},
            {"name": FILE, "size": bytes.len(), "digest": format!("sha256:{sum}"),
             "browser_download_url": format!("{FROM}{version}/{FILE}")},
        ]})
    }

    #[test]
    fn only_a_newer_one_from_our_own_place_with_a_check_counts() {
        let good = release("v1.2.0", b"new");
        assert_eq!(newer(&good, "1.1.9", FILE).unwrap().version, "1.2.0");
        assert!(newer(&good, "1.2.0", FILE).is_none(), "the same");
        assert!(newer(&good, "1.10.0", FILE).is_none(), "older");
        assert!(
            newer(&good, "1.0.0", "Mikuda.dmg").is_none(),
            "not for here"
        );
        for (part, value) in [
            ("digest", Value::Null),
            ("digest", json!("sha256:12")),
            ("size", json!(0)),
            ("size", json!(BIGGEST + 1)),
            (
                "browser_download_url",
                json!("https://evil.example/Mikuda-Setup.exe"),
            ),
        ] {
            let mut bad = good.clone();
            bad["assets"][1][part] = value;
            assert!(newer(&bad, "1.0.0", FILE).is_none(), "{part}");
        }
        let mut early = good.clone();
        early["prerelease"] = true.into();
        assert!(newer(&early, "1.0.0", FILE).is_none());
        assert!(newer(&json!({"message": "Not Found"}), "1.0.0", FILE).is_none());
    }

    /// Only reads the public page. By hand:
    /// `cargo test the_real_page -- --ignored --nocapture`
    #[test]
    #[ignore = "asks GitHub"]
    fn the_real_page_has_what_is_needed() {
        let answer = ask().expect("GitHub answered");
        for file in ["Mikuda-Setup.exe", "Mikuda.dmg"] {
            let found = newer(&answer, "0.0.1", file).expect(file);
            println!("{found:?}");
        }
        println!("newer than this one: {:?}", newer(&answer, HERE, FILE));
    }

    #[test]
    fn it_asks_once_a_day_and_never_in_private_mode_or_when_off() {
        let home = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(home.path().into());
        let news = News::default();
        let set = |name, value: Option<&str>| {
            settings::set(&desk, &[(name, value.map(String::from))]).unwrap();
        };
        let never = || panic!("it asked");
        assert!(
            news.look_with(&desk, 1, never).is_none(),
            "before the setup"
        );
        set("setup", Some("done"));
        set("private", Some("yes"));
        assert!(news.look_with(&desk, 1, never).is_none());
        set("private", None);
        set(ON, Some("off"));
        assert!(news.look_with(&desk, 1, never).is_none());
        set(ON, None);
        assert!(news.look_with(&desk, 1, || None).is_none(), "no internet");
        assert!(news.look_with(&desk, 1, never).is_none(), "once a day");
        let there = || Some(release("v99.0.0", b"new"));
        let told = news.look_with(&desk, 2, there).unwrap();
        assert!(told.contains("99.0.0"));
        assert!(news.look_with(&desk, 3, there).is_none(), "told once");
    }

    #[test]
    fn a_changed_file_is_never_opened() {
        let home = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(home.path().into());
        settings::set(&desk, &[("setup", Some("done".into()))]).unwrap();
        let news = News::default();
        assert!(news.install(&desk).is_err());
        news.look_with(&desk, 1, || Some(release("v99.0.0", b"new")));
        assert_eq!(news.install(&desk), Err("Get it first.".into()));
        let file = home.path().join("new-version/99.0.0").join(FILE);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"changed").unwrap();
        assert!(
            news.install(&desk)
                .unwrap_err()
                .contains("not the right one")
        );
        assert!(!file.exists());
    }
}
