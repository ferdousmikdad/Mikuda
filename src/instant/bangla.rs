//! Instant commands said in Bangla. A clear Bangla command is turned into the
//! English words the instant commands already know, so every check and rule
//! stays the same. Anything that is not clearly one of these goes to the brain
//! as it was said. The answer is given back in Bangla.
//!
//! Bangla puts the verb last: "ক্রোম খোলো" is "Chrome open".

/// Whether the text is written in Bangla letters.
pub fn is_bangla(text: &str) -> bool {
    text.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c))
}

/// Bangla letters such as "ড়" can be written as one letter or as two. Here
/// they are always one, and Bangla digits are written as ours.
fn plain_letters(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\u{09BC}' => match out.pop() {
                Some('\u{09A1}') => out.push('\u{09DC}'),
                Some('\u{09A2}') => out.push('\u{09DD}'),
                Some('\u{09AF}') => out.push('\u{09DF}'),
                Some(other) => {
                    out.push(other);
                    out.push(c);
                }
                None => out.push(c),
            },
            '\u{09E6}'..='\u{09EF}' => out.push(char::from(b'0' + (c as u32 - 0x09E6) as u8)),
            c => out.push(c),
        }
    }
    out
}

/// Whether two words are the same, however their letters were written.
fn same(a: &str, b: &str) -> bool {
    plain_letters(a) == plain_letters(b)
}

/// One space between words, no full stop at the end, no commas.
pub fn plain(text: &str) -> String {
    let text = plain_letters(text).replace([',', '?', '!', '\u{0964}'], " ");
    let text = text.trim().trim_end_matches('.');
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `words` without one of `ends` at its end.
fn strip_end<'a>(words: &'a str, end: &str) -> Option<&'a str> {
    words.strip_suffix(plain_letters(end).as_str())
}

fn strip_start<'a>(words: &'a str, start: &str) -> Option<&'a str> {
    words.strip_prefix(plain_letters(start).as_str())
}

/// Polite words around a request.
fn bare(mut words: &str) -> &str {
    const BEFORE: [&str; 7] = ["হে ", "হেই ", "মিকুডা ", "প্লিজ ", "একটু ", "দয়া করে ", "আচ্ছা "];
    const AFTER: [&str; 4] = [" প্লিজ", " তো", " একটু", " এখন"];
    loop {
        let before = words;
        for start in BEFORE {
            words = strip_start(words, start).unwrap_or(words);
        }
        for end in AFTER {
            words = strip_end(words, end).unwrap_or(words);
        }
        if words == before {
            return words;
        }
    }
}

/// Whole commands, said one way or another.
const PHRASES: &[(&[&str], &str)] = &[
    (
        &[
            "নিচে স্ক্রল করো",
            "নিচে যাও",
            "নিচে নামো",
            "স্ক্রল ডাউন",
            "স্ক্রল ডাউন করো",
        ],
        "scroll down",
    ),
    (
        &[
            "উপরে স্ক্রল করো",
            "উপরে যাও",
            "উপরে ওঠো",
            "স্ক্রল আপ",
            "স্ক্রল আপ করো",
        ],
        "scroll up",
    ),
    (&["কপি করো"], "copy"),
    (&["পেস্ট করো"], "paste"),
    (&["কাট করো"], "cut"),
    (&["আনডু করো", "আগের মতো করো"], "undo"),
    (&["রিডু করো"], "redo"),
    (
        &["সব সিলেক্ট করো", "সব নির্বাচন করো", "সিলেক্ট অল করো"],
        "select all",
    ),
    (&["সেভ করো"], "save"),
    (&["নতুন ট্যাব খোলো", "নতুন ট্যাব"], "new tab"),
    (&["ট্যাব বন্ধ করো", "ট্যাবটা বন্ধ করো"], "close tab"),
    (&["বন্ধ করা ট্যাব খোলো", "আগের ট্যাব আবার খোলো"], "reopen tab"),
    (&["পরের ট্যাবে যাও", "পরের ট্যাব"], "next tab"),
    (&["আগের ট্যাবে যাও", "আগের ট্যাব"], "previous tab"),
    (&["রিফ্রেশ করো", "রিলোড করো"], "refresh"),
    (
        &["পেছনে যাও", "পিছনে যাও", "ব্যাক করো", "আগের পেজে যাও"],
        "go back",
    ),
    (&["সামনে যাও", "পরের পেজে যাও"], "go forward"),
    (&["জুম ইন করো"], "zoom in"),
    (&["জুম আউট করো"], "zoom out"),
    (&["ডেস্কটপ দেখাও", "ডেস্কটপে যাও"], "show desktop"),
    (
        &[
            "পরের স্ক্রিনে যাও",
            "পরের স্ক্রিন",
            "স্ক্রিন বদলাও",
            "অন্য স্ক্রিনে যাও",
        ],
        "next screen",
    ),
    (&["আগের স্ক্রিনে যাও", "আগের স্ক্রিন"], "previous screen"),
    (
        &[
            "আমার স্ক্রিনে ফিরে যাও",
            "আমার স্ক্রিনে ফিরে আসো",
            "আমার স্ক্রিনে যাও",
            "এই স্ক্রিনে ফিরে আসো",
        ],
        "go back to my screen",
    ),
    (&["সব মিনিমাইজ করো", "সব ছোট করো"], "minimize all"),
    (
        &["কী কী খোলা আছে", "কি কি খোলা আছে", "কী খোলা আছে", "কি খোলা আছে"],
        "what is open",
    ),
    (
        &["টাইমার বন্ধ করো", "টাইমার বাতিল করো", "টাইমার থামাও"],
        "cancel the timer",
    ),
    (
        &["আর কত সময় বাকি", "কত সময় বাকি", "আর কতক্ষণ বাকি", "কতক্ষণ বাকি"],
        "how much time is left",
    ),
];

