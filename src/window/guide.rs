//! What the first setup needs from Mikuda beside the answers it keeps: the
//! guide's voice, a look at the microphone, the practice list, and short
//! lessons in talking. See `docs/describe/look.md`, section 8.
//!
//! The guide's English sentences are recorded and come with Mikuda, so it can
//! speak before any voice is downloaded. In Bangla the system's own voice
//! says them, where it has one.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
        mpsc::sync_channel,
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    control_check::At,
    guard::{Display, Drawing, Shape},
    screen::Rect,
    system::{Caught, SAY_RATE, System},
    tongue,
    voice::{settings::Settings, split::loudness},
};

/// Each sentence: its name, its words, and its sound (Ogg with Opus). Made by
/// the test `the_guides_voice_is_recorded`, with Mikuda's own voice.
macro_rules! lines {
    ($($name:literal: $words:literal,)*) => {
        pub const LINES: &[(&str, &str, &[u8])] = &[
            $(($name, $words, include_bytes!(concat!("../../assets/guide/", $name, ".ogg"))),)*
        ];
    };
}

lines! {
    "hello": "Hi, I'm Mikuda. I live on your computer, and I help you with your work. Which language do you speak?",
    "name": "Nice to meet you. What should I call you?",
    "help": "What takes too much of your time? Pick all that fit.",
    "job": "Is there one job you do again and again? Tell me, and I will bring it to you at its time.",
    "ears": "Now I need my ears and my voice. They are free, and they stay on your computer. Press Download.",
    "coming": "They are on the way. We can go on while they download.",
    "microphone": "Now, let me hear you. Press Allow, and say yes to your computer.",
    "control": "To help you, I need the mouse and the keys. Press Open. Find Mikuda in the list, and turn it on.",
    "input": "Let me see your hands too, so I stop when you move. Turn on Mikuda in this list.",
    "screen": "And the last one. Let me see the screen, so I know what you are working on. Turn on Mikuda here.",
    "again": "Thank you! I must start again now. I will be right back, at this same place.",
    "test": "Can I hear you? Say anything, and watch the bars.",
    "heard": "I hear you well.",
    "talk": "This is how you talk to me. Hold these keys, tell me your name, and let go.",
    "greet": "This is how you talk to me. Hold these keys, say hello, and let go.",
    "ask": "Now ask me something small. Hold the keys, and say: what time is it?",
    "hands": "I can use your computer too. Press Start, take your hands off, and watch the pointer.",
    "turn": "Now move your mouse. That always stops me.",
    "boss": "See? You are always the boss.",
    "brain": "For bigger work I need a bigger brain. Pick one. You can also do this later.",
    "sent": "Before we start, this is what leaves your computer, and when.",
    "phone": "Do you want me on your phone too? You can also do this later.",
    "ready": "You are ready. What shall we do first?",
}

/// The sentences for the page, which shows what is said.
pub fn words() -> String {
    let all: serde_json::Map<String, Value> = LINES
        .iter()
        .map(|(name, words, _)| ((*name).to_owned(), Value::from(*words)))
        .collect();
    Value::Object(all).to_string()
}

/// The sound of a sentence, and its kind.
pub fn sound(system: &dyn System, name: &str, bangla: bool) -> Option<(&'static str, Vec<u8>)> {
    let (_, words, recorded) = LINES.iter().find(|(own, _, _)| *own == name)?;
    if !bangla {
        return Some(("audio/ogg", recorded.to_vec()));
    }
    let sound = system.say_bangla(tongue::bangla(words)?)?;
    Some(("audio/wav", wav(&sound)))
}

/// Plain sound as a file: one channel, 16 bits.
fn wav(sound: &[f32]) -> Vec<u8> {
    let bytes = (sound.len() * 2) as u32;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + bytes).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&SAY_RATE.to_le_bytes());
    file.extend_from_slice(&(SAY_RATE * 2).to_le_bytes());
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&bytes.to_le_bytes());
    for sample in sound {
        let sample = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.extend_from_slice(&sample.to_le_bytes());
    }
    file
}

/// How often, and how many times, Mikuda looks for the settings window.
const LOOK: Duration = Duration::from_millis(400);
const LOOKS: usize = 300;
/// Which card is shown. A newer one ends it.
static CARD: AtomicU64 = AtomicU64::new(0);

