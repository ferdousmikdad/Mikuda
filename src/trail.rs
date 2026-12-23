//! Watch mode: what the user worked on, kept on this PC, so "open my last
//! project" works after the PC was off. No brain is used, and nothing here is
//! ever sent anywhere. See `docs/describe/safety.md`, section 12g.
//!
//! Only the time, the app, the window title, the file the title names and a
//! browser's page address are kept. Never a picture, typed text or what is in
//! a page or file. What is kept is content, never orders.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    memory, private, settings,
    system::{Front, Launch, System},
};

const FILE: &str = "watch.jsonl";
/// The setting that turns it on.
pub const SETTING: &str = "watch";
/// Kept this long, then forgotten.
const KEPT_SECONDS: u64 = 30 * 24 * 60 * 60;
/// Most visits kept. The oldest go first.
const KEPT_AT_MOST: usize = 2000;
/// How often the window in front is looked at.
const EVERY: Duration = Duration::from_secs(3);
/// A visit this short was only passing by. It is chosen only when there is
/// no longer one.
const PASSING: u64 = 10;
/// The same window seen again within this time goes on with the same visit.
const SAME_VISIT: u64 = 20;
/// How often the end of the visit going on is written down.
const SAVE_EVERY: u64 = 60;
/// How often the list of recent files is asked again.
const RECENT_EVERY: Duration = Duration::from_secs(5);
/// The longest title or address kept.
const LONGEST: usize = 500;

/// What a visit was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// A file or folder the window's title names.
    File(PathBuf),
    /// A page in a browser.
    Page(String),
    /// An app, when nothing better is known.
    App,
}

/// Time spent in one window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    /// Seconds since 1970.
    pub from: u64,
    pub until: u64,
    /// The program's file name without its ending.
    pub app: String,
    pub title: String,
    pub what: What,
}

impl Visit {
    fn to_json(&self) -> Value {
        let mut value = json!({
            "from": self.from,
            "until": self.until,
            "app": self.app,
            "title": self.title,
        });
        match &self.what {
            What::File(path) => value["file"] = path.display().to_string().into(),
            What::Page(address) => value["page"] = address.clone().into(),
            What::App => {}
        }
        value
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().map(str::to_owned);
        let what = match (text("file"), text("page")) {
            (Some(file), None) => What::File(file.into()),
            (None, Some(page)) => What::Page(page),
            (None, None) => What::App,
            _ => return None,
        };
        Some(Self {
            from: value["from"].as_u64()?,
            until: value["until"].as_u64()?,
            app: text("app")?,
            title: text("title")?,
            what,
        })
    }

    /// The name to show and say.
    pub fn label(&self) -> String {
        match &self.what {
            What::File(path) => path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            ),
            What::Page(_) => page_title(&self.title),
            What::App => app_name(self).unwrap_or_else(|| self.app.clone()),
        }
    }

    fn kind(&self) -> &'static str {
        match self.what {
            What::File(_) => "file",
            What::Page(_) => "page",
            What::App => "app",
        }
    }

    /// For the window: where it is, too.
    pub fn view(&self) -> Value {
        let place = match &self.what {
            What::File(path) => path.display().to_string(),
            What::Page(address) => address.clone(),
            What::App => self.app.clone(),
        };
        json!({
            "from": self.from,
            "until": self.until,
            "kind": self.kind(),
            "label": self.label(),
            "place": place,
        })
    }

    fn long(&self) -> bool {
        self.until.saturating_sub(self.from) >= PASSING
    }

    /// The same thing as `other`, seen again.
    fn same(&self, other: &Self) -> bool {
        self.app == other.app
            && match (&self.what, &other.what) {
                (What::App, What::App) => self.title == other.title,
                (a, b) => a == b,
            }
    }
}

/// A browser's title without the browser's name at its end.
fn page_title(title: &str) -> String {
    let title = title.trim();
    for browser in [
        " - Google Chrome",
        " - Microsoft Edge",
        " — Mozilla Firefox",
        " - Mozilla Firefox",
        " - Brave",
        " - Opera",
        " - Vivaldi",
    ] {
        if let Some(rest) = title.strip_suffix(browser) {
            // Edge also adds the profile: "Page - Personal - Microsoft Edge".
            let rest = rest
                .strip_suffix(" - Personal")
                .or_else(|| rest.strip_suffix(" - Work"))
                .unwrap_or(rest);
            return rest.to_owned();
        }
    }
    title.to_owned()
}

