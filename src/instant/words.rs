//! Understanding commands that need no model: open, switch to, minimize, close,
//! search, scroll, shortcuts and typing.
//!
//! This only says what was asked for. Doing it goes through the same checks,
//! confirmation and takeover rules as anything a model asks for. A phrase that
//! is not clearly one of these goes to the model.
use super::files;
use crate::{
    act::Action,
    system::{Launch, Media, OpenWindow, Volume, WindowAction},
};

pub const SCROLL_STEPS: i32 = 5;

const SITES: &[(&str, &str)] = &[
    ("youtube", "https://youtube.com"),
    ("google", "https://google.com"),
    ("gmail", "https://mail.google.com"),
    ("github", "https://github.com"),
    ("wikipedia", "https://wikipedia.org"),
    ("facebook", "https://facebook.com"),
    ("messenger", "https://messenger.com"),
    ("instagram", "https://instagram.com"),
    ("whatsapp", "https://web.whatsapp.com"),
    ("linkedin", "https://linkedin.com"),
    ("twitter", "https://x.com"),
    ("reddit", "https://reddit.com"),
    ("tiktok", "https://tiktok.com"),
    ("pinterest", "https://pinterest.com"),
    ("dribbble", "https://dribbble.com"),
    ("dribble", "https://dribbble.com"),
    ("behance", "https://behance.net"),
    ("canva", "https://canva.com"),
    ("netflix", "https://netflix.com"),
    ("amazon", "https://amazon.com"),
    ("chatgpt", "https://chatgpt.com"),
    ("stack overflow", "https://stackoverflow.com"),
    ("google maps", "https://maps.google.com"),
    ("google drive", "https://drive.google.com"),
    ("google docs", "https://docs.google.com"),
    ("google sheets", "https://sheets.google.com"),
    ("google translate", "https://translate.google.com"),
];
const ALIASES: &[(&str, &str)] = &[
    ("chrome browser", "google chrome"),
    ("chrom", "google chrome"),
    ("crome", "google chrome"),
    // How Whisper has been heard to spell "Figma".
    ("fema", "figma"),
    ("female", "figma"),
    ("sigma", "figma"),
    ("fig ma", "figma"),
    ("chrome", "google chrome"),
    ("edge", "microsoft edge"),
    ("calc", "calculator"),
    ("vs code", "visual studio code"),
    ("vscode", "visual studio code"),
    ("windows settings", "settings"),
];
/// Endings that make a single word a website rather than, say, a file name.
const DOMAINS: &[&str] = &[
    "com", "org", "net", "io", "dev", "app", "ai", "co", "bd", "edu", "gov", "uk", "in", "de",
    "fr", "ca", "au", "eu", "tv", "me", "info", "xyz", "shop", "store", "design", "studio",
];
/// Phrase, then the keys. `mod` is Ctrl, or Command on macOS.
const SHORTCUTS: &[(&str, &str)] = &[
    ("copy", "mod+c"),
    ("paste", "mod+v"),
    ("cut", "mod+x"),
    ("undo", "mod+z"),
    ("redo", "mod+y"),
    ("select all", "mod+a"),
    ("save", "mod+s"),
    ("new tab", "mod+t"),
    ("close tab", "mod+w"),
    ("reopen tab", "mod+shift+t"),
    ("next tab", "mod+tab"),
    ("previous tab", "mod+shift+tab"),
    ("refresh", "f5"),
    ("reload", "f5"),
    ("go back", "alt+left"),
    ("go forward", "alt+right"),
    ("zoom in", "mod+="),
    ("zoom out", "mod+-"),
    ("show desktop", "win+d"),
    ("switch window", "alt+tab"),
];
/// Other ways to say a shortcut or a short command.
const ALSO: &[(&[&str], &str)] = &[
    (
        &[
            "open a new tab",
            "open new tab",
            "open another tab",
            "a new tab",
        ],
        "new tab",
    ),
    (
        &[
            "close this tab",
            "close the tab",
            "close current tab",
            "close the current tab",
        ],
        "close tab",
    ),
    (
        &[
            "reopen the tab",
            "reopen closed tab",
            "reopen the closed tab",
            "open the closed tab",
            "reopen the last tab",
            "open the last closed tab",
        ],
        "reopen tab",
    ),
    (&["go to the next tab", "go to next tab"], "next tab"),
    (
        &["go to the previous tab", "go to previous tab"],
        "previous tab",
    ),
    (
        &[
            "refresh the page",
            "refresh this page",
            "refresh page",
            "refresh this",
            "reload the page",
            "reload this page",
            "reload page",
        ],
        "refresh",
    ),
    (&["copy this", "copy it", "copy that"], "copy"),
    (
        &["paste it", "paste this", "paste here", "paste it here"],
        "paste",
    ),
    (
        &["save this", "save it", "save the file", "save this file"],
        "save",
    ),
    (&["undo that", "undo this", "undo it"], "undo"),
    (&["redo that", "redo this", "redo it"], "redo"),
    (&["show the desktop", "show me the desktop"], "show desktop"),
    (
        &[
            "scroll down a little",
            "scroll down a bit",
            "scroll down more",
            "scroll more",
        ],
        "scroll down",
    ),
    (
        &["scroll up a little", "scroll up a bit", "scroll up more"],
        "scroll up",
    ),
    (&["zoom in a little", "zoom in more"], "zoom in"),
    (&["zoom out a little", "zoom out more"], "zoom out"),
];

/// The short command for one of the other ways to say it.
fn usual(words: &str) -> &str {
    ALSO.iter()
        .find(|(said, _)| said.contains(&words))
        .map_or(words, |(_, short)| short)
}

