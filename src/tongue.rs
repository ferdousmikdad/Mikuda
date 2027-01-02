//! Mikuda's own words in Bangla. `bangla.tsv` holds each English sentence of
//! the bar and the window and its Bangla beside it: one list, so a person can
//! read and correct it. What is not in the list stays English.

use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{settings, system::System};

const LIST: &str = include_str!("bangla.tsv");
/// "bangla", else English.
pub const SETTING: &str = "language";

/// Whether Mikuda's own words are shown in Bangla now.
static ON: AtomicBool = AtomicBool::new(false);

static WORDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| pairs().collect());

pub fn pairs() -> impl Iterator<Item = (&'static str, &'static str)> {
    LIST.lines().filter_map(|line| line.split_once('\t'))
}

pub fn chosen(system: &dyn System) -> bool {
    settings::get(system, SETTING).as_deref() == Some("bangla")
}

/// As the settings say. Asked at the start and after a change.
pub fn load(system: &dyn System) {
    ON.store(chosen(system), Ordering::Relaxed);
}

/// The Bangla for one whole sentence of Mikuda's.
pub fn bangla(english: &str) -> Option<&'static str> {
    WORDS.get(english).copied()
}

/// As it is shown now. Only whole known sentences change, so the user's own
/// words never do.
pub fn shown(text: &str) -> String {
    ON.load(Ordering::Relaxed)
        .then(|| bangla(text))
        .flatten()
        .unwrap_or(text)
        .to_owned()
}

/// Marks round the user's own words in an answer, so only Mikuda's words are
/// put in Bangla.
const FROM: char = '\u{E000}';
const TO: char = '\u{E001}';

pub fn own(text: &str) -> String {
    format!("{FROM}{}{TO}", text.replace([FROM, TO], ""))
}