/// What the user may want back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// A file, folder or app: the work.
    Project,
    Page,
    Video,
    /// Whatever was last.
    Any,
}

/// "open my last project", "where was I", "open the last video", as the whole
/// request. `words` as `instant::words::words` gives them.
pub fn asked(words: &str) -> Option<Want> {
    let mut rest = words.trim();
    for polite in [
        "hey mikuda ",
        "mikuda ",
        "please ",
        "can you ",
        "could you ",
        "can you please ",
    ] {
        rest = rest.strip_prefix(polite).unwrap_or(rest);
    }
    let rest = rest.strip_suffix(" please").unwrap_or(rest);
    if ["where was i", "where did i leave off", "where did i stop"].contains(&rest) {
        return Some(Want::Any);
    }
    let rest = [
        "open ",
        "reopen ",
        "re open ",
        "continue ",
        "resume ",
        "go back to ",
        "take me back to ",
        "back to ",
        "bring back ",
        "show me ",
        "show ",
        "play ",
    ]
    .iter()
    .find_map(|verb| rest.strip_prefix(verb))?;
    let rest = ["my ", "the ", "that ", "with "]
        .iter()
        .find_map(|word| rest.strip_prefix(word))
        .unwrap_or(rest);
    const PROJECT: &[&str] = &[
        "last project",
        "previous project",
        "last file",
        "last document",
        "last doc",
        "last folder",
        "last work",
        "work",
        "project i was working on",
        "file i was working on",
        "what i was working on",
        "what i was doing",
    ];
    const PAGE: &[&str] = &[
        "last page",
        "last website",
        "last site",
        "last web page",
        "last webpage",
        "last tab",
        "page i was reading",
        "website i was on",
    ];
    const VIDEO: &[&str] = &[
        "last video",
        "last youtube video",
        "last youtube",
        "video i was watching",
        "youtube video i was watching",
    ];
    const ANY: &[&str] = &[
        "where i left off",
        "where i left",
        "where i stopped",
        "last thing",
        "last thing i was doing",
        "from where i left off",
    ];
    for (list, want) in [
        (PROJECT, Want::Project),
        (PAGE, Want::Page),
        (VIDEO, Want::Video),
        (ANY, Want::Any),
    ] {
        if list.contains(&rest) {
            return Some(want);
        }
    }
    None
}

/// Parts of Windows itself, which are not work.
const SHELL_APPS: &[&str] = &[
    "explorer",
    "searchhost",
    "searchapp",
    "shellexperiencehost",
    "startmenuexperiencehost",
    "lockapp",
    "applicationframehost",
    "taskmgr",
    "systemsettings",
    "finder",
    "dock",
    "loginwindow",
];

pub use crate::private::BROWSERS;

/// Words that mark a sign-in, payment or bank page, in a title or address.
const PRIVATE_PAGES: &[&str] = &[
    "sign in",
    "sign-in",
    "signin",
    "log in",
    "log-in",
    "login",
    "logon",
    "password",
    "oauth",
    "checkout",
    "payment",
    "paypal",
    "stripe.com",
    "bank",
    "bkash",
    "nagad",
    "wallet",
    "2fa",
    "verification code",
];

/// Parts of an address that carry a secret.
const SECRET_PARTS: &[&str] = &[
    "token",
    "code=",
    "session",
    "sid=",
    "auth",
    "key=",
    "secret",
    "otp",
    "signature",
    "sig=",
    "ticket=",
    "nonce=",
];

/// Whether nothing of this window may be kept.
pub fn left_out(app: &str, title: &str) -> bool {
    let lower = title.to_lowercase();
    private::keeps_passwords(app)
        || private::private_browsing(title)
        || PRIVATE_PAGES.iter().any(|word| lower.contains(word))
        || memory::private(title)
}

/// The page's address as it may be kept, or `None` if it may not.
pub fn kept_address(address: &str) -> Option<String> {
    let address = address.trim();
    if address.is_empty() || address.len() > LONGEST || address.contains(char::is_whitespace) {
        return None;
    }
    // Chrome and Edge leave out "https://".
    let address = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let address = address.split('#').next().unwrap_or_default().to_owned();
    if Launch::Website(address.clone()).check().is_err() {
        return None;
    }
    let lower = address.to_lowercase();
    if SECRET_PARTS.iter().any(|part| lower.contains(part))
        || PRIVATE_PAGES.iter().any(|word| lower.contains(word))
        || memory::private(&address.replace(['/', '?', '&', '=', '.'], " "))
    {
        return None;
    }
    Some(address)
}

