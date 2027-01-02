//! What another device of the user's may reach here, and nothing beside it
//! (`safety.md` 12zj, 1 to 4). Every path is followed to where it really
//! leads, links too, before it is looked at.

use std::{
    fs::{self, File},
    path::{Component, Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::{FOLDERS, FULL, SHARE};
use crate::{
    finder::{Finder, Query, Searched, score},
    settings,
    system::System,
};

/// The same answer for what is not there and for what is not shared, so
/// nobody can find out which.
pub const NOT_SHARED: &str = "That is not shared there.";
/// Most names of one folder that are told.
const NAMES_MOST: usize = 2000;
const FOUND_MOST: usize = 30;
/// A search without the list looks at so many names, and for so long.
const WALKS_MOST: usize = 200_000;
const WALKS_FOR: Duration = Duration::from_secs(8);

/// Files that hold passwords, keys or logins, by their ending and by name.
const SECRET_ENDINGS: [&str; 22] = [
    "kdbx",
    "kdb",
    "pem",
    "pfx",
    "p12",
    "ppk",
    "key",
    "keystore",
    "jks",
    "keychain",
    "keychain-db",
    "agilekeychain",
    "opvault",
    "1pux",
    "psafe3",
    "gpg",
    "asc",
    "pgp",
    "ovpn",
    "rdp",
    "wallet",
    "enpassdb",
];
const SECRET_NAMES: [&str; 20] = [
    "wallet.dat",
    "logins.json",
    "signons.sqlite",
    "key3.db",
    "key4.db",
    "cert9.db",
    "login data",
    "login data for account",
    "web data",
    "cookies",
    "cookies.sqlite",
    "local state",
    "credentials",
    "credentials.json",
    "credentials.xml",
    "client_secret.json",
    "secrets.json",
    "secrets.toml",
    "appdata",
    "$recycle.bin",
];

/// Never shown and never given, whatever is shared. Names in any case.
pub fn never(name: &str) -> bool {
    let name = name.to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    // Keynote's files end as some keys do: those are told apart when read.
    name.starts_with('.')
        || name.contains(':')
        || (ending != "key" && SECRET_ENDINGS.contains(&ending))
        || SECRET_NAMES.contains(&name.as_str())
        || ["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", "ntuser"]
            .iter()
            .any(|secret| name.starts_with(secret))
        // What password managers and browsers write when they export.
        || (["csv", "txt", "json", "xlsx", "html"].contains(&ending)
            && ["passwords", "password", "bitwarden_export", "lastpass_export", "1password"]
                .iter()
                .any(|secret| name.starts_with(secret)))
}

/// A Keynote file is an archive; any other ".key" is taken for a secret.
fn is_secret_key(path: &Path, file: &mut File) -> bool {
    use std::io::{Read, Seek};
    let key = path
        .extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("key"));
    let mut first = [0; 2];
    let archive = key && file.read_exact(&mut first).is_ok() && &first == b"PK";
    let back = file.rewind().is_ok();
    key && !(archive && back)
}

/// Windows writes the true path of a file with a mark in front.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path,
    }
}

fn truly(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok().map(plain)
}