/// "Do this and come back to this screen": the request without that end.
pub fn then_back(request: &str) -> Option<String> {
    const PLACES: [&str; 3] = ["এই স্ক্রিনে", "আমার স্ক্রিনে", "এখানে"];
    const COMES: [&str; 4] = ["ফিরে আসো", "ফিরে এসো", "ফিরে যাও", "ফিরে আসবে"];
    let mut spoken: Vec<&str> = request.split_whitespace().collect();
    let count = |text: &str| text.split_whitespace().count();
    let long = PLACES.iter().find_map(|place| {
        COMES.iter().find_map(|come| {
            let end = format!("{place} {come}");
            let at = spoken.len().checked_sub(count(&end))?;
            same(&plain(&spoken[at..].join(" ")), &end).then_some(at)
        })
    })?;
    spoken.truncate(long);
    if spoken.last().is_some_and(|last| {
        ["তারপর", "এরপর", "এবং", "আর"]
            .iter()
            .any(|and| same(last, and))
    }) {
        spoken.pop();
    }
    let task = spoken.join(" ");
    let task = task.trim_end_matches([',', '\u{0964}']).trim();
    (!task.is_empty()).then(|| task.to_owned())
}

/// Ways to say "do" at the end, all written as "করো".
const DO: [&str; 7] = [
    " করে দাও",
    " করে দিন",
    " করে দে",
    " করুন",
    " করেন",
    " কর",
    " করো",
];

fn with_do(words: &str) -> String {
    for ending in DO {
        if let Some(rest) = strip_end(words, ending) {
            return format!("{rest} করো");
        }
    }
    words.to_owned()
}

/// Apps and sites, as Whisper writes them in Bangla letters.
const NAMES: &[(&str, &str)] = &[
    ("গুগল ক্রোম", "google chrome"),
    ("ক্রোম", "chrome"),
    ("গুগল", "google"),
    ("ইউটিউব", "youtube"),
    ("জিমেইল", "gmail"),
    ("গিটহাব", "github"),
    ("উইকিপিডিয়া", "wikipedia"),
    ("ফিগমা", "figma"),
    ("ক্যালকুলেটর", "calculator"),
    ("ক্যালকুলেটার", "calculator"),
    ("নোটপ্যাড", "notepad"),
    ("নোট প্যাড", "notepad"),
    ("ফাইল এক্সপ্লোরার", "file explorer"),
    ("সেটিংস", "settings"),
    ("সেটিং", "settings"),
    ("মাইক্রোসফট এজ", "microsoft edge"),
    ("এজ", "edge"),
    ("ফটোশপ", "photoshop"),
    ("এক্সেল", "excel"),
    ("ওয়ার্ড", "word"),
    ("পাওয়ারপয়েন্ট", "powerpoint"),
    ("স্পটিফাই", "spotify"),
    ("হোয়াটসঅ্যাপ", "whatsapp"),
    ("টেলিগ্রাম", "telegram"),
    ("ডিসকর্ড", "discord"),
    ("ভিএস কোড", "vs code"),
    ("পেইন্ট", "paint"),
    ("ক্যামেরা", "camera"),
    ("ক্যালেন্ডার", "calendar"),
    ("টার্মিনাল", "terminal"),
    ("ফায়ারফক্স", "firefox"),
    ("ফেসবুক", "facebook.com"),
    ("টাস্ক ম্যানেজার", "task manager"),
    ("স্নিপিং টুল", "snipping tool"),
    ("ঘড়ি", "clock"),
];

