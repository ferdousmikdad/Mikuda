//! Deciding whether words were meant for Mikuda. No sound and no server here:
//! it works on the text that Whisper made.
use std::time::Duration;

/// How long after "Hey Mikuda" the command may follow.
const ARMED: Duration = Duration::from_secs(8);
/// How long a follow-up may take after Mikuda is done.
pub const FOLLOW: Duration = Duration::from_secs(8);

#[derive(Debug, PartialEq)]
pub enum Voice {
    /// The name alone: the request comes next.
    Listening,
    Command(String),
    /// Writing mode is on: the words as they were said, to write or to edit.
    Write(String),
    Stop,
    /// The conversation is over.
    Bye,
}

/// Bangla words for what Mikuda listens for, and their English. Whisper writes
/// Bangla in Bangla letters, and the name in several ways.
const BANGLA: [(&str, &str); 18] = [
    ("মিকুডা", "Mikuda"),
    ("মিকুদা", "Mikuda"),
    ("মিকুড়া", "Mikuda"),
    ("মিকুরা", "Mikuda"),
    ("মিকোডা", "Mikuda"),
    ("মিকুটা", "Mikuda"),
    ("হে", "hey"),
    ("হেই", "hey"),
    ("হাই", "hi"),
    ("ওকে", "okay"),
    ("থামো", "stop"),
    ("থামুন", "stop"),
    ("থাম", "stop"),
    ("স্টপ", "stop"),
    ("বাই", "bye"),
    ("বিদায়", "bye"),
    ("দাঁড়াও", "wait"),
    ("চুপ", "quiet"),
];

/// Bangla letters can be written in two ways, with or without a dot below.
fn plain_bangla(word: &str) -> String {
    word.chars()
        .filter(|&c| c != '\u{09BC}')
        .map(|c| match c {
            '\u{09DC}' => '\u{09A1}',
            '\u{09DD}' => '\u{09A2}',
            '\u{09DF}' => '\u{09AF}',
            c => c,
        })
        .collect()
}

/// The English for a Bangla word Mikuda listens for.
fn english(word: &str) -> Option<&'static str> {
    let core = word.trim_matches(|c: char| c.is_ascii_punctuation() || c == '\u{0964}');
    if !core.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)) {
        return None;
    }
    let core = plain_bangla(core);
    let known = |core: &str| {
        let mut all = BANGLA.iter();
        let found = all.find(|(bangla, _)| plain_bangla(bangla) == core);
        found.map(|(_, english)| *english)
    };
    // The small Bangla model writes "hey" and the name as one word.
    let joined = || {
        let name = ["হেই", "হে"]
            .iter()
            .find_map(|hey| core.strip_prefix(hey))?;
        (known(name) == Some("Mikuda")).then_some("hey Mikuda")
    };
    known(&core).or_else(joined)
}

