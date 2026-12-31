//! Settings changed by words, typed or spoken, with no brain. See
//! `docs/describe/program.md`, section 3.
//!
//! **Words may only make Mikuda safer or more private.** What gives it more
//! reach (private mode off, a cloud brain, using the mouse, the wake word, a
//! new talk key) needs a click in the window: the answer says where, and the
//! window opens that place. Two more may be turned on by words, as the user
//! decided on 2026-12-25: Watch mode and the small brain's notes, which stay
//! on this computer. Only whole, clear sentences count; anything else goes on
//! as an ordinary request.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    brain::{self, Choice, Showing},
    life::{manner, talk},
    news, settings,
    small::watch::Watch,
    system::System,
    tongue, trail,
    voice::{self, Controls, models},
    web,
    window::story::{Story, Who},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Use the mouse and keyboard.
    Do,
    Show,
    /// Point at each step; the user does it.
    Guide,
    /// In Mikuda's own Chrome window.
    Background,
    Answer,
}

impl Way {
    fn written(self) -> &'static str {
        match self {
            Self::Do => "do",
            Self::Show => "show",
            Self::Guide => "guide",
            Self::Background => "background",
            Self::Answer => "answer",
        }
    }

    fn read(written: &str) -> Self {
        match written {
            "show" => Self::Show,
            "guide" => Self::Guide,
            "background" => Self::Background,
            "answer" => Self::Answer,
            _ => Self::Do,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Private(bool),
    /// Answers read out loud.
    Speak(bool),
    Wake(bool),
    /// Voice ID: answer only to the user's voice.
    OnlyMe(bool),
    /// Learn the voice, or delete it.
    MyVoice,
    /// The boy voice, or the girl voice.
    Boy(bool),
    /// The other of the two voices.
    OtherVoice,
    Theme(&'static str),
    /// Floating, or the notch at the top of the screen.
    Style(&'static str),
    Startup(bool),
    Way(Way),
    /// The local model.
    Local,
    /// A brain that sends to the cloud, by its title.
    Cloud(&'static str),
    TalkKey,
    /// Mikuda's own words in Bangla, and hearing Bangla when it can.
    Bangla(bool),
    /// The model that turns speech into text, by its id.
    Hearing(&'static str),
    /// By a part of its name; the usual one with "". None only shows them.
    Microphone(Option<String>),
    /// The morning plan, or the evening report.
    Talk(&'static str, bool),
    /// Watch mode: note the apps and pages worked on, on this computer.
    Watch(bool),
    SmallBrain(bool),
    /// Send earlier requests to the brain when the user speaks of them.
    Recall(bool),
    /// The screen the notch is on: "mouse" or "main".
    NotchScreen(&'static str),
    /// Look for a new version once a day.
    News(bool),
    NewsNow,
    /// What Mikuda calls the user; none with "".
    Name(String),
    /// Only open a part of Settings.
    Open(Place),
    /// "What can I change", and "what mode are you in".
    List,
    Now,
}

/// Where in the window a click is needed: a part of Settings, `picker` for
/// the brain picker, or `way` for the buttons beside the message box.
pub type Place = &'static str;

impl Change {
    /// Where to click, when words may not do it.
    pub fn needs_click(&self) -> Option<(Place, String)> {
        let (place, said) = match self {
            Self::Private(false) => (
                "privacy",
                "Private mode can only be turned off with a click. I opened Privacy in Settings.",
            ),
            Self::Wake(true) => (
                "voice",
                "The wake word keeps the microphone open, so it is turned on with a click. I \
                 opened Voice in Settings.",
            ),
            Self::OnlyMe(false) => (
                "voice",
                "Voice ID can only be turned off with a click. I opened Voice in Settings.",
            ),
            Self::MyVoice => (
                "voice",
                "Your voice is learned and deleted with a click. I opened Voice in Settings.",
            ),
            Self::TalkKey => (
                "voice",
                "A new talk key is chosen with a click. I opened Voice in Settings.",
            ),
            Self::Recall(true) => (
                "general",
                "Then the AI gets your last requests when you speak of earlier work, so it is \
                 turned on with a click. I opened Settings.",
            ),
            Self::Hearing("sarvam") => (
                "voice",
                "Sarvam gets your voice in the cloud, so it is chosen with a click. I opened \
                 Voice in Settings.",
            ),
            Self::Way(Way::Do) => (
                "way",
                "Letting me use the mouse and keyboard needs a click: press \"Do it\" beside the \
                 message box.",
            ),
            Self::Cloud(title) => {
                return Some((
                    "picker",
                    format!(
                        "{title} sends what is on the screen to the cloud, so it is chosen with \
                         a click. Pick it in the brain list at the top."
                    ),
                ));
            }
            _ => return None,
        };
        Some((place, said.into()))
    }
}

/// Bangla words, in both kinds of letters, for the words of a setting. The
/// small words around them mean nothing here.
const BANGLA: &[(&str, &str)] = &[
    ("মোড", "mode"),
    ("মুড", "mode"),
    ("চালু", "on"),
    ("অন", "on"),
    ("chalu", "on"),
    ("বন্ধ", "off"),
    ("অফ", "off"),
    ("bondho", "off"),
    ("bandho", "off"),
    ("করো", ""),
    ("কর", ""),
    ("করুন", ""),
    ("হও", ""),
    ("হয়ে", ""),
    ("যাও", ""),
    ("দাও", ""),
    ("koro", ""),
    ("kor", ""),
    ("korun", ""),
    ("koren", ""),
    ("hou", ""),
    ("hoye", ""),
    ("jao", ""),
    ("jaw", ""),
    ("dao", ""),
    ("daw", ""),
    ("বাংলা", "bangla"),
    ("বাংলায়", "bangla"),
    ("banglay", "bangla"),
    ("ইংরেজি", "english"),
    ("ইংলিশ", "english"),
    ("ingreji", "english"),
    ("নচ", "notch"),
    ("নচে", "notch"),
    ("ফ্লোটিং", "floating"),
    ("ভাসো", "floating"),
    ("bhasho", "floating"),
    ("গাইড", "guide"),
    ("প্রাইভেট", "private"),
    ("ডার্ক", "dark"),
    ("লাইট", "light"),
    ("রাইটিং", "writing"),
    ("লেখার", "writing"),
    ("lekhar", "writing"),
    ("কথা", "speak"),
    ("বলো", "speak"),
    ("kotha", "speak"),
    ("bolo", "speak"),
];

/// Bangla letters can be written in more than one way.
pub fn from_bangla(text: &str) -> String {
    let text = crate::instant::bangla::plain(text);
    text.split(' ')
        .map(|word| {
            let same = |one: &str| crate::instant::bangla::plain(one) == word;
            let found = BANGLA.iter().find(|(bangla, _)| same(bangla));
            found.map_or(word, |(_, english)| english)
        })
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lower case, no punctuation, no polite words around it.
pub fn plain(text: &str) -> String {
    let text = text.to_lowercase().replace(['\'', '’'], "");
    let text: String = text
        .chars()
        .map(|c| match c {
            // Bangla has letters that hang on another one.
            '\u{0980}'..='\u{09FF}' => c,
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    let mut words: Vec<&str> = text.split_whitespace().collect();
    for start in [
        &["hey", "mikuda"][..],
        &["mikuda"],
        &["please"],
        &["can", "you"],
        &["could", "you"],
        &["please"],
    ] {
        if words.starts_with(start) {
            words.drain(..start.len());
        }
    }
    for end in [&["please"][..], &["for", "me"], &["please"], &["now"]] {
        if words.ends_with(end) {
            words.truncate(words.len() - end.len());
        }
    }
    words.join(" ")
}

/// "x on", "turn on x", "enable x" and the like, for any of the names.
fn switched(words: &str, names: &[&str]) -> Option<bool> {
    for name in names {
        let with_the = format!("the {name}");
        for name in [*name, with_the.as_str()] {
            for (on, ways) in [
                (true, ["on", "enable", "start", "activate"]),
                (false, ["off", "disable", "stop", "deactivate"]),
            ] {
                for way in ways {
                    let said = [
                        format!("{name} {way}"),
                        format!("turn {way} {name}"),
                        format!("turn {name} {way}"),
                        format!("switch {way} {name}"),
                        format!("switch {name} {way}"),
                        format!("{way} {name}"),
                    ];
                    if said.iter().any(|said| said == words) {
                        return Some(on);
                    }
                    if on
                        && (words == format!("use {name}") || words == format!("switch to {name}"))
                    {
                        return Some(true);
                    }
                }
            }
        }
    }
    None
}

/// "use x", "switch to x" and the like.
fn chosen<'a>(words: &'a str, verbs: &[&str]) -> Option<&'a str> {
    verbs.iter().find_map(|verb| {
        let rest = words.strip_prefix(verb)?.strip_prefix(' ')?;
        Some(rest.strip_prefix("the ").unwrap_or(rest))
    })
}

const PRIVATE: [&str; 2] = ["private mode", "privacy mode"];
const SPEAK: [&str; 8] = [
    "spoken replies",
    "spoken answers",
    "voice replies",
    "voice answers",
    "speaking answers",
    "speaking replies",
    "reading answers out loud",
    "your voice",
];
const WAKE: [&str; 3] = ["wake word", "wakeword", "hey mikuda"];
const VOICE_ID: [&str; 2] = ["voice id", "voice recognition"];
const STARTUP: [&str; 9] = [
    "start with windows",
    "start with the computer",
    "start with my computer",
    "start with my pc",
    "start with the pc",
    "start with the system",
    "start at startup",
    "start at login",
    "start when i sign in",
];

/// What Whisper writes for some words of the settings. Tried only when the
/// sentence is no setting as it stands, and used only when it is one then.
const MISHEARD: &[(&str, &str)] = &[
    ("not mode", "notch mode"),
    ("nuts mode", "notch mode"),
    ("nudge", "notch"),
    ("natch", "notch"),
    ("nach", "notch"),
    ("knotch", "notch"),
    ("notes mode", "notch mode"),
    ("died", "guide"),
    ("dyed", "guide"),
    ("guy", "guide"),
    ("guy'd", "guide"),
    ("gide", "guide"),
    ("guided", "guide"),
    ("like mode", "light mode"),
    ("lite", "light"),
    ("doc mode", "dark mode"),
    ("duck mode", "dark mode"),
    ("folding", "floating"),
    ("floating with it", "floating widget"),
    ("bongla", "bangla"),
    ("banala", "bangla"),
    ("bangle", "bangla"),
    ("bengali", "bangla"),
    ("bangalore", "bangla"),
    ("dot mode", "dark mode"),
    ("modos", "mode off"),
    ("modov", "mode off"),
    ("modoff", "mode off"),
    ("mo gon", "mode on"),
    ("modon", "mode on"),
    ("bon glamot", "bangla mode"),
    ("bonglamot", "bangla mode"),
    ("banglamor", "bangla mode"),
    ("banglana", "bangla"),
    ("bandana", "bangla"),
    ("bangladesh", "bangla"),
    ("clog code", "claude code"),
    ("cloud core", "claude code"),
    ("top keys", "talk key"),
    ("knob", "notch"),
    ("system team", "system theme"),
    ("widgets", "widget"),
    ("floating with you", "floating widget"),
    ("small green", "small brain"),
    ("evening record", "evening report"),
    ("morning flag", "morning plan"),
    ("more", "mode"),
    ("move", "mode"),
    ("load", "mode"),
    ("loads", "mode"),
    ("nodes", "mode"),
    ("riding", "writing"),
    ("righting", "writing"),
    ("cloud code", "claude code"),
    ("clod code", "claude code"),
    ("top key", "talk key"),
    ("took key", "talk key"),
    ("tall key", "talk key"),
    ("privet", "private"),
    ("mood", "mode"),
    ("mod", "mode"),
];

/// The words as they were most likely said. None when nothing changes.
pub fn misheard(words: &str) -> Option<String> {
    let mut text = format!(" {words} ");
    // Last, "of" can only be "off".
    if let Some(start) = text.strip_suffix(" of ") {
        text = format!("{start} off ");
    }
    // From the end, so that "died mood" is "guide mode".
    for (heard, said) in MISHEARD.iter().rev() {
        text = text.replace(&format!(" {heard} "), &format!(" {said} "));
    }
    let text = text.trim();
    (text != words).then(|| text.to_owned())
}

/// A sentence about a mode in the user's own words: "make yourself in the
/// notch", "bangla mode on".
pub struct Loose {
    /// What is left when the small words are gone.
    pub core: String,
    /// "on" or "off", if it was said.
    pub on: Option<bool>,
    /// "Mode", "style" and the like were said.
    pub mode: bool,
    /// It is about Mikuda: "you", "yourself".
    pub you: bool,
    /// It is about a language: "speak", "answer in".
    pub speak: bool,
}

pub fn loose(words: &str) -> Option<Loose> {
    const ON: &[&str] = &["on", "enable", "start", "activate"];
    const OFF: &[&str] = &[
        "off",
        "stop",
        "disable",
        "deactivate",
        "quit",
        "exit",
        "leave",
        "end",
        "close",
        "dont",
        "not",
        "never",
        "no",
        "without",
    ];
    const MODE: &[&str] = &["mode", "style", "theme", "widget", "look", "way"];
    const YOU: &[&str] = &["you", "yourself", "your", "self", "mikuda"];
    const SPEAK: &[&str] = &[
        "speak",
        "talk",
        "answer",
        "reply",
        "language",
        "listen",
        "understand",
    ];
    const SMALL: &[&str] = &[
        "a", "an", "the", "to", "in", "into", "inside", "at", "as", "make", "put", "set", "change",
        "choose", "pick", "select", "use", "switch", "turn", "go", "be", "become", "get", "move",
        "stay", "keep", "now", "back", "again", "i", "want", "need", "lets", "let", "please",
        "with", "me", "top", "screen", "e", "te", "ta",
    ];
    let mut found = Loose {
        core: String::new(),
        on: None,
        mode: false,
        you: false,
        speak: false,
    };
    let mut core = Vec::new();
    for word in words.split(' ') {
        if OFF.contains(&word) {
            found.on = Some(false);
        } else if ON.contains(&word) {
            found.on = found.on.or(Some(true));
        } else if MODE.contains(&word) {
            found.mode = true;
        } else if YOU.contains(&word) {
            found.you = true;
        } else if SPEAK.contains(&word) {
            found.speak = true;
        } else if !SMALL.contains(&word) {
            core.push(word);
        }
    }
    found.core = core.join(" ");
    (!found.core.is_empty()).then_some(found)
}

fn read_loosely(words: &str) -> Option<Change> {
    let said = loose(words)?;
    let on = said.on != Some(false);
    let mine = said.mode || said.you;
    Some(match said.core.as_str() {
        "notch" => Change::Style(if on { "notch" } else { "floating" }),
        "floating" | "float" | "floating cloud" => {
            Change::Style(if on { "floating" } else { "notch" })
        }
        "dark" | "night" if mine => Change::Theme(if on { "dark" } else { "light" }),
        "light" | "day" if mine => Change::Theme(if on { "light" } else { "dark" }),
        "private" | "privacy" if mine => Change::Private(on),
        "bangla" if mine || said.speak || words == "switch to bangla" => Change::Bangla(on),
        "english" if words == "switch to english" => Change::Bangla(false),
        "english" if mine || said.speak => Change::Bangla(!on),
        "guide" | "guidance" if said.mode => Change::Way(if on { Way::Guide } else { Way::Do }),
        "show only" | "only show" if said.mode => Change::Way(if on { Way::Show } else { Way::Do }),
        "background" if said.mode => Change::Way(if on { Way::Background } else { Way::Do }),
        "do it" if said.mode && on => Change::Way(Way::Do),
        "watch" if said.mode => Change::Watch(on),
        "small brain" if said.on.is_some() => Change::SmallBrain(on),
        "morning plan" | "morning report" if said.on.is_some() => {
            Change::Talk(talk::MORNING_ON, on)
        }
        "evening report" | "evening plan" if said.on.is_some() => {
            Change::Talk(talk::EVENING_ON, on)
        }
        "wake word" if said.on.is_some() => Change::Wake(on),
        "spoken replies" if said.on.is_some() => Change::Speak(on),
        _ => return None,
    })
}

/// Settings with sentences of their own.
fn read_whole(words: &str) -> Option<Change> {
    let is = |list: &[&str]| list.contains(&words);
    if is(&[
        "let the small brain watch",
        "let your small brain watch",
        "small brain watch",
        "small brain start watching",
    ]) {
        return Some(Change::SmallBrain(true));
    }
    if is(&[
        "watch what i work on",
        "note what i work on",
        "remember what i work on",
    ]) {
        return Some(Change::Watch(true));
    }
    if is(&[
        "stop noting what i work on",
        "dont note what i work on",
        "stop watching what i work on",
        "dont watch what i work on",
    ]) {
        return Some(Change::Watch(false));
    }
    if is(&["remember my earlier work", "remember earlier work"]) {
        return Some(Change::Recall(true));
    }
    if is(&[
        "dont remember my earlier work",
        "stop remembering my earlier work",
    ]) {
        return Some(Change::Recall(false));
    }
    if is(&[
        "show the notch on the mouse screen",
        "notch on the mouse screen",
        "put the notch on the mouse screen",
        "notch follow the mouse",
        "notch follow my mouse",
        "notch follows the mouse",
        "notch follows my mouse",
        "the notch should follow my mouse",
    ]) {
        return Some(Change::NotchScreen("mouse"));
    }
    if is(&[
        "show the notch on the main screen",
        "notch on the main screen",
        "put the notch on the main screen",
        "keep the notch on the main screen",
    ]) {
        return Some(Change::NotchScreen("main"));
    }
    if is(&[
        "check for a new version",
        "check for new version",
        "check for an update",
        "check for updates",
        "is there a new version of you",
        "update yourself",
    ]) {
        return Some(Change::NewsNow);
    }
    if is(&[
        "tell me about new versions",
        "start checking for new versions",
    ]) {
        return Some(Change::News(true));
    }
    if is(&[
        "dont tell me about new versions",
        "stop checking for new versions",
        "dont check for new versions",
        "stop checking for updates",
    ]) {
        return Some(Change::News(false));
    }
    if is(&[
        "change your voice",
        "change the voice",
        "use another voice",
        "use a different voice",
        "use the other voice",
    ]) {
        return Some(Change::OtherVoice);
    }
    if is(&["stop talking", "dont talk", "stop speaking"]) {
        return Some(Change::Speak(false));
    }
    if is(&[
        "talk again",
        "start talking",
        "start talking again",
        "speak again",
        "you can talk",
    ]) {
        return Some(Change::Speak(true));
    }
    if is(&[
        "use better recognition",
        "better recognition",
        "use the better recognition",
        "hear me better",
        "understand me better",
        "better hearing",
    ]) {
        return Some(Change::Hearing("english-clear"));
    }
    if is(&[
        "use fast recognition",
        "fast recognition",
        "use the fast recognition",
        "faster hearing",
        "hear me faster",
    ]) {
        return Some(Change::Hearing(models::FIRST));
    }
    if is(&[
        "use bangla recognition",
        "bangla recognition",
        "use the bangla recognition",
        "bangla hearing",
    ]) {
        return Some(Change::Hearing(models::BANGLA));
    }
    if is(&[
        "use fast bangla recognition",
        "use the fast bangla recognition",
        "fast bangla recognition",
        "use fast bangla",
        "use the fast bangla model",
        "use the small bangla model",
    ]) {
        return Some(Change::Hearing(models::SMALL));
    }
    if is(&[
        "use small and fast",
        "use the small and fast model",
        "use small and fast recognition",
        "use the small and fast recognition",
        "small and fast recognition",
    ]) {
        return Some(Change::Hearing(models::TINY));
    }
    if is(&[
        "use many languages",
        "listen in many languages",
        "listen in any language",
    ]) {
        return Some(Change::Hearing("turbo"));
    }
    if is(&["use sarvam", "listen with sarvam", "use sarvam for speech"]) {
        return Some(Change::Hearing("sarvam"));
    }
    if is(&[
        "change the microphone",
        "change my microphone",
        "change microphone",
        "choose a microphone",
        "choose the microphone",
        "which microphone",
        "which microphone do you use",
        "which microphone are you using",
        "use another microphone",
        "show the microphones",
    ]) {
        return Some(Change::Microphone(None));
    }
    let microphone =
        chosen(words, &["use", "switch to", "change to", "listen with"]).and_then(|rest| {
            rest.strip_suffix(" microphone")
                .or(rest.strip_suffix(" mic"))
        });
    if let Some(name) = microphone {
        let usual = ["usual", "normal", "default", "system"].contains(&name);
        let name = if usual {
            ""
        } else {
            name.trim_start_matches("my ")
        };
        return Some(Change::Microphone(Some(name.to_owned())));
    }
    if is(&[
        "what can i change",
        "what can i change by voice",
        "what settings can i change",
        "what settings can i change by voice",
        "what can i say to change your settings",
        "which settings can i change",
    ]) {
        return Some(Change::List);
    }
    if is(&[
        "what mode are you in",
        "which mode are you in",
        "what mode is on",
        "which mode is on",
        "what are your settings",
        "tell me your settings",
    ]) {
        return Some(Change::Now);
    }
    open_settings(words).map(Change::Open)
}

/// "Open your voice settings". With "your" or the name, so that the
/// computer's own settings are not meant.
fn open_settings(words: &str) -> Option<Place> {
    let rest = ["open ", "show ", "show me ", "go to "]
        .iter()
        .find_map(|verb| words.strip_prefix(verb))?;
    // Mikuda's own pages. "The history" of a browser is not meant.
    match rest {
        "my history" | "your history" | "mikuda history" => return Some("history"),
        "my day" | "my day page" | "my planner" | "the planner" | "planner" => return Some("day"),
        "my dashboard" | "the dashboard" | "dashboard" => return Some("dash"),
        "my work" | "the work page" | "work page" | "my work page" => return Some("work"),
        "my workflows" | "the workflows" | "workflows" => return Some("flows"),
        "my agents" | "your agents" | "agents" | "my helpers" | "helpers" => {
            return Some("agents");
        }
        _ => {}
    }
    let rest = ["your ", "mikuda ", "mikudas "]
        .iter()
        .find_map(|whose| rest.strip_prefix(whose))?;
    let part = rest.strip_suffix("settings")?.trim();
    Some(match part {
        "" | "general" => "general",
        "voice" => "voice",
        "brain" | "brains" => "brains",
        "skill" | "skills" => "skills",
        "background" => "background",
        "privacy" | "private" => "privacy",
        "about" => "about",
        _ => return None,
    })
}

/// "Call me Boss". Not "call me at five", which is for the brain.
pub fn name_said(request: &str) -> Option<String> {
    let words = plain(request);
    if ["forget my name", "dont call me by my name"].contains(&words.as_str()) {
        return Some(String::new());
    }
    // "My name is Rahim" is the same wish; the rest is read as after "me".
    if let Some(name) = words.strip_prefix("my name is ") {
        return name_said(&format!(
            "call me {}",
            request
                .split_whitespace()
                .rev()
                .take(name.split(' ').count())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    let asked = words
        .strip_prefix("you can call me ")
        .or_else(|| words.strip_prefix("call me "))?;
    const NOT_NAMES: &[&str] = &[
        "at", "in", "on", "when", "back", "later", "now", "if", "after", "before", "tomorrow",
        "today", "tonight", "a", "an", "the", "by", "from", "with", "every", "once", "again",
        "and", "or", "soon", "names", "on",
    ];
    let count = asked.split(' ').count();
    if count > 2 || asked.split(' ').any(|word| NOT_NAMES.contains(&word)) {
        return None;
    }
    // As it was written, with its capital letters.
    let own: Vec<&str> = request
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .collect();
    let me = own
        .iter()
        .position(|word| word.eq_ignore_ascii_case("me"))?;
    let name = own.get(me + 1..me + 1 + count)?.join(" ");
    let mut letters = name.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

/// What the words ask to change, if they are a whole, clear settings
/// sentence.
pub fn read(request: &str) -> Option<Change> {
    let words = plain(request);
    if words.is_empty() || words.split(' ').count() > 9 {
        return None;
    }
    let read = as_it_stands;
    // Whisper writes "um, dark mode" as "I'm Dark Mode".
    let words = match words.strip_prefix("im ") {
        Some(mode) if mode.ends_with(" mode") && read_plain(mode).is_some() => mode.to_owned(),
        _ => words,
    };
    read(&words)
        .or_else(|| read(&misheard(&words)?))
        .or_else(|| read(&from_bangla(&words)))
        .or_else(|| name_said(request).map(Change::Name))
}

fn as_it_stands(words: &str) -> Option<Change> {
    read_plain(words)
        .or_else(|| read_whole(words))
        .or_else(|| read_loosely(words))
}

/// Whether these are the words of a setting with nothing put right.
pub fn is_clear(request: &str) -> bool {
    let words = plain(request);
    as_it_stands(&words).is_some() || as_it_stands(&from_bangla(&words)).is_some()
}

fn read_plain(words: &str) -> Option<Change> {
    if let Some(on) = switched(words, &PRIVATE) {
        return Some(Change::Private(on));
    }
    if matches!(
        words,
        "go private" | "be private" | "keep everything on this pc"
    ) {
        return Some(Change::Private(true));
    }
    if let Some(on) = switched(words, &SPEAK) {
        return Some(Change::Speak(on));
    }
    match words {
        "speak answers"
        | "speak your answers"
        | "speak replies"
        | "read answers out loud"
        | "read your answers out loud"
        | "unmute yourself"
        | "unmute your voice"
        | "voice on"
        | "talk out loud" => return Some(Change::Speak(true)),
        "dont speak answers"
        | "dont speak your answers"
        | "dont speak replies"
        | "stop speaking answers"
        | "stop speaking your answers"
        | "stop talking out loud"
        | "stop speaking out loud"
        | "dont talk out loud"
        | "dont read answers out loud"
        | "stop reading answers out loud"
        | "mute yourself"
        | "mute your voice"
        | "be silent"
        | "voice off"
        | "dont speak"
        | "answer silently"
        | "answer in text only" => return Some(Change::Speak(false)),
        _ => {}
    }
    if let Some(on) = switched(words, &WAKE) {
        return Some(Change::Wake(on));
    }
    if let Some(on) = switched(words, &VOICE_ID) {
        return Some(Change::OnlyMe(on));
    }
    match words {
        "only answer to me"
        | "answer only to me"
        | "only answer to my voice"
        | "answer only to my voice"
        | "only listen to me"
        | "listen only to me"
        | "only listen to my voice"
        | "listen only to my voice" => return Some(Change::OnlyMe(true)),
        "answer to everyone"
        | "answer to anyone"
        | "answer to other voices"
        | "listen to everyone"
        | "listen to anyone" => return Some(Change::OnlyMe(false)),
        "learn my voice" | "learn my voice again" | "delete my voice" => {
            return Some(Change::MyVoice);
        }
        _ => {}
    }
    let voice = chosen(
        words,
        &["use", "switch to", "change to", "change the voice to"],
    )
    .unwrap_or(words);
    match voice.strip_prefix("a ").unwrap_or(voice) {
        "boy voice" | "male voice" | "mans voice" | "man voice" => return Some(Change::Boy(true)),
        "talk like a boy" | "talk like a man" | "speak like a boy" | "speak like a man" => {
            return Some(Change::Boy(true));
        }
        "talk like a girl" | "talk like a woman" | "speak like a girl" | "speak like a woman" => {
            return Some(Change::Boy(false));
        }
        "girl voice" | "female voice" | "womans voice" | "woman voice" => {
            return Some(Change::Boy(false));
        }
        _ => {}
    }
    // Look.
    let look = chosen(
        words,
        &["use", "switch to", "change to", "turn on", "go", "make it"],
    )
    .unwrap_or(words);
    match look {
        "dark theme" | "dark mode" | "dark look" => return Some(Change::Theme("dark")),
        "light theme" | "light mode" | "light look" => {
            return Some(Change::Theme("light"));
        }
        "system theme" | "theme of the system" | "system look" | "follow the system theme" => {
            return Some(Change::Theme("system"));
        }
        _ => {}
    }
    match look {
        "notch" | "notch mode" | "notch style" | "the notch" => {
            return Some(Change::Style("notch"));
        }
        "floating" | "floating mode" | "floating style" | "float mode" | "the floating cloud"
        | "floating cloud" => return Some(Change::Style("floating")),
        _ => {}
    }
    match words {
        "go dark" => return Some(Change::Theme("dark")),
        "go light" => return Some(Change::Theme("light")),
        "turn off dark mode" | "dark mode off" | "turn dark mode off" => {
            return Some(Change::Theme("light"));
        }
        "follow the system" | "match the system theme" | "same theme as the system" => {
            return Some(Change::Theme("system"));
        }
        _ => {}
    }
    // Starting with the computer.
    for name in STARTUP {
        if words == name || words == format!("always {name}") {
            return Some(Change::Startup(true));
        }
        let rest = name.strip_prefix("start ").unwrap_or(name);
        if [
            format!("dont {name}"),
            format!("do not {name}"),
            format!("never {name}"),
            format!("stop starting {rest}"),
        ]
        .iter()
        .any(|said| said == words)
        {
            return Some(Change::Startup(false));
        }
        {
            for said in [format!("starting {rest}"), format!("start {rest}")] {
                if let Some(on) = switched(words, &[said.as_str()]) {
                    return Some(Change::Startup(on));
                }
            }
        }
    }
    if words == "stop starting by yourself" {
        return Some(Change::Startup(false));
    }
    // The way of working.
    // "Do it" alone is often an answer to the brain, so it counts only with
    // a verb or "mode".
    let verb = chosen(
        words,
        &["use", "switch to", "go to", "change to", "turn on"],
    );
    let way = verb.unwrap_or(words);
    let moded = way.strip_suffix(" mode");
    let marked = verb.is_some() || moded.is_some();
    match moded.unwrap_or(way) {
        "answer only"
        | "words only"
        | "only answer me"
        | "just answer me"
        | "just answer dont touch anything"
        | "answer dont touch anything"
        | "answer dont do anything"
        | "just answer dont do anything" => {
            return Some(Change::Way(Way::Answer));
        }
        "show only" => return Some(Change::Way(Way::Show)),
        "guide me" | "guide me through it" | "guide me step by step" => {
            return Some(Change::Way(Way::Guide));
        }
        "guide" if marked => return Some(Change::Way(Way::Guide)),
        "background" | "the background" | "work in the background" if marked => {
            return Some(Change::Way(Way::Background));
        }
        "work in the background" => return Some(Change::Way(Way::Background)),
        "my mouse" | "you can use my mouse" | "take control" => {
            return Some(Change::Way(Way::Do));
        }
        "do it" if marked => return Some(Change::Way(Way::Do)),
        _ => {}
    }
    // The brain. "Switch to Codex" alone switches to its window, so a cloud
    // brain needs the word brain or model, or "use".
    let brain = chosen(
        words,
        &[
            "use",
            "switch to",
            "go back to",
            "change to",
            "change the brain to",
            "set the brain to",
            "switch the brain to",
        ],
    );
    if let Some(brain) = brain {
        let named = brain
            .strip_suffix(" brain")
            .or_else(|| brain.strip_suffix(" model"));
        let bare = named.unwrap_or(brain);
        let named = named.is_some() || words.contains(" brain to ") || words.starts_with("use ");
        match bare {
            "local" | "offline" | "on device" => {
                if named || bare == "local" {
                    return Some(Change::Local);
                }
            }
            "claude code" if named => return Some(Change::Cloud("Claude Code")),
            "codex" if named => return Some(Change::Cloud("Codex")),
            "claude" | "claude api" if named => return Some(Change::Cloud("The Claude API")),
            "gemini" | "gemini live" if named => return Some(Change::Cloud("Gemini Live")),
            "openrouter" | "open router" if named => return Some(Change::Cloud("OpenRouter")),
            "command code" if named => return Some(Change::Cloud("Command Code")),
            "openai" | "open ai" if named => return Some(Change::Cloud("OpenAI")),
            "deepseek" | "deep seek" if named => return Some(Change::Cloud("DeepSeek")),
            "cloud" if named => return Some(Change::Cloud("A cloud brain")),
            _ => {}
        }
    }
    if matches!(words, "go local" | "stay local" | "work offline") {
        return Some(Change::Local);
    }
    // The talk key.
    if [
        "change the talk key",
        "set the talk key",
        "change my talk key",
        "new talk key",
    ]
    .iter()
    .any(|start| words == *start || words.starts_with(&format!("{start} ")))
    {
        return Some(Change::TalkKey);
    }
    None
}

/// What may be changed from here.
pub struct Here<'a> {
    pub system: &'a dyn System,
    pub controls: Option<&'a Controls>,
    pub answer_only: &'a AtomicBool,
    pub showing: &'a Showing,
    pub story: &'a Story,
    pub small: &'a Watch,
    /// Writing mode is on.
    pub writing: bool,
}

/// What was done, in words, and whether private mode was turned on now.
pub struct Done {
    pub said: String,
    pub private_now: bool,
}

fn said(said: impl Into<String>) -> Done {
    Done {
        said: said.into(),
        private_now: false,
    }
}

fn saved(here: &Here, changes: &[(&str, Option<String>)], words: &str) -> Done {
    match settings::set(here.system, changes) {
        Ok(()) => said(words),
        Err(why) => said(why),
    }
}

/// Do a change that words may make. One that needs a click is not done: the
/// window is asked to open the right place.
pub fn apply(change: Change, here: &Here) -> Done {
    if let Some((place, words)) = change.needs_click() {
        here.story.open(place);
        return said(words);
    }
    let system = here.system;
    match change {
        Change::Private(_) => {
            if settings::private(system) {
                return said("Private mode is already on.");
            }
            let mut done = saved(here, &[("private", Some("on".into()))], "");
            if !done.said.is_empty() {
                return done;
            }
            here.story.add(
                Who::Note,
                "Private mode is on: the screen and voice stay on this PC.",
                None,
            );
            done.private_now = true;
            done.said = match Choice::saved(system) {
                Some(choice) if choice.cloud() => format!(
                    "Private mode is on. {} is a cloud brain, so until you choose the local \
                     model I only do what needs no brain.",
                    choice.title()
                ),
                _ => "Private mode is on. Nothing leaves this PC now.".into(),
            };
            done
        }
        Change::Speak(on) => {
            let now = here.controls.map(|c| c.speak.load(Ordering::Relaxed));
            let now = now
                .or_else(|| settings::on(system, "speak"))
                .unwrap_or(true);
            if now == on {
                return said(if on {
                    "Spoken replies are already on."
                } else {
                    "Spoken replies are already off."
                });
            }
            if let Some(controls) = here.controls {
                controls.speak.store(on, Ordering::Relaxed);
            }
            let word = if on { "on" } else { "off" };
            let mut done = saved(
                here,
                &[("speak", Some(word.into()))],
                if on {
                    "Spoken replies are on."
                } else {
                    "Spoken replies are off. My answers are shown, not spoken."
                },
            );
            if on && here.controls.is_some_and(|c| !c.can_speak) {
                done.said += " I cannot speak here yet, though.";
            }
            done
        }
        Change::Wake(_) => {
            let now = here.controls.map(|c| c.wake.load(Ordering::Relaxed));
            if now.or_else(|| settings::on(system, "wake_word")) != Some(true) {
                return said("The wake word is already off.");
            }
            if let Some(controls) = here.controls {
                controls.wake.store(false, Ordering::Relaxed);
            }
            saved(
                here,
                &[("wake_word", Some("off".into()))],
                "The wake word is off. Hold the talk key to speak.",
            )
        }
        Change::OnlyMe(_) => {
            let Some(controls) = here.controls else {
                return said("Voice is not ready, so I cannot do that.");
            };
            if controls.id.on() {
                return said("I already answer only to your voice.");
            }
            match controls.id.turn(true) {
                Ok(()) => said(
                    "Voice ID is on. Spoken requests work only in your voice, and anyone can \
                     still say stop.",
                ),
                Err(why) => {
                    here.story.open("voice");
                    said(format!("{why} I opened Voice in Settings."))
                }
            }
        }
        Change::Boy(boy) => {
            let who = if boy { "boy" } else { "girl" };
            if settings::get(system, "voice").as_deref().unwrap_or("girl") == who {
                return said(format!("I already use the {who} voice."));
            }
            saved(
                here,
                &[("voice", Some(who.into()))],
                &format!("I will use the {who} voice from the next start."),
            )
        }
        Change::Style(style) => {
            if settings::get(system, "style")
                .as_deref()
                .unwrap_or("floating")
                == style
            {
                return said(format!("I am already in {style} style."));
            }
            saved(
                here,
                &[("style", Some(style.into()))],
                if style == "notch" {
                    "I am in the notch at the top of the screen now."
                } else {
                    "I am floating again. Drag me anywhere."
                },
            )
        }
        Change::Theme(theme) => {
            if settings::get(system, "theme")
                .as_deref()
                .unwrap_or(crate::window::THEME)
                == theme
            {
                return said(match theme {
                    "system" => "The look already follows the system.".to_string(),
                    theme => format!("The look is already {theme}."),
                });
            }
            saved(
                here,
                &[("theme", Some(theme.into()))],
                match theme {
                    "dark" => "The look is dark now.",
                    "light" => "The look is light now.",
                    _ => "The look follows the system now.",
                },
            )
        }
        Change::Startup(on) => {
            if system.starts_with_system() == Some(on) {
                return said(if on {
                    "I already start when you sign in."
                } else {
                    "I already do not start by myself."
                });
            }
            match system.start_with_system(on) {
                Ok(()) if on => said("I will start when you sign in."),
                Ok(()) => said("I will not start by myself any more."),
                Err(why) => said(why),
            }
        }
        Change::Way(way) => {
            let now = Way::read(here.showing.way(here.answer_only));
            let words = match way {
                Way::Answer => "answer only: I answer in words and do not use the computer",
                Way::Guide => "guide: I point at each step on the screen, and you do it",
                Way::Show => "show only: I point at what I would do, and do nothing",
                Way::Background => {
                    "background: I work on web pages in my own Chrome window, and your mouse \
                     stays yours"
                }
                Way::Do => "do it: I use the mouse and keyboard while you watch",
            };
            if now == way {
                return said(format!("It is already {words}."));
            }
            if way == Way::Background {
                if !system.abilities().browse {
                    return said(web::setup::NOT_HERE);
                }
                // These ways do less, so words may not leave them for it.
                if now != Way::Do {
                    here.story.open("way");
                    return said(
                        "In the background I click and type in my own Chrome window, so it needs \
                         a click from here: press Background beside the message box.",
                    );
                }
                if !web::setup::asked(system) {
                    here.story.open("background");
                    return said(
                        "Background needs my Chrome add-on first. I opened the steps in Settings.",
                    );
                }
            }
            // Answer only never looks at the screen; showing and guiding do.
            if now == Way::Answer {
                here.story.open("way");
                return said(
                    "Showing and guiding look at your screen, so leaving answer only needs a \
                     click: press the way you want beside the message box.",
                );
            }
            here.showing.choose(here.answer_only, way.written());
            saved(
                here,
                &[("way", Some(way.written().into()))],
                &format!("Now {words}."),
            )
        }
        Change::Local => {
            let all = brain::choices(system);
            let saved_one = Choice::saved(system);
            if let Some(choice @ Choice::Local(_)) = &saved_one
                && all
                    .iter()
                    .any(|(one, problem)| one == choice && problem.is_none())
            {
                return said("I already use the local model.");
            }
            let Some((choice, _)) = all
                .into_iter()
                .find(|(choice, problem)| matches!(choice, Choice::Local(_)) && problem.is_none())
            else {
                return said(
                    "No local model is set up yet, so I cannot switch to one. Get one in \
                     Settings, Dependencies.",
                );
            };
            match choice.save(system) {
                Ok(()) => {
                    here.story
                        .add(Who::Note, &format!("Brain: {}", choice.about()), None);
                    said("I use the local model now. Nothing I see leaves this PC.")
                }
                Err(why) => said(why),
            }
        }
        Change::OtherVoice => {
            let boy = settings::get(system, "voice").as_deref() == Some("boy");
            apply(Change::Boy(!boy), here)
        }
        Change::Bangla(on) => bangla(on, here),
        Change::Hearing(id) => match hearing(id, here) {
            Ok(title) => said(format!("I hear with \"{title}\" now.")),
            Err(why) => said(why),
        },
        Change::Microphone(name) => microphone(name.as_deref(), here),
        Change::Talk(which, on) => {
            let value = on.then(|| "true".to_string());
            let morning = which == talk::MORNING_ON;
            let words = match (morning, on) {
                (true, true) => "I will tell you the day's plan each morning.",
                (true, false) => "No more morning plan.",
                (false, true) => "I will tell you what was done each evening.",
                (false, false) => "No more evening report.",
            };
            saved(here, &[(which, value)], words)
        }
        Change::Recall(_) => saved(
            here,
            &[(talk::RECALL_ON, None)],
            "The AI does not get your earlier requests.",
        ),
        Change::Watch(on) => {
            if trail::on(system) == on {
                return said(if on {
                    "Watch mode is already on."
                } else {
                    "Watch mode is already off."
                });
            }
            let words = if on && settings::private(system) {
                "Watch mode is on, but it notes nothing while private mode is on."
            } else if on {
                "Watch mode is on: I note the apps, files and pages you work on, on this PC only."
            } else {
                "Watch mode is off."
            };
            let value = on.then(|| "true".to_string());
            saved(here, &[(trail::SETTING, value)], words)
        }
        Change::SmallBrain(on) => match here.small.switch(system, on) {
            Ok(()) if on => said(
                "The small brain watches now. It only writes notes, on this computer: see \
                 Settings, Brain.",
            ),
            Ok(()) => said("The small brain does not watch any more."),
            Err(why) => said(why),
        },
        Change::NotchScreen(screen) => saved(
            here,
            &[("notch_screen", Some(screen.into()))],
            if screen == "mouse" {
                "The notch is on the screen your mouse is on."
            } else {
                "The notch stays on the main screen."
            },
        ),
        Change::News(on) => saved(
            here,
            &[(news::ON, Some(if on { "on" } else { "off" }.into()))],
            if on {
                "I look for a new version once a day, and tell you."
            } else {
                "I do not look for new versions any more."
            },
        ),
        Change::NewsNow => {
            here.story.open("about");
            said(if news::on(system) {
                "I look once a day. What I found is in About, which I opened."
            } else {
                "Looking for new versions is off. You can turn it on in About, which I opened."
            })
        }
        Change::Name(name) => match manner::set_name(system, &name) {
            Ok(()) if name.is_empty() => said("I will not use a name for you."),
            Ok(()) => said(format!("Okay. I will call you {name}.")),
            Err(why) => said(why),
        },
        Change::Open(place) => {
            here.story.open(place);
            said(match place {
                "history" => "I opened the history.",
                "day" => "I opened the Planner.",
                "flows" => "I opened the workflows.",
                "dash" => "I opened the dashboard.",
                "work" => "I opened the work page.",
                "agents" => "I opened Agents.",
                _ => "I opened my settings.",
            })
        }
        Change::List => said(LIST),
        Change::Now => said(now(here)),
        // Each of these needs a click, and was answered above.
        Change::Cloud(_) | Change::TalkKey | Change::MyVoice => said(""),
    }
}

const LIST: &str = "By voice you can change: notch or floating; dark, light or system look; guide, \
                    show only, answer only or background; private mode on; Bangla or English; \
                    writing mode; my voice, and whether I speak; better or fast recognition; the \
                    microphone; morning plan and evening report; watch mode; the small brain; \
                    starting with the computer; and what I call you. Some things need your click: \
                    private mode off, voice ID off, the wake word on, a cloud AI and \"Do it\".";

/// What is on, in one line.
fn now(here: &Here) -> String {
    let system = here.system;
    let on = |on: bool| if on { "on" } else { "off" };
    let speaks = here.controls.map_or_else(
        || settings::on(system, "speak").unwrap_or(true),
        |c| c.speak.load(Ordering::Relaxed),
    );
    format!(
        "I am in \"{}\" mode, {} style, {} look, in {}. Private mode is {}, speaking is {}, watch \
         mode is {}, writing mode is {}.",
        match Way::read(here.showing.way(here.answer_only)) {
            Way::Do => "do it",
            Way::Show => "show only",
            Way::Guide => "guide",
            Way::Background => "background",
            Way::Answer => "answer only",
        },
        settings::get(system, "style")
            .as_deref()
            .unwrap_or("floating"),
        settings::get(system, "theme")
            .as_deref()
            .unwrap_or(crate::window::THEME),
        if tongue::chosen(system) {
            "Bangla"
        } else {
            "English"
        },
        on(settings::private(system)),
        on(speaks),
        on(trail::on(system)),
        on(here.writing),
    )
}

/// Choose the model that hears, if it is here. Getting one is a click.
fn hearing(id: &str, here: &Here) -> Result<String, String> {
    let system = here.system;
    let Some(model) = models::find(system, id) else {
        return Err("I do not know that speech model.".into());
    };
    if models::problem(system, &model).is_some() {
        here.story.open("voice");
        return Err(format!(
            "\"{}\" is not on this computer yet ({}). I opened Voice in Settings: press Download \
             there, then say it again.",
            model.title,
            models::size_in_words(model.size)
        ));
    }
    models::choose(system, id).map(|model| model.title)
}

fn bangla(on: bool, here: &Here) -> Done {
    let system = here.system;
    let changed = settings::set(system, &[(tongue::SETTING, on.then(|| "bangla".into()))]);
    tongue::load(system);
    if let Err(why) = changed {
        return said(why);
    }
    models::hear_too(system, if on { "bn" } else { "en" });
    let model = models::chosen(system);
    let hears = model.language;
    if !on {
        // Back to hearing English, where that model is here.
        let left = hears != voice::models::Language::Bangla || hearing(models::FIRST, here).is_ok();
        return said(if left {
            "English mode is on."
        } else {
            "English mode is on for my words. To hear English, get an English speech model in \
             Voice, which I opened."
        });
    }
    let coming = model.id == models::TINY && models::problem(system, &model).is_some();
    if hears != voice::models::Language::English && !coming {
        return said("Bangla mode is on.");
    }
    match hearing(models::bangla_here(system), here) {
        Ok(_) => said("Bangla mode is on. I hear Bangla now too."),
        Err(_) => said(
            "Bangla mode is on for my words. To understand spoken Bangla I need a speech model \
             that knows it: \"Small and fast\" is 75 MB, the one with fewer mistakes 823 MB. I \
             opened Voice in Settings: press Download there.",
        ),
    }
}

fn microphone(name: Option<&str>, here: &Here) -> Done {
    let system = here.system;
    let all = system.microphones();
    let names = all
        .iter()
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let show = |start: &str| {
        here.story.open("voice");
        if all.is_empty() {
            return said("I cannot see your microphones here. I opened Voice in Settings.");
        }
        said(format!(
            "{start} There are: {names}. Say \"use the\", then its name and \"microphone\"."
        ))
    };
    let Some(name) = name else {
        return show("I opened Voice in Settings.");
    };
    let found: Vec<_> = all
        .iter()
        .filter(|(_, one)| plain(one).contains(name))
        .collect();
    let (id, title) = match found.as_slice() {
        _ if name.is_empty() => ("", "the usual microphone"),
        [(id, title)] => (id.as_str(), title.as_str()),
        [] => return show("I do not see that microphone."),
        _ => return show("More than one is called that."),
    };
    match voice::settings::Settings::choose_microphone(system, id) {
        Ok(()) => {
            if let Some(controls) = here.controls {
                controls.reopen.store(true, Ordering::Relaxed);
            }
            said(format!("I listen with {title} now."))
        }
        Err(why) => said(why),
    }
}

#[cfg(test)]
mod tests;