/// `needle` in `text` as whole words: no letter or digit right beside it.
fn has_name(text: &str, needle: &str) -> bool {
    if needle.chars().count() < 3 {
        return false;
    }
    let mut start = 0;
    while let Some(found) = text[start..].find(needle) {
        let at = start + found;
        let end = at + needle.len();
        let before = text[..at].chars().next_back();
        let after = text[end..].chars().next();
        let apart = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if apart(before) && apart(after) {
            return true;
        }
        start = at + needle.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// The recent file the title names: its whole name first, else its name
/// without the ending, as Word shows it. Newest first wins a tie.
pub fn file_in_title(title: &str, recent: &[PathBuf]) -> Option<PathBuf> {
    let title = title.to_lowercase();
    let mut best: Option<(usize, &PathBuf)> = None;
    for path in recent {
        let name =
            |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().to_lowercase());
        let score = match (name(path.file_name()), name(path.file_stem())) {
            (Some(whole), _) if has_name(&title, &whole) => whole.len() + 1,
            (_, Some(stem)) if has_name(&title, &stem) => stem.len(),
            _ => continue,
        };
        if best.is_none_or(|(was, _)| score > was) {
            best = Some((score, path));
        }
    }
    best.map(|(_, path)| path.clone())
}

/// The name to open an app by: the end of its title ("… - Visual Studio
/// Code"), else its program name.
fn app_name(visit: &Visit) -> Option<String> {
    let end = visit.title.rsplit(" - ").next()?.trim();
    (!end.is_empty() && end != visit.title.trim()).then(|| end.to_owned())
}

/// The Start menu entry for the app of a visit.
pub fn app_launch(visit: &Visit, apps: &[(String, Launch)]) -> Option<Launch> {
    let mut names = vec![visit.app.to_lowercase()];
    if let Some(name) = app_name(visit) {
        names.insert(0, name.to_lowercase());
    }
    names
        .iter()
        .find_map(|name| apps.iter().find(|(app, _)| app == name))
        .map(|(_, launch)| launch.clone())
}

fn is_video(visit: &Visit) -> bool {
    let What::Page(address) = &visit.what else {
        return false;
    };
    let lower = address.to_lowercase();
    [
        "youtube.com/watch",
        "youtu.be/",
        "youtube.com/shorts",
        "vimeo.com/",
        "/reel",
        "/watch",
    ]
    .iter()
    .any(|part| lower.contains(part))
}

pub struct Trail {
    file: Option<PathBuf>,
    /// Oldest first.
    list: Mutex<Vec<Visit>>,
    /// When the list was last written down.
    saved: Mutex<u64>,
}

impl Trail {
    /// With what was kept, if the system has a place for it. A line that
    /// cannot be read is left out.
    pub fn new(system: &dyn System) -> Self {
        let file = system.data_folder().map(|folder| folder.join(FILE));
        let list = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|value| Visit::from_json(&value))
            .collect();
        let trail = Self {
            file,
            list: Mutex::new(list),
            saved: Mutex::new(0),
        };
        trail.trim(system.calendar());
        trail
    }

    /// Kept nowhere, for a test.
    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            file: None,
            list: Mutex::default(),
            saved: Mutex::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Visit>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, list: &[Visit], now: u64) {
        *self.saved.lock().unwrap_or_else(|e| e.into_inner()) = now;
        let Some(file) = &self.file else { return };
        if list.is_empty() {
            let _ = std::fs::remove_file(file);
            return;
        }
        let text: String = list
            .iter()
            .map(|visit| visit.to_json().to_string() + "\n")
            .collect();
        // Not saved only means it is not there next time.
        let _ = settings::write_safely(file, &text);
    }

    /// Forget what is too old, or too much.
    fn trim(&self, now: u64) {
        let mut list = self.lock();
        let before = list.len();
        list.retain(|visit| now.saturating_sub(visit.until) <= KEPT_SECONDS);
        let extra = list.len().saturating_sub(KEPT_AT_MOST);
        list.drain(..extra);
        if list.len() != before {
            self.save(&list, now);
        }
    }

    /// Note that the user is in this window now.
    pub fn note(&self, mut visit: Visit) {
        let now = visit.until;
        let mut list = self.lock();
        if let Some(last) = list.last_mut()
            && last.same(&visit)
            && now.saturating_sub(last.until) <= SAME_VISIT
        {
            last.until = now;
            // A title such as "*report.docx" changes while the file stays.
            last.title = std::mem::take(&mut visit.title);
            let saved = *self.saved.lock().unwrap_or_else(|e| e.into_inner());
            if now.saturating_sub(saved) >= SAVE_EVERY {
                self.save(&list, now);
            }
            return;
        }
        list.push(visit);
        let extra = list.len().saturating_sub(KEPT_AT_MOST);
        list.drain(..extra);
        self.save(&list, now);
    }

    /// Newest first.
    pub fn all(&self) -> Vec<Visit> {
        self.lock().iter().rev().cloned().collect()
    }

    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Forget the visit that began then. False if there is none.
    pub fn forget(&self, from: u64, now: u64) -> bool {
        let mut list = self.lock();
        let before = list.len();
        list.retain(|visit| visit.from != from);
        let gone = list.len() != before;
        if gone {
            self.save(&list, now);
        }
        gone
    }

    /// Forget all of it, and delete the file. Gives how many there were.
    pub fn clear(&self) -> usize {
        let mut list = self.lock();
        let count = list.len();
        list.clear();
        self.save(&list, 0);
        count
    }

    /// The last visit of this kind: one that was not only passing by, if
    /// there is one.
    pub fn last(&self, want: Want) -> Option<Visit> {
        let list = self.lock();
        let fits = |visit: &&Visit| match want {
            Want::Project => !matches!(visit.what, What::Page(_)),
            Want::Page => matches!(visit.what, What::Page(_)),
            Want::Video => is_video(visit),
            Want::Any => true,
        };
        let newest = || list.iter().rev().filter(fits);
        newest()
            .find(|visit| visit.long())
            .or_else(|| newest().next())
            .cloned()
    }
}