/// "এটা" and the like: the window in front.
const THIS: [&str; 6] = ["এটা", "এটি", "এই উইন্ডো", "উইন্ডোটা", "এই অ্যাপ", "অ্যাপটা"];

/// The English name of an app said in Bangla, or as it was if it is written
/// in English letters already.
fn name(said: &str) -> Option<String> {
    let said = said.trim();
    if said.is_empty() {
        return None;
    }
    if THIS.iter().any(|this| same(this, said)) {
        return Some("it".into());
    }
    if !is_bangla(said) {
        return Some(said.to_owned());
    }
    // "ক্রোমটা", "ক্রোমে", "ক্রোমের": the name with an ending.
    let forms = std::iter::once(said).chain(
        ["টা", "টি", "তে", "ের", "র", "ে", " এ", "এ"]
            .into_iter()
            .filter_map(|ending| strip_end(said, ending).filter(|rest| !rest.is_empty())),
    );
    for form in forms {
        if let Some((_, english)) = NAMES.iter().find(|(bangla, _)| same(bangla, form)) {
            return Some((*english).into());
        }
    }
    None
}

/// Words at the end that ask to open something.
const OPEN: [&str; 11] = [
    "খুলে দাও",
    "খুলে দিন",
    "খোলো",
    "খুলো",
    "খোল",
    "খুলুন",
    "ওপেন করো",
    "চালু করো",
    "চালাও",
    "লঞ্চ করো",
    "স্টার্ট করো",
];
const GO: [&str; 5] = ["যাও", "চলো", "যান", "সুইচ করো", "নিয়ে যাও"];
const CLOSE: [&str; 2] = ["বন্ধ করো", "ক্লোজ করো"];
const SMALL: [&str; 2] = ["মিনিমাইজ করো", "ছোট করো"];
const BIG: [&str; 2] = ["ম্যাক্সিমাইজ করো", "বড় করো"];
const SEARCH: [&str; 7] = [
    "সার্চ করো",
    "খোঁজো",
    "খুঁজো",
    "খোঁজ",
    "খুঁজে দাও",
    "খুঁজে দেখাও",
    "খোঁজ করো",
];
const TYPE: [&str; 4] = ["লেখো", "লিখে দাও", "টাইপ করো", "লিখো"];
const CLICK: [&str; 3] = ["ক্লিক করো", "চাপো", "প্রেস করো"];
const PLAY: [&str; 2] = ["প্লে করো", "বাজাও"];

/// What comes before one of `verbs` at the end.
fn before<'a>(words: &'a str, verbs: &[&str]) -> Option<&'a str> {
    verbs.iter().find_map(|verb| {
        let rest = strip_end(words, verb)?.strip_suffix(' ')?;
        (!rest.is_empty()).then_some(rest)
    })
}

/// The text to type: "লেখো আমি আসছি" or "আমি আসছি টাইপ করো". Kept as it
/// was said, with its punctuation. "চিঠি লিখে দাও" asks to write a letter,
/// so "লেখো" counts only at the start.
fn to_type(text: &str) -> Option<String> {
    let text = text.trim();
    for verb in TYPE {
        if let Some(rest) = text.strip_prefix(verb).and_then(|r| r.strip_prefix(' ')) {
            return Some(rest.trim().to_owned());
        }
    }
    let end = text.trim_end_matches(['\u{0964}', '.', '!']).trim_end();
    for verb in ["টাইপ করো", "টাইপ করে দাও"] {
        if let Some(rest) = end.strip_suffix(verb).and_then(|r| r.strip_suffix(' ')) {
            return Some(rest.trim().to_owned());
        }
    }
    None
}

/// "5 মিনিটের টাইমার দাও".
fn timer(words: &str) -> Option<String> {
    let rest = ["টাইমার দাও", "টাইমার সেট করো", "টাইমার চালু করো", "টাইমার"]
        .iter()
        .find_map(|end| strip_end(words, end))?
        .trim();
    let (count, unit) = rest.split_once(' ')?;
    let count: u32 = count.parse().ok()?;
    let unit = match unit.trim() {
        "সেকেন্ডের" | "সেকেন্ড" => "second",
        "মিনিটের" | "মিনিট" => "minute",
        "ঘণ্টার" | "ঘন্টার" | "ঘণ্টা" | "ঘন্টা" => {
            "hour"
        }
        _ => return None,
    };
    let plural = if count == 1 { "" } else { "s" };
    Some(format!("set a timer for {count} {unit}{plural}"))
}