/// While the system's settings are in front: words and an arrow beside their
/// window, so the user sees what to do there. Gone when it is done.
pub fn show_where<D: Display + 'static>(
    system: Arc<dyn System>,
    display: D,
    done: fn(&dyn System) -> Option<bool>,
) {
    if done(&*system) != Some(false) {
        return;
    }
    let number = CARD.fetch_add(1, Ordering::Relaxed) + 1;
    thread::spawn(move || {
        let mut drawn = None;
        for _ in 0..LOOKS {
            system.sleep(LOOK);
            if CARD.load(Ordering::Relaxed) != number || done(&*system) != Some(false) {
                break;
            }
            let at = system.settings_in_front();
            if at == drawn {
                continue;
            }
            display.draw(None);
            drawn = at;
            let Some(area) = at else { continue };
            let monitors = system.monitors().unwrap_or_default();
            let (x, y) = area.middle();
            let Some(monitor) = monitors.iter().find(|one| one.area.contains(x, y)) else {
                continue;
            };
            for one in beside(area, monitor.area, monitor.dpi as f32 / 96.0) {
                display.draw(Some(one));
            }
        }
        // A newer card draws its own.
        if drawn.is_some() && CARD.load(Ordering::Relaxed) == number {
            display.draw(None);
        }
    });
}

/// The words where there is room beside the window, and an arrow from them to
/// its list.
fn beside(window: Rect, screen: Rect, scale: f32) -> Vec<Drawing> {
    let (wide, high, room) = (
        (290.0 * scale) as i32,
        (30.0 * scale) as i32,
        (40.0 * scale) as i32,
    );
    let words = tongue::shown("Turn on Mikuda in this list");
    let y = window.y + window.height * 2 / 5;
    let right = window.x + window.width;
    let (from, start, end) = if right + room + wide <= screen.x + screen.width {
        let from = (right + room, y);
        (from, (from.0 - room / 3, y + high / 2), right - room)
    } else if window.x - room - wide >= screen.x {
        let from = (window.x - room - wide, y);
        // The list is in the right part of the window.
        (
            from,
            (from.0 + wide, y + high / 2),
            window.x + window.width * 2 / 5,
        )
    } else {
        // No room beside it: over its lower edge, where nothing is pressed.
        let from = (
            window.x + window.width / 2,
            (window.y + window.height).min(screen.y + screen.height) - 2 * high,
        );
        return vec![Drawing {
            shape: Shape::Words,
            from,
            to: from,
            words,
        }];
    };
    vec![
        Drawing {
            shape: Shape::Words,
            from,
            to: from,
            words,
        },
        Drawing {
            shape: Shape::Arrow,
            from: start,
            to: (end, y + high / 2),
            words: String::new(),
        },
    ]
}

/// Bars shown for the microphone.
const BARS: usize = 24;
/// Pieces of 20 ms for one bar.
const IN_A_BAR: usize = 4;
/// Louder than this, and than the room, is a voice.
const VOICE: f32 = 0.012;
const OVER_ROOM: f32 = 3.0;
/// So many loud bars in all: a word or two, not a knock.
const ENOUGH: u32 = 5;
/// The page asks all the time while it shows the bars. Without that, and
/// after a minute in any case, the microphone closes.
const ALONE: Duration = Duration::from_secs(2);
const MOST: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Default, PartialEq)]
struct Bars {
    levels: VecDeque<f32>,
    room: f32,
    loud: u32,
    problem: Option<&'static str>,
}

impl Bars {
    fn add(&mut self, level: f32) {
        // The room is as quiet as the quietest moment, slowly forgotten.
        self.room = if self.levels.is_empty() {
            level
        } else {
            level.min(self.room * 1.02 + 0.000_01)
        };
        if level > VOICE && level > self.room * OVER_ROOM {
            self.loud += 1;
        }
        self.levels.push_back(level);
        if self.levels.len() > BARS {
            self.levels.pop_front();
        }
    }
}

/// How the practice list goes.
#[derive(Clone, Debug, Default, PartialEq)]
struct Practice {
    going: bool,
    /// Rows the pointer has reached.
    rows: usize,
    turn: bool,
    passed: bool,
    problem: Option<String>,
}

#[derive(Default)]
struct Inner {
    bars: Bars,
    asked: Duration,
    practice: Practice,
}

#[derive(Default)]
pub struct Guide {
    inner: Mutex<Inner>,
    /// Which look at the microphone runs. 0: none.
    test: AtomicU64,
    tests: AtomicU64,
}

