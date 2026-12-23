//! Saved steps with blanks: "make a frame 1080 by 1350" becomes "make a frame
//! {1 number} by {2 number}", and its steps type `{1}` and `{2}`. The next
//! time the values come from the new request, so the steps work for another
//! size too. No value is ever kept: what was typed is a piece of the request,
//! or the steps are not saved at all. See `docs/describe/safety.md` 12f.

use serde_json::{Value, json};

use crate::{live, memory};

/// Files and formats a click may be named by.
const FORMATS: [&str; 12] = [
    "png", "jpg", "jpeg", "svg", "pdf", "webp", "gif", "mp4", "mov", "psd", "csv", "docx",
];
/// What may stand behind a typed number.
const UNITS: [&str; 4] = ["%", "px", "pt", "rem"];
/// The longest text one blank takes, in characters.
const LONGEST: usize = 200;
/// A request with more words than this is not read for blanks.
const WORDS_AT_MOST: usize = 60;

/// What a blank takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Colour,
    Format,
    Text,
}

const KINDS: [(Kind, &str); 4] = [
    (Kind::Number, "number"),
    (Kind::Colour, "colour"),
    (Kind::Format, "format"),
    (Kind::Text, "text"),
];

/// A word or number of a request.
#[derive(Clone, Debug, PartialEq)]
struct Token {
    /// In small letters; a number without its thousands marks.
    plain: String,
    /// Where it is in the request, in bytes.
    from: usize,
    to: usize,
    /// Written with "#" in front, as a colour is.
    marked: bool,
}

impl Token {
    fn is(&self, kind: Kind) -> bool {
        match kind {
            Kind::Number => !self.marked && is_number(&self.plain),
            Kind::Colour => is_colour(&self.plain, self.marked),
            Kind::Format => FORMATS.contains(&self.plain.as_str()),
            Kind::Text => true,
        }
    }
}

fn is_number(word: &str) -> bool {
    let word = word.strip_prefix('-').unwrap_or(word);
    word.starts_with(|c: char| c.is_ascii_digit())
        && word.ends_with(|c: char| c.is_ascii_digit())
        && word.chars().all(|c| c.is_ascii_digit() || c == '.')
        && word.matches('.').count() <= 1
}

/// "1e66f5" and "fff". Letters alone, such as "added", are a word.
fn is_colour(word: &str, marked: bool) -> bool {
    matches!(word.len(), 3 | 6 | 8)
        && word.chars().all(|c| c.is_ascii_hexdigit())
        && (marked || word.chars().any(|c| c.is_ascii_digit()))
}

/// The words and numbers of a request: "1080x1350px" is "1080", "x", "1350"
/// and "px", and "1,080" is 1080. A colour stays whole.
fn tokens(text: &str) -> Vec<Token> {
    let letters: Vec<(usize, char)> = text.char_indices().collect();
    let end_of = |at: usize| letters.get(at).map_or(text.len(), |(byte, _)| *byte);
    let digit = |at: usize| letters.get(at).is_some_and(|(_, c)| c.is_ascii_digit());
    let mut all = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let (from, letter) = letters[at];
        let first = at == 0 || letters[at - 1].1.is_whitespace();
        if !letter.is_alphanumeric() && !(letter == '-' && first && digit(at + 1)) {
            at += 1;
            continue;
        }
        // "x1350" right behind "1080" is a word and another number.
        let behind = at > 0 && letters[at - 1].1.is_ascii_digit();
        let mut end = at + 1;
        while letters
            .get(end)
            .is_some_and(|(_, c)| c.is_alphanumeric() && !(behind && c.is_ascii_digit()))
        {
            end += 1;
        }
        let word = text[from..end_of(end)].to_lowercase();
        let marked = at > 0 && letters[at - 1].1 == '#';
        let whole = is_colour(&word, marked) && (marked || !is_number(&word));
        if (letter.is_ascii_digit() || letter == '-') && !whole {
            // Only the number: what follows it is another word.
            end = at + 1;
            let mut plain = String::from(letter);
            loop {
                if digit(end) {
                    plain.push(letters[end].1);
                    end += 1;
                } else if letters.get(end).is_some_and(|(_, c)| *c == '.')
                    && digit(end + 1)
                    && !plain.contains('.')
                {
                    plain.push('.');
                    end += 1;
                } else if letters.get(end).is_some_and(|(_, c)| *c == ',')
                    && (1..=3).all(|next| digit(end + next))
                    && !digit(end + 4)
                {
                    end += 1;
                } else {
                    break;
                }
            }
            all.push(Token {
                plain,
                from,
                to: end_of(end),
                marked: marked && whole,
            });
        } else {
            all.push(Token {
                plain: word,
                from,
                to: end_of(end),
                marked: marked && whole,
            });
        }
        at = end;
    }
    all
}