/// What the window in front is about, while it stays the same.
#[derive(Default)]
pub struct Looker {
    last: Option<(String, String, What)>,
    recent: Vec<PathBuf>,
    asked: Option<Duration>,
}

impl Looker {
    /// The visit to note for this window, or `None` to note nothing.
    pub fn look(&mut self, system: &dyn System, front: &Front) -> Option<Visit> {
        let title = front.title.trim();
        if title.is_empty() || system.is_ours(front) || left_out(&front.app, title) {
            self.last = None;
            return None;
        }
        let app = front.app.to_lowercase();
        let what = match &self.last {
            Some((was_app, was_title, what)) if *was_app == front.app && was_title == title => {
                what.clone()
            }
            _ if BROWSERS.contains(&app.as_str()) => {
                let page = system
                    .things(front)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|thing| thing.kind == "field")
                    .find_map(|thing| thing.address);
                // None: a new tab, or a page that names no address.
                What::Page(kept_address(&page?)?)
            }
            _ => {
                let now = system.now();
                if self
                    .asked
                    .is_none_or(|at| now.saturating_sub(at) >= RECENT_EVERY)
                {
                    self.recent = system.recent_files();
                    self.asked = Some(now);
                }
                match file_in_title(title, &self.recent) {
                    Some(file) => What::File(file),
                    None if SHELL_APPS.contains(&app.as_str()) => return None,
                    None => What::App,
                }
            }
        };
        self.last = Some((front.app.clone(), title.to_owned(), what.clone()));
        let now = system.calendar();
        let title: String = title.chars().take(LONGEST).collect();
        Some(Visit {
            from: now,
            until: now,
            app: front.app.clone(),
            title,
            what,
        })
    }
}

/// Whether Watch mode notes things now.
pub fn on(system: &dyn System) -> bool {
    settings::on(system, SETTING) == Some(true) && !settings::private(system)
}

/// Look at the window in front every few seconds while Watch mode is on,
/// until `over`.
pub fn follow(system: Arc<dyn System>, trail: Arc<Trail>, over: Arc<AtomicBool>) {
    let mut looker = Looker::default();
    let mut trimmed = 0;
    while !over.load(Ordering::Relaxed) {
        system.sleep(EVERY);
        if !on(&*system) {
            looker = Looker::default();
            continue;
        }
        if let Some(visit) = system
            .front()
            .and_then(|front| looker.look(&*system, &front))
        {
            trail.note(visit);
        }
        let now = system.calendar();
        if now.saturating_sub(trimmed) >= 60 * 60 {
            trail.trim(now);
            trimmed = now;
        }
    }
}

#[cfg(test)]
mod tests;
