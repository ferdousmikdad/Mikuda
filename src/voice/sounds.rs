//! How a word that is in no list is said: from its letters, by rules. Made for
//! names first, as those are most of what the lists lack.

/// Every sound used here. Each gets a word of its own in the word list, and
/// the voice joins words written with "-" with no gap between them. So any
/// word can be given to it sound by sound.
const SOUNDS: [&str; 44] = [
    "ˈ", "ˌ", "ɑ", "æ", "ə", "ɛ", "ɪ", "i", "ʊ", "u", "ʌ", "ɔ", "ɜ", "A", "I", "O", "W", "Y", "b",
    "d", "f", "h", "j", "k", "l", "m", "n", "p", "s", "t", "v", "w", "z", "ɡ", "ŋ", "ɹ", "ʃ", "ʒ",
    "ʤ", "ʧ", "θ", "ð", "ᵊ", "ᵻ",
];

/// Lines for the word list, one for each sound.
pub fn lines() -> String {
    let line = |(n, sound): (usize, &&str)| format!("zq{n} {sound}\n");
    SOUNDS.iter().enumerate().map(line).collect()
}

/// The sounds as one word for the voice.
fn joined(sounds: &[&str]) -> String {
    let names: Vec<_> = sounds
        .iter()
        .filter_map(|sound| SOUNDS.iter().position(|s| s == sound))
        .map(|n| format!("zq{n}"))
        .collect();
    names.join("-")
}

/// Without accents, which the rules do not know.
fn plain(word: &str) -> String {
    let mut out = String::new();
    for c in word.to_lowercase().chars() {
        out.push_str(match c {
            'à' | 'á' | 'â' | 'ã' | 'å' | 'ā' | 'ą' | 'ă' => "a",
            'ä' | 'æ' => "e",
            'ç' | 'ć' => "c",
            'č' => "ch",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => "i",
            'ł' => "l",
            'ñ' | 'ń' | 'ň' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => "o",
            'ř' => "r",
            'š' | 'ş' | 'ś' => "sh",
            'ß' => "ss",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => "u",
            'ý' | 'ÿ' => "y",
            'ž' | 'ź' | 'ż' => "z",
            'ğ' => "g",
            _ => {
                out.push(c);
                continue;
            }
        });
    }
    out
}

fn vowel(c: u8) -> bool {
    b"aeiou".contains(&c)
}

/// A word as the voice can say it, or nothing if its letters are to be named:
/// "PDF", "src" and "xkcd" are not words one can say.
pub fn out(word: &str) -> Option<String> {
    let (stem, owner) = match word.strip_suffix("'s") {
        Some(stem) => (stem, true),
        None => (word, false),
    };
    let capitals = stem.chars().all(char::is_uppercase) && stem.len() <= 5;
    let small = stem.len() <= 3 && stem.chars().all(char::is_lowercase);
    let letters = plain(stem).replace('\'', "");
    let sayable = letters.bytes().all(|c| c.is_ascii_lowercase())
        && letters.bytes().any(|c| vowel(c) || c == b'y')
        && !letters
            .as_bytes()
            .windows(5)
            .any(|w| !w.iter().any(|&c| vowel(c) || c == b'y'));
    if capitals || small || !sayable {
        return None;
    }
    let mut sounds = of(&letters);
    if owner {
        sounds.extend(match sounds.last() {
            Some(&("p" | "t" | "k" | "f" | "θ")) => &["s"][..],
            Some(&("s" | "z" | "ʃ" | "ʒ" | "ʧ" | "ʤ")) => &["ᵻ", "z"],
            _ => &["z"],
        });
    }
    Some(joined(&sounds))
}

/// A piece of a word: the letters of one sound or of a few.
enum Piece {
    Still(&'static [&'static str]),
    /// Where the vowel letters are, and how many.
    Vowel(usize, usize),
}

/// Two or three letters that make one sound, longest first.
const TOGETHER: [(&str, &[&str]); 25] = [
    ("sch", &["ʃ"]),
    ("tch", &["ʧ"]),
    ("chh", &["ʧ"]),
    ("ch", &["ʧ"]),
    ("sh", &["ʃ"]),
    ("th", &["θ"]),
    ("ph", &["f"]),
    ("kh", &["k"]),
    ("bh", &["b"]),
    ("dh", &["d"]),
    ("jh", &["ʤ"]),
    ("zh", &["ʒ"]),
    ("rh", &["ɹ"]),
    ("wh", &["w"]),
    ("ck", &["k"]),
    ("cq", &["k"]),
    ("qu", &["k", "w"]),
    ("nk", &["ŋ", "k"]),
    ("nx", &["ŋ", "k", "s"]),
    ("dj", &["ʤ"]),
    ("ts", &["t", "s"]),
    ("tz", &["t", "s"]),
    ("cz", &["ʧ"]),
    ("wr", &["ɹ"]),
    ("dg", &["ʤ"]),
];