/// The request without "Mikuda" in front of it.
fn asked(request: &str) -> Vec<Token> {
    let mut all = tokens(request);
    if all.len() > 1 && all[0].plain == "hey" && all[1].plain == "mikuda" {
        all.remove(0);
    }
    if all.first().is_some_and(|word| word.plain == "mikuda") {
        all.remove(0);
    }
    all
}

/// One part of a kept request.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Word(String),
    Blank(usize, Kind),
}

/// Read "make a frame {1 number} by {2 number}". `None` when it has no blank
/// or is not written right.
fn pieces(pattern: &str) -> Option<Vec<Piece>> {
    let mut all = Vec::new();
    let mut rest = pattern.trim();
    let mut most = 0;
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('{') {
            let (inside, after) = inside.split_once('}')?;
            let (number, kind) = inside.split_once(' ')?;
            let number: usize = number.parse().ok()?;
            let kind = KINDS.iter().find(|(_, name)| *name == kind)?.0;
            // Each new one is one higher, so none is missing.
            if number == 0 || number > most + 1 {
                return None;
            }
            most = most.max(number);
            all.push(Piece::Blank(number, kind));
            rest = after.trim_start();
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            let word = &rest[..end];
            if word.contains(['{', '}']) {
                return None;
            }
            all.push(Piece::Word(word.to_string()));
            rest = rest[end..].trim_start();
        }
    }
    (most > 0 && all.len() <= WORDS_AT_MOST).then_some(all)
}

/// Whether a kept request has blanks.
pub fn has(pattern: &str) -> bool {
    pieces(pattern).is_some()
}

/// A kept request for people: "make a frame ‹number› by ‹number›".
pub fn shown(pattern: &str) -> String {
    let Some(all) = pieces(pattern) else {
        return pattern.to_string();
    };
    let words: Vec<String> = all
        .into_iter()
        .map(|piece| match piece {
            Piece::Word(word) => word,
            Piece::Blank(_, kind) => KINDS
                .iter()
                .find(|(one, _)| *one == kind)
                .map_or(String::new(), |(_, name)| format!("‹{name}›")),
        })
        .collect();
    words.join(" ")
}

/// How many different blanks a kept request has.
fn count(pattern: &str) -> usize {
    pieces(pattern).map_or(0, |all| {
        all.iter()
            .map(|piece| match piece {
                Piece::Blank(number, _) => *number,
                Piece::Word(_) => 0,
            })
            .max()
            .unwrap_or(0)
    })
}

/// How many plain words a kept request has: more say better what is meant.
pub fn plain_count(pattern: &str) -> usize {
    pieces(pattern).map_or(0, |all| {
        all.iter()
            .filter(|piece| matches!(piece, Piece::Word(_)))
            .count()
    })
}

/// Whether one of its blanks takes any words.
pub fn takes_text(pattern: &str) -> bool {
    pieces(pattern).is_some_and(|all| {
        all.iter()
            .any(|piece| matches!(piece, Piece::Blank(_, Kind::Text)))
    })
}

/// Whether a typed step holds nothing but one blank of this request: no text
/// is ever kept.
pub fn typed_fine(pattern: &str, text: &str) -> bool {
    let text = text.strip_prefix('#').unwrap_or(text);
    let text = UNITS
        .iter()
        .find_map(|unit| text.strip_suffix(unit))
        .unwrap_or(text);
    text.strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'))
        .map(|text| text.strip_suffix('^').unwrap_or(text))
        .and_then(|number| number.parse::<usize>().ok())
        .is_some_and(|number| (1..=count(pattern)).contains(&number))
}

