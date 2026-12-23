//! Fixed words that the model has no say in. "Don't delete this" must never
//! delete, however sure the model is. The same as `brain/careful.py` in the
//! small brain's own repository.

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

/// Whether this must go to the main brain, whatever the model says.
pub fn held_back(request: &str, action: &str) -> bool {
    if LIGHT.contains(&action) {
        return false;
    }
    let text = super::letters::one_way(&request.to_lowercase()).replace('’', "'");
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
                    && ["ব", "ছ", "ছে", "ছি", "নি"]
                        .iter()
                        .any(|end| word.len() > end.len() && word.ends_with(end))
        })
}
