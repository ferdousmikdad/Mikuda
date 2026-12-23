//! Cuts text into the pieces the model knows: the most likely way to cut each
//! word, as the model learned it.

use std::collections::HashMap;

use serde_json::Value;

pub struct Pieces {
    known: HashMap<String, (u32, f32)>,
    letters: HashMap<char, String>,
    unknown: f32,
    longest_piece: usize,
    longest: usize,
}

const BEGIN: u32 = 0;
const END: u32 = 2;
const UNKNOWN: u32 = 3;
const SPACE: char = '▁';

impl Pieces {
    pub fn read(head: &Value, longest: usize) -> Option<Self> {
        let list = head["pieces"].as_array()?;
        let mut known = HashMap::with_capacity(list.len());
        let mut least = 0.0_f32;
        for (id, one) in list.iter().enumerate() {
            let (piece, how) = (one[0].as_str()?, one[1].as_f64()? as f32);
            least = least.min(how);
            // The first four are signs, not text; so is the last.
            if id > 3 && piece != "<mask>" {
                known.insert(piece.to_owned(), (u32::try_from(id).ok()?, how));
            }
        }
        let letters = head["letters"]
            .as_object()?
            .iter()
            .map(|(from, to)| Some((from.chars().next()?, to.as_str()?.to_owned())))
            .collect::<Option<_>>()?;
        Some(Self {
            longest_piece: known.keys().map(|p| p.chars().count()).max()?,
            known,
            letters,
            unknown: least - 10.0,
            longest: longest.max(3),
        })
    }

    pub fn cut(&self, text: &str) -> Vec<u32> {
        let mut plain = String::with_capacity(text.len());
        for letter in text.chars() {
            match self.letters.get(&letter) {
                Some(other) => plain += other,
                None => plain.push(letter),
            }
        }
        let mut words: Vec<Vec<char>> = vec![vec![SPACE]];
        let mut after_space = false;
        for letter in plain.chars() {
            let space = letter == ' ';
            if space && !after_space {
                if words.len() == 1 && words[0].len() == 1 {
                    // A space at the very start is the sign itself.
                } else {
                    words.push(vec![SPACE]);
                }
            } else if !space && let Some(word) = words.last_mut() {
                word.push(letter);
            }
            after_space = space;
        }
        let mut ids = vec![BEGIN];
        for word in &words {
            self.word(word, &mut ids);
        }
        ids.truncate(self.longest - 1);
        ids.push(END);
        ids
    }

    fn word(&self, word: &[char], ids: &mut Vec<u32>) {
        // The best way to reach each place: its worth, where from, the piece.
        let mut ways: Vec<Option<(f32, usize, u32)>> = vec![None; word.len() + 1];
        ways[0] = Some((0.0, 0, 0));
        let mut piece = String::new();
        for from in 0..word.len() {
            let Some((worth, ..)) = ways[from] else {
                continue;
            };
            piece.clear();
            let mut single = false;
            for (to, letter) in word.iter().enumerate().skip(from).take(self.longest_piece) {
                piece.push(*letter);
                if let Some((id, how)) = self.known.get(piece.as_str()) {
                    single |= to == from;
                    if ways[to + 1].is_none_or(|(old, ..)| worth + how > old) {
                        ways[to + 1] = Some((worth + how, from, *id));
                    }
                }
            }
            if !single && ways[from + 1].is_none_or(|(old, ..)| worth + self.unknown > old) {
                ways[from + 1] = Some((worth + self.unknown, from, UNKNOWN));
            }
        }
        let first = ids.len();
        let mut at = word.len();
        while at > 0 {
            let Some((_, from, id)) = ways[at] else {
                return;
            };
            // Unknown letters beside each other are one piece.
            if id != UNKNOWN || ids.len() == first || ids.last() != Some(&UNKNOWN) {
                ids.push(id);
            }
            at = from;
        }
        ids[first..].reverse();
    }
}