/// Whether this step types.
pub fn types(step: &Value) -> bool {
    matches!(step["action"].as_str(), Some("type" | "paste"))
}

/// Whether what was typed is a piece of this request, so that the steps may
/// be kept with a blank in its place.
pub fn from_request(request: &str, step: &Value) -> bool {
    cut(request, std::slice::from_ref(step)).is_some()
}

/// A value of the request that the steps used.
struct Used {
    kind: Kind,
    /// Its words, in small letters.
    words: Vec<String>,
}

/// Where some words are in the request, not counting taken ones.
fn places(all: &[Token], words: &[String], taken: &[Option<usize>]) -> Vec<usize> {
    if words.is_empty() || words.len() > all.len() {
        return Vec::new();
    }
    (0..=all.len() - words.len())
        .filter(|&at| {
            (0..words.len()).all(|i| all[at + i].plain == words[i] && taken[at + i].is_none())
        })
        .collect()
}

fn plain(text: &str) -> Vec<String> {
    tokens(text).into_iter().map(|token| token.plain).collect()
}

/// A typed text split where a new line or a tab goes to the next field.
fn typed(step: &Value) -> Option<Vec<Value>> {
    let what = step["action"].as_str()?;
    let text = step["text"].as_str()?;
    let mut all = Vec::new();
    let mut part = String::new();
    let push = |part: &mut String, all: &mut Vec<Value>| {
        if !part.is_empty() {
            all.push(json!({"action": what, "text": std::mem::take(part)}));
        }
    };
    for letter in text.chars().filter(|c| *c != '\r') {
        let key = match letter {
            '\n' => "Enter",
            '\t' => "Tab",
            letter => {
                part.push(letter);
                continue;
            }
        };
        push(&mut part, &mut all);
        all.push(json!({"action": "keys", "keys": key}));
    }
    push(&mut part, &mut all);
    if let (Some(expect), Some(last)) = (step.get("expect"), all.last_mut()) {
        last["expect"] = expect.clone();
    }
    (!all.is_empty()).then_some(all)
}

/// The parts of a typed text around its value: "#", the value and "px".
fn around(text: &str) -> (&str, &str, &str) {
    let (mark, rest) = match text.strip_prefix('#') {
        Some(rest) => ("#", rest),
        None => ("", text),
    };
    let unit = UNITS.iter().find(|unit| {
        rest.strip_suffix(**unit).is_some_and(|number| {
            tokens(number)
                .first()
                .is_some_and(|token| token.is(Kind::Number) && token.to == number.len())
        })
    });
    match unit {
        Some(unit) => (mark, &rest[..rest.len() - unit.len()], unit),
        None => (mark, rest, ""),
    }
}