const KEYS: &[&str] = &[
    "ctrl",
    "cmd",
    "alt",
    "shift",
    "win",
    "enter",
    "tab",
    "esc",
    "escape",
    "space",
    "up",
    "down",
    "left",
    "right",
    "pageup",
    "pagedown",
    "home",
    "end",
    "delete",
    "backspace",
];

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Positive scrolls up.
    Scroll(i32),
    /// One combination, such as `ctrl+shift+t`.
    Keys(String),
    Type(String),
    /// Something to do to a window that is already open.
    Window {
        action: WindowAction,
        id: String,
        label: String,
        /// It was in front already, so the answer says so.
        already: bool,
    },
    /// Only an answer: there is nothing to do.
    Say(String),
    /// Work on files, planned once the selection has been read.
    File(files::Ask),
    Quit {
        ids: Vec<String>,
        label: String,
    },
    Open {
        launch: Launch,
        label: String,
    },
    /// Again and again, with no model: see `repeat`.
    Repeat(super::repeat::Repeat),
    /// Go on with the repeat the user's hand paused.
    Continue,
    /// Open a file Watch mode noted: see `trail`.
    Reopen {
        path: std::path::PathBuf,
        label: String,
    },
    /// Find a file by its name: see `finder`.
    Find(crate::finder::Query),
    /// To another screen: a full-screen app or a desktop.
    Screen(Side),
    /// The sound of the computer.
    Sound(Volume),
    /// The song another app plays.
    Song(Media),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Next,
    Previous,
    /// The screen the user was on before Mikuda went to another.
    Back,
}

/// The user's own place, as they call it.
const MY_SCREEN: &[&str] = &[
    "this screen",
    "my screen",
    "the screen",
    "that screen",
    "the same screen",
    "this window",
    "my window",
    "this app",
    "where i was",
];
const BACK_TO: &[&str] = &[
    "back to ",
    "go back to ",
    "come back to ",
    "bring me back to ",
    "take me back to ",
    "return to ",
    "switch back to ",
];

fn side(words: &str) -> Option<Side> {
    let there = ["go to ", "switch to ", "move to ", "swipe to ", "show "]
        .iter()
        .find_map(|verb| words.strip_prefix(verb))
        .unwrap_or(words);
    let there = ["the ", "my "]
        .iter()
        .find_map(|the| there.strip_prefix(the))
        .unwrap_or(there);
    match there {
        "next screen"
        | "next desktop"
        | "next space"
        | "screen on the right"
        | "right screen"
        | "next full screen"
        | "switch screen"
        | "change screen"
        | "swipe left" => {
            return Some(Side::Next);
        }
        "previous screen" | "previous desktop" | "previous space" | "screen on the left"
        | "left screen" | "swipe right" => return Some(Side::Previous),
        _ => {}
    }
    let mine = words == "come back"
        || words == "come back here"
        || BACK_TO
            .iter()
            .filter_map(|back| words.strip_prefix(back))
            .any(|place| MY_SCREEN.contains(&place));
    mine.then_some(Side::Back)
}

/// "Do this and come back to my screen": the request without its end, when
/// it asks to come back to where the user is, in `app`.
pub fn then_back(request: &str, app: &str) -> Option<String> {
    if super::bangla::is_bangla(request) {
        return super::bangla::then_back(request);
    }
    let spoken: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = spoken
        .iter()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .collect();
    let at = plain
        .iter()
        .rposition(|word| word == "and" || word == "then")?;
    let end = plain[at + 1..].join(" ");
    let end = end.strip_prefix("then ").unwrap_or(&end);
    let end = end.strip_suffix(" please").unwrap_or(end);
    let here = [
        "come back",
        "come back here",
        "back here",
        "go back here",
        "return here",
    ]
    .contains(&end)
        || BACK_TO
            .iter()
            .filter_map(|back| end.strip_prefix(back))
            .any(|place| MY_SCREEN.contains(&place) || crate::learn::is_named(app, place));
    // "And then": both words go.
    let at = if at > 0 && plain[at - 1] == "and" {
        at - 1
    } else {
        at
    };
    let task = spoken[..at].join(" ");
    let task = task.trim_end_matches([',', '.', ';']).trim();
    (here && !task.is_empty()).then(|| task.to_owned())
}

impl Command {
    /// Whether this acts on whichever window has the keyboard.
    pub fn needs_window(&self) -> bool {
        match self {
            Self::Scroll(_) | Self::Type(_) | Self::Repeat(_) | Self::Continue => true,
            Self::Keys(keys) => keys != "alt+tab" && keys != "win+d",
            _ => false,
        }
    }

    /// Whether this uses the screen, the mouse or the keyboard.
    pub fn acts(&self) -> bool {
        !matches!(self, Self::Say(_))
    }
}

/// What is around when a request is read.
pub struct Around<'a> {
    /// Apps in the Start menu, by their name in small letters.
    pub apps: &'a [(String, Launch)],
    pub windows: &'a [OpenWindow],
    /// Ctrl, or Command on a Mac.
    pub main_key: &'a str,
    pub can_undo: bool,
    /// A repeat was paused by the user's hand, and "continue" goes on with it.
    pub can_continue: bool,
    /// No window in front means the Desktop is, where files can be selected.
    pub desktop: bool,
}

fn keys(chord: &str, main: &str) -> String {
    if main == "cmd" {
        let mac = match chord {
            "mod+y" => "cmd+shift+z",
            "mod+tab" => "ctrl+tab",
            "mod+shift+tab" => "ctrl+shift+tab",
            "f5" => "cmd+r",
            "alt+left" => "cmd+[",
            "alt+right" => "cmd+]",
            "win+d" => "f11",
            "alt+tab" => "cmd+tab",
            _ => "",
        };
        if !mac.is_empty() {
            return mac.into();
        }
    }
    chord.replace("mod", main)
}

