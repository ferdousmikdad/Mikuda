//! Getting the program of an AI, and signing in to it, with clicks only: no
//! terminal. The program comes from its maker's own address, is used only
//! when its check number is right and, on a Mac, when its maker signed it.
//! The user signs in on the maker's own page in their browser. Mikuda starts
//! that and waits; it never sees a password, a code or a token. See
//! `docs/describe/brains.md`, section 2c.

use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{claude_code, codex, messages::tls, program};
use crate::{settings, system::System, voice::models};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ai {
    Claude,
    Codex,
}

pub const ALL: [Ai; 2] = [Ai::Claude, Ai::Codex];

const CLAUDE_FROM: &str = "https://downloads.claude.ai/claude-code-releases";
const CODEX_FROM: &str = "https://releases.openai.com/codex/";
/// Who must have signed the program, as Apple knows them.
const CLAUDE_MAKER: &str = "Q6L2SF6YDW";
const CODEX_MAKER: &str = "2DC432GLL2";
const BIGGEST: u64 = 1024 * 1024 * 1024;
const BIGGEST_LIST: u64 = 8 * 1024 * 1024;
/// How long the user has to sign in.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// How long a program may take to say whether it is signed in.
const ANSWER: Duration = Duration::from_secs(20);
/// Its last answer counts this long.
const FRESH: Duration = Duration::from_secs(4);
const NO_PLACE: &str = "I have no folder for it.";
const NO_LIST: &str = "I could not ask its maker for it. Is the internet on?";
const ODD_LIST: &str = "Its maker's list is not as I know it, so I took nothing.";
const NOT_FOR_HERE: &str = "I cannot get this one on this computer yet.";

/// The names of the two programs for one kind of computer, as their makers
/// write them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub claude: &'static str,
    pub codex: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
struct Found {
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Default)]
struct Signing {
    stop: Arc<AtomicBool>,
    going: bool,
    problem: Option<String>,
}

#[derive(Default)]
struct Known {
    signing: BTreeMap<Ai, Signing>,
    /// Whether Claude Code is signed in, when it said so, and whether it is
    /// asked right now.
    claude: Option<bool>,
    at: Option<Instant>,
    asking: bool,
}

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

fn with<T>(then: impl FnOnce(&mut Known) -> T) -> T {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    then(known.get_or_insert_default())
}

impl Ai {
    pub fn read(name: &str) -> Option<Self> {
        ALL.into_iter().find(|ai| ai.id() == name)
    }

    /// As its brain is written in the settings.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude-code",
            Self::Codex => "codex",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }

    /// Its name among the downloads.
    fn download_id(self) -> &'static str {
        match self {
            Self::Claude => "get-claude-code",
            Self::Codex => "get-codex",
        }
    }

    fn maker(self) -> &'static str {
        match self {
            Self::Claude => CLAUDE_MAKER,
            Self::Codex => CODEX_MAKER,
        }
    }

    fn find(self) -> Option<PathBuf> {
        match self {
            Self::Claude => claude_code::find(),
            Self::Codex => codex::find(),
        }
    }
}

/// Where the Codex that Mikuda fetched is.
pub fn own_codex(system: &dyn System) -> Option<PathBuf> {
    Some(
        system
            .big_folder()?
            .join("codex")
            .join("program")
            .join(program("codex")),
    )
}

fn good(url: String, from: &str, size: u64, sha256: &str) -> Result<Found, String> {
    let right = url.starts_with(from)
        && !url.contains("..")
        && (1..=BIGGEST).contains(&size)
        && sha256.len() == 64
        && sha256.chars().all(|c| c.is_ascii_hexdigit());
    right
        .then(|| Found {
            url,
            size,
            sha256: sha256.to_ascii_lowercase(),
        })
        .ok_or(ODD_LIST.into())
}

/// A version number and nothing else, as it becomes part of an address.
fn version(text: &str) -> Option<&str> {
    let text = text.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    (text.starts_with(|c: char| c.is_ascii_digit()) && text.len() < 40 && text.chars().all(plain))
        .then_some(text)
}

fn claude_in(list: &Value, version: &str, build: Build) -> Result<Found, String> {
    let one = &list["platforms"][build.claude];
    let (Some(file), Some(sum), Some(size)) = (
        one["binary"].as_str(),
        one["checksum"].as_str(),
        one["size"].as_u64(),
    ) else {
        return Err(ODD_LIST.into());
    };
    if file != "claude" && file != "claude.exe" {
        return Err(ODD_LIST.into());
    }
    let url = format!("{CLAUDE_FROM}/{version}/{}/{file}", build.claude);
    good(url, CLAUDE_FROM, size, sum)
}