impl Guide {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Open the microphone and only measure how loud it is. No sound is kept
    /// and no word is read.
    pub fn listen(self: &Arc<Self>, system: &Arc<dyn System>) -> Result<(), String> {
        if system.microphone_allowed() == Some(false) {
            return Err("Allow the microphone first.".into());
        }
        let number = self.tests.fetch_add(1, Ordering::Relaxed) + 1;
        self.test.store(number, Ordering::Relaxed);
        {
            let mut inner = self.lock();
            inner.bars = Bars::default();
            inner.asked = system.now();
        }
        let (out, caught) = sync_channel(64);
        let device = Settings::microphone(&**system);
        let (guide, system) = (self.clone(), system.clone());
        thread::spawn(move || {
            let open = system.microphone(device.as_deref(), out);
            let begun = system.now();
            let mut piece = Vec::new();
            let mut gone = open.is_none();
            while !gone && guide.test.load(Ordering::Relaxed) == number {
                match caught.recv_timeout(Duration::from_millis(200)) {
                    Ok(Caught::Sound(sound)) => piece.push(loudness(&sound)),
                    Ok(Caught::Gone) => gone = true,
                    Err(_) => {}
                }
                let now = system.now();
                let mut inner = guide.lock();
                if piece.len() >= IN_A_BAR {
                    let level = piece.drain(..).fold(0.0, f32::max);
                    inner.bars.add(level);
                }
                if now.saturating_sub(inner.asked) > ALONE || now.saturating_sub(begun) > MOST {
                    break;
                }
            }
            drop(open);
            if gone {
                guide.lock().bars.problem = Some("I cannot open the microphone.");
            }
            let _ = guide
                .test
                .compare_exchange(number, 0, Ordering::Relaxed, Ordering::Relaxed);
        });
        Ok(())
    }

    pub fn stop_listening(&self) {
        self.test.store(0, Ordering::Relaxed);
    }

    /// The practice list begins. False while it runs already.
    pub fn begin(&self) -> bool {
        let practice = &mut self.lock().practice;
        if practice.going {
            return false;
        }
        *practice = Practice {
            going: true,
            ..Practice::default()
        };
        true
    }

    pub fn at(&self, at: At) {
        let practice = &mut self.lock().practice;
        match at {
            At::Place(number) => practice.rows = number + 1,
            At::YourTurn => practice.turn = true,
        }
    }

    pub fn end(&self, done: Result<(), String>) {
        let practice = &mut self.lock().practice;
        practice.going = false;
        practice.passed = done.is_ok();
        practice.problem = done.err();
    }

    pub fn view(&self, now: Duration) -> Value {
        let mut inner = self.lock();
        inner.asked = now;
        let Inner { bars, practice, .. } = &*inner;
        json!({
            "listening": self.test.load(Ordering::Relaxed) != 0,
            // As the ear hears it: twice as loud is not twice as high.
            "bars": bars.levels.iter().map(|level| (level * 8.0).sqrt().min(1.0)).collect::<Vec<_>>(),
            "heard": bars.loud >= ENOUGH,
            "microphoneProblem": bars.problem,
            "practice": {
                "going": practice.going, "rows": practice.rows, "turn": practice.turn,
                "passed": practice.passed, "problem": practice.problem,
            },
        })
    }
}

/// What the page is teaching now. While it does, what the user says is part of
/// the lesson and no work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    /// Saying a name.
    Talk,
    /// A first small question.
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Teaching {
    pub lesson: Lesson,
    /// "Try as a new user": nothing is kept.
    pub only_a_try: bool,
}

/// The lesson, and when the page last said that it still shows it.
static TEACHING: Mutex<Option<(Teaching, Duration)>> = Mutex::new(None);
/// The page says so every half second. A page that is gone teaches nothing.
const TEACHES: Duration = Duration::from_secs(4);

pub fn teach(what: Option<Teaching>, now: Duration) {
    *TEACHING.lock().unwrap_or_else(|e| e.into_inner()) = what.map(|what| (what, now));
}

/// When the page last said that the setup is on the screen.
static OPEN: Mutex<Option<Duration>> = Mutex::new(None);

pub fn opened(at: Option<Duration>) {
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = at;
}

pub fn is_open(now: Duration) -> bool {
    let at = *OPEN.lock().unwrap_or_else(|e| e.into_inner());
    at.is_some_and(|at| now.saturating_sub(at) < TEACHES)
}

pub fn teaching(now: Duration) -> Option<Teaching> {
    let teaching = *TEACHING.lock().unwrap_or_else(|e| e.into_inner());
    teaching
        .filter(|(_, at)| now.saturating_sub(*at) < TEACHES)
        .map(|(what, _)| what)
}

/// "lesson=talk&try=1", as the page writes it.
pub fn read(query: &str) -> Option<Teaching> {
    let has = |what: &str| query.split('&').any(|pair| pair == what);
    let lesson = match () {
        () if has("lesson=talk") => Lesson::Talk,
        () if has("lesson=ask") => Lesson::Ask,
        () => return None,
    };
    Some(Teaching {
        lesson,
        only_a_try: has("try=1"),
    })
}