/// "control s", "ctrl plus s" and "command s" as `ctrl+s` and `cmd+s`.
fn chord(said: &str, main: &str) -> String {
    let said = said
        .replace(" plus ", "+")
        .replace("page up", "pageup")
        .replace("page down", "pagedown")
        .replace("space bar", "space")
        .replace("spacebar", "space")
        .replace(" key", "")
        .replace(" arrow", "")
        .replace([' ', '-'], "+");
    said.split('+')
        .filter(|key| !key.is_empty())
        .map(|key| match key {
            "control" => "ctrl",
            // Another system has no such key.
            "command" | "cmd" => main,
            "option" => "alt",
            "windows" => "win",
            "return" => "enter",
            key => key,
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn pressed(chord: &str) -> Option<String> {
    let parts: Vec<String> = chord.split('+').map(|k| k.trim().to_owned()).collect();
    let known = |key: &String| {
        KEYS.contains(&key.as_str())
            || (key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric())
            || key
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (1..=12).contains(&n))
    };
    parts.iter().all(known).then(|| parts.join("+"))
}

/// The text to type, unless it reads like a longer request.
fn literal(text: &str) -> Option<&str> {
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return (!inner.is_empty()).then_some(inner);
        }
    }
    let lower = format!("{} ", text.to_lowercase());
    let vague = [
        "in ", "into ", "on ", "of ", "a ", "an ", "the ", "my ", "out ", "it ", "this ", "that ",
    ];
    let joined = [" and ", " then ", " in ", " into "];
    (!text.is_empty()
        && !vague.iter().any(|word| lower.starts_with(word))
        && !joined.iter().any(|word| lower.contains(word)))
    .then_some(text)
}

fn website(name: &str) -> Option<String> {
    // A page a developer runs on this computer.
    if let Some(port) = name
        .strip_prefix("localhost ")
        .or_else(|| name.strip_prefix("localhost:"))
        .map(|port| port.trim_start_matches("port "))
    {
        return port
            .parse::<u16>()
            .ok()
            .map(|port| format!("http://localhost:{port}"));
    }
    let name = name.strip_prefix("https://").unwrap_or(name);
    // An address without its lock stays as it was said.
    let (start, name) = match name.strip_prefix("http://") {
        Some(rest) => ("http", rest),
        None => ("https", name),
    };
    let name = &name.replace(" dot ", ".").replace(" slash ", "/");
    let host = name.split('/').next()?;
    let (rest, ending) = host.rsplit_once('.')?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._/".contains(c);
    (!rest.is_empty() && DOMAINS.contains(&ending) && name.chars().all(plain))
        .then(|| format!("{start}://{name}"))
}

/// Lowercase letters and digits with single spaces. Edge puts invisible
/// characters in its titles.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| c != '\u{200b}')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn alias(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, full)| full)
}

/// The open window called `name`. The front one wins.
fn window<'a>(name: &str, open: &'a [OpenWindow]) -> Option<&'a OpenWindow> {
    let wanted = alias(name);
    let is = |window: &&OpenWindow| {
        let app = window.app.to_lowercase();
        let title = plain(&window.title);
        // Only the end of a title names the program. A web page about an app
        // is not that app.
        let program = title.rsplit([' ', '-', '—', '|']).next().unwrap_or("");
        app == wanted
            || app == name
            || title == wanted
            || wanted.ends_with(&format!(" {app}"))
            || [" - ", " — "]
                .iter()
                .any(|dash| title.ends_with(&format!("{dash}{wanted}")))
            || (program == wanted && title.ends_with(&format!(" - {wanted}")))
    };
    open.iter()
        .find(|w| w.front && is(w))
        .or_else(|| open.iter().find(is))
}

/// Letters to change, add or remove to turn one word into the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The one app or open program that sounds like a misheard `name`.
fn closest(name: &str, apps: &[(String, Launch)], open: &[OpenWindow]) -> Option<String> {
    if name.len() < 4 || name.contains('.') {
        return None;
    }
    let mut near: Vec<(usize, String)> = apps
        .iter()
        .map(|(app, _)| app.clone())
        .chain(open.iter().map(|w| w.app.to_lowercase()))
        .filter(|app| app.chars().next() == name.chars().next())
        .map(|app| (distance(name, &app), app))
        .filter(|(far, app)| {
            *far <= if app.len() >= 8 { 2 } else { 1 } + usize::from(name.len() == 4)
        })
        .collect();
    near.sort();
    near.dedup();
    match near.as_slice() {
        [(_, only)] => Some(only.clone()),
        [(best, first), (next, _), ..] if best < next => Some(first.clone()),
        _ => None,
    }
}

fn title_case(name: &str) -> String {
    name.split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// An app by its name without its maker and its year: "photoshop" is "adobe
/// photoshop 2025". Only when just one fits. On a Mac "settings" is called
/// "system settings".
fn by_short_name(name: &str, apps: &[(String, Launch)]) -> Option<String> {
    let short = |app: &str| {
        let app = ["adobe ", "microsoft ", "google ", "apple ", "system "]
            .iter()
            .find_map(|maker| app.strip_prefix(maker))
            .unwrap_or(app);
        match app.rsplit_once(' ') {
            Some((rest, year)) if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) => {
                rest.to_owned()
            }
            _ => app.to_owned(),
        }
    };
    // "adobe photoshop" is it too, and "photo shop", as it is often heard.
    let one = |name: &str| name.replace(' ', "");
    let name = one(&short(name));
    let mut fits = apps.iter().filter(|(app, _)| one(&short(app)) == name);
    let (only, _) = fits.next()?;
    fits.next().is_none().then(|| only.clone())
}