/// Its address and check number. The list does not say how big it is.
fn codex_in(list: &Value, build: Build) -> Result<(String, String), String> {
    let file = format!("codex-{}.tar.gz", build.codex);
    let one = list["assets"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["name"] == file.as_str()))
        .ok_or(ODD_LIST)?;
    let url = one["browser_download_url"].as_str().ok_or(ODD_LIST)?;
    let sum = one["digest"]
        .as_str()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or(ODD_LIST)?;
    Ok((url.into(), sum.into()))
}

fn asker() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(tls())
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("Mikuda")
        .build()
        .new_agent()
}

fn text(url: &str) -> Result<String, String> {
    let answer = asker().get(url).call().map_err(|_| NO_LIST)?;
    let mut text = String::new();
    let body = answer.into_body().into_reader();
    body.take(BIGGEST_LIST)
        .read_to_string(&mut text)
        .map_err(|_| NO_LIST)?;
    Ok(text)
}

fn list(url: &str) -> Result<Value, String> {
    serde_json::from_str(&text(url)?).map_err(|_| ODD_LIST.into())
}

fn newest(ai: Ai, build: Build) -> Result<Found, String> {
    match ai {
        Ai::Claude => {
            let said = text(&format!("{CLAUDE_FROM}/stable"))?;
            let version = version(&said).ok_or(ODD_LIST)?;
            let list = list(&format!("{CLAUDE_FROM}/{version}/manifest.json"))?;
            claude_in(&list, version, build)
        }
        Ai::Codex => {
            let list = list(&format!("{CODEX_FROM}channels/latest"))?;
            let (url, sum) = codex_in(&list, build)?;
            // Checked before anything is asked from it.
            good(url.clone(), CODEX_FROM, 1, &sum)?;
            let size = asker()
                .head(&url)
                .call()
                .ok()
                .and_then(|answer| {
                    let size = answer.headers().get("content-length")?;
                    size.to_str().ok()?.parse().ok()
                })
                .ok_or(NO_LIST)?;
            good(url, CODEX_FROM, size, &sum)
        }
    }
}

/// Put the checked program where it belongs.
fn settle(system: &dyn System, ai: Ai, build: Build, file: &Path) -> Result<(), String> {
    match ai {
        // Its own installer, as its maker's page does it: it then keeps
        // itself up to date.
        Ai::Claude => {
            system.make_runnable(file)?;
            system.signed_by(file, ai.maker())?;
            let mut child = quiet(Command::new(file).arg("install").arg("stable"))
                .spawn()
                .map_err(|_| "Claude Code could not be started.")?;
            system.keep_with_us(&child);
            let done = wait(
                &mut child,
                Duration::from_secs(180),
                &AtomicBool::new(false),
            );
            if done != Some(true) || ai.find().is_none() {
                return Err("Claude Code could not install itself.".into());
            }
            Ok(())
        }
        Ai::Codex => {
            let to = own_codex(system).ok_or(NO_PLACE)?;
            let folder = to.parent().ok_or(NO_PLACE)?;
            fs::create_dir_all(folder).map_err(|_| NO_PLACE)?;
            let inside = format!("codex-{}", build.codex);
            let fresh = file.parent().ok_or(NO_PLACE)?;
            system.unpack(file, std::slice::from_ref(&inside), fresh)?;
            let fresh = fresh.join(inside);
            system.make_runnable(&fresh)?;
            system.signed_by(&fresh, ai.maker())?;
            fs::rename(&fresh, &to).map_err(|_| NO_PLACE.into())
        }
    }
}

fn quiet(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// Wait for a program to end. `None` when it was stopped or took too long;
/// it is ended then.
fn wait(child: &mut Child, most: Duration, stop: &AtomicBool) -> Option<bool> {
    let until = Instant::now() + most;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status.success());
        }
        if stop.load(Ordering::Relaxed) || Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// The user clicked Download.
pub fn download(system: &Arc<dyn System>, ai: Ai) -> Result<(), String> {
    if settings::private(&**system) {
        return Err(settings::PRIVATE.into());
    }
    if ai.find().is_some() {
        return Err("It is here already.".into());
    }
    let build = system.ai_build().ok_or(NOT_FOR_HERE)?;
    let folder = system
        .big_folder()
        .ok_or(NO_PLACE)?
        .join("getting")
        .join(ai.id());
    let system = system.clone();
    models::begin(ai.download_id(), 0, move |stop, tell| {
        let found = newest(ai, build)?;
        models::set_total(ai.download_id(), found.size);
        // Named by its check number: a half one of another version is not
        // gone on with.
        let file = folder.join(program(&found.sha256[..16]));
        models::grab(&found.url, &file, found.size, &found.sha256, stop, tell)?;
        let done = settle(&*system, ai, build, &file);
        let _ = fs::remove_dir_all(&folder);
        done
    })
}

