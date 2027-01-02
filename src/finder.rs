//! Find files fast, with no brain: Mikuda's own list of the names of the
//! user's files, kept in memory only and made again in the background. A
//! search goes through the list in milliseconds. Names are content, never
//! orders, and are never written down or sent anywhere.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use crate::system::System;

/// Most names kept, about 40 MB in memory.
const AT_MOST: usize = 1_500_000;
/// The list is made again when it is older than this.
const FRESH: u64 = 60 * 60;
/// Time after Mikuda starts before the first list is made.
const FIRST_WAIT: Duration = Duration::from_secs(15);
/// Most matches given back.
pub const SHOWN: usize = 5;

/// Folders whose insides are never listed: they are big, and not the user's
/// own work.
const SKIPPED: &[&str] = &[
    "node_modules",
    "__pycache__",
    "site-packages",
    "bower_components",
    "$recycle.bin",
    "system volume information",
    "appdata",
    "steamapps",
    "windowsapps",
    "epic games",
    "unreal engine",
    "windows.old",
    "$windows.~bt",
    "$windows.~ws",
];

/// The same, only right under a drive or the home folder.
const SKIPPED_AT_TOP: &[&str] = &[
    "program files",
    "program files (x86)",
    "programdata",
    "windows",
    "library",
];

/// What the user is looking for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// Each must be in the name, in small letters.
    pub words: Vec<String>,
    pub kind: Kind,
    /// The newest first, as in "my last photo".
    pub newest: bool,
}

impl Query {
    pub fn in_words(&self) -> String {
        if self.words.is_empty() {
            return self.kind.noun().to_owned();
        }
        self.words.join(" ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Any,
    Folder,
    Picture,
    Video,
    Sound,
    Pdf,
    Document,
}

impl Kind {
    fn endings(self) -> &'static [&'static str] {
        match self {
            Self::Any | Self::Folder => &[],
            Self::Picture => &[
                "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "tif", "tiff", "svg",
            ],
            Self::Video => &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v"],
            Self::Sound => &["mp3", "wav", "m4a", "flac", "ogg", "aac", "wma"],
            Self::Pdf => &["pdf"],
            Self::Document => &[
                "doc", "docx", "pdf", "txt", "rtf", "odt", "md", "xls", "xlsx", "csv", "ppt",
                "pptx",
            ],
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Self::Any => "file",
            Self::Folder => "folder",
            Self::Picture => "picture",
            Self::Video => "video",
            Self::Sound => "song",
            Self::Pdf => "PDF",
            Self::Document => "document",
        }
    }

    pub fn fits(self, name: &str, folder: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Folder => folder,
            kind => {
                !folder
                    && name.rsplit_once('.').is_some_and(|(_, ending)| {
                        kind.endings()
                            .iter()
                            .any(|known| known.eq_ignore_ascii_case(ending))
                    })
            }
        }
    }
}

/// "find my cv", "where is the file budget", "find photos of my cat", as the
/// whole request. `words` as `instant::words::words` gives them. A search
/// that does not clearly mean files is left for the web search or the brain.
pub fn asked(words: &str) -> Option<Query> {
    let mut rest = words.trim();
    for polite in [
        "hey mikuda ",
        "mikuda ",
        "please ",
        "can you ",
        "could you ",
    ] {
        rest = rest.strip_prefix(polite).unwrap_or(rest);
    }
    let rest = rest.strip_suffix(" please").unwrap_or(rest);
    // These name files themselves.
    let sure = [
        "search my files for ",
        "search my computer for ",
        "search my pc for ",
        "search files for ",
        "find in my files ",
        "find on my pc ",
        "find on my computer ",
    ];
    let (rest, sure) = match sure.iter().find_map(|verb| rest.strip_prefix(verb)) {
        Some(rest) => (rest, true),
        None => (
            [
                "find ",
                "where is ",
                "where s ",
                "wheres ",
                "locate ",
                "look for ",
                "show me where ",
            ]
            .iter()
            .find_map(|verb| rest.strip_prefix(verb))?,
            false,
        ),
    };
    let mut kind = Kind::Any;
    let mut newest = false;
    let mut marked = sure;
    let mut words = Vec::new();
    for word in rest.split(' ').filter(|word| !word.is_empty()) {
        let was = kind;
        match word {
            "my" | "file" | "files" => marked = true,
            "the" | "a" | "an" | "called" | "named" | "of" | "with" | "for" | "me" | "is"
            | "are" | "on" | "in" | "pc" | "computer" | "laptop" | "this" | "that" => {}
            "folder" | "folders" => kind = Kind::Folder,
            "photo" | "photos" | "picture" | "pictures" | "image" | "images" | "pic" | "pics" => {
                kind = Kind::Picture
            }
            "video" | "videos" | "movie" | "movies" | "clip" => kind = Kind::Video,
            "song" | "songs" | "music" | "audio" | "recording" => kind = Kind::Sound,
            "pdf" | "pdfs" => kind = Kind::Pdf,
            "document" | "documents" | "doc" | "docs" => kind = Kind::Document,
            "last" | "latest" | "newest" | "recent" => newest = true,
            word => words.push(word.to_owned()),
        }
        if kind != was {
            marked = true;
        }
    }
    // "find cats" may mean a page or the web: only file words say files.
    // A name with an ending, such as "budget.xlsx", is a file too.
    let named_file = words.iter().any(|word| {
        word.rsplit_once('.')
            .is_some_and(|(stem, ending)| !stem.is_empty() && (1..=5).contains(&ending.len()))
    });
    if !(marked || named_file) || (words.is_empty() && !(newest && kind != Kind::Any)) {
        return None;
    }
    // "where is my phone, mouse or keys": things, not files.
    if words.len() > 4 {
        return None;
    }
    Some(Query {
        words,
        kind,
        newest,
    })
}