/// Drop the notes Whisper writes for sounds, such as `[BLANK_AUDIO]`.
fn clean(text: &str) -> String {
    let mut depth = 0_u32;
    let kept: String = text
        .chars()
        .filter(|&c| {
            match c {
                '[' | '(' => depth += 1,
                ']' | ')' => {
                    depth = depth.saturating_sub(1);
                    return false;
                }
                _ => {}
            }
            depth == 0 && c != '*' && c != '♪'
        })
        .collect();
    kept.split_whitespace()
        .map(|word| english(word).unwrap_or(word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn bare(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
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

/// How a call begins, also as Whisper mishears "hey". It counts only with
/// the name right after it.
const CALLS: [&str; 17] = [
    "hey", "hi", "hay", "okay", "ok", "here", "hear", "hello", "he", "yeah", "team", "tim", "kim",
    "take", "tame", "hate", "name",
];

/// What follows "Hey Mikuda", if the words start with it. Whisper spells the
/// name in several ways, so near misses count after "hey".
fn after_name(text: &str) -> Option<&str> {
    let mut words = text.split_whitespace();
    let first = bare(words.next()?);
    let second = words.next().map(bare).unwrap_or_default();
    let third = words.next().map(bare).unwrap_or_default();
    let greeting = CALLS.contains(&first.as_str());
    let near = |word: &str, slack| !word.is_empty() && distance(word, "mikuda") <= slack;
    let taken = if first.ends_with("uda") && distance(&first, "heymikuda") <= 3 {
        // Heard as one word, such as "Hamikuda".
        1
    } else if greeting && near(&second, 2) {
        2
    } else if greeting && second.len() < 4 && near(&format!("{second}{third}"), 2) {
        3
    } else if near(&first, 1) {
        1
    } else {
        return None;
    };
    let mut rest = text;
    for _ in 0..taken {
        rest = rest.trim_start();
        rest = &rest[rest.find(char::is_whitespace).unwrap_or(rest.len())..];
    }
    Some(
        rest.trim_start_matches(|c: char| !c.is_alphanumeric())
            .trim(),
    )
}

fn is_stop(text: &str) -> bool {
    let words: Vec<String> = text.split_whitespace().map(bare).collect();
    // "Small and fast" sometimes hears "stopped".
    ["stop", "stop it", "stop that", "stop stop", "stopped"].contains(&words.join(" ").as_str())
}

fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(bare)
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_bye(text: &str) -> bool {
    [
        "bye",
        "bye bye",
        "goodbye",
        "good bye",
        "ok bye",
        "okay bye",
        "thanks bye",
        "thank you bye",
        "bye mikuda",
        "thats all",
        "that is all",
    ]
    .contains(&words_of(text).join(" ").as_str())
}

/// Sounds and politeness that are not a request.
fn is_filler(text: &str) -> bool {
    [
        "you",
        "um",
        "uh",
        "hmm",
        "mm",
        "okay",
        "ok",
        "thanks",
        "thank you",
        "yeah",
        "hey",
        "hi",
    ]
    .contains(&words_of(text).join(" ").as_str())
}

/// A sound while thinking, which nobody wants in a message.
fn is_hum(text: &str) -> bool {
    ["um", "uh", "hmm", "mm", "mhm", "ah", "er", "you"].contains(&words_of(text).join(" ").as_str())
}

/// What Whisper writes for noise: it learned from videos, so it hears their
/// endings.
fn is_made_up(text: &str) -> bool {
    let heard = words_of(text).join(" ");
    [
        "thanks for watching",
        "thank you for watching",
        "thank you so much for watching",
        "please subscribe",
        "subtitles by",
    ]
    .iter()
    .any(|start| heard.starts_with(start))
}

/// Whether most of what was heard is what Mikuda itself just said.
fn is_echo(text: &str, own: &str) -> bool {
    let heard = words_of(text);
    let own = words_of(own);
    let same = heard.iter().filter(|word| own.contains(word)).count();
    heard.len() >= 3 && same * 10 >= heard.len() * 7
}

/// What follows a greeting and the name, wherever they are.
fn name_within(text: &str) -> Option<&str> {
    text.split_whitespace()
        .filter(|word| CALLS.contains(&bare(word).as_str()))
        .find_map(|word| {
            let at = word.as_ptr() as usize - text.as_ptr() as usize;
            after_name(&text[at..])
        })
}

/// Whether Mikuda was called by name.
pub fn named(text: &str) -> bool {
    name_within(&clean(text)).is_some()
}

/// What cuts in while Mikuda is talking.
#[derive(Debug, PartialEq)]
pub enum Cut {
    /// Stop talking, and the task.
    Stop,
    /// Stop talking only.
    Quiet,
    /// The name: what follows is for Mikuda.
    Name,
}

/// `own` is what Mikuda is saying, so that it cannot cut itself off.
pub fn cut_in(text: &str, own: &str) -> Option<Cut> {
    let text = clean(text);
    let own = words_of(own);
    let said = |word: &str| own.iter().any(|w| w == word);
    if name_within(&text).is_some() && !said("mikuda") {
        return Some(Cut::Name);
    }
    let heard = words_of(&text);
    let asked = |word: &str| !said(word) && heard.iter().any(|w| w == word);
    if asked("stop") {
        Some(Cut::Stop)
    } else {
        (asked("wait") || asked("quiet")).then_some(Cut::Quiet)
    }
}

/// How something was said.
#[derive(Clone, Copy, Default)]
pub struct How {
    /// The talk key was used, so no name is needed.
    pub held: bool,
    /// It began while a follow-up needed no name.
    pub follow: bool,
    /// A follow-up was open, but another app played sound, so the name was
    /// needed after all.
    pub drowned: bool,
    /// Mikuda was talking at the same time.
    pub over: bool,
    /// Writing mode is on, and no other app played sound.
    pub write: bool,
    /// When the first word came.
    pub began: Duration,
}

/// Decides what was meant for Mikuda.
#[derive(Default)]
pub struct Ears {
    pub armed_until: Option<Duration>,
}

impl Ears {
    fn order(text: &str) -> Voice {
        if is_stop(text) {
            return Voice::Stop;
        }
        if is_bye(text) {
            return Voice::Bye;
        }
        // The models end sentences with a full stop, or with "!" after a
        // short command, which is not to be typed.
        Voice::Command(text.trim_end_matches(['.', '!', '\u{0964}']).to_owned())
    }

    /// `busy` is set while a task runs, when a plain "stop" is enough. `own`
    /// is what Mikuda last said.
    pub fn hear(
        &mut self,
        text: &str,
        how: How,
        busy: bool,
        own: &str,
        now: Duration,
    ) -> Option<Voice> {
        let text = clean(text);
        if !text.chars().any(char::is_alphanumeric) || is_made_up(&text) {
            return None;
        }
        // Mostly our own voice, so only a call by name counts. A plain "stop"
        // was already acted on while we talked.
        if how.over && !how.held {
            return match name_within(&text) {
                _ if words_of(own).iter().any(|w| w == "mikuda") => None,
                Some("") => {
                    self.armed_until = Some(now + ARMED);
                    Some(Voice::Listening)
                }
                rest => rest.map(Self::order),
            };
        }
        let armed = self
            .armed_until
            .take()
            .is_some_and(|until| how.began < until);
        match after_name(&text) {
            Some("") => {
                self.armed_until = Some(now + ARMED);
                Some(Voice::Listening)
            }
            Some(rest) => Some(Self::order(rest)),
            // "Bye" and "thank you" are words of a message here.
            None if how.write && is_stop(&text) => Some(Voice::Stop),
            None if how.write && (is_hum(&text) || is_echo(&text, own)) => None,
            None if how.write => Some(Voice::Write(text)),
            None if how.held || armed || (busy && is_stop(&text)) => Some(Self::order(&text)),
            None if how.follow && !is_filler(&text) && !is_echo(&text, own) => {
                Some(Self::order(&text))
            }
            None => None,
        }
    }
}

/// Helps it spell the name. It must not contain "Hey Mikuda", or Whisper takes
/// that as already said and leaves it out.
pub const PROMPT: &str = "Commands for the assistant called Mikuda.";
/// Whisper reads only a few hundred words of hint.
const HINT: usize = 400;

/// The prompt, naming as many of `names` as fit, so Whisper can spell them.
pub fn hint(names: impl IntoIterator<Item = String>) -> String {
    let mut listed: Vec<String> = Vec::new();
    let mut length = 0;
    for name in names {
        if length + name.len() > HINT {
            break;
        }
        if !listed.iter().any(|other| other.eq_ignore_ascii_case(&name)) {
            length += name.len() + 2;
            listed.push(name);
        }
    }
    if listed.is_empty() {
        PROMPT.into()
    } else {
        format!("{PROMPT} Open {}.", listed.join(", "))
    }
}

/// Names the settings, for a second listening.
pub const SETTINGS_PROMPT: &str = "Commands for the assistant called Mikuda, such as notch mode, \
     guide mode, light mode, dark mode, Bangla mode on, private mode off, writing mode, floating \
     widget, use Claude Code.";

/// With so many words after the name it is no setting.
const SETTING_WORDS: usize = 7;

/// Whether the words after the name are a setting or about writing.
pub fn is_setting(text: &str) -> bool {
    let text = clean(text);
    after_name(&text).is_some_and(|rest| {
        crate::writing::asked(rest).is_some() || crate::setting_words::read(rest).is_some()
    })
}

/// How much of a text Mikuda knows, to choose between two languages for the
/// same sound: 0 nothing, more with its name, more with a whole command.
pub fn known(text: &str) -> u8 {
    let text = clean(text);
    let rest = after_name(&text);
    let order = rest.unwrap_or(&text);
    let words = words_of(order);
    let whole = !words.is_empty()
        && (is_stop(order)
            || is_bye(order)
            || matches!(words.join(" ").as_str(), "wait" | "quiet")
            || crate::writing::asked(order).is_some()
            || crate::setting_words::read(order).is_some());
    u8::from(rest.is_some()) + 2 * u8::from(whole)
}

/// A short call that is no setting, and does not begin as other requests do:
/// perhaps a setting that was heard wrong.
pub fn unclear(text: &str) -> bool {
    const OTHERS: &[&str] = &[
        "open", "play", "pause", "search", "google", "scroll", "close", "type", "click", "what",
        "whats", "who", "when", "where", "why", "how", "is", "are", "tell", "find", "set",
        "remind", "remember", "add", "create", "send", "delete", "save", "copy", "paste", "undo",
        "minimize", "maximize", "next", "stop", "thanks", "thank", "volume", "download",
    ];
    let clean = clean(text);
    let Some(rest) = after_name(&clean) else {
        return false;
    };
    let words = words_of(rest);
    (1..=SETTING_WORDS).contains(&words.len())
        && !OTHERS.contains(&words[0].as_str())
        && crate::writing::asked(rest).is_none()
        && !crate::setting_words::is_clear(rest)
}

/// Keeps a follow-up open while Mikuda works or talks (`active`), then for a
/// while more. True while it is the user's turn. `hearing` keeps it open in the
/// middle of a sentence.
pub fn follow_up(
    until: &mut Option<Duration>,
    now: Duration,
    active: bool,
    paused: bool,
    hearing: bool,
) -> bool {
    let Some(end) = *until else {
        return false;
    };
    if paused {
        // The user took over, so talk in the room must not start work.
        *until = None;
    } else if active {
        *until = Some(now + FOLLOW);
    } else if now > end && !hearing {
        *until = None;
    }
    until.is_some() && !active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_found_however_whisper_spells_it() {
        for (text, rest) in [
            ("Hey Mikuda, open calculator.", "open calculator."),
            ("Hey, Mikuta open chrome", "open chrome"),
            ("Hey McEuda.", ""),
            ("Hi Me Kuda, scroll down", "scroll down"),
            ("Mikuda stop", "stop"),
            ("Hamikuda, open Figma", "open Figma"),
            ("Hamicuda, switch to Figma", "switch to Figma"),
        ] {
            assert_eq!(after_name(text), Some(rest), "{text}");
        }
        for text in [
            "Hey Michael, how are you",
            "I think we should open the window",
            "Hey, open the door",
            "Canada is large",
        ] {
            assert_eq!(after_name(text), None, "{text}");
        }
    }

    #[test]
    fn bangla_is_heard_too() {
        let mut ears = Ears::default();
        let held = How {
            held: true,
            ..How::default()
        };
        let now = Duration::ZERO;
        let call = ears.hear("হে মিকুডা, ক্রোম খোলো।", How::default(), false, "", now);
        assert_eq!(call, Some(Voice::Command("ক্রোম খোলো".into())));
        assert!(named("হেই মিকুড়া"));
        assert!(named("হেমিকুদা") && named("হেইমিকুডা"));
        assert!(!named("হেমন্ত") && !named("হে"));
        assert_eq!(ears.hear("থামো।", held, true, "", now), Some(Voice::Stop));
        assert_eq!(ears.hear("বাই", held, false, "", now), Some(Voice::Bye));
        assert_eq!(cut_in("চুপ", "আমি বলছি"), Some(Cut::Quiet));
        // Words that only look alike stay as they are.
        assert_eq!(clean("হেমন্ত থামবে"), "হেমন্ত থামবে");
    }

    #[test]
    fn only_words_meant_for_mikuda_are_acted_on() {
        let mut ears = Ears::default();
        let mut hear = |text: &str, held, busy| {
            let how = How {
                held,
                ..How::default()
            };
            ears.hear(text, how, busy, "", Duration::ZERO)
        };
        let order = |text: &str| Some(Voice::Command(text.into()));
        assert_eq!(hear("open notepad.", false, false), None);
        assert_eq!(hear("[BLANK_AUDIO]", true, false), None);
        assert_eq!(hear("Open Notepad.", true, false), order("Open Notepad"));
        assert_eq!(
            hear("Hey Mikuda, scroll down.", false, false),
            order("scroll down")
        );
        // A plain "stop" counts only while something is running.
        assert_eq!(hear("Stop.", false, false), None);
        assert_eq!(hear("Stop.", false, true), Some(Voice::Stop));
        assert_eq!(hear("Mikuda stopped.", false, true), Some(Voice::Stop));
        // The name alone, then the command, and only the next one.
        assert_eq!(hear("Hey Mikuda.", false, false), Some(Voice::Listening));
        assert_eq!(hear("open chrome", false, false), order("open chrome"));
        assert_eq!(hear("open chrome", false, false), None);
    }

    #[test]
    fn words_made_up_from_noise_are_dropped() {
        for text in ["Thanks for watching!", "Thank you for watching."] {
            assert!(is_made_up(text), "{text}");
        }
        assert!(!is_made_up("watch the video"));
    }

    #[test]
    fn follow_ups_need_no_name_and_bye_ends_them() {
        let mut ears = Ears::default();
        let follow = How {
            follow: true,
            ..How::default()
        };
        let own = "I opened the calculator for you.";
        let mut hear = |text: &str| ears.hear(text, follow, false, own, Duration::ZERO);
        assert_eq!(hear("Close it."), Some(Voice::Command("Close it".into())));
        assert_eq!(hear("Thank you."), None);
        assert_eq!(hear("I opened the calculator."), None);
        assert_eq!(hear("Bye."), Some(Voice::Bye));
        assert_eq!(hear("Hey Mikuda, goodbye."), Some(Voice::Bye));
    }

    #[test]
    fn mikuda_does_not_act_on_its_own_voice() {
        let own = "Press stop to cancel. I am still working on it.";
        assert_eq!(cut_in("to cancel. I am", own), None);
        assert_eq!(cut_in("still working stop", own), None);
        assert_eq!(cut_in("working on it wait", own), Some(Cut::Quiet));
        assert_eq!(
            cut_in("am still Stop!", "I am still here."),
            Some(Cut::Stop)
        );
        assert_eq!(cut_in("am still hey Mikuda", own), Some(Cut::Name));
        let over = How {
            over: true,
            follow: true,
            ..How::default()
        };
        let (mut ears, now) = (Ears::default(), Duration::ZERO);
        assert_eq!(ears.hear("Open the folder.", over, true, own, now), None);
        assert_eq!(
            ears.hear(
                "still working. Hey Mikuda, open chrome.",
                over,
                true,
                own,
                now
            ),
            Some(Voice::Command("open chrome".into()))
        );
        assert_eq!(
            ears.hear("Hey Mikuda.", over, false, "say hey mikuda", now),
            None
        );
    }

    #[test]
    fn a_conversation_closes_after_silence_or_taking_over() {
        let at = Duration::from_secs;
        let mut until = Some(at(8));
        assert!(!follow_up(&mut until, at(20), true, false, false));
        assert!(follow_up(&mut until, at(27), false, false, false));
        assert!(follow_up(&mut until, at(40), false, false, true));
        assert!(!follow_up(&mut until, at(40), false, false, false));
        assert_eq!(until, None);
        until = Some(at(50));
        assert!(!follow_up(&mut until, at(41), false, true, false));
        assert_eq!(until, None);
    }

    #[test]
    fn a_request_may_begin_until_eight_seconds_after_the_name() {
        for (began, heard) in [(7, true), (9, false)] {
            let mut ears = Ears::default();
            ears.hear("Hey Mikuda.", How::default(), false, "", Duration::ZERO);
            let how = How {
                began: Duration::from_secs(began),
                ..How::default()
            };
            // It is understood some seconds after it began.
            let now = Duration::from_secs(12);
            let order = ears.hear("open chrome", how, false, "", now);
            assert_eq!(order.is_some(), heard, "{began}");
        }
    }

    #[test]
    fn the_hint_names_apps_once_and_stays_short() {
        let names = ["Figma", "figma", "Notepad"].map(String::from);
        assert_eq!(hint(names), format!("{PROMPT} Open Figma, Notepad."));
        assert_eq!(hint([]), PROMPT);
        assert!(hint((0..200).map(|n| format!("Application {n}"))).len() < HINT + 100);
    }
}
