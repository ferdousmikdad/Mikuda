//! Fixed words that the model has no say in. "Don't delete this" must never
//! delete, however sure the model is. The same as `brain/careful.py` in the
//! small brain's own repository; an ignored test compares them.
//!
//! `HARM`: any no, if, question or "already" goes to the main brain. `LIGHT`:
//! never held back. The rest is harmless and can be taken back: there a "no"
//! counts only when it is about the job, not when it is the reason.

const ENGLISH: [&str; 34] = [
    "never", "not", "no", "without", "cannot", "stop", "wait", "if", "when", "until", "unless",
    "after", "before", "did", "have", "has", "was", "were", "is", "are", "already", "yet", "what",
    "why", "how", "who", "don't", "dont", "doesn't", "doesnt", "can't", "cant", "won't", "wont",
];
const BANGLISH: [&str; 24] = [
    "na", "nai", "noy", "ni", "ki", "kina", "kivabe", "keno", "jodi", "jokhon", "pore", "por",
    "age", "thak", "daraw", "korbo", "hoise", "hoyche", "gese", "geche", "naki", "korba", "korio",
    "korle",
];
const BANGLA: [&str; 17] = [
    "না",
    "নাই",
    "নেই",
    "নয়",
    "নি",
    "কি",
    "কী",
    "কিনা",
    "কীভাবে",
    "কেন",
    "যদি",
    "যখন",
    "পরে",
    "পর",
    "আগে",
    "থাক",
    "দাঁড়াও",
];
/// A mistake here is noticed at once and taken back with a word.
const LIGHT: [&str; 23] = [
    "louder",
    "quieter",
    "mute",
    "next_song",
    "play_pause",
    "scroll_down",
    "scroll_up",
    "other_one",
    "undo",
    "redo",
    "reminder",
    "timer",
    "find_file",
    "search",
    "remember",
    "again",
    "type",
    "brighter",
    "dimmer",
    "zoom_in",
    "zoom_out",
    "refresh",
    "show_desktop",
];

/// Work or privacy can be lost, or others see it. "press" may be any button.
const HARM: [&str; 9] = [
    "close",
    "delete",
    "pay",
    "press",
    "publish",
    "restart",
    "send",
    "shut_down",
    "sleep",
];
const FILLER: [&str; 25] = [
    "accha",
    "and",
    "arey",
    "bhai",
    "can",
    "could",
    "ebar",
    "ekhon",
    "ektu",
    "hey",
    "just",
    "mikuda",
    "now",
    "ok",
    "okay",
    "please",
    "so",
    "would",
    "you",
    "আচ্ছা",
    "একটু",
    "এখন",
    "এবার",
    "ভাই",
    "মিকুদা",
];
/// These hold back wherever they stand.
const ALWAYS: [&str; 72] = [
    "after",
    "already",
    "ashle",
    "asle",
    "before",
    "bolle",
    "darao",
    "daraw",
    "dile",
    "ele",
    "gele",
    "hold",
    "hole",
    "if",
    "jodi",
    "jokhon",
    "kali",
    "kalke",
    "kano",
    "kemne",
    "keno",
    "khulle",
    "ki",
    "kina",
    "kivabe",
    "korba",
    "korle",
    "later",
    "naki",
    "never",
    "nile",
    "once",
    "parle",
    "pele",
    "stop",
    "thak",
    "thakle",
    "thamo",
    "tomorrow",
    "unless",
    "until",
    "wait",
    "when",
    "whenever",
    "without",
    "yet",
    "আসলে",
    "এলে",
    "করলে",
    "কাল",
    "কালকে",
    "কি",
    "কিনা",
    "কিভাবে",
    "কী",
    "কীভাবে",
    "কেন",
    "খুললে",
    "গেলে",
    "থাক",
    "থাকলে",
    "থামো",
    "দাঁড়াও",
    "দিলে",
    "নাকি",
    "নিলে",
    "পারলে",
    "পেলে",
    "বললে",
    "যখন",
    "যদি",
    "হলে",
];
/// A question when the sentence begins with it.
const ASKS: [&str; 22] = [
    "am", "are", "did", "didn't", "do", "does", "has", "have", "haven't", "how", "is", "isn't",
    "shall", "should", "was", "were", "what", "where", "which", "who", "why", "will",
];
const SOMEBODY: [&str; 7] = ["he", "i", "it", "nobody", "she", "they", "we"];
const FEELS: [&str; 6] = ["have", "hear", "know", "like", "see", "understand"];
const NO: [&str; 10] = [
    "na",
    "nai",
    "nei",
    "ni",
    "noy",
    "না",
    "নাই",
    "নি",
    "নেই",
    "নয়",
];
const ORDER: [&str; 85] = [
    "anen",
    "ano",
    "banao",
    "banaw",
    "bosao",
    "boshao",
    "chalao",
    "charo",
    "cholo",
    "dao",
    "daw",
    "de",
    "dekhao",
    "den",
    "dhoro",
    "din",
    "felen",
    "felo",
    "jao",
    "jaw",
    "khol",
    "kholo",
    "khujo",
    "khulen",
    "khulo",
    "koiren",
    "kor",
    "koren",
    "koro",
    "korun",
    "lagao",
    "lagaw",
    "mar",
    "maro",
    "namao",
    "namaw",
    "nao",
    "naw",
    "nen",
    "ney",
    "rakh",
    "rakhen",
    "rakho",
    "sorao",
    "soraw",
    "thakuk",
    "tolo",
    "uthao",
    "আনেন",
    "আনো",
    "উঠাও",
    "ওঠাও",
    "কর",
    "করুন",
    "করেন",
    "করো",
    "খুলুন",
    "খুলো",
    "খোঁজো",
    "খোল",
    "খোলো",
    "চলো",
    "চালাও",
    "ছাড়ো",
    "তোলো",
    "থাকুক",
    "দাও",
    "দিন",
    "দে",
    "দেখাও",
    "দেন",
    "ধরো",
    "নাও",
    "নামাও",
    "নেন",
    "ফেলেন",
    "ফেলো",
    "বসাও",
    "বানাও",
    "মারো",
    "যাও",
    "রাখেন",
    "রাখো",
    "লাগাও",
    "সরাও",
];
/// They only end like "I will".
const NOT_VERBS: [&str; 9] = [
    "browse",
    "close",
    "database",
    "mouse",
    "please",
    "use",
    "ট্যাব",
    "সব",
    "সবাই",
];
/// "I will", "I have".
const DONE: [&str; 14] = [
    "cho",
    "che",
    "chi",
    "chen",
    "se",
    "si",
    "lam",
    "bo",
    "ছ",
    "ছে",
    "ছি",
    "ছেন",
    "লাম",
    "ব",
];