/// One name, inside the list's one long text, so a million names stay small.
struct Item {
    start: u32,
    len: u16,
    folder: u32,
    /// Seconds since 1970.
    changed: u32,
    is_folder: bool,
}

#[derive(Default)]
struct List {
    folders: Vec<PathBuf>,
    names: String,
    items: Vec<Item>,
    /// When it was made, in seconds since 1970. None before the first.
    made: Option<u64>,
}

impl List {
    fn name(&self, item: &Item) -> &str {
        let start = item.start as usize;
        &self.names[start..start + usize::from(item.len)]
    }

    fn push(&mut self, folder: u32, name: &str, changed: u32, is_folder: bool) -> bool {
        let (Ok(start), Ok(len)) = (u32::try_from(self.names.len()), u16::try_from(name.len()))
        else {
            return false;
        };
        self.names.push_str(name);
        self.items.push(Item {
            start,
            len,
            folder,
            changed,
            is_folder,
        });
        true
    }

    /// Add another list after this one, while there is room.
    fn join(&mut self, other: Self) {
        let first = self.folders.len() as u32;
        for item in &other.items {
            if self.items.len() >= AT_MOST {
                break;
            }
            self.push(
                first + item.folder,
                other.name(item),
                item.changed,
                item.is_folder,
            );
        }
        self.folders.extend(other.folders);
    }
}

/// A match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub folder: bool,
}

#[derive(Default)]
pub struct Finder {
    list: Mutex<List>,
    making: AtomicBool,
}

/// What a search gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Searched {
    /// The list is still being made for the first time.
    NotYet,
    Found(Vec<Found>),
}

fn changed(path: &fs::Metadata) -> u32 {
    path.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| u32::try_from(time.as_secs()).unwrap_or(u32::MAX))
}

/// Whether the insides of this folder are left out.
fn skipped(path: &Path, name: &str, top: bool, guarded: &[String]) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with('.')
        || SKIPPED.contains(&lower.as_str())
        || (top && SKIPPED_AT_TOP.contains(&lower.as_str()))
        // Where Epic's launcher puts Unreal Engine: "UE_5.4" and the like.
        || (top && lower.starts_with("ue_"))
        // Build tools mark their caches so (Rust's `target` and others).
        || path.join("CACHEDIR.TAG").exists()
        || guarded.contains(&path.to_string_lossy().to_lowercase())
}