/// Cut the letters into pieces. A silent "e" at the end is left out.
fn pieces(word: &[u8]) -> Vec<Piece> {
    let at = |i: usize| word.get(i).copied().unwrap_or(0);
    let is_vowel = |i: usize| vowel(at(i)) || (at(i) == b'y' && !vowel(at(i + 1)) && i > 0);
    let others = (0..word.len().saturating_sub(1)).any(is_vowel);
    let mut out = Vec::new();
    let mut i = 0;
    while i < word.len() {
        let rest = &word[i..];
        if is_vowel(i) {
            let last = i + 1 == word.len();
            if last && at(i) == b'e' && others && !is_vowel(i - 1) {
                break;
            }
            // Two letters that are one vowel.
            let pair = [at(i), at(i + 1)];
            let one = matches!(
                &pair,
                b"aa"
                    | b"ai"
                    | b"au"
                    | b"ay"
                    | b"ea"
                    | b"ee"
                    | b"ei"
                    | b"eu"
                    | b"ey"
                    | b"ie"
                    | b"oa"
                    | b"oi"
                    | b"oo"
                    | b"ou"
                    | b"oy"
                    | b"ue"
                    | b"uu"
                    | b"ii"
            );
            // "Pieter" but "Daniela", "Thea" and "Noah".
            let apart = (pair == *b"oa" || pair == *b"ea") && i + 2 >= word.len() - 1
                || pair == *b"ie" && i + 3 < word.len() && at(i + 2) == b'l';
            let long = if one && !apart { 2 } else { 1 };
            out.push(Piece::Vowel(i, long));
            i += long;
            continue;
        }
        if i == 0 && (rest.starts_with(b"kn") || rest.starts_with(b"ps")) {
            i += 1;
            continue;
        }
        if let Some((letters, sounds)) = TOGETHER
            .iter()
            .find(|(letters, _)| rest.starts_with(letters.as_bytes()))
        {
            out.push(Piece::Still(sounds));
            i += letters.len();
            continue;
        }
        let next = at(i + 1);
        let soft = matches!(next, b'e' | b'i' | b'y');
        let mut long = 1;
        let sounds: &[&str] = match word[i] {
            b'b' => &["b"],
            b'c' if soft => &["s"],
            b'c' | b'k' | b'q' => &["k"],
            b'd' => &["d"],
            b'f' => &["f"],
            b'g' if next == b'h' => {
                long = 2;
                if i == 0 || is_vowel(i + 2) {
                    &["ɡ"]
                } else {
                    &[]
                }
            }
            // "Orange", but "Gita".
            b'g' if next == b'e' && i + 2 == word.len() => &["ʤ"],
            b'g' => &["ɡ"],
            b'h' if is_vowel(i + 1) => &["h"],
            b'j' => &["ʤ"],
            b'l' => &["l"],
            b'm' => &["m"],
            b'n' if next == b'g' && !is_vowel(i + 2) => {
                long = 2;
                &["ŋ"]
            }
            b'n' if next == b'g' && i + 3 < word.len() => &["ŋ"],
            b'n' => &["n"],
            b'p' => &["p"],
            b'r' => &["ɹ"],
            // "Adams", but "Atlas".
            b's' if i + 1 == word.len() && i > 0 && b"bdglmnrv".contains(&word[i - 1]) => &["z"],
            b's' => &["s"],
            b't' => &["t"],
            b'v' => &["v"],
            b'w' if is_vowel(i + 1) || i == 0 => &["w"],
            b'x' if i == 0 => &["z"],
            b'x' => &["k", "s"],
            b'y' => &["j"],
            b'z' => &["z"],
            _ => &[],
        };
        // "nn" is one sound, but "cc" in "accent" is two.
        if long == 1 && next == word[i] && !(next == b'c' && matches!(at(i + 2), b'e' | b'i')) {
            long = 2;
        }
        out.push(Piece::Still(sounds));
        i += long;
    }
    out
}

/// The sounds of a word in small plain letters.
fn of(word: &str) -> Vec<&'static str> {
    let word = word.as_bytes();
    let pieces = pieces(word);
    let vowels: Vec<(usize, usize)> = pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Vowel(at, long) => Some((*at, *long)),
            Piece::Still(_) => None,
        })
        .collect();
    let count = vowels.len();
    // "Pichai" is said strongest at its end, most others one before that.
    let heavy = vowels.last().is_some_and(|&(at, long)| {
        long == 2 && at + 2 == word.len() && !matches!(&word[at..], b"ey" | b"ie" | b"ue")
    });
    let strong = if heavy {
        count - 1
    } else {
        count.saturating_sub(2)
    };
    let mut out = Vec::new();
    let mut nth = 0;
    for piece in &pieces {
        match *piece {
            Piece::Still(sounds) => out.extend(sounds),
            Piece::Vowel(at, long) => {
                if nth == strong {
                    out.push("ˈ");
                } else if nth + 2 == strong {
                    out.push("ˌ");
                }
                out.extend(voiced(word, at, long, nth == strong, count == 1));
                nth += 1;
            }
        }
    }
    out
}