pub fn stop(ai: Ai) {
    models::stop(ai.download_id());
    with(|known| {
        if let Some(signing) = known.signing.get(&ai) {
            signing.stop.store(true, Ordering::Relaxed);
        }
    });
}

/// The user clicked Connect: the program opens its maker's page in the
/// user's browser, and ends once they signed in there.
pub fn connect(system: &Arc<dyn System>, ai: Ai) -> Result<(), String> {
    if settings::private(&**system) {
        return Err(settings::PRIVATE.into());
    }
    let file = ai.find().ok_or("Download it first.")?;
    let mut command = Command::new(file);
    match ai {
        Ai::Claude => {
            command
                .args(["auth", "login"])
                .env_remove("ANTHROPIC_API_KEY")
                .env_remove("ANTHROPIC_AUTH_TOKEN");
        }
        Ai::Codex => {
            command
                .arg("login")
                .env("CODEX_HOME", codex::home(&**system)?)
                .env_remove("OPENAI_API_KEY")
                .env_remove("CODEX_API_KEY");
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    with(|known| {
        if known.signing.get(&ai).is_some_and(|signing| signing.going) {
            return Err("Your browser is open for it already.".to_string());
        }
        let signing = Signing {
            stop: stop.clone(),
            going: true,
            problem: None,
        };
        known.signing.insert(ai, signing);
        Ok(())
    })?;
    let system = system.clone();
    thread::spawn(move || {
        let problem = match quiet(&mut command).spawn() {
            Err(_) => Some(format!("{} could not be started.", ai.name())),
            Ok(mut child) => {
                system.keep_with_us(&child);
                match wait(&mut child, PATIENCE, &stop) {
                    Some(true) => None,
                    Some(false) => Some("The sign-in did not work. Try again.".into()),
                    None if stop.load(Ordering::Relaxed) => None,
                    None => Some("Nobody signed in, so I stopped waiting. Try again.".into()),
                }
            }
        };
        with(|known| {
            known.at = None;
            if let Some(signing) = known.signing.get_mut(&ai) {
                signing.going = false;
                signing.problem = problem;
            }
        });
    });
    Ok(())
}

/// What Claude Code says about its own sign-in. Only yes or no is kept.
fn ask_claude(system: &dyn System, file: &Path) -> Option<bool> {
    let mut child = Command::new(file)
        .args(["auth", "status"])
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    system.keep_with_us(&child);
    // Short enough to wait in the pipe until it ends.
    wait(&mut child, ANSWER, &AtomicBool::new(false))?;
    let mut said = String::new();
    child.stdout.take()?.read_to_string(&mut said).ok()?;
    logged_in(&said)
}

fn logged_in(said: &str) -> Option<bool> {
    serde_json::from_str::<Value>(said).ok()?["loggedIn"].as_bool()
}

/// Ask it beside everything else, unless it said so just now.
fn look_at_claude(system: &Arc<dyn System>) {
    let Some(file) = claude_code::find() else {
        with(|known| known.claude = None);
        return;
    };
    let ask = with(|known| {
        let fresh = known.at.is_some_and(|at| at.elapsed() < FRESH);
        let ask = !fresh && !known.asking;
        known.asking |= ask;
        ask
    });
    if ask {
        let system = system.clone();
        thread::spawn(move || {
            let said = ask_claude(&*system, &file);
            with(|known| {
                known.claude = said;
                known.at = Some(Instant::now());
                known.asking = false;
            });
        });
    }
}

/// How each one stands. `signed` is null while it is not known.
pub fn view(system: &Arc<dyn System>) -> Value {
    look_at_claude(system);
    let one = |ai: Ai| {
        let here = ai.find().is_some();
        let signed = match ai {
            Ai::Claude => with(|known| known.claude),
            Ai::Codex => codex::home(&**system)
                .ok()
                .map(|home| codex::signed_in(&home)),
        };
        let (going, problem) = with(|known| {
            known
                .signing
                .get(&ai)
                .map_or((false, None), |one| (one.going, one.problem.clone()))
        });
        json!({
            "here": here,
            "offered": system.ai_build().is_some(),
            "signed": if here { json!(signed) } else { json!(false) },
            "signing": going,
            "problem": problem,
            "download": models::progress(ai.download_id()).map(|down| json!({
                "got": down.got, "total": down.total, "problem": down.problem,
            })),
        })
    };
    json!({"claude-code": one(Ai::Claude), "codex": one(Ai::Codex)})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    const MAC: Build = Build {
        claude: "darwin-arm64",
        codex: "aarch64-apple-darwin",
    };

    fn sum() -> String {
        "aB".repeat(32)
    }

    #[test]
    fn only_a_checked_file_from_the_maker_counts() {
        let list = json!({"platforms": {"darwin-arm64":
            {"binary": "claude", "checksum": sum(), "size": 5}}});
        let found = claude_in(&list, "2.1.352", MAC).unwrap();
        assert_eq!(
            found.url,
            format!("{CLAUDE_FROM}/2.1.352/darwin-arm64/claude")
        );
        assert_eq!(found.sha256, sum().to_lowercase());
        for (part, value) in [
            ("binary", json!("../evil")),
            ("checksum", json!("12")),
            ("checksum", Value::Null),
            ("size", json!(0)),
            ("size", json!(BIGGEST + 1)),
        ] {
            let mut bad = list.clone();
            bad["platforms"]["darwin-arm64"][part] = value;
            assert!(claude_in(&bad, "2.1.352", MAC).is_err(), "{part}");
        }

        let file = "codex-aarch64-apple-darwin.tar.gz";
        let list = json!({"assets": [
            {"name": "codex-other.tar.gz"},
            {"name": file, "digest": format!("sha256:{}", sum()),
             "browser_download_url": format!("{CODEX_FROM}releases/1.0.0/{file}")}]});
        let (url, sum) = codex_in(&list, MAC).unwrap();
        assert!(good(url, CODEX_FROM, 5, &sum).is_ok());
        for bad in [
            "https://evil.example/codex.tar.gz",
            "https://releases.openai.com/codex/../x",
        ] {
            assert!(good(bad.into(), CODEX_FROM, 5, &sum).is_err(), "{bad}");
        }
        assert!(codex_in(&json!({"message": "no"}), MAC).is_err());
    }

    #[test]
    fn a_version_is_only_a_number() {
        assert_eq!(version(" 2.1.352\n"), Some("2.1.352"));
        for bad in ["", "latest", "2/../x", "2.1 3", "<html>"] {
            assert_eq!(version(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_yes_or_no_is_read_from_its_answer() {
        assert_eq!(logged_in(r#"{"loggedIn": true, "email": "x"}"#), Some(true));
        assert_eq!(logged_in(r#"{"loggedIn": false}"#), Some(false));
        assert_eq!(logged_in("Please log in"), None);
    }

    #[test]
    fn private_mode_gets_and_connects_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().into());
        settings::set(&desk, &[("private", Some("yes".into()))]).unwrap();
        let system: Arc<dyn System> = Arc::new(desk);
        for ai in ALL {
            assert_eq!(download(&system, ai), Err(settings::PRIVATE.into()));
            assert_eq!(connect(&system, ai), Err(settings::PRIVATE.into()));
        }
    }

    /// Only reads the makers' public lists. By hand:
    /// `cargo test the_makers_lists -- --ignored --nocapture`
    #[test]
    #[ignore = "asks the makers"]
    fn the_makers_lists_have_what_is_needed() {
        for ai in ALL {
            println!("{:?}", newest(ai, MAC).unwrap());
        }
    }

    /// The real Codex, fetched, checked and unpacked in a new folder.
    #[test]
    #[ignore = "fetches 120 MB"]
    fn the_real_codex_comes_and_is_its_makers() {
        let dir = tempfile::tempdir().unwrap();
        let real = crate::system::shared();
        let found = newest(Ai::Codex, real.ai_build().unwrap()).unwrap();
        let file = dir.path().join("codex.archive");
        let stop = AtomicBool::new(false);
        models::grab(&found.url, &file, found.size, &found.sha256, &stop, &|_| {}).unwrap();
        let inside = format!("codex-{}", real.ai_build().unwrap().codex);
        real.unpack(&file, std::slice::from_ref(&inside), dir.path())
            .unwrap();
        let file = dir.path().join(inside);
        real.signed_by(&file, CODEX_MAKER).unwrap();
        assert!(real.signed_by(&file, CLAUDE_MAKER).is_err());
        let said = Command::new(file).arg("--version").output().unwrap();
        println!("{}", String::from_utf8_lossy(&said.stdout));
        assert!(said.status.success());
    }
}