/// Pieces of the answers about tasks and days, the longer ones first.
const PIECES: [(&str, &str); 108] = [
    (
        " does not show its screen. Switch it on there: Settings, Phone and cloud, \"My other computers may see this screen\".",
        " তার স্ক্রিন দেখায় না। সেখানে চালু করো: সেটিংস, ফোন ও ক্লাউড, \"আমার অন্য কম্পিউটার এই স্ক্রিন দেখতে পারে\"।",
    ),
    (" no longer sees this screen.", " আর এই স্ক্রিন দেখছে না।"),
    (" sees this screen now.", " এখন এই স্ক্রিন দেখছে।"),
    (
        " no longer controls this computer.",
        " আর এই কম্পিউটার চালাচ্ছে না।",
    ),
    (" controls this computer now.", " এখন এই কম্পিউটার চালাচ্ছে।"),
    (
        " looks at files on this computer.",
        " এই কম্পিউটারের ফাইল দেখছে।",
    ),
    (" took a copy of ", " একটা কপি নিয়েছে: "),
    (" came from ", " এসেছে এখান থেকে: "),
    (" is here, from ", " এখানে এসেছে, এখান থেকে: "),
    (
        ". It is in Downloads, From my devices.",
        "। এটা Downloads-এর From my devices ফোল্ডারে আছে।",
    ),
    (" is on ", " আছে এখানে: "),
    (
        " now, in Downloads, From my devices.",
        ", Downloads-এর From my devices ফোল্ডারে।",
    ),
    ("A file did not come over. ", "একটা ফাইল আসা-যাওয়া হয়নি। "),
    (" into the bin.", " বিনে ফেলেছে।"),
    (" is on its way here.", " এখানে আসছে।"),
    (" is on its way there.", " সেখানে যাচ্ছে।"),
    ("I found no file ", "এই নামের কোনো ফাইল পাইনি: "),
    (
        " does not share files. Switch it on there: Settings, Phone and cloud, \"Files for my other devices\".",
        " ফাইল শেয়ার করে না। সেখানে চালু করো: সেটিংস, ফোন ও ক্লাউড, \"আমার অন্য ডিভাইসের জন্য ফাইল\"।",
    ),
    ("Which one?\n", "কোনটা?\n"),
    ("Say a part of the file's name.", "ফাইলের নামের একটা অংশ বলো।"),
    (
        ". It begins there after your click, or by itself if you allowed that there.",
        "। সেখানে তোমার ক্লিকের পর শুরু হবে, বা তুমি অনুমতি দিয়ে থাকলে নিজে থেকে।",
    ),
    (
        " is off. It gets this when it is on.",
        " বন্ধ আছে। চালু হলে এটা পাবে।",
    ),
    ("Which computer: ", "কোন কম্পিউটার: "),
    ("? Say its name.", "? নামটা বলো।"),
    ("Asked on ", "যেখানে বলা হয়েছে: "),
    ("Copied: ", "কপি হয়েছে: "),
    ("The card is on your dashboard: ", "কার্ডটা তোমার ড্যাশবোর্ডে: "),
    (
        ". Press its round arrow to read it.",
        "। পড়তে গোল তীরে চাপ দাও।",
    ),
    ("Was this right? ", "এটা কি ঠিক ছিল? "),
    ("It is time for: ", "এখন সময়: "),
    (" parts are done", "টি ভাগ শেষ"),
    ("Send to ", "পাঠাও: "),
    ("Not sent to ", "পাঠানো হয়নি: "),
    (" suggested for the people book", "টি প্রস্তাব মানুষজনের জন্য"),
    (" parts done", "টি ভাগ শেষ"),
    (
        ", one waits for you in the Planner",
        ", একটি প্ল্যানারে তোমার অপেক্ষায়",
    ),
    (" wait for you in the Planner", "টি প্ল্যানারে তোমার অপেক্ষায়"),
    (" did not work", "টি হয়নি"),
    ("Please check: ", "দেখে নিও: "),
    (" to answer today: ", "টির উত্তর আজ দরকার: "),
    (
        "No mail needs an answer today. ",
        "আজ কোনো মেইলের উত্তর দরকার নেই। ",
    ),
    (" good to know, ", "টি জেনে রাখার মতো, "),
    (" can wait.", "টি পরে দেখলেও চলে।"),
    ("Mail: ", "মেইল: "),
    ("No new mail.", "নতুন মেইল নেই।"),
    ("Ready for ", "তৈরি: "),
    (
        "Say \"send it\", or click in the Planner",
        "বলো \"পাঠাও\", বা প্ল্যানারে ক্লিক করো",
    ),
    ("Sent to ", "পাঠানো হয়েছে: "),
    ("In your calendar", "তোমার ক্যালেন্ডারে"),
    ("Your calendar is empty", "তোমার ক্যালেন্ডার খালি"),
    (" this week", " এই সপ্তাহে"),
    (" The link is in the chat.", " লিংক চ্যাটে আছে।"),
    ("I found ", "পেয়েছি: "),
    (" did not answer your mail ", " তোমার মেইলের উত্তর দেয়নি: "),
    ("You wrote to ", "তুমি লিখেছিলে: "),
    (
        " is not in your people book. Add them in Settings, People, or say their mail address.",
        " তোমার মানুষজনের তালিকায় নেই। সেটিংসে, মানুষজন-এ যোগ করো, বা মেইল ঠিকানা বলো।",
    ),
    ("Which one: ", "কোনজন: "),
    ("Which file: ", "কোন ফাইল: "),
    (
        "? Say it again with the whole name.",
        "? পুরো নাম দিয়ে আবার বলো।",
    ),
    ("? Say its whole name.", "? পুরো নামটা বলো।"),
    (
        "Nothing has a day in the next 7 days.",
        "আগামী ৭ দিনে কিছু নেই।",
    ),
    (
        "Nothing was ticked off today, and that is fine.",
        "আজ কিছু শেষ হয়নি, তাতে সমস্যা নেই।",
    ),
    ("In the next 7 days: ", "আগামী ৭ দিনে: "),
    ("Your list is empty.", "তোমার তালিকা খালি।"),
    ("nothing on your list.", "তালিকায় কিছু নেই।"),
    (
        "One thing waits for you, see the Planner.",
        "একটি জিনিস তোমার অপেক্ষায়, প্ল্যানার দেখো।",
    ),
    (
        " things wait for you, see the Planner.",
        "টি জিনিস তোমার অপেক্ষায়, প্ল্যানার দেখো।",
    ),
    ("Nothing waits for you.", "তোমার অপেক্ষায় কিছু নেই।"),
    ("Nothing is unfinished.", "কোনো কাজ বাকি নেই।"),
    (" more tasks have no day.", "টি কাজের দিন ঠিক নেই।"),
    (" more task has no day.", "টি কাজের দিন ঠিক নেই।"),
    ("! I hear you well.", "! তোমাকে ভালো শুনছি।"),
    ("! Nice to meet you.", "! দেখা হয়ে ভালো লাগল।"),
    ("Hi, ", "হাই, "),
    ("Good morning", "শুভ সকাল"),
    ("Good evening", "শুভ সন্ধ্যা"),
    ("Done today: ", "আজ হয়েছে: "),
    ("My jobs: ", "আমার কাজ: "),
    ("I will do: ", "আমি করব: "),
    ("Reminders: ", "মনে করানো: "),
    ("Added: ", "যোগ করেছি: "),
    ("Moved: ", "সরিয়েছি: "),
    ("Done: ", "হয়ে গেছে: "),
    ("Late: ", "দেরি হয়েছে: "),
    ("Which one? ", "কোনটি? "),
    ("One task: ", "একটি কাজ: "),
    (" tasks: ", "টি কাজ: "),
    (" Well done!", " দারুণ!"),
    ("Yesterday", "গতকাল"),
    ("yesterday", "গতকাল"),
    ("Today", "আজ"),
    ("today", "আজ"),
    ("Tomorrow", "আগামীকাল"),
    ("tomorrow", "আগামীকাল"),
    ("Monday", "সোমবার"),
    ("Tuesday", "মঙ্গলবার"),
    ("Wednesday", "বুধবার"),
    ("Thursday", "বৃহস্পতিবার"),
    ("Friday", "শুক্রবার"),
    ("Saturday", "শনিবার"),
    ("Sunday", "রবিবার"),
    ("finished", "হয়েছে"),
    ("missed", "হয়নি"),
    ("let go", "বাদ গেছে"),
    ("stopped", "থেমেছে"),
    ("error", "সমস্যা হয়েছে"),
    (" at ", " "),
    (". ", "। "),
];