/// The English for a Bangla command, if it is a clear one.
pub fn english(text: &str) -> Option<String> {
    if !is_bangla(text) || text.contains(['\n', '\r']) {
        return None;
    }
    if let Some(typed) = to_type(text) {
        return (!typed.is_empty()).then(|| format!("type \"{typed}\""));
    }
    let words = plain(text);
    let words = with_do(bare(&words));
    let words = words.as_str();
    for (said, english) in PHRASES {
        if said.iter().any(|one| same(one, words)) {
            return Some((*english).into());
        }
    }
    if let Some(order) = timer(words) {
        return Some(order);
    }
    // "গুগলে বিড়াল খোঁজো", "ইউটিউবে গান সার্চ করো".
    if let Some(query) = before(words, &SEARCH) {
        for (site, english) in [
            ("ইউটিউবে ", "search youtube for "),
            ("ইউটিউব এ ", "search youtube for "),
            ("গুগলে ", "search "),
            ("গুগল এ ", "search "),
        ] {
            if let Some(query) = strip_start(query, site) {
                return Some(format!("{english}{query}"));
            }
        }
        return Some(format!("search {query}"));
    }
    if let Some(thing) = before(words, &CLOSE) {
        return Some(format!("close {}", name(thing)?));
    }
    if let Some(thing) = before(words, &SMALL) {
        return Some(format!("minimize {}", name(thing)?));
    }
    if let Some(thing) = before(words, &BIG) {
        return Some(format!("maximize {}", name(thing)?));
    }
    if let Some(thing) = before(words, &CLICK) {
        let thing = thing.strip_suffix(" এ").unwrap_or(thing);
        return Some(format!(
            "click {}",
            name(thing).unwrap_or_else(|| thing.into())
        ));
    }
    if let Some(thing) = before(words, &PLAY) {
        return Some(format!(
            "play {}",
            name(thing).unwrap_or_else(|| thing.into())
        ));
    }
    if let Some(thing) = before(words, &OPEN) {
        return Some(format!("open {}", name(thing)?));
    }
    if let Some(thing) = before(words, &GO) {
        return Some(format!("go to {}", name(thing)?));
    }
    None
}

/// "5 minutes" as it is said in Bangla, with "of" at the end: "5 মিনিটের".
fn length_of(time: &str) -> String {
    let said = time
        .replace(" and ", " ")
        .replace(" seconds", " সেকেন্ড")
        .replace(" second", " সেকেন্ড")
        .replace(" minutes", " মিনিট")
        .replace(" minute", " মিনিট")
        .replace(" hours", " ঘণ্টা")
        .replace(" hour", " ঘণ্টা");
    if said.ends_with("ঘণ্টা") {
        format!("{said}র")
    } else {
        format!("{said}ের")
    }
}