/// Switch to it if it is open, and start it if it is not.
fn open(name: &str, apps: &[(String, Launch)], windows: &[OpenWindow]) -> Option<Command> {
    // Speech often writes these as two words.
    let site_name = match name {
        "you tube" | "you-tube" => "youtube",
        "g mail" | "g-mail" => "gmail",
        "chat gpt" => "chatgpt",
        "git hub" => "github",
        "face book" => "facebook",
        "linked in" => "linkedin",
        "whats app" => "whatsapp",
        "what's app" => "whatsapp",
        "pin interest" => "pinterest",
        "tik tok" => "tiktok",
        _ => name,
    };
    let site = SITES
        .iter()
        .find(|(site, _)| *site == site_name)
        .map(|(_, url)| (*url).to_owned())
        .or_else(|| website(name));
    // "whats app" is the app where there is one.
    let name = if apps.iter().any(|(app, _)| app == site_name) {
        site_name
    } else {
        name
    };
    let known = |name: &str| {
        window(name, windows).is_some() || apps.iter().any(|(app, _)| app == alias(name))
    };
    let name = if known(name) || site.is_some() {
        name.to_owned()
    } else if let Some(full) = by_short_name(alias(name), apps) {
        full
    } else {
        closest(alias(name), apps, windows)?
    };
    let label = title_case(alias(&name));
    if let Some(found) = window(&name, windows) {
        // Shown even when in front: the Mikuda window may be covering it.
        return Some(Command::Window {
            action: WindowAction::Show,
            id: found.id.clone(),
            label,
            already: found.front && !found.minimized,
        });
    }
    let launch = apps
        .iter()
        .find(|(app, _)| app == alias(&name))
        .map(|(_, launch)| launch.clone())
        .or_else(|| site.map(Launch::Website))?;
    Some(Command::Open { launch, label })
}