/// An answer in the language of the request, without the marks.
pub fn finish(said: &str, in_bangla: bool) -> String {
    if !in_bangla {
        return said.replace([FROM, TO], "");
    }
    let mut out = String::new();
    for (i, part) in said.split([FROM, TO]).enumerate() {
        // Every second part is the user's own.
        if i % 2 == 1 {
            out += part;
            continue;
        }
        let mut part = times(part);
        for (english, bangla) in PIECES {
            part = part.replace(english, bangla);
        }
        if let Some(rest) = part.strip_suffix('.') {
            part = format!("{rest}।");
        }
        out.extend(part.chars().map(|c| match c.to_digit(10) {
            Some(digit) => char::from_u32(0x09E6 + digit).unwrap_or(c),
            None => c,
        }));
    }
    out
}

/// "5:00 PM" as "বিকাল 5:00".
fn times(text: &str) -> String {
    let mut words: Vec<String> = text.split(' ').map(str::to_owned).collect();
    for at in (1..words.len()).rev() {
        let end = words[at].trim_end_matches(['.', ';', ',']).to_owned();
        let rest = words[at][end.len()..].to_owned();
        let hour = words[at - 1]
            .split_once(':')
            .and_then(|(hour, _)| hour.parse::<u32>().ok());
        let part = match (end.as_str(), hour) {
            ("AM", Some(12)) => "রাত",
            ("AM", Some(1..=4)) => "ভোর",
            ("AM", Some(_)) => "সকাল",
            ("PM", Some(12 | 1..=3)) => "দুপুর",
            ("PM", Some(4 | 5)) => "বিকাল",
            ("PM", Some(6 | 7)) => "সন্ধ্যা",
            ("PM", Some(_)) => "রাত",
            _ => continue,
        };
        words[at - 1] = format!("{part} {}{rest}", words[at - 1]);
        words.remove(at);
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{instant::bangla::is_bangla, ui::wording};

    #[test]
    fn the_list_is_whole_and_every_word_of_the_bar_is_in_it() {
        let all: Vec<_> = pairs().collect();
        assert_eq!(all.len(), LIST.lines().count(), "a line without a tab");
        assert_eq!(all.len(), WORDS.len(), "the same English twice");
        for (english, bangla) in all {
            assert!(!is_bangla(english) && is_bangla(bangla), "{english}");
        }
        for word in [
            wording::LISTENING,
            wording::THINKING,
            wording::FILES_SEEN,
            wording::COMPUTER_SEES,
            wording::COMPUTER_CONTROLS,
            wording::WORKING,
            wording::CHANGING,
            wording::DONE,
            wording::BEHIND,
            wording::JOB,
            wording::WATCHING,
            wording::PAUSED,
            wording::STOPPED,
            wording::ASKING,
            wording::CONFIRM,
            wording::CANCEL,
            wording::RESUME,
            wording::DO_IT,
            wording::EMPTY_BOX,
            wording::NO_KEYBOARD,
            wording::YOUR_TURN,
            wording::PROBLEM,
            wording::STUCK_WINDOW,
            wording::HEARD_NOTHING,
            wording::SAY_NAME,
            wording::NO_MICROPHONE,
            wording::NO_EARS,
            wording::NO_VOICE,
            wording::ONLY_MINE,
            wording::NOT_SURE,
            wording::CANNOT_CHECK,
            wording::NO_KEY,
            wording::WRITING_OVER,
            wording::WRITING_IDLE,
        ] {
            assert!(bangla(word).is_some(), "{word}");
        }
    }

    #[test]
    fn answers_are_in_bangla_and_the_users_words_stay() {
        let said = format!(
            "Added: {}, Friday at 5:00 PM.",
            own("Done today at Monday 5")
        );
        assert_eq!(
            finish(&said, true),
            "যোগ করেছি: Done today at Monday 5, শুক্রবার বিকাল ৫:০০।"
        );
        assert_eq!(
            finish(&said, false),
            "Added: Done today at Monday 5, Friday at 5:00 PM."
        );
    }
}