/// The answer to a Bangla command, in Bangla. What is not known stays as it
/// was.
pub fn answer(said: &str) -> String {
    let made = |rest: Option<&str>, after: &str| {
        rest.map(|name| {
            let name = name.trim_end_matches('.');
            let name = if name == "the window" {
                "উইন্ডোটা"
            } else {
                name
            };
            format!("{name} {after}")
        })
    };
    let fixed = match said {
        "Scrolled down." => Some("নিচে স্ক্রল করেছি।".to_owned()),
        "Scrolled up." => Some("উপরে স্ক্রল করেছি।".to_owned()),
        "Typed it." => Some("লিখে দিয়েছি।".to_owned()),
        "There is no timer." => Some("কোনো টাইমার নেই।".to_owned()),
        "Cancelled the timer." => Some("টাইমার বাতিল করেছি।".to_owned()),
        "Nothing is open." => Some("কিছুই খোলা নেই।".to_owned()),
        _ => None,
    };
    let timer = said
        .strip_prefix("Timer set for ")
        .map(|time| format!("{} টাইমার দিয়েছি।", length_of(time.trim_end_matches('.'))));
    let open = said
        .strip_prefix("You have ")
        .and_then(|rest| rest.strip_suffix(" open."));
    fixed
        .or(timer)
        .or_else(|| made(said.strip_prefix("Opened "), "খুলেছি।"))
        .or_else(|| made(said.strip_prefix("Switched to "), "এ গিয়েছি।"))
        .or_else(|| made(said.strip_prefix("Now in "), "এ এসেছি।"))
        .or_else(|| made(said.strip_prefix("Back in "), "এ ফিরে এসেছি।"))
        .or_else(|| made(said.strip_prefix("Closed "), "বন্ধ করেছি।"))
        .or_else(|| made(said.strip_prefix("Minimized "), "ছোট করেছি।"))
        .or_else(|| made(said.strip_prefix("Maximized "), "বড় করেছি।"))
        .or_else(|| made(said.strip_prefix("Pressed "), "চেপেছি।"))
        .or_else(|| made(said.strip_suffix(" is already open."), "খোলাই আছে।"))
        .or_else(|| made(open, "খোলা আছে।"))
        .unwrap_or_else(|| said.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bangla_commands_become_the_english_ones() {
        for (said, wanted) in [
            ("ক্রোম খোলো।", "open chrome"),
            ("গুগল ক্রোম খুলে দাও", "open google chrome"),
            ("হে মিকুডা, ক্যালকুলেটর খুলুন", "open calculator"),
            ("Figma খোলো", "open figma"),
            ("নোটপ্যাড বন্ধ করো", "close notepad"),
            ("এটা বন্ধ করুন", "close it"),
            ("এটা ছোট করো", "minimize it"),
            ("ক্রোমটা বড় করো", "maximize chrome"),
            ("ক্রোমে যাও", "go to chrome"),
            ("নিচে স্ক্রল করো", "scroll down"),
            ("উপরে যাও।", "scroll up"),
            ("কপি করে দাও", "copy"),
            ("পরের স্ক্রিনে যাও", "next screen"),
            ("আমার স্ক্রিনে ফিরে যাও।", "go back to my screen"),
            ("নতুন ট্যাব খোলো", "new tab"),
            ("কী কী খোলা আছে?", "what is open"),
            ("গুগলে বিড়াল খোঁজো", "search বিড়াল"),
            ("ইউটিউবে বাংলা গান সার্চ করো", "search youtube for বাংলা গান"),
            ("৫ মিনিটের টাইমার দাও", "set a timer for 5 minutes"),
            ("১ ঘণ্টার টাইমার", "set a timer for 1 hour"),
            ("টাইমার বাতিল করো", "cancel the timer"),
            ("লেখো আমি ভালো আছি।", "type \"আমি ভালো আছি।\""),
            ("আমি আসছি টাইপ করো", "type \"আমি আসছি\""),
        ] {
            assert_eq!(english(said), Some(plain_letters(wanted)), "{said}");
        }
        // The letter "ড়" written as two letters is the same word.
        assert_eq!(
            english("ক্রোমটা বড\u{09BC} করো").as_deref(),
            Some("maximize chrome")
        );
    }

    #[test]
    fn coming_back_is_heard_in_bangla_too() {
        let task = |said| then_back(said);
        assert_eq!(
            task("ক্রোম খোলো, তারপর এই স্ক্রিনে ফিরে আসো।").as_deref(),
            Some("ক্রোম খোলো")
        );
        assert_eq!(task("কাজটা করে এখানে ফিরে এসো").as_deref(), Some("কাজটা করে"));
        assert_eq!(task("এই স্ক্রিনে ফিরে আসো"), None);
        assert_eq!(task("ক্রোম খোলো"), None);
    }

    #[test]
    fn what_is_not_clear_goes_to_the_brain() {
        for said in [
            "আমাকে একটা গল্প বলো",
            "অজানা জিনিস খোলো",
            "আজকের আবহাওয়া কেমন",
            "একটা চিঠি লিখে দাও",
            "open chrome",
            "",
        ] {
            assert_eq!(english(said), None, "{said}");
        }
    }

    #[test]
    fn the_answer_comes_back_in_bangla() {
        assert_eq!(answer("Opened Google Chrome."), "Google Chrome খুলেছি।");
        assert_eq!(answer("Scrolled down."), "নিচে স্ক্রল করেছি।");
        assert_eq!(answer("Closed the window."), "উইন্ডোটা বন্ধ করেছি।");
        assert_eq!(answer("Timer set for 5 minutes."), "5 মিনিটের টাইমার দিয়েছি।");
        assert_eq!(answer("Timer set for 1 hour."), "1 ঘণ্টার টাইমার দিয়েছি।");
        assert_eq!(answer("Something new."), "Something new.");
    }
}