fn small(path: &Path) -> Vec<String> {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// Whether `inner` is `outer` or in it, in any case.
fn within(inner: &Path, outer: &Path) -> bool {
    small(inner).starts_with(&small(outer))
}

pub struct Inside {
    roots: Vec<PathBuf>,
    guarded: Vec<PathBuf>,
    pub all: bool,
    pub full: bool,
}

/// The chosen folders, as they are kept.
pub fn folders(system: &dyn System) -> Vec<String> {
    let kept = settings::get(system, FOLDERS).unwrap_or_default();
    serde_json::from_str(&kept).unwrap_or_default()
}

fn guarded(system: &dyn System) -> Vec<PathBuf> {
    let mut all = system.guarded_folders();
    all.extend(system.data_folder());
    all.extend(system.big_folder());
    // As they are written and where they lead.
    let led: Vec<PathBuf> = all.iter().filter_map(|folder| truly(folder)).collect();
    all.extend(led);
    all
}

/// A folder the user wants to share, as it is kept then.
pub fn folder(system: &dyn System, path: &str) -> Result<String, String> {
    const NO: &str = "That folder cannot be shared.";
    let path = Path::new(path.trim());
    if !path.is_absolute() {
        return Err("Write the whole path of the folder.".into());
    }
    let folder = truly(path).filter(|folder| folder.is_dir());
    let folder = folder.ok_or("There is no such folder.")?;
    let hidden = folder.components().any(|part| match part {
        Component::Normal(name) => never(&name.to_string_lossy()),
        _ => false,
    });
    if hidden || guarded(system).iter().any(|own| within(&folder, own)) {
        return Err(NO.into());
    }
    folder.to_str().map(str::to_owned).ok_or_else(|| NO.into())
}

impl Inside {
    /// Read anew for each question, so a switch counts at once.
    pub fn now(system: &dyn System) -> Option<Self> {
        if settings::private(system) {
            return None;
        }
        let share = settings::get(system, SHARE);
        let all = share.as_deref() == Some("all");
        let roots: Vec<PathBuf> = match share.as_deref() {
            Some("all") => {
                let all = system.search_folders();
                all.iter().filter_map(|root| truly(root)).collect()
            }
            // Kept as the true path. One that leads elsewhere now was changed
            // into a link since, and is not what the user chose.
            Some("folders") => {
                let all = folders(system).into_iter().map(PathBuf::from);
                all.filter(|root| truly(root).as_ref() == Some(root))
                    .collect()
            }
            _ => return None,
        };
        Some(Self {
            roots,
            guarded: guarded(system),
            all,
            full: settings::on(system, FULL) == Some(true),
        })
    }

    /// Whether this true path is shared.
    fn has(&self, path: &Path) -> bool {
        let root = self
            .roots
            .iter()
            .find_map(|root| path.strip_prefix(root).ok());
        root.is_some_and(|rest| {
            rest.components().all(|part| match part {
                Component::Normal(name) => name.to_str().is_some_and(|name| !never(name)),
                _ => false,
            })
        }) && !self.guarded.iter().any(|own| within(path, own))
    }

    /// Where it truly is, if it is shared.
    pub fn check(&self, path: &str) -> Result<PathBuf, String> {
        let asked = Path::new(path);
        let straight = asked.is_absolute()
            && !path.contains('\0')
            && !asked.components().any(|part| part == Component::ParentDir);
        let found = truly(asked).filter(|found| straight && self.has(found));
        found.ok_or_else(|| NOT_SHARED.into())
    }

    /// The same, for what is to be changed: no shared folder itself, and none
    /// that holds something guarded.
    pub fn change(&self, path: &str) -> Result<PathBuf, String> {
        if !self.full {
            return Err("Full control is off there.".into());
        }
        // A link is changed itself, not what it leads to: so not at all.
        let link = fs::symlink_metadata(path).is_ok_and(|data| data.is_symlink());
        let found = self.check(path)?;
        let holds = self.roots.iter().chain(&self.guarded);
        if link || holds.into_iter().any(|own| within(own, &found)) {
            return Err("That cannot be changed from here.".into());
        }
        Ok(found)
    }

    /// Open it to read, and look again where it led.
    pub fn open(&self, path: &str) -> Result<(PathBuf, File, u64, u64), String> {
        let found = self.check(path)?;
        if !found.is_file() {
            return Err(NOT_SHARED.into());
        }
        let mut file = File::open(&found).map_err(|_| "That file cannot be read there.")?;
        let data = file.metadata().map_err(|_| NOT_SHARED)?;
        if self.check(path)? != found || !data.is_file() || is_secret_key(&found, &mut file) {
            return Err(NOT_SHARED.into());
        }
        Ok((found, file, data.len(), time(&data)))
    }

    pub fn roots(&self) -> Vec<Value> {
        let all = self.roots.iter().filter(|root| self.has(root));
        all.map(|root| {
            let name = root.file_name().unwrap_or(root.as_os_str());
            json!({"path": root.to_string_lossy(), "name": name.to_string_lossy()})
        })
        .collect()
    }

    fn told(&self, path: &Path, name: &str) -> Option<Value> {
        let found = self.check(path.to_str()?).ok()?;
        let data = fs::metadata(&found).ok()?;
        (data.is_dir() || data.is_file()).then(|| {
            json!({"path": found.to_string_lossy(), "name": name, "folder": data.is_dir(),
                   "size": data.len(), "time": time(&data)})
        })
    }

    /// What is in a folder, folders first.
    pub fn list(&self, path: &str) -> Result<Value, String> {
        let folder = self.check(path)?;
        let entries = fs::read_dir(&folder).map_err(|_| "That folder cannot be read there.")?;
        let mut names: Vec<(bool, String)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
                Some((!folder, entry.file_name().into_string().ok()?))
            })
            .filter(|(_, name)| !never(name))
            .collect();
        names.sort_by_cached_key(|(file, name)| (*file, name.to_lowercase()));
        let more = names.len() > NAMES_MOST;
        names.truncate(NAMES_MOST);
        let all = names.iter();
        let all: Vec<Value> = all
            .filter_map(|(_, name)| self.told(&folder.join(name), name))
            .collect();
        let up = folder.parent().filter(|up| self.has(up));
        Ok(
            json!({"path": folder.to_string_lossy(), "all": all, "more": more,
                  "up": up.map(|up| up.to_string_lossy())}),
        )
    }

    /// By name, the best first.
    pub fn find(&self, system: &dyn System, finder: Option<&Finder>, query: &Query) -> Value {
        let listed = system.search_folders();
        let listed: Vec<PathBuf> = listed.iter().filter_map(|root| truly(root)).collect();
        let found = finder.map(|finder| {
            finder.search_in(query, FOUND_MOST, &|path| {
                truly(path).is_some_and(|path| self.has(&path))
            })
        });
        let (mut all, walked): (Vec<PathBuf>, Vec<&PathBuf>) = match found {
            Some(Searched::Found(found)) => (
                found.into_iter().map(|one| one.path).collect(),
                // A disk that is not in the list.
                self.roots
                    .iter()
                    .filter(|root| !listed.iter().any(|own| root.starts_with(own)))
                    .collect(),
            ),
            _ => (Vec::new(), self.roots.iter().collect()),
        };
        all.extend(self.walk(system, &walked, query));
        let all = all.iter().take(FOUND_MOST).filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            self.told(path, name)
        });
        json!({ "all": all.collect::<Vec<_>>() })
    }

    fn walk(&self, system: &dyn System, roots: &[&PathBuf], query: &Query) -> Vec<PathBuf> {
        let start = system.now();
        let mut waits: std::collections::VecDeque<PathBuf> =
            roots.iter().map(|root| (*root).clone()).collect();
        let (mut hits, mut seen) = (Vec::new(), 0);
        while let Some(folder) = waits.pop_front() {
            if seen > WALKS_MOST || system.now().saturating_sub(start) > WALKS_FOR {
                break;
            }
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                seen += 1;
                let (Ok(kind), Ok(name)) = (entry.file_type(), entry.file_name().into_string())
                else {
                    continue;
                };
                let path = entry.path();
                if kind.is_symlink() || !self.has(&path) {
                    continue;
                }
                if query.kind.fits(&name, kind.is_dir())
                    && let Some(score) = score(&name, query)
                {
                    let changed = entry.metadata().map_or(0, |data| time(&data));
                    hits.push((score, changed, path.clone()));
                }
                if kind.is_dir() && name != "node_modules" {
                    waits.push_back(path);
                }
            }
        }
        if query.newest {
            hits.sort_by_key(|one| std::cmp::Reverse((one.1, one.0)));
        } else {
            hits.sort_by_key(|one| std::cmp::Reverse((one.0, one.1)));
        }
        hits.truncate(FOUND_MOST);
        hits.into_iter().map(|(_, _, path)| path).collect()
    }
}

