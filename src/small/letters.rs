//! How much a name on the screen looks or sounds like something in the
//! request. Knows typos, and Bangla letters beside English ones: ফিগমা,
//! figgma, Figma. The same as `brain/letters.py` in the small brain's own
//! repository.

use std::collections::BTreeSet;

/// Three letters can be stored in two ways; here always as one letter.
pub fn one_way(text: &str) -> String {
    text.replace("\u{9a1}\u{9bc}", "\u{9dc}")
        .replace("\u{9a2}\u{9bc}", "\u{9dd}")
        .replace("\u{9af}\u{9bc}", "\u{9df}")
}

fn consonant(letter: char) -> Option<&'static str> {
    Some(match letter {
        '\u{995}' => "k",
        '\u{996}' => "kh",
        '\u{997}' => "g",
        '\u{998}' => "gh",
        '\u{999}' => "ng",
        '\u{99a}' | '\u{99b}' => "ch",
        '\u{99c}' => "j",
        '\u{99d}' => "jh",
        '\u{99e}' | '\u{9a3}' | '\u{9a8}' => "n",
        '\u{99f}' | '\u{9a4}' | '\u{9ce}' => "t",
        '\u{9a0}' | '\u{9a5}' => "th",
        '\u{9a1}' | '\u{9a6}' => "d",
        '\u{9a2}' | '\u{9a7}' => "dh",
        '\u{9aa}' => "p",
        '\u{9ab}' => "f",
        '\u{9ac}' => "b",
        '\u{9ad}' => "bh",
        '\u{9ae}' => "m",
        '\u{9af}' => "j",
        '\u{9b0}' | '\u{9dc}' => "r",
        '\u{9b2}' => "l",
        '\u{9b6}' | '\u{9b7}' => "sh",
        '\u{9b8}' => "s",
        '\u{9b9}' => "h",
        '\u{9dd}' => "rh",
        '\u{9df}' => "y",
        _ => return None,
    })
}

fn vowel(letter: char) -> Option<&'static str> {
    Some(match letter {
        '\u{985}' | '\u{993}' | '\u{9cb}' => "o",
        '\u{986}' | '\u{9be}' => "a",
        '\u{987}' | '\u{988}' | '\u{9bf}' | '\u{9c0}' => "i",
        '\u{989}' | '\u{98a}' | '\u{9c1}' | '\u{9c2}' => "u",
        '\u{98b}' | '\u{9c3}' => "ri",
        '\u{98f}' | '\u{9c7}' => "e",
        '\u{990}' | '\u{9c8}' => "oi",
        '\u{994}' | '\u{9cc}' => "ou",
        '\u{982}' => "ng",
        '\u{983}' | '\u{981}' => "",
        '\u{964}' => ".",
        _ => return None,
    })
}

/// Bangla in English letters, roughly as people type it.
pub fn latin(text: &str) -> String {
    let letters: Vec<char> = one_way(text).chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&letter) = letters.get(i) {
        if let Some(sound) = consonant(letter) {
            out += sound;
            match letters.get(i + 1) {
                Some('\u{9cd}') => i += 1,
                // The unwritten vowel, mostly said when another follows.
                Some(after) if consonant(*after).is_some() => out.push('o'),
                _ => {}
            }
        } else if let Some(sound) = vowel(letter) {
            out += sound;
        } else if ('\u{9e6}'..='\u{9ef}').contains(&letter) {
            out.extend(char::from_digit(letter as u32 - 0x9e6, 10));
        } else {
            out.push(letter);
        }
        i += 1;
    }
    out
}

const SOUNDS: [(&str, &str); 18] = [
    ("ph", "f"),
    ("ck", "k"),
    ("sh", "s"),
    ("ch", "c"),
    ("th", "t"),
    ("bh", "b"),
    ("kh", "k"),
    ("gh", "g"),
    ("dh", "d"),
    ("jh", "j"),
    ("x", "ks"),
    ("q", "k"),
    ("c", "k"),
    ("z", "j"),
    ("v", "b"),
    ("w", "u"),
    ("ee", "i"),
    ("oo", "u"),
];

/// Only the sound of it, with no spaces.
pub fn plain(text: &str) -> String {
    let mut text: String = latin(&text.to_lowercase())
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    for (from, to) in SOUNDS {
        text = text.replace(from, to);
    }
    let mut out: Vec<char> = text.replace('y', "i").chars().collect();
    out.dedup();
    out.into_iter().collect()
}

/// Letters to change, add, drop or swap.
pub fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut line: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut new = vec![i];
        for j in 1..=b.len() {
            let other = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (line[j] + 1).min(new[j - 1] + 1).min(line[j - 1] + other);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            new.push(best);
        }
        before = std::mem::replace(&mut line, new);
    }
    line[b.len()]
}

fn alike(said: &str, name: &str) -> f32 {
    let longest = said.len().max(name.len());
    if said.is_empty()
        || name.is_empty()
        || said.len().abs_diff(name.len()) as f32 > 0.4 * longest as f32
    {
        return 0.0;
    }
    let score = 1.0 - distance(said.as_bytes(), name.as_bytes()) as f32 / longest as f32;
    if score >= 0.5 { score } else { 0.0 }
}

const ENDINGS: [&str; 7] = ["e", "te", "ta", "er", "ti", "ke", "i"];

/// Every one to four words beside each other, by their sound.
pub fn windows(request: &str) -> BTreeSet<String> {
    let words: Vec<&str> = request
        .split(|c: char| c.is_whitespace() || ",.!?।\"".contains(c))
        .filter(|word| !word.is_empty())
        .collect();
    let mut found = BTreeSet::new();
    for size in 1..=4 {
        for some in words.windows(size) {
            let part = plain(&some.join(" "));
            // Bangla puts its small words on the end: "figmate", "ফিগমায়".
            for end in ENDINGS {
                if let Some(short) = part.strip_suffix(end)
                    && short.len() > 2
                {
                    found.insert(short.to_owned());
                }
            }
            found.insert(part);
        }
    }
    found
}

/// "Budget plan.xlsx" is said without its ending.
fn without_ending(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((front, end))
            if (2..=5).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            front
        }
        _ => name,
    }
}

/// 0 to 1: the best place in the request where this name is said.
pub fn score(windows: &BTreeSet<String>, name: &str) -> f32 {
    let name = plain(without_ending(name));
    windows
        .iter()
        .map(|part| alike(part, &name))
        .fold(0.0, f32::max)
}