/// The name in "My name is Rahim", "I'm Rahim", "আমার নাম রহিম", or just
/// "Rahim". As it was said, with its capital letters.
pub fn name_in(request: &str) -> Option<String> {
    /// Words before the name. The longer ones first.
    const BEFORE: &[&[&str]] = &[
        &["my", "name", "is"],
        &["you", "can", "call", "me"],
        &["call", "me"],
        &["i", "am"],
        &["this", "is"],
        &["it", "is"],
        &["amar", "nam"],
        &["ami"],
        &["আমার", "নাম"],
        &["আমি"],
        &["name", "is"],
        &["my", "name's"],
        &["i'm"],
        &["it's"],
    ];
    const HELLO: &[&str] = &[
        "hi",
        "hello",
        "hey",
        "mikuda",
        "well",
        "um",
        "uh",
        "so",
        "yes",
        "ok",
        "okay",
        "salam",
        "হাই",
        "হ্যালো",
        "মিকুডা",
        "জি",
        "হ্যাঁ",
    ];
    /// Alone, or first after "I am", these are no name.
    const NO_NAME: &[&str] = &[
        "a",
        "an",
        "the",
        "no",
        "not",
        "you",
        "what",
        "who",
        "why",
        "how",
        "when",
        "where",
        "stop",
        "test",
        "testing",
        "thanks",
        "thank",
        "good",
        "fine",
        "here",
        "ready",
        "sorry",
        "please",
        "can",
        "could",
        "open",
        "close",
        "time",
        "it",
        "and",
        "i",
        "in",
        "on",
        "at",
        "very",
        "too",
        "my",
        "name",
        "is",
        "nothing",
        "one",
        "two",
        "bye",
        "না",
        "কী",
        "কি",
        "কে",
        "কেন",
        "ধন্যবাদ",
        "ভালো",
        "একজন",
    ];
    let own: Vec<&str> = request
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| c.is_ascii_punctuation() || "।…’‘“”".contains(c)))
        .filter(|word| !word.is_empty())
        .collect();
    let plain: Vec<String> = own
        .iter()
        .map(|word| word.to_lowercase().replace('’', "'"))
        .collect();
    let mut from = plain
        .iter()
        .take_while(|word| HELLO.contains(&word.as_str()))
        .count();
    let before = BEFORE.iter().find(|before| {
        plain[from..].len() >= before.len()
            && plain[from..].iter().zip(**before).all(|(a, b)| a == b)
    });
    from += before.map_or(0, |before| before.len());
    // "আমার নাম রহিম হলো" keeps only the name; two words are enough for one.
    let most = if before.is_some() { 3 } else { 2 };
    let name = &own[from..];
    if name.is_empty()
        || name.len() > most
        || plain[from..].iter().any(|w| NO_NAME.contains(&w.as_str()))
        || !name
            .iter()
            .all(|word| word.chars().next().is_some_and(char::is_alphabetic))
    {
        return None;
    }
    let name = name.join(" ");
    let mut letters = name.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