/// When it was changed, in seconds since 1970.
fn time(data: &fs::Metadata) -> u64 {
    let changed = data.modified().ok();
    let since = changed.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |time| time.as_secs())
}

// ---- Names ----

/// A name that every system can keep, from one that came over the line. It
/// is a name only: never a way to another folder.
pub fn name(given: &str) -> String {
    let fine = |c: char| match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        // These make a name look like another one.
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' => '_',
        c if c.is_control() => '_',
        c => c,
    };
    let clean: String = given.chars().map(fine).collect();
    let clean = clean
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' ']);
    let (stem, ending) = match clean.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() && ending.len() <= 16 => (stem, Some(ending)),
        _ => (clean, None),
    };
    let mut stem = stem.to_owned();
    while stem.len() > 180 {
        stem.pop();
    }
    let first = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let device = ["con", "prn", "aux", "nul"].contains(&first.as_str())
        || (first.len() == 4
            && (first.starts_with("com") || first.starts_with("lpt"))
            && first.ends_with(|c: char| c.is_ascii_digit()));
    if stem.is_empty() {
        stem = "file".into();
    } else if device {
        stem.insert(0, '_');
    }
    match ending {
        Some(ending) => format!("{stem}.{ending}"),
        None => stem,
    }
}

/// "invoice (2).pdf" and so on.
pub fn numbered(name: &str, number: u32) -> String {
    match name.rsplit_once('.') {
        _ if number < 2 => name.into(),
        Some((stem, ending)) if !stem.is_empty() => format!("{stem} ({number}).{ending}"),
        _ => format!("{name} ({number})"),
    }
}

/// What may be opened there from another device: things to look at and hear.
/// Never what runs by itself.
pub fn opens(path: &Path) -> bool {
    const SHOWS: [&str; 46] = [
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "tif", "tiff", "mp4", "mkv", "mov",
        "avi", "webm", "wmv", "m4v", "mp3", "wav", "m4a", "flac", "ogg", "aac", "wma", "pdf",
        "doc", "docx", "txt", "rtf", "odt", "ods", "odp", "md", "xls", "xlsx", "csv", "ppt",
        "pptx", "pages", "numbers", "key", "psd", "ai", "indd", "blend", "epub", "log",
    ];
    let ending = path.extension().and_then(|ending| ending.to_str());
    path.is_file() && ending.is_some_and(|ending| SHOWS.contains(&&*ending.to_lowercase()))
}