/// Whisper sometimes spells a name out, as in "F-I-G-M-A".
fn unspell(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let letters: Vec<&str> = word.split('-').collect();
            if letters.len() > 2 && letters.iter().all(|letter| letter.len() == 1) {
                letters.concat()
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Can you open Figma from the taskbar, please" is "open figma".
fn bare_request(words: &str) -> &str {
    const BEFORE: [&str; 28] = [
        "uh ",
        "um ",
        "er ",
        "well ",
        "hey ",
        "ok ",
        "okay ",
        "so ",
        "now ",
        "and ",
        "mikuda ",
        "please ",
        "can you ",
        "could you ",
        "would you ",
        "will you ",
        "let's ",
        "lets ",
        "let us ",
        "i want you to ",
        "i want to ",
        "i need you to ",
        "i need to ",
        "i told you to ",
        "i told you ",
        "i said to ",
        "i said ",
        "just ",
    ];
    const AFTER: [&str; 4] = [" please", " for me", " now", " again"];
    let mut words = words;
    loop {
        let before = words;
        // "Well done" is praise.
        if words.starts_with("well done") {
            return words;
        }
        for start in BEFORE {
            words = words.strip_prefix(start).unwrap_or(words);
        }
        for end in AFTER {
            words = words.strip_suffix(end).unwrap_or(words);
        }
        if words == before {
            return words;
        }
    }
}

/// The name in "the Figma app from the bottom task bar".
fn bare_name(name: &str) -> &str {
    let name = match name.split_once(" from ") {
        Some((name, place))
            if ["bar", "bottom", "desktop", "below"]
                .iter()
                .any(|word| place.contains(word)) =>
        {
            name
        }
        _ => name,
    };
    let name = ["um ", "uh ", "the ", "my ", "up "]
        .iter()
        .fold(name, |name, word| name.strip_prefix(word).unwrap_or(name));
    [
        " app",
        " application",
        " window",
        " program",
        " website",
        " site",
    ]
    .iter()
    .fold(name, |name, word| name.strip_suffix(word).unwrap_or(name))
}

/// As a web form sends it: letters stay, a space is "+", the rest is "%" and
/// two digits.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b' ' => "+".to_owned(),
            b if b.is_ascii_alphanumeric() || b"*-._".contains(&b) => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn search_url(site: &str, query: &str) -> Option<Command> {
    let (base, key) = match site {
        "youtube" => ("https://www.youtube.com/results", "search_query"),
        _ => ("https://www.google.com/search", "q"),
    };
    Some(Command::Open {
        launch: Launch::Website(format!("{base}?{key}={}", encode(query))),
        label: format!("a search for {query}"),
    })
}

/// A web search, unless it is about something already on the screen.
fn search(words: &str, apps: &[(String, Launch)], windows: &[OpenWindow]) -> Option<Command> {
    let mut site = "google";
    let mut rest = words;
    // "open chrome and search cats"
    if let Some((first, then)) = words.split_once(" and ")
        && let Some(name) = first
            .strip_prefix("open ")
            .or_else(|| first.strip_prefix("go to "))
    {
        match bare_name(name) {
            "youtube" => site = "youtube",
            "chrome" | "google chrome" | "google" | "edge" | "microsoft edge" | "browser" => {}
            _ => return None,
        }
        rest = then;
    }
    // "find cats on youtube": with no place it may be about a file.
    let there = rest.ends_with(" on youtube") || rest.ends_with(" on google");
    let mut query = [
        "find ",
        "look for ",
        "search youtube for ",
        "search google for ",
        "search on google for ",
        "search the web for ",
        "search for ",
        "search ",
        "look up ",
        "google ",
    ]
    .iter()
    .find_map(|verb| {
        let query = rest.strip_prefix(verb)?;
        if !there && ["find ", "look for "].contains(verb) {
            return None;
        }
        if verb.contains("youtube") {
            site = "youtube";
        }
        Some(query)
    })?;
    for (end, place) in [
        (" on youtube", "youtube"),
        (" in youtube", "youtube"),
        (" on google", "google"),
        (" in google", "google"),
        (" in chrome", "google"),
        (" on chrome", "google"),
    ] {
        if let Some(left) = query.strip_suffix(end) {
            (query, site) = (left, place);
        }
    }
    // "Google sheets", "google drive": a place, not a question.
    if rest.starts_with("google ")
        && [
            "sheets",
            "docs",
            "drive",
            "ads",
            "analytics",
            "forms",
            "play",
            "pay",
            "photo",
            "maps",
            "slides",
            "calendar",
            "meet",
            "photos",
            "chrome",
        ]
        .contains(&query.split(' ').next().unwrap_or(""))
    {
        return None;
    }
    let here = query.split(' ').any(|word| {
        // Mail and files are the user's own, never a question for the web.
        [
            "this", "here", "my", "mail", "mails", "email", "emails", "inbox", "file", "files",
            "folder", "chat", "chats", "messages",
        ]
        .contains(&word)
    });
    let inside = [" in ", " on "].iter().any(|joint| {
        query.rsplit_once(joint).is_some_and(|(_, name)| {
            let name = bare_name(name);
            window(name, windows).is_some() || apps.iter().any(|(app, _)| app == alias(name))
        })
    });
    (!query.is_empty() && !here && !inside).then(|| search_url(site, query))?
}

/// "minimize it", "close Figma".
fn arrange(words: &str, windows: &[OpenWindow], main: &str) -> Option<Command> {
    let (verb, name) = words.split_once(' ')?;
    let action = match verb {
        "minimize" | "minimise" => WindowAction::Minimize,
        "maximize" | "maximise" => WindowAction::Maximize,
        "close" => WindowAction::Close,
        _ => return None,
    };
    if action == WindowAction::Minimize && ["all", "everything", "all windows"].contains(&name) {
        return Some(Command::Keys("win+d".into()));
    }
    let front = ["it", "this", "that", "this window", "the window", "window"];
    // In a browser "it" is the page, never all the other tabs with it.
    if action == WindowAction::Close
        && ["it", "this", "that"].contains(&name)
        && windows
            .iter()
            .find(|w| w.front)
            .is_some_and(|w| crate::private::BROWSERS.contains(&w.app.to_lowercase().as_str()))
    {
        return Some(Command::Keys(keys("mod+w", main)));
    }
    // Only an exact name, so a misheard one cannot close the wrong thing.
    let found = if front.contains(&name) {
        windows.iter().find(|w| w.front)?
    } else {
        window(bare_name(name), windows)?
    };
    let label = if front.contains(&name) {
        "the window".into()
    } else {
        title_case(alias(bare_name(name)))
    };
    Some(Command::Window {
        action,
        id: found.id.clone(),
        label,
        already: false,
    })
}

fn listing(windows: &[OpenWindow]) -> Command {
    let mut names: Vec<String> = Vec::new();
    for window in windows {
        // Shared by all Store apps, so only the title tells them apart.
        let name = if window.app.is_empty() || window.app == "ApplicationFrameHost" {
            window.title.clone()
        } else {
            title_case(&window.app)
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Command::Say(if names.is_empty() {
        "Nothing is open.".into()
    } else {
        format!("You have {} open.", names.join(", "))
    })
}

/// What was said, in lowercase with no punctuation or polite parts.
pub fn words(text: &str) -> String {
    let spoken = plain(&text.replace([',', '?', '!'], " "));
    let spoken = unspell(spoken.trim_end_matches('.'));
    bare_request(spoken.trim_end()).to_owned()
}

/// The app in "open calculator and type 2": opened at once, while the brain
/// gets the rest. Only an app with exactly that name, never a website.
pub fn first_app(text: &str, around: &Around) -> Option<(Action, String)> {
    let words = words(text);
    let (first, rest) = [" and then ", " then ", " and "]
        .iter()
        .filter_map(|joint| words.split_once(joint))
        .min_by_key(|(first, _)| first.len())?;
    let name = ["open ", "launch ", "start "]
        .iter()
        .find_map(|verb| first.strip_prefix(verb))
        .map(bare_name)?;
    if rest.is_empty() || SITES.iter().any(|(site, _)| *site == name) {
        return None;
    }
    let label = title_case(alias(name));
    if let Some(found) = window(name, around.windows) {
        let action = Action::Window {
            action: WindowAction::Show,
            id: found.id.clone(),
        };
        return Some((action, label));
    }
    let (app, _) = around.apps.iter().find(|(app, _)| app == alias(name))?;
    // By its name, so the steps can be saved.
    Some((Action::Open(Launch::App(app.clone())), label))
}

pub fn parse(text: &str, around: &Around) -> Option<Command> {
    let (apps, windows) = (around.apps, around.windows);
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return None;
    }
    // Typed text keeps its case and punctuation.
    if let Some((verb, rest)) = text.split_once(' ')
        && verb.eq_ignore_ascii_case("type")
    {
        return literal(rest.trim()).map(|t| Command::Type(t.to_owned()));
    }
    // Whisper adds commas and full stops where the speaker paused.
    let words = &words(text);
    let words = words.as_str();
    // Not the folder: "open the desktop" is that.
    if usual(words) == "show desktop" {
        return Some(Command::Keys(keys("win+d", around.main_key)));
    }
    // The ends of a page. In a file window the same keys open and close folders.
    let browser = windows
        .iter()
        .find(|w| w.front)
        .is_some_and(|w| crate::private::BROWSERS.contains(&w.app.to_lowercase().as_str()));
    if browser {
        let to = words
            .strip_prefix("scroll ")
            .or_else(|| words.strip_prefix("go "));
        let mac = around.main_key == "cmd";
        match to {
            Some("to the bottom" | "to bottom" | "all the way down") => {
                return Some(Command::Keys(
                    if mac { "cmd+down" } else { "ctrl+end" }.into(),
                ));
            }
            Some("to the top" | "to top" | "all the way up") => {
                return Some(Command::Keys(
                    if mac { "cmd+up" } else { "ctrl+home" }.into(),
                ));
            }
            _ => {}
        }
        match words {
            "close this page" | "close the page" => {
                return Some(Command::Keys(keys("mod+w", around.main_key)));
            }
            "go to the previous page"
            | "previous page"
            | "last page"
            | "go back to the last page" => {
                return Some(Command::Keys(keys("alt+left", around.main_key)));
            }
            "bookmark this page" | "bookmark this" | "bookmark the page" => {
                return Some(Command::Keys(keys("mod+d", around.main_key)));
            }
            "new window" | "open a new window" | "open new window" => {
                return Some(Command::Keys(keys("mod+n", around.main_key)));
            }
            _ => {}
        }
    }
    // In File Explorer "undo that" is about files, so the files come first.
    if let Some(ask) = files::parse(words, text, windows, around.can_undo, around.desktop) {
        return Some(Command::File(ask));
    }
    let words = usual(words);
    // Whisper writes "quit Calculator" as "Quick Calculator".
    if let Some(name) = words
        .strip_prefix("quit ")
        .or_else(|| words.strip_prefix("quick "))
        .map(bare_name)
    {
        // Only an exact name, as for closing.
        let app = window(name, windows)?.app.clone();
        let ids = windows
            .iter()
            .filter(|w| w.app == app && !app.eq_ignore_ascii_case("explorer"))
            .map(|w| w.id.clone())
            .collect::<Vec<_>>();
        let label = title_case(alias(name));
        return (!ids.is_empty()).then_some(Command::Quit { ids, label });
    }
    if around.can_continue
        && [
            "continue",
            "go on",
            "keep going",
            "resume",
            "carry on",
            "continue repeating",
        ]
        .contains(&words)
    {
        return Some(Command::Continue);
    }
    match words {
        "scroll down" => return Some(Command::Scroll(-SCROLL_STEPS)),
        "scroll up" => return Some(Command::Scroll(SCROLL_STEPS)),
        _ => {}
    }
    if let Some((_, chord)) = SHORTCUTS.iter().find(|(phrase, _)| *phrase == words) {
        return Some(Command::Keys(keys(chord, around.main_key)));
    }
    // Windows has no keys for these that a program may press.
    if around.main_key == "cmd" {
        match words {
            "take a screenshot"
            | "take screenshot"
            | "screenshot"
            | "take a picture of the screen"
            | "capture the screen" => return Some(Command::Keys("cmd+shift+3".into())),
            "lock the screen" | "lock screen" | "lock my screen" | "lock the computer"
            | "lock my computer" | "lock my mac" | "lock the mac" | "lock my laptop" => {
                return Some(Command::Keys("ctrl+cmd+q".into()));
            }
            _ => {}
        }
    }
    if let Some(chord) = words
        .strip_prefix("press ")
        .or_else(|| words.strip_prefix("hit "))
        .map(|rest| rest.strip_prefix("the ").unwrap_or(rest))
    {
        return pressed(&self::chord(chord, around.main_key)).map(Command::Keys);
    }
    if [
        "what is open",
        "what's open",
        "what apps are open",
        "which apps are open",
        "what is running",
    ]
    .contains(&words)
    {
        return Some(listing(windows));
    }
    if let Some(side) = side(words) {
        return Some(Command::Screen(side));
    }
    if let Some(command) =
        search(words, apps, windows).or_else(|| arrange(words, windows, around.main_key))
    {
        return Some(command);
    }
    // "I need calculator". Only an exact name: much else can be needed.
    if let Some(name) = words.strip_prefix("i need ") {
        let name = bare_name(name.strip_prefix("a ").unwrap_or(name));
        let known =
            window(name, windows).is_some() || apps.iter().any(|(app, _)| app == alias(name));
        return known.then(|| open(name, apps, windows))?;
    }
    [
        "open ",
        "launch ",
        "start ",
        "go to ",
        "switch to ",
        // How Whisper has been heard to write it.
        "switched to ",
        "go back to ",
        "come back to ",
        "switch back to ",
        "back to ",
        "bring up ",
        "show me ",
        "show ",
    ]
    .iter()
    .find_map(|verb| words.strip_prefix(verb))
    .and_then(|name| open(bare_name(name), apps, windows))
}

pub fn done(command: &Command) -> String {
    match command {
        Command::Scroll(delta) if *delta < 0 => "Scrolled down.".into(),
        Command::Scroll(_) => "Scrolled up.".into(),
        Command::Keys(chord) if chord == "cmd+shift+3" => {
            "Took a screenshot. Look on your desktop.".into()
        }
        Command::Keys(chord) if chord == "ctrl+cmd+q" => "Locking the screen.".into(),
        Command::Keys(chord) => format!("Pressed {chord}."),
        Command::Type(_) => "Typed it.".into(),
        Command::Open { label, .. } => format!("Opened {label}."),
        Command::Say(answer) => answer.clone(),
        Command::File(_) => String::new(),
        Command::Repeat(repeat) => format!("Repeated {}.", repeat.what),
        Command::Continue => "Went on.".into(),
        Command::Reopen { label, .. } => format!("Opened {label}."),
        Command::Find(_) | Command::Screen(_) | Command::Sound(_) => String::new(),
        Command::Song(Media::PlayPause) => "Done.".into(),
        Command::Song(Media::Next) => "Next song.".into(),
        Command::Song(Media::Previous) => "Previous song.".into(),
        Command::Quit { label, .. } => format!("Closed {label}."),
        Command::Window {
            label,
            already: true,
            ..
        } => format!("{label} is already open."),
        Command::Window { action, label, .. } => match action {
            WindowAction::Minimize => format!("Minimized {label}."),
            WindowAction::Maximize => format!("Maximized {label}."),
            WindowAction::Close => format!("Closed {label}."),
            WindowAction::Show => format!("Switched to {label}."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<(String, Launch)> {
        vec![
            ("google chrome".into(), Launch::Entry("Chrome".into())),
            (
                "notepad".into(),
                Launch::Entry("Microsoft.WindowsNotepad_x!App".into()),
            ),
            ("calculator".into(), Launch::App("Calculator".into())),
        ]
    }

    fn read(text: &str, windows: &[OpenWindow]) -> Option<Command> {
        let apps = apps();
        let around = Around {
            apps: &apps,
            windows,
            main_key: "ctrl",
            can_undo: false,
            can_continue: false,
            desktop: false,
        };
        parse(text, &around)
    }

    fn opened(command: Option<Command>) -> String {
        match command {
            Some(Command::Open { launch, .. }) => launch.target().into(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn close_it_closes_only_the_tab_in_every_browser() {
        for app in ["chrome", "Google Chrome", "Safari", "msedge", "Firefox"] {
            let open = [OpenWindow {
                id: "7".into(),
                title: "Cats".into(),
                app: app.into(),
                minimized: false,
                front: true,
                elsewhere: false,
            }];
            for words in ["close it", "close this", "close this tab"] {
                assert_eq!(
                    read(words, &open),
                    Some(Command::Keys("ctrl+w".into())),
                    "{app}: {words}"
                );
            }
        }
    }

    #[test]
    fn an_app_is_found_without_its_maker_and_year() {
        let app = |name: &str| (name.to_owned(), Launch::App(name.to_owned()));
        let apps = [
            app("adobe photoshop 2025"),
            app("microsoft word"),
            app("system settings"),
        ];
        let around = Around {
            apps: &apps,
            windows: &[],
            main_key: "cmd",
            can_undo: false,
            can_continue: false,
            desktop: false,
        };
        for (said, wanted) in [
            ("open photoshop", "adobe photoshop 2025"),
            ("open word", "microsoft word"),
            ("open settings", "system settings"),
        ] {
            assert_eq!(opened(parse(said, &around)), wanted, "{said}");
        }
        // Two of them: the brain asks or looks.
        let two = [app("adobe photoshop 2024"), app("adobe photoshop 2025")];
        let around = Around {
            apps: &two,
            ..around
        };
        assert_eq!(parse("open photoshop", &around), None);
        assert_eq!(
            parse("press command shift s", &around),
            Some(Command::Keys("cmd+shift+s".into()))
        );
    }

    #[test]
    fn clear_commands_are_instant_and_the_rest_go_to_the_model() {
        let parse = |text| read(text, &[]);
        assert_eq!(parse("Scroll down."), Some(Command::Scroll(-SCROLL_STEPS)));
        assert_eq!(
            parse("please new tab"),
            Some(Command::Keys("ctrl+t".into()))
        );
        assert_eq!(
            parse("press ctrl+shift+f5"),
            Some(Command::Keys("ctrl+shift+f5".into()))
        );
        assert_eq!(
            parse("type Hello from Mikuda!"),
            Some(Command::Type("Hello from Mikuda!".into()))
        );
        assert_eq!(
            parse("type \"rock and roll\""),
            Some(Command::Type("rock and roll".into()))
        );
        for (text, target) in [
            ("open chrome", "Chrome"),
            ("Open Notepad", "Microsoft.WindowsNotepad_x!App"),
            ("open calc", "Calculator"),
            ("open youtube", "https://youtube.com"),
            (
                "Hey Mikuda, can you go to You Tube, please?",
                "https://youtube.com",
            ),
            ("open G-mail", "https://mail.google.com"),
            ("open g mail", "https://mail.google.com"),
            ("go to wikipedia.org", "https://wikipedia.org"),
        ] {
            assert_eq!(opened(parse(text)), target, "{text}");
        }
        for unclear in [
            "open notepad and type hi",
            "open notes.txt",
            "open old tool",
            "scroll down to the comments",
            "type my address",
            "type hello in the search box",
            "press the blue button",
            "copy the address of this tab",
            "what is on my screen",
            "type hi\nrm -rf",
        ] {
            assert_eq!(parse(unclear), None, "{unclear}");
        }
        assert!(parse("press delete").is_some_and(|c| c.needs_window()));
        assert!(!parse("press win+d").unwrap().needs_window());
    }

    #[test]
    fn everyday_ways_to_ask_for_an_app_are_instant() {
        for text in [
            "I told you, open calculator",
            "I told you to open the calculator.",
            "I said open calculator!",
            "I need calculator",
            "I need a calculator please",
            "I need you to open calculator",
        ] {
            assert_eq!(opened(read(text, &[])), "Calculator", "{text}");
        }
        for unclear in [
            "I told you not to open calculator",
            "I need help",
            "I need calculater",
            "I need calculator results in my sheet",
        ] {
            assert_eq!(read(unclear, &[]), None, "{unclear}");
        }
    }

    #[test]
    fn the_app_of_a_longer_request_is_found_by_its_exact_name() {
        let apps = apps();
        let windows = taskbar();
        let first = |text: &str, windows: &[OpenWindow]| {
            let around = Around {
                apps: &apps,
                windows,
                main_key: "ctrl",
                can_undo: false,
                can_continue: false,
                desktop: false,
            };
            first_app(text, &around)
        };
        assert_eq!(
            first("Open calculator and type 2 is to do", &[]),
            Some((
                Action::Open(Launch::App("calculator".into())),
                "Calculator".into()
            ))
        );
        // Open already: shown, not started again.
        assert_eq!(
            first("open notepad, then type hi and save it", &windows),
            Some((
                Action::Window {
                    action: WindowAction::Show,
                    id: "3".into()
                },
                "Notepad".into()
            ))
        );
        for other in [
            "open calculator",
            "open notpad and type hi",
            "open youtube and find cats",
            "open the report and email it",
            "close notepad and open calculator",
        ] {
            assert_eq!(first(other, &[]), None, "{other}");
        }
    }

    fn taskbar() -> Vec<OpenWindow> {
        let window = |id: &str, title: &str, app: &str, minimized, front| OpenWindow {
            id: id.into(),
            title: title.into(),
            app: app.into(),
            minimized,
            front,
            elsewhere: false,
        };
        vec![
            window(
                "1",
                "Figma tips - YouTube - Google \u{200b}Chrome",
                "chrome",
                false,
                true,
            ),
            window("2", "Design – Figma", "Figma", true, false),
            window("3", "notes - Notepad", "Notepad", false, false),
        ]
    }

    #[test]
    fn open_windows_are_switched_to_rather_than_started_again() {
        let windows = taskbar();
        let parse = |text| read(text, &windows);
        let act = |action, id: &str, label: &str| {
            Some(Command::Window {
                action,
                id: id.into(),
                label: label.into(),
                already: false,
            })
        };
        for text in [
            "open figma",
            "Can you open the Figma from bottom task bar?",
            "Okay, let's open FEMA.",
            "open the female",
            "switch to figma please",
            "Switched to Figma.",
            "Open F-I-G-M-A.",
        ] {
            assert_eq!(parse(text), act(WindowAction::Show, "2", "Figma"), "{text}");
        }
        let chrome = parse("open chrome").unwrap();
        assert_eq!(done(&chrome), "Google Chrome is already open.");
        assert_eq!(
            parse("open notpad"),
            act(WindowAction::Show, "3", "Notepad")
        );
        assert_eq!(
            parse("minimize it"),
            act(WindowAction::Minimize, "1", "the window")
        );
        // Chrome is in front: only its tab closes, unless the window is meant.
        for text in ["Okay, close it", "close this", "close that"] {
            assert_eq!(parse(text), Some(Command::Keys("ctrl+w".into())), "{text}");
        }
        assert_eq!(
            parse("close this window"),
            act(WindowAction::Close, "1", "the window")
        );
        let mut notes = taskbar();
        notes[0].front = false;
        notes[2].front = true;
        assert_eq!(
            read("close it", &notes),
            act(WindowAction::Close, "3", "the window")
        );
        assert_eq!(
            parse("close notepad"),
            act(WindowAction::Close, "3", "Notepad")
        );
        // A misheard name never closes anything.
        assert_eq!(parse("close notpad"), None);
        assert_eq!(parse("quit notpad"), None);
        assert_eq!(
            parse("minimise everything"),
            Some(Command::Keys("win+d".into()))
        );
        assert_eq!(
            parse("what is open?"),
            Some(Command::Say("You have Chrome, Figma, Notepad open.".into()))
        );
    }

    #[test]
    fn other_screens_are_asked_for_in_words() {
        let windows = taskbar();
        let parse = |text: &str| read(text, &windows);
        for (text, side) in [
            ("next screen", Side::Next),
            ("Go to the next screen.", Side::Next),
            ("switch screen", Side::Next),
            ("previous desktop", Side::Previous),
            ("go back to my screen", Side::Back),
            ("Back to this screen", Side::Back),
            ("take me back to where I was", Side::Back),
        ] {
            assert_eq!(parse(text), Some(Command::Screen(side)), "{text}");
        }
        // In a browser this is the page before.
        assert_eq!(parse("go back"), Some(Command::Keys("alt+left".into())));
        assert!(matches!(
            parse("go back to figma"),
            Some(Command::Window { action: WindowAction::Show, id, .. }) if id == "2"
        ));
        assert_eq!(parse("what is on the next screen of this form"), None);
    }

    #[test]
    fn coming_back_is_the_end_of_a_request_and_not_the_task() {
        let task = |text| then_back(text, "Orca");
        for (text, left) in [
            (
                "Open Chrome, search for cats and come back to this screen.",
                "Open Chrome, search for cats",
            ),
            ("Export it, and then back to my screen", "Export it"),
            ("post the Draft then come back to Orca", "post the Draft"),
            ("do it and come back here please", "do it"),
        ] {
            assert_eq!(task(text).as_deref(), Some(left), "{text}");
        }
        for other in [
            "open the page and go back",
            "come back to this screen",
            "copy it and go back to figma",
            "write a note about a man who left and never came back",
        ] {
            assert_eq!(task(other), None, "{other}");
        }
    }

    #[test]
    fn quitting_closes_every_window_of_the_app() {
        let windows = taskbar();
        assert_eq!(
            read("quit notepad", &windows),
            Some(Command::Quit {
                ids: vec!["3".into()],
                label: "Notepad".into()
            })
        );
        assert_eq!(read("quit blender", &windows), None);
    }

    #[test]
    fn searches_go_straight_to_the_results() {
        let windows = taskbar();
        let found = |text| opened(read(text, &windows));
        for text in [
            "search logo design",
            "Open Chrome and search for logo design.",
            "can you google logo design",
        ] {
            assert_eq!(
                found(text),
                "https://www.google.com/search?q=logo+design",
                "{text}"
            );
        }
        assert_eq!(
            found("search cats & dogs on youtube"),
            "https://www.youtube.com/results?search_query=cats+%26+dogs"
        );
        assert_eq!(
            found("search bangla বাংলা"),
            "https://www.google.com/search?q=bangla+%E0%A6%AC%E0%A6%BE%E0%A6%82%E0%A6%B2%E0%A6%BE"
        );
        for unclear in [
            "search this page",
            "search for layers in figma",
            "search my files",
        ] {
            assert_eq!(read(unclear, &windows), None, "{unclear}");
        }
    }
}