/// The name the user goes by: written in this setup, or kept before.
pub fn known_name(system: &dyn System) -> Option<String> {
    super::plan::view(system)["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| crate::life::manner::name(system))
}

/// Any way to ask for the time, in English or Bangla.
pub fn asks_time(request: &str) -> bool {
    let words = request.to_lowercase();
    [
        "what time",
        "the time",
        "time is it",
        "time now",
        "baje",
        "বাজে",
        "কত বাজ",
        "সময়",
        "সময়",
    ]
    .iter()
    .any(|ask| words.contains(ask))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn every_sentence_has_a_sound_and_its_bangla() {
        for (name, words, sound) in LINES {
            assert!(sound.starts_with(b"OggS"), "{name}");
            assert!(tongue::bangla(words).is_some(), "{words}");
        }
        let desk = Pretend::new();
        assert_eq!(sound(&desk, "hello", false).unwrap().0, "audio/ogg");
        assert!(sound(&desk, "goodbye", false).is_none());
        // No Bangla voice here: silent, never English to someone who chose
        // Bangla.
        assert!(sound(&desk, "hello", true).is_none());
    }

    #[test]
    fn plain_sound_becomes_a_file() {
        let file = wav(&[0.0, 1.0, -1.0]);
        assert_eq!(file.len(), 44 + 6);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(&file[46..48], &i16::MAX.to_le_bytes());
    }

    #[test]
    fn a_voice_counts_and_a_quiet_or_noisy_room_does_not() {
        let after = |levels: &[f32]| {
            let mut bars = Bars::default();
            for level in levels {
                bars.add(*level);
            }
            bars.loud >= ENOUGH
        };
        assert!(!after(&[0.002; 100]), "quiet");
        assert!(!after(&[0.05; 100]), "a fan");
        let mut knock = [0.002; 60];
        knock[30] = 0.5;
        assert!(!after(&knock), "a knock");
        let mut voice = [0.002; 60];
        voice[20..30].fill(0.08);
        assert!(after(&voice));
    }

    #[test]
    fn the_microphone_closes_when_nobody_looks() {
        let desk = Arc::new(Pretend::new());
        desk.world().microphone_allowed = Some(true);
        let system: Arc<dyn System> = desk.clone();
        let guide = Arc::new(Guide::default());
        guide.listen(&system).unwrap();
        guide.stop_listening();
        assert_eq!(guide.view(system.now())["listening"], false);
        desk.world().microphone_allowed = Some(false);
        assert!(guide.listen(&system).is_err());
    }

    #[test]
    fn the_card_is_beside_the_settings_and_never_off_the_screen() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 1440,
            height: 900,
        };
        let at = |x, width| {
            let window = Rect {
                x,
                y: 100,
                width,
                height: 600,
            };
            (window, beside(window, screen, 1.0))
        };
        let (window, right) = at(100, 700);
        assert!(right[0].from.0 > window.x + window.width);
        assert!(
            right[1].to.0 < right[1].from.0,
            "it points back at the window"
        );
        let (window, left) = at(700, 700);
        assert!(left[0].from.0 + 290 <= window.x && left[0].from.0 >= 0);
        assert!(left[1].to.0 > left[1].from.0);
        let (_, inside) = at(0, 1440);
        assert_eq!(inside.len(), 1);
        assert!(inside[0].from.1 < 900);
    }

    #[test]
    fn a_name_is_heard_and_other_words_are_none() {
        for (said, name) in [
            ("Ferdous.", "Ferdous"),
            ("My name is Ferdous.", "Ferdous"),
            ("Hi Mikuda, I'm Rina!", "Rina"),
            ("hello, I am rina khan", "Rina khan"),
            ("My name’s Tom", "Tom"),
            ("আমার নাম রহিম।", "রহিম"),
            ("Amar nam Rahim", "Rahim"),
        ] {
            assert_eq!(name_in(said).as_deref(), Some(name), "{said}");
        }
        for said in [
            "",
            "Hello.",
            "Thank you.",
            "What time is it?",
            "I am not sure",
            "I'm fine",
            "Open the calculator",
            "123",
            "ধন্যবাদ।",
        ] {
            assert_eq!(name_in(said), None, "{said}");
        }
        assert!(asks_time("What time is it?") && asks_time("এখন কয়টা বাজে?"));
        assert!(asks_time("kota baje") && !asks_time("Open calculator"));
    }

    #[test]
    fn a_lesson_ends_by_itself() {
        let what = read("lesson=talk&try=1").unwrap();
        assert!(what.only_a_try && what.lesson == Lesson::Talk);
        assert_eq!(read("after=3"), None);
        let at = Duration::from_secs(1_000_000);
        teach(Some(what), at);
        assert_eq!(teaching(at + Duration::from_secs(1)), Some(what));
        assert_eq!(teaching(at + TEACHES), None);
        teach(None, at);
        assert_eq!(teaching(at), None);
    }

    /// Says all sentences with the real voice, as WAV files in
    /// `MIKUDA_GUIDE`. `docs/describe/look.md`, section 8, tells how they
    /// become the files in `assets/guide`.
    #[test]
    #[ignore = "needs the real voice"]
    fn the_guides_voice_is_recorded() {
        use crate::voice::mouth::{Kokoro, Maker};
        let to = std::path::PathBuf::from(std::env::var_os("MIKUDA_GUIDE").unwrap());
        let us = std::env::var_os("MIKUDA_PROGRAM").unwrap().into();
        let system = crate::system::shared();
        let folder = system.big_folder().unwrap().join("voice");
        let mut voice = Kokoro::new(system, us, folder, false);
        for (name, words, _) in LINES {
            let mut whole = Vec::new();
            let mut rest = format!("{words} ");
            for sentence in crate::voice::words::sentences(&mut rest) {
                whole.extend(voice.make(&sentence).unwrap());
                whole.extend(vec![0.0; SAY_RATE as usize / 6]);
            }
            whole.extend(voice.make(&rest).unwrap_or_default());
            std::fs::write(to.join(format!("{name}.wav")), wav(&whole)).unwrap();
        }
    }
}