/// Steps that worked, with a blank for each value that came from the
/// request, and the request with the same blanks. `None` when something was
/// typed that is not a piece of the request, when the request looks private,
/// or when a value cannot be told apart. Steps with no value stay as they are,
/// and so does the request (`Some(None, …)`).
pub fn cut(request: &str, steps: &[Value]) -> Option<(Option<String>, Vec<Value>)> {
    let all = asked(request);
    let mut out: Vec<Value> = Vec::new();
    for step in steps {
        if types(step) {
            out.extend(typed(step)?);
        } else {
            out.push(step.clone());
        }
    }
    let any = out.iter().any(types);
    if any && (memory::private(request) || all.len() > WORDS_AT_MOST) {
        return None;
    }
    // The values: what was typed, the longest first, so that no piece of one
    // is taken for another.
    let mut wanted: Vec<Vec<String>> = Vec::new();
    for step in out.iter().filter(|step| types(step)) {
        let (_, value, _) = around(step["text"].as_str()?);
        if value.chars().count() > LONGEST {
            return None;
        }
        let words = plain(value);
        if words.is_empty() {
            return None;
        }
        wanted.push(words);
    }
    // And the numbers, colours and formats that a click is named by.
    for step in out.iter().filter(|step| step["action"] == "click") {
        for token in tokens(step["name"].as_str().unwrap_or_default()) {
            let named = [Kind::Number, Kind::Colour, Kind::Format]
                .iter()
                .any(|kind| token.is(*kind));
            if named && all.iter().any(|word| word.plain == token.plain) {
                wanted.push(vec![token.plain]);
            }
        }
    }
    wanted.sort_by_key(|words| std::cmp::Reverse(words.len()));
    wanted.dedup();
    let mut used: Vec<Used> = Vec::new();
    // For each word of the request, the blank it belongs to.
    let mut taken: Vec<Option<usize>> = vec![None; all.len()];
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for words in wanted {
        if used.iter().any(|one| one.words == words) {
            continue;
        }
        let found = places(&all, &words, &taken);
        if found.is_empty() {
            return None;
        }
        let first = &all[found[0]];
        let kind = match words.len() {
            1 if first.is(Kind::Number) => Kind::Number,
            1 if first.is(Kind::Colour) => Kind::Colour,
            1 if first.is(Kind::Format) => Kind::Format,
            _ => Kind::Text,
        };
        let mut next = 0;
        for at in found {
            // "ha ha ha" holds "ha ha" twice, one over the other.
            if at < next {
                continue;
            }
            next = at + words.len();
            starts.push((at, used.len()));
            taken[at..next].fill(Some(used.len()));
        }
        used.push(Used { kind, words });
    }
    if used.is_empty() {
        return Some((None, out));
    }
    // Numbered as they come in the request.
    starts.sort_unstable();
    let mut order: Vec<usize> = Vec::new();
    for (_, which) in &starts {
        if !order.contains(which) {
            order.push(*which);
        }
    }
    let number = |which: usize| order.iter().position(|one| *one == which).unwrap_or(0) + 1;
    let mut pattern: Vec<String> = Vec::new();
    let mut at = 0;
    while at < all.len() {
        match taken[at] {
            None => {
                pattern.push(all[at].plain.clone());
                at += 1;
            }
            Some(which) => {
                let name = KINDS
                    .iter()
                    .find(|(kind, _)| *kind == used[which].kind)
                    .map_or("text", |(_, name)| *name);
                pattern.push(format!("{{{} {name}}}", number(which)));
                at += used[which].words.len();
            }
        }
    }
    let pattern = pattern.join(" ");
    // A request that is only a blank says nothing.
    if plain_count(&pattern) == 0 {
        return None;
    }
    let as_done = out.clone();
    let blank = |words: &[String]| {
        used.iter()
            .position(|one| one.words == words)
            .map(|which| (number(which), used[which].kind))
    };
    for step in &mut out {
        fill_in_blanks(step, request, &all, blank, &used)?;
    }
    // It must give back the very same steps for the very same request.
    let same = |one: &Value, other: &Value| {
        ["text", "name"].iter().all(|key| {
            let small = |step: &Value| step[key].as_str().map(str::to_lowercase);
            small(one) == small(other)
        })
    };
    let again = filled(&pattern, &out, request)?;
    let fine = again
        .iter()
        .zip(&as_done)
        .all(|(one, other)| same(one, other));
    fine.then_some((Some(pattern), out))
}

