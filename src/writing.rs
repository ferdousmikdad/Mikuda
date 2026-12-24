//! Writing mode (`safety.md` 12w): what the user says is typed where their
//! cursor is, with no brain. Here is what the words mean and what waits to be
//! typed; `brain/writing.rs` does the typing. Nothing said is kept.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use crate::setting_words::{Loose, from_bangla, loose, misheard, plain};

/// Tells the worker that something waits to be typed.
pub const MARK: &str = "\u{1}write what was said";
/// Without a word for this long it ends by itself.
const IDLE: Duration = Duration::from_secs(120);
/// So many sentences can still be taken out again.
const PIECES: usize = 20;

struct Open {
    /// The window it began in. Nowhere else is typed.
    window: String,
    app: String,
    heard: VecDeque<String>,
    /// What was typed, the last one at the end.
    pieces: Vec<String>,
    /// When the last letter was typed.
    typed_at: Duration,
    last: Duration,
    count: usize,
}

#[derive(Default)]
pub struct Writing(Mutex<Option<Open>>);

impl Writing {
    fn lock(&self) -> MutexGuard<'_, Option<Open>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn on(&self) -> bool {
        self.lock().is_some()
    }

    pub fn open(&self, window: &str, app: &str, now: Duration) {
        *self.lock() = Some(Open {
            window: window.into(),
            app: app.into(),
            heard: VecDeque::new(),
            pieces: Vec::new(),
            typed_at: now,
            last: now,
            count: 0,
        });
    }

    /// How many sentences were written, if it was on.
    pub fn close(&self) -> Option<usize> {
        self.lock().take().map(|open| open.count)
    }

    /// The window it writes in, and its app.
    pub fn place(&self) -> Option<(String, String)> {
        let open = self.lock();
        open.as_ref()
            .map(|open| (open.window.clone(), open.app.clone()))
    }

    /// One more sentence for the line. False when it is off.
    pub fn say(&self, text: String, now: Duration) -> bool {
        let mut open = self.lock();
        let Some(open) = open.as_mut() else {
            return false;
        };
        open.heard.push_back(text);
        open.last = now;
        true
    }

    pub fn heard_at(&self, now: Duration) {
        if let Some(open) = self.lock().as_mut() {
            open.last = now;
        }
    }

    pub fn idle(&self, now: Duration) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|open| open.heard.is_empty() && now.saturating_sub(open.last) >= IDLE)
    }

    pub fn next(&self) -> Option<String> {
        self.lock().as_mut()?.heard.pop_front()
    }

    /// The user took over: what still waits is not typed.
    pub fn drop_heard(&self) {
        if let Some(open) = self.lock().as_mut() {
            open.heard.clear();
        }
    }

    /// The words as they go into the box: a space before them when something
    /// of ours is right before.
    pub fn joined(&self, words: &str) -> String {
        let open = self.lock();
        let before = open.as_ref().and_then(|open| open.pieces.last());
        match before {
            Some(before) if !before.ends_with('\n') => format!(" {words}"),
            _ => words.into(),
        }
    }

    pub fn typed(&self, piece: String, now: Duration) {
        if let Some(open) = self.lock().as_mut() {
            open.count += usize::from(!piece.trim().is_empty());
            open.pieces.push(piece);
            if open.pieces.len() > PIECES {
                open.pieces.remove(0);
            }
            open.typed_at = now;
        }
    }

    /// What was typed last, and when the last letter was typed.
    pub fn last_piece(&self) -> Option<(String, Duration)> {
        let open = self.lock();
        let open = open.as_ref()?;
        Some((open.pieces.last()?.clone(), open.typed_at))
    }

    pub fn taken_out(&self, now: Duration) {
        if let Some(open) = self.lock().as_mut() {
            open.pieces.pop();
            open.count = open.count.saturating_sub(1);
            open.typed_at = now;
        }
    }

    /// Something else is before the cursor now: nothing of ours is taken out
    /// any more.
    pub fn forget_pieces(&self) {
        if let Some(open) = self.lock().as_mut() {
            open.pieces.clear();
        }
    }
}

/// A request about writing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Start,
    Stop,
    /// Only these words, and no mode.
    Once(String),
}