/// The sound of the vowel letters at `at`.
fn voiced(
    word: &[u8],
    at: usize,
    long: usize,
    strong: bool,
    only: bool,
) -> &'static [&'static str] {
    let after = &word[at + long..];
    let ends = after.is_empty();
    if long == 2 {
        return match &word[at..at + 2] {
            b"aa" => &["ɑ"],
            b"ai" if ends => &["I"],
            b"ai" | b"ay" | b"ei" => &["A"],
            b"au" => &["ɔ"],
            b"eu" => &["j", "u"],
            b"oa" => &["O"],
            b"oi" | b"oy" => &["Y"],
            b"oo" | b"ou" | b"ue" | b"uu" => &["u"],
            _ => &["i"],
        };
    }
    let is_vowel = |i: usize| after.get(i).is_some_and(|&c| vowel(c) || c == b'y');
    // One consonant and a silent "e" make it long, as in "Skype".
    let silent_e = after.len() == 2 && !is_vowel(0) && after[1] == b'e';
    // A consonant that no vowel follows closes it.
    // "ch", "sh" and the like count as one.
    let one = if after.get(1) == Some(&b'h') { 2 } else { 1 };
    let closed = !ends && !is_vowel(0) && !is_vowel(one);
    let r = after.first() == Some(&b'r') && !is_vowel(1);
    let nasal = matches!(after, [b'l'..=b'n']);
    match word[at] {
        b'a' if silent_e => &["A"],
        b'a' if r => &["ɑ"],
        b'a' if after.starts_with(b"w") && !is_vowel(1) => &["ɔ"],
        b'a' if only && closed => &["æ"],
        b'a' if strong => &["ɑ"],
        b'a' => &["ə"],
        b'e' if silent_e => &["i"],
        b'e' if r && strong => &["ɜ"],
        b'e' if (r || nasal) && !strong => &["ə"],
        // "Ikea" and "Thea".
        b'e' if ends || is_vowel(0) => &["i"],
        b'e' => &["ɛ"],
        b'i' | b'y' if silent_e => &["I"],
        b'y' if ends && only => &["I"],
        b'i' | b'y' if closed => &["ɪ"],
        b'i' | b'y' => &["i"],
        b'o' if silent_e => &["O"],
        b'o' if r => &["ɔ"],
        b'o' if nasal && !strong => &["ə"],
        b'o' if closed && strong => &["ɑ"],
        b'o' => &["O"],
        b'u' if r => &["ɜ"],
        b'u' if closed && only => &["ʌ"],
        b'u' if closed => &["ʊ"],
        _ => &["u"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sounded_out() {
        for (word, sounds) in [
            ("pichai", "p i ʧ ˈ I"),
            ("sundar", "s ˈ ʊ n d ɑ ɹ"),
            ("satya", "s ˈ ɑ t j ə"),
            ("nadella", "n ə d ˈ ɛ l ə"),
            ("grafana", "ɡ ɹ ə f ˈ ɑ n ə"),
            ("kubernetes", "k ˌ u b ə ɹ n ˈ ɛ t ɛ s"),
            ("ikea", "i k ˈ i ə"),
            ("skype", "s k ˈ I p"),
            ("jam", "ʤ ˈ æ m"),
            ("bhatt", "b ˈ æ t"),
            ("knox", "n ˈ ɑ k s"),
        ] {
            assert_eq!(of(word).join(" "), sounds, "{word}");
        }
    }

    #[test]
    fn letters_are_named_only_where_no_word_can_be_said() {
        for word in ["PDF", "src", "xkcd", "API", "NVMe1", "バ", "Xkzqrta"] {
            assert_eq!(out(word), None, "{word}");
        }
        for word in ["Raj", "Sundar", "Müller", "Nguyen", "Ikea", "D'Souza"] {
            assert!(out(word).is_some(), "{word}");
        }
        let (one, its) = (out("Nadella").unwrap(), out("Nadella's").unwrap());
        assert_eq!(its, format!("{one}-{}", joined(&["z"])));
    }

    #[test]
    fn any_letters_at_all_are_safe_and_every_sound_is_in_the_list() {
        let letters = "aeiouybcghknqrstwxz'é";
        for a in letters.chars() {
            for b in letters.chars() {
                for c in letters.chars() {
                    for word in [format!("{a}{b}{c}"), format!("M{a}{b}{c}{a}e")] {
                        let _ = out(&word);
                        let word = plain(&word).replace('\'', "");
                        for sound in of(&word) {
                            assert!(SOUNDS.contains(&sound), "{sound} of {word}");
                        }
                    }
                }
            }
        }
        assert_eq!(lines().lines().count(), SOUNDS.len());
        let sounds = TOGETHER.iter().flat_map(|(_, sounds)| *sounds);
        assert!(sounds.into_iter().all(|s| SOUNDS.contains(s)));
    }
}