fn among(list: &[&str], word: &str) -> bool {
    list.iter().any(|one| super::letters::one_way(one) == word)
}

fn ends(word: &str, how: &[&str]) -> bool {
    !among(&NOT_VERBS, word)
        && how
            .iter()
            .any(|end| word.ends_with(end) && word.chars().count() >= end.chars().count() + 2)
}

/// Whether a no, an if or a question is about the job itself.
fn about_the_job(text: &str, may_stop: bool) -> bool {
    let mut words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || ",;!?।\"".contains(c))
        .map(|word| word.trim_matches('.'))
        .filter(|word| !word.is_empty() && !(may_stop && *word == "stop"))
        .collect();
    let first = words.iter().position(|word| !among(&FILLER, word));
    words.drain(..first.unwrap_or(words.len()));
    if words
        .first()
        .is_none_or(|word| *word == "not" || ASKS.contains(word))
    {
        return true;
    }
    let last = words.iter().rposition(|word| among(&ORDER, word));
    let held = words.iter().enumerate().any(|(i, word)| {
        let word = *word;
        let before = if i > 0 { words[i - 1] } else { "" };
        let after = words.get(i + 1).copied().unwrap_or("");
        let do_not = word == "do" && after == "not";
        let says = if do_not {
            words.get(i + 2).copied().unwrap_or("")
        } else {
            after
        };
        among(&ALWAYS, word)
            || (do_not || matches!(word, "don't" | "dont"))
                && !(SOMEBODY.contains(&before) && FEELS.contains(&says))
            || matches!(
                word,
                "can't" | "cant" | "cannot" | "won't" | "wont" | "doesn't" | "doesnt"
            ) && matches!(before, "you" | "")
            || word == "should" && after == "i"
            || word == "tell" && after == "me"
            || word == "how" && matches!(after, "to" | "do")
            || word == "not" && (before == "or" || after == "to")
            // "zip koro na", "zip na koro", and a no with no order after it.
            || among(&NO, word)
                && (last.is_none_or(|last| last < i)
                    || among(&ORDER, before)
                    || among(&ORDER, after))
            // "mail er por", "10 minute pore": later. "pore lagbe": only why.
            || matches!(word, "por" | "pore" | "পর" | "পরে")
                && !(matches!(after, "lagbe" | "লাগবে") || ends(after, &["bo", "ব"]))
            || matches!(word, "age" | "আগে") && before.ends_with(['r', 'র'])
    });
    // No order at all, but "I will" or "I have".
    held || last.is_none() && words.iter().any(|word| ends(word, &DONE))
}

/// "nevre send it" is a no too.
fn misspelled_no(text: &str) -> bool {
    text.split_whitespace()
        .map(|word| word.trim_matches([',', '.', ';', '!', '?']))
        .filter(|word| word.chars().count() >= 4 && *word != "dont")
        .any(|word| {
            ["never", "don't"].iter().any(|no| {
                word.as_bytes()[0] == no.as_bytes()[0]
                    && super::letters::distance(word.as_bytes(), no.as_bytes()) == 1
            })
        })
}

/// Whether this must go to the main brain, whatever the model says.
pub fn held_back(request: &str, action: &str) -> bool {
    if LIGHT.contains(&action) {
        return false;
    }
    let text = super::letters::one_way(&request.to_lowercase()).replace('’', "'");
    if misspelled_no(&text) {
        return true;
    }
    if !HARM.contains(&action) {
        return about_the_job(&text, action == "record_screen");
    }
    let whole = text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '_');
    let parts = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    let words: Vec<&str> = whole.chain(parts).filter(|w| !w.is_empty()).collect();
    words.iter().any(|word| {
        ENGLISH.contains(word)
            || BANGLISH.contains(word)
            || *word == "korar"
            // "pathabo", "koreche": will I, has it.
            || word.is_ascii()
                && ["bo", "cho", "che", "chi"]
                    .iter()
                    .any(|end| word.strip_suffix(end).is_some_and(|w| w.len() >= 3))
    }) || text.contains("should i")
        || text.contains("hold on")
        || text.split_whitespace().any(|word| {
            BANGLA.iter().any(|no| super::letters::one_way(no) == word)
                || !word.starts_with("মুছ")
                    // "all" and "tab" only end like "I will".
                    && !matches!(word, "সব" | "ট্যাব")
                    && ["ব", "ছ", "ছে", "ছি", "নি"]
                        .iter()
                        .any(|end| word.len() > end.len() && word.ends_with(end))
        })
}