const START: &[&str] = &[
    "start writing",
    "start typing",
    "start dictation",
    "take dictation",
    "dictation",
    "write this",
    "write this message",
    "write this down",
    "write the message",
    "write my message",
    "write a message",
    "write message",
    "write here",
    "write what i say",
    "write what im saying",
    "type what i say",
    "write my words",
    "type my words",
    "lekho",
    "likho",
    "lekha shuru koro",
    "ami ja boli lekho",
    "ami ja boli likho",
    "eta lekho",
    "লেখো",
    "লিখো",
    "লেখা শুরু করো",
    "আমি যা বলি লেখো",
    "আমি যা বলি তা লেখো",
];
const STOP: &[&str] = &[
    "stop writing",
    "stop typing",
    "stop the writing",
    "stop dictation",
    "end writing",
    "finish writing",
    "done writing",
    "im done writing",
    "i am done writing",
    "stop riding",
    "lekha bondho koro",
    "ar likho na",
    "লেখা বন্ধ করো",
    "লেখা থামাও",
];

/// `words` in one of the lists, with spelling differences of Bangla letters
/// and of polite words already gone.
fn among(words: &str, list: &[&str]) -> bool {
    list.iter().any(|one| plain(one) == words)
}

/// "Writing mode", "write this message", "stop writing". Only whole, clear
/// sentences: "write a poem about rain" is for the brain.
pub fn asked(request: &str) -> Option<Ask> {
    let words = plain(request);
    let read = |words: &str| {
        if among(words, STOP) {
            return Some(Ask::Stop);
        }
        if among(words, START) {
            return Some(Ask::Start);
        }
        match loose(words)? {
            Loose {
                core,
                on,
                mode: true,
                ..
            } if ["writing", "write", "typing", "dictation"].contains(&core.as_str()) => {
                Some(if on == Some(false) {
                    Ask::Stop
                } else {
                    Ask::Start
                })
            }
            _ => None,
        }
    };
    read(&words)
        .or_else(|| read(&misheard(&words)?))
        .or_else(|| read(&from_bangla(&words)))
        .or_else(|| once(request).map(Ask::Once))
}

/// "Write this message: I am late", with the words after a colon, or after
/// "write exactly".
fn once(request: &str) -> Option<String> {
    let request = request.trim();
    let lower = request.to_ascii_lowercase();
    // ASCII lower case keeps every place in the text.
    let rest = [
        "write this message:",
        "write this:",
        "write here:",
        "write exactly ",
    ]
    .iter()
    .find_map(|start| lower.starts_with(start).then(|| &request[start.len()..]))?;
    let rest = rest.trim().trim_matches('"').trim();
    (!rest.is_empty()).then(|| rest.chars().filter(|c| !c.is_control()).collect())
}

/// What a sentence means while writing mode is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Line,
    TakeOut,
    Stop,
    /// Mikuda never sends.
    Send,
}

fn order(text: &str) -> Option<Part> {
    let words = plain(text);
    Some(match words.as_str() {
        "new line"
        | "newline"
        | "next line"
        | "a new line"
        | "go to the next line"
        | "new paragraph"
        | "notun line"
        | "নতুন লাইন" => Part::Line,
        "delete that"
        | "delete the last one"
        | "delete the last sentence"
        | "scratch that"
        | "remove that"
        | "erase that"
        | "take that out"
        | "undo that"
        | "eta muche dao"
        | "এটা মুছে দাও" => Part::TakeOut,
        "send" | "send it" | "send that" | "send this" | "send the message"
        | "send this message" | "press send" | "press enter" | "hit enter" | "pathao" | "পাঠাও" => {
            Part::Send
        }
        _ if asked(text) == Some(Ask::Stop) => Part::Stop,
        _ => return None,
    })
}