/// Every name under one folder, nearest first, links not followed.
fn make(root: &Path, guarded: &[String], stop: &(dyn Fn() -> bool + Sync)) -> List {
    let mut list = List::default();
    let mut waiting = VecDeque::from([(root.to_owned(), true)]);
    while let Some((folder, top)) = waiting.pop_front() {
        if stop() || list.items.len() >= AT_MOST {
            break;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let Ok(number) = u32::try_from(list.folders.len()) else {
            break;
        };
        list.folders.push(folder);
        for entry in entries.filter_map(Result::ok) {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if kind.is_dir() && skipped(&path, &name, top, guarded) {
                continue;
            }
            let changed = entry.metadata().map_or(0, |data| changed(&data));
            if !list.push(number, &name, changed, kind.is_dir()) {
                return list;
            }
            if kind.is_dir() {
                waiting.push_back((path, false));
            }
        }
    }
    list
}

/// Every name under these folders: each made at the same time, as they may
/// be on different disks, and joined in this order, so the first always fits.
fn make_all(roots: &[PathBuf], guarded: &[PathBuf], stop: &(dyn Fn() -> bool + Sync)) -> List {
    let guarded: Vec<String> = guarded
        .iter()
        .map(|folder| folder.to_string_lossy().to_lowercase())
        .collect();
    let lists: Vec<List> = std::thread::scope(|scope| {
        let making: Vec<_> = roots
            .iter()
            .map(|root| scope.spawn(|| make(root, &guarded, stop)))
            .collect();
        making
            .into_iter()
            .map(|one| one.join().unwrap_or_default())
            .collect()
    });
    let mut all = List::default();
    for list in lists {
        all.join(list);
    }
    all
}

/// `word` in small letters is in `name`, whatever the case of the name.
fn has(name: &str, word: &str) -> bool {
    if word.is_ascii() {
        let (name, word) = (name.as_bytes(), word.as_bytes());
        word.is_empty()
            || name
                .windows(word.len())
                .any(|part| part.eq_ignore_ascii_case(word))
    } else {
        name.to_lowercase().contains(word)
    }
}

/// How well a name fits: higher is better. None if it does not.
pub fn score(name: &str, query: &Query) -> Option<u32> {
    if !query.words.iter().all(|word| has(name, word)) {
        return None;
    }
    let lower = name.to_lowercase();
    let stem = lower
        .rsplit_once('.')
        .map_or(lower.as_str(), |(stem, _)| stem);
    let joined = query.words.join(" ");
    let mut score = 0;
    if stem == joined || lower == joined {
        score += 1000;
    } else if query
        .words
        .first()
        .is_some_and(|first| lower.starts_with(first.as_str()))
    {
        score += 500;
    }
    // Each word as a whole word, not inside another.
    let whole = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| query.words.iter().any(|word| word == part))
        .count();
    score += 100 * whole as u32;
    // Shorter names that fit are closer.
    score += 100u32.saturating_sub(lower.chars().count() as u32);
    Some(score)
}

impl Finder {
    fn lock(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Make the list again, unless it is being made. Slow: call it beside.
    pub fn refresh(&self, system: &dyn System, stop: &(dyn Fn() -> bool + Sync)) {
        if self.making.swap(true, Ordering::Relaxed) {
            return;
        }
        let roots = system.search_folders();
        let mut list = make_all(&roots, &system.guarded_folders(), stop);
        list.made = Some(system.calendar());
        if !stop() {
            *self.lock() = list;
        }
        self.making.store(false, Ordering::Relaxed);
    }

    /// Whether the list should be made again.
    pub fn stale(&self, now: u64) -> bool {
        self.lock()
            .made
            .is_none_or(|made| now.saturating_sub(made) >= FRESH)
    }

    /// The best matches, best first, only those still there.
    pub fn search(&self, query: &Query) -> Searched {
        self.search_in(query, SHOWN, &|path| path.exists())
    }

    /// The same, only those that `fits` says yes to.
    pub fn search_in(&self, query: &Query, most: usize, fits: &dyn Fn(&Path) -> bool) -> Searched {
        let list = self.lock();
        if list.made.is_none() {
            return Searched::NotYet;
        }
        let mut hits: Vec<(u32, u32, &Item)> = list
            .items
            .iter()
            .filter(|item| query.kind.fits(list.name(item), item.is_folder))
            .filter_map(|item| Some((score(list.name(item), query)?, item.changed, item)))
            .collect();
        if query.newest {
            hits.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        } else {
            hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        }
        let found = hits
            .iter()
            .map(|(_, _, item)| Found {
                path: list.folders[item.folder as usize].join(list.name(item)),
                folder: item.is_folder,
            })
            .filter(|found| fits(&found.path))
            .take(most)
            .collect::<Vec<_>>();
        Searched::Found(found)
    }
}

/// Make the list soon after Mikuda starts, and again when it is old, until
/// `over`.
pub fn keep_fresh(system: Arc<dyn System>, finder: Arc<Finder>, over: Arc<AtomicBool>) {
    let stop = || over.load(Ordering::Relaxed);
    let mut waited = Duration::ZERO;
    while waited < FIRST_WAIT {
        if stop() {
            return;
        }
        system.sleep(Duration::from_secs(1));
        waited += Duration::from_secs(1);
    }
    while !stop() {
        if finder.stale(system.calendar()) {
            finder.refresh(&*system, &stop);
        }
        system.sleep(Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests;