/// Put blanks in place of the values of one step.
fn fill_in_blanks(
    step: &mut Value,
    request: &str,
    all: &[Token],
    blank: impl Fn(&[String]) -> Option<(usize, Kind)>,
    used: &[Used],
) -> Option<()> {
    let holds = |text: &str| {
        let words = plain(text);
        used.iter()
            .any(|one| words.windows(one.words.len()).any(|part| part == one.words))
    };
    match step["action"].as_str()? {
        "type" | "paste" => {
            let text = step["text"].as_str()?.to_string();
            let (mark, value, unit) = around(&text);
            let words = plain(value);
            let (number, kind) = blank(&words)?;
            let mut big = "";
            if kind == Kind::Text {
                // It must be the very words of the request, but for a first
                // letter that was made a capital.
                let at = places(all, &words, &vec![None; all.len()]);
                let said = |at: &usize| &request[all[*at].from..all[at + words.len() - 1].to];
                if at.iter().any(|at| said(at) == value) {
                } else if at.iter().any(|at| capital(said(at)) == value) {
                    big = "^";
                } else {
                    return None;
                }
            } else if tokens(value).first()?.plain != value.to_lowercase() {
                // "1,080" was typed: another number may need no mark.
                return None;
            }
            step["text"] = json!(format!("{mark}{{{number}{big}}}{unit}"));
        }
        "click" => {
            let name = step["name"].as_str()?.to_string();
            let mut new = String::new();
            let mut from = 0;
            for token in tokens(&name) {
                if let Some((number, kind)) = blank(std::slice::from_ref(&token.plain))
                    && kind != Kind::Text
                {
                    new += &name[from..token.from];
                    new += &format!("{{{number}}}");
                    from = token.to;
                }
            }
            new += &name[from..];
            // A thing named by the user's own words, such as a search result,
            // is another thing the next time.
            if holds(&new) {
                return None;
            }
            step["name"] = json!(new);
        }
        _ => {
            for key in ["keys", "target"] {
                if step[key].as_str().is_some_and(holds) {
                    return None;
                }
            }
        }
    }
    if let Some(expect) = step["expect"].as_str().map(String::from) {
        // What it expects is only a check: without the words of the request.
        if holds(&expect) {
            step.as_object_mut()?.remove("expect");
        }
    }
    Some(())
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A text that goes on to say what else to do is for a brain, not to be typed.
fn says_more(words: &[Token]) -> bool {
    const MORE: [&str; 8] = [
        "press", "click", "hit", "save", "copy", "paste", "open", "close",
    ];
    words.iter().any(|word| word.plain == "then")
        || words.windows(2).any(|two| {
            two[0].plain == "and"
                && (MORE.contains(&two[1].plain.as_str()) || live::is_doing(&two[1].plain))
        })
}

/// All ways to read a request as this pattern, at most two.
fn ways(
    pattern: &[Piece],
    words: &[Token],
    so_far: &mut Vec<(usize, usize, usize)>,
    at: usize,
    out: &mut Vec<Vec<(usize, usize, usize)>>,
) {
    if out.len() > 1 {
        return;
    }
    let Some((piece, rest)) = pattern.split_first() else {
        if at == words.len() {
            out.push(so_far.clone());
        }
        return;
    };
    match piece {
        Piece::Word(word) => {
            if words.get(at).is_some_and(|token| token.plain == *word) {
                ways(rest, words, so_far, at + 1, out);
            }
        }
        Piece::Blank(number, kind) => {
            let most = if *kind == Kind::Text {
                words.len().saturating_sub(at)
            } else {
                1
            };
            for long in 1..=most {
                let Some(taken) = words.get(at..at + long) else {
                    break;
                };
                if !taken.iter().all(|token| token.is(*kind)) {
                    break;
                }
                // The same blank twice is the same value twice.
                let same =
                    so_far
                        .iter()
                        .find(|(one, ..)| one == number)
                        .is_none_or(|(_, from, to)| {
                            words[*from..*to]
                                .iter()
                                .map(|token| &token.plain)
                                .eq(taken.iter().map(|token| &token.plain))
                        });
                if !same {
                    continue;
                }
                so_far.push((*number, at, at + long));
                ways(rest, words, so_far, at + long, out);
                so_far.pop();
            }
        }
    }
}

/// The steps for this request, with its own values in the blanks. `None`
/// when the request is not this one, or can be read in two ways.
pub fn filled(pattern: &str, steps: &[Value], request: &str) -> Option<Vec<Value>> {
    let all = asked(request);
    if all.len() > WORDS_AT_MOST {
        return None;
    }
    let pieces = pieces(pattern)?;
    let mut found = Vec::new();
    ways(&pieces, &all, &mut Vec::new(), 0, &mut found);
    let [way] = &found[..] else {
        return None;
    };
    let kind_of = |number: usize| {
        pieces.iter().find_map(|piece| match piece {
            Piece::Blank(one, kind) if *one == number => Some(*kind),
            _ => None,
        })
    };
    let mut values: Vec<(usize, String)> = Vec::new();
    for (number, from, to) in way {
        let words = &all[*from..*to];
        let value = match kind_of(*number)? {
            Kind::Number => words[0].plain.clone(),
            Kind::Text if says_more(words) => return None,
            _ => request[words[0].from..words[words.len() - 1].to].to_string(),
        };
        if value.chars().count() > LONGEST || value.contains(['{', '}']) {
            return None;
        }
        values.push((*number, value));
    }
    let put = |text: &str| {
        let mut text = text.to_string();
        for (number, value) in &values {
            text = text
                .replace(&format!("{{{number}}}"), value)
                .replace(&format!("{{{number}^}}"), &capital(value));
        }
        text
    };
    Some(
        steps
            .iter()
            .map(|step| {
                let mut step = step.clone();
                for key in ["text", "name"] {
                    if let Some(text) = step[key].as_str().map(put) {
                        step[key] = json!(text);
                    }
                }
                step
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typing(text: &str) -> Value {
        json!({"action": "type", "text": text})
    }

    fn click(name: &str) -> Value {
        json!({"action": "click", "name": name})
    }

    fn frame() -> Vec<Value> {
        vec![
            json!({"action": "keys", "keys": "f"}),
            click("W"),
            typing("1080\t"),
            typing("1350\n"),
        ]
    }

    #[test]
    fn steps_for_one_size_work_for_another() {
        let (pattern, steps) = cut("Make a frame 1080 by 1350.", &frame()).unwrap();
        let pattern = pattern.unwrap();
        assert_eq!(pattern, "make a frame {1 number} by {2 number}");
        assert_eq!(
            steps[2..],
            [
                typing("{1}"),
                json!({"action": "keys", "keys": "Tab"}),
                typing("{2}"),
                json!({"action": "keys", "keys": "Enter"}),
            ]
        );
        assert!(!json!(steps).to_string().contains("1080"));
        let new = filled(&pattern, &steps, "Mikuda, make a frame 1,920 by 1080").unwrap();
        assert_eq!(new[2], typing("1920"));
        assert_eq!(new[4], typing("1080"));
        let new = filled(&pattern, &steps, "make a frame 100,000 by 12.5").unwrap();
        assert_eq!((&new[2], &new[4]), (&typing("100000"), &typing("12.5")));
        for other in [
            "make a frame wide by tall",
            "make a frame 1080",
            "make a red frame 1080 by 1350",
            "make a frame 1080 by 1350 and export it",
        ] {
            assert!(filled(&pattern, &steps, other).is_none(), "{other}");
        }
    }

    #[test]
    fn a_size_written_together_is_two_numbers() {
        let (pattern, steps) = cut("make a frame 1080x1350px", &frame()).unwrap();
        let pattern = pattern.unwrap();
        assert_eq!(pattern, "make a frame {1 number} x {2 number} px");
        let new = filled(&pattern, &steps, "make a frame 800x600px").unwrap();
        assert_eq!((&new[2], &new[4]), (&typing("800"), &typing("600")));
    }

    #[test]
    fn text_colours_and_formats_are_blanks_too() {
        let (pattern, _) = cut("fill it with #112233", &[typing("112233")]).unwrap();
        assert_eq!(pattern.unwrap(), "fill it with {1 colour}");
        let steps = [
            typing("Good morning"),
            typing("#1E66F5"),
            click("Save as PNG"),
        ];
        let (pattern, kept) = cut("type good morning in #1E66F5 and save as png", &steps).unwrap();
        let pattern = pattern.unwrap();
        assert_eq!(
            pattern,
            "type {1 text} in {2 colour} and save as {3 format}"
        );
        assert_eq!(kept[0], typing("{1^}"));
        assert_eq!(kept[1], typing("#{2}"));
        assert_eq!(kept[2], click("Save as {3}"));
        let new = filled(&pattern, &kept, "type see you in #ff00aa and save as jpg").unwrap();
        assert_eq!(
            new,
            [typing("See you"), typing("#ff00aa"), click("Save as jpg")]
        );
        // A number is no colour, and a word no format.
        assert!(filled(&pattern, &kept, "type hi in blue and save as png").is_none());
        assert!(filled(&pattern, &kept, "type hi in #ff00aa and save as you like").is_none());
    }

    #[test]
    fn what_was_not_in_the_request_is_never_kept() {
        assert!(cut("log in for me", &[typing("hunter2")]).is_none());
        assert!(cut("write a poem", &[typing("Roses are red")]).is_none());
        assert!(cut("type hello", &[typing("hello!")]).is_none());
        // A request that looks private is not kept either.
        assert!(cut("type my password abc", &[typing("abc")]).is_none());
        // Only a value says nothing.
        assert!(cut("hello", &[typing("hello")]).is_none());
        // With nothing typed, all stays as it is.
        let (pattern, steps) = cut("export this", &[click("Export")]).unwrap();
        assert_eq!((pattern, steps), (None, vec![click("Export")]));
    }

    #[test]
    fn a_value_used_elsewhere_too_is_not_guessed() {
        let site = json!({"action": "website", "target": "https://x.com/search?q=cats"});
        assert!(cut("search for cats", &[site, typing("cats")]).is_none());
        let named = [typing("cats"), click("Funny cats")];
        assert!(cut("search for cats", &named).is_none());
        // A check that names the value is only left out.
        let mut check = typing("cats");
        check["expect"] = json!("cats - Search");
        let (_, steps) = cut("search for cats", &[check]).unwrap();
        assert_eq!(steps, [typing("{1}")]);
    }

    #[test]
    fn equal_values_share_a_blank_and_must_stay_equal() {
        let (pattern, steps) = cut(
            "make a square 500 by 500",
            &[typing("500\t"), typing("500")],
        )
        .unwrap();
        let pattern = pattern.unwrap();
        assert_eq!(pattern, "make a square {1 number} by {1 number}");
        assert!(filled(&pattern, &steps, "make a square 80 by 80").is_some());
        assert!(filled(&pattern, &steps, "make a square 80 by 90").is_none());
    }

    #[test]
    fn a_request_that_says_more_or_reads_two_ways_goes_to_the_brain() {
        let (pattern, steps) = cut("type hello", &[typing("hello")]).unwrap();
        let pattern = pattern.unwrap();
        assert!(filled(&pattern, &steps, "type rock and roll").is_some());
        for more in [
            "type hello then send it",
            "type hello and press enter",
            "type hello and send it to Ana",
        ] {
            assert!(filled(&pattern, &steps, more).is_none(), "{more}");
        }
        let two = "write {1 text} in {2 text}";
        let steps = [typing("{1}"), typing("{2}")];
        assert!(filled(two, &steps, "write hi in bold").is_some());
        assert!(filled(two, &steps, "write all in one in bold").is_none());
    }

    #[test]
    fn only_right_patterns_and_blanks_are_read() {
        for wrong in [
            "make a frame",
            "make {2 number}",
            "make {1}",
            "make {1 thing}",
            "make {1 number",
            "ma{ke {1 number}",
        ] {
            assert!(!has(wrong), "{wrong}");
        }
        let pattern = "make {1 number} by {2 number}";
        for fine in ["{1}", "{2^}", "#{1}", "{2}px", "{1}%"] {
            assert!(typed_fine(pattern, fine), "{fine}");
        }
        for wrong in ["{3}", "{0}", "hello", "{1} hello", "{1}{2}", "", "{x}"] {
            assert!(!typed_fine(pattern, wrong), "{wrong}");
        }
    }

    #[test]
    fn other_languages_do_not_break_it() {
        let (pattern, steps) = cut("লেখো শুভ সকাল", &[typing("শুভ সকাল")]).unwrap_or_default();
        if let Some(pattern) = pattern {
            assert!(filled(&pattern, &steps, "লেখো শুভ রাত").is_some());
        }
    }
}