/// The parts of what was said. An order counts alone, or as the last
/// sentence: "I am late. Stop writing."
pub fn parts(said: &str) -> Vec<Part> {
    let said: String = said
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let said = said.trim();
    if said.is_empty() {
        return Vec::new();
    }
    if let Some(order) = order(said) {
        return vec![order];
    }
    let inner = said.trim_end_matches(['.', '!', '?', ' ', '\u{0964}']);
    if let Some(at) = inner.rfind(['.', '!', '?', '\u{0964}']) {
        let end = at + inner[at..].chars().next().map_or(1, char::len_utf8);
        if let Some(last) = order(&inner[end..]) {
            return vec![Part::Text(said[..end].trim().into()), last];
        }
    }
    vec![Part::Text(said.into())]
}

/// How many times Backspace takes this out. None when that is not sure: some
/// scripts take out more than one letter at a time, or less.
pub fn letters(piece: &str) -> Option<usize> {
    let sure = |c: char| c < '\u{0250}' || ('\u{2010}'..='\u{2026}').contains(&c);
    piece.chars().all(sure).then(|| piece.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_is_asked_for_in_many_ways_and_nothing_else_is() {
        for said in [
            "writing mode",
            "Hey Mikuda, writing mode.",
            "writing mode on",
            "turn on writing mode",
            "switch to writing mode",
            "go to the writing mode please",
            "typing mode",
            "dictation mode",
            "riding mode",
            "Write this message.",
            "write what I say",
            "start writing",
            "লেখো",
            "writing mode chalu koro",
        ] {
            assert_eq!(asked(said), Some(Ask::Start), "{said}");
        }
        for said in [
            "stop writing",
            "Stop writing, please.",
            "writing mode off",
            "turn off writing mode",
            "I'm done writing",
            "লেখা বন্ধ করো",
        ] {
            assert_eq!(asked(said), Some(Ask::Stop), "{said}");
        }
        for said in [
            "write a poem about rain",
            "write him that I am coming late",
            "write this as a list",
            "write this message in English",
            "writing",
            "is writing mode good",
            "stop",
        ] {
            assert_eq!(asked(said), None, "{said}");
        }
        assert_eq!(
            asked("Write this message: I'm coming late, sorry!"),
            Some(Ask::Once("I'm coming late, sorry!".into()))
        );
    }

    #[test]
    fn only_whole_orders_are_orders() {
        let text = |text: &str| Part::Text(text.into());
        for (said, means) in [
            ("I'm coming late.", vec![text("I'm coming late.")]),
            ("New line.", vec![Part::Line]),
            ("Delete that.", vec![Part::TakeOut]),
            ("Send it!", vec![Part::Send]),
            ("Stop writing.", vec![Part::Stop]),
            (
                "See you at five. Stop writing.",
                vec![text("See you at five."), Part::Stop],
            ),
            (
                "Please delete that file from the server.",
                vec![text("Please delete that file from the server.")],
            ),
            (
                "Send it to me tomorrow.",
                vec![text("Send it to me tomorrow.")],
            ),
            ("Version 1.2 is out.", vec![text("Version 1.2 is out.")]),
            ("Thank you.", vec![text("Thank you.")]),
            ("one\ntwo", vec![text("one two")]),
            (" ", vec![]),
        ] {
            assert_eq!(parts(said), means, "{said}");
        }
    }

    #[test]
    fn it_ends_by_itself_and_keeps_only_what_it_may_take_out() {
        let at = Duration::from_secs;
        let writing = Writing::default();
        assert!(!writing.say("lost".into(), at(1)));
        writing.open("1", "Notes", at(1));
        assert!(writing.say("hello".into(), at(2)));
        assert!(!writing.idle(at(500)), "a sentence still waits");
        assert_eq!(writing.next().as_deref(), Some("hello"));
        assert_eq!(writing.joined("hello"), "hello");
        writing.typed("hello".into(), at(3));
        assert_eq!(writing.joined("you"), " you");
        writing.typed("\n".into(), at(4));
        assert_eq!(writing.joined("you"), "you");
        assert!(!writing.idle(at(121)));
        assert!(writing.idle(at(122)));
        for _ in 0..50 {
            writing.typed("x".into(), at(5));
        }
        assert_eq!(writing.lock().as_ref().unwrap().pieces.len(), PIECES);
        assert_eq!(writing.close(), Some(51));
        assert!(!writing.on());
        assert_eq!(letters("I’m late…"), Some(9));
        assert_eq!(letters("আমি"), None);
    }
}
