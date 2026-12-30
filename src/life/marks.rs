//! What the user marked on the screen with the pointing key, and what is
//! asked about it. In memory only, and gone with the mark. See `safety.md`
//! 12zf.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use crate::{brain::Past, instant::bangla, screen::Rect};

/// Before a request that is about the mark. The words after it are the user's.
pub const MARK: &str = "\u{1}mark ";
/// A question will come: get the AI ready.
pub const SOON: &str = "\u{1}mark-soon";
/// Which key points: "control", or "off". Else Option.
pub const SETTING: &str = "point_key";
/// Marks asked about together, as in "compare these two".
const TOGETHER: usize = 3;
/// A second mark this soon after the first belongs to it.
const JOINS: Duration = Duration::from_secs(8);
/// Questions and answers kept about one mark.
const PAST: usize = 6;

pub type Line = Vec<(i32, i32)>;

/// What a line drawn by hand means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The mouse only rested there.
    Spot,
    /// A line under words.
    Under,
    Around,
}

fn bounds(line: &[(i32, i32)]) -> Rect {
    let (mut left, mut top) = line.first().copied().unwrap_or_default();
    let (mut right, mut bottom) = (left, top);
    for (x, y) in line {
        (left, right) = (left.min(*x), right.max(*x));
        (top, bottom) = (top.min(*y), bottom.max(*y));
    }
    Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

/// The circle in a line, without the way to it and from it: the longest part
/// that comes back to where it began.
fn circle(line: &[(i32, i32)], s: f32) -> &[(i32, i32)] {
    let near = (26.0 * s) as i64;
    let least = (60.0 * s) as i32;
    // At most some hundred points are compared with each other.
    let step = (line.len() / 300).max(1);
    let mut best: Option<(i64, usize, usize)> = None;
    for from in (0..line.len()).step_by(step) {
        for to in (from + step..line.len()).step_by(step) {
            let (a, b) = (line[from], line[to]);
            let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
            if dx * dx + dy * dy > near * near {
                continue;
            }
            let area = bounds(&line[from..=to]);
            if area.width < least / 2 || area.height < least / 4 {
                continue;
            }
            let size = i64::from(area.width) * i64::from(area.height);
            if best.is_none_or(|(most, ..)| size > most) {
                best = Some((size, from, to));
            }
        }
    }
    best.map_or(line, |(_, from, to)| &line[from..=to])
}

/// What a line means and which part of the screen it marks. `s` is how many
/// pixels a point has.
pub fn read(line: &[(i32, i32)], s: f32) -> (Shape, Rect) {
    let all = bounds(line);
    let points = |n: f32| (n * s) as i32;
    if all.width.max(all.height) < points(14.0) {
        return (Shape::Spot, all);
    }
    if all.width >= points(40.0) && all.height <= points(18.0).max(all.width / 10) {
        // The words stand above the line.
        let area = Rect {
            x: all.x - points(4.0),
            y: all.y - points(26.0),
            width: all.width + points(8.0),
            height: all.height + points(32.0),
        };
        return (Shape::Under, area);
    }
    (Shape::Around, bounds(circle(line, s)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// The key is held, and the mouse draws.
    #[default]
    Drawing,
    /// Nothing was asked yet: the small buttons show.
    Choosing,
    /// Only rested on something for a moment: nothing shows until a question
    /// comes.
    Resting,
    Asking,
    Answered,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    /// Another mark, another number.
    pub number: u64,
    pub lines: Vec<Line>,
    pub areas: Vec<Rect>,
    pub stage: Stage,
    /// Since when it is at this stage.
    pub since: Duration,
    /// The answer, or why there is none.
    pub said: String,
}

#[derive(Default)]
struct Inner {
    mark: Option<Mark>,
    count: u64,
    /// The next words are about the mark, whatever they are.
    wants: bool,
    /// The microphone was opened for the mark: saying nothing is fine.
    voice: bool,
    past: Vec<Past>,
    /// The picture that was asked about, for the next question.
    picture: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Marks(Mutex<Inner>);

impl Marks {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn now(&self) -> Option<Mark> {
        self.lock().mark.clone()
    }

    /// The key is held: a new mark, or one more beside the last.
    pub fn begin(&self, now: Duration) {
        let mut inner = self.lock();
        let joins = inner.mark.as_ref().is_some_and(|mark| {
            mark.stage == Stage::Choosing
                && now.saturating_sub(mark.since) < JOINS
                && mark.areas.len() < TOGETHER
        });
        if !joins {
            inner.count += 1;
            inner.past.clear();
            inner.mark = Some(Mark {
                number: inner.count,
                ..Mark::default()
            });
        }
        inner.picture = None;
        inner.wants = false;
        inner.voice = true;
        if let Some(mark) = &mut inner.mark {
            mark.stage = Stage::Drawing;
            mark.since = now;
            mark.lines.push(Line::new());
        }
    }

    /// The mouse is here now. True when the line grew.
    pub fn draw(&self, at: (i32, i32)) -> bool {
        const MOST: usize = 4000;
        let mut inner = self.lock();
        let line = inner
            .mark
            .as_mut()
            .filter(|mark| mark.stage == Stage::Drawing)
            .and_then(|mark| mark.lines.last_mut());
        let Some(line) = line else { return false };
        let moved = line
            .last()
            .is_none_or(|last| (last.0 - at.0).abs() + (last.1 - at.1).abs() >= 3);
        if moved && line.len() < MOST {
            line.push(at);
        }
        moved
    }

    /// The key was let go on this area. `shows`: the small buttons come.
    pub fn end(&self, area: Rect, shows: bool, now: Duration) {
        let mut inner = self.lock();
        inner.wants = shows;
        if let Some(mark) = &mut inner.mark {
            mark.areas.push(area);
            let shows = shows || mark.areas.len() > 1;
            mark.stage = if shows {
                Stage::Choosing
            } else {
                Stage::Resting
            };
            mark.since = now;
        }
    }

    pub fn clear(&self) {
        let mut inner = self.lock();
        let count = inner.count;
        *inner = Inner {
            count,
            ..Inner::default()
        };
    }

    /// Whatever is typed next is about the mark.
    pub fn wants(&self, on: bool) {
        self.lock().wants = on;
    }

    /// A mark waits for a question: go on listening for a moment after the
    /// key was let go.
    pub fn waits(&self) -> bool {
        let inner = self.lock();
        let choosing = |mark: &Mark| mark.stage == Stage::Choosing;
        inner.voice && inner.mark.as_ref().is_some_and(choosing)
    }

    /// Whether the user draws now.
    pub fn draws(&self) -> bool {
        let drawing = |mark: &Mark| mark.stage == Stage::Drawing;
        self.lock().mark.as_ref().is_some_and(drawing)
    }

    /// Whether the microphone was open for the mark, once.
    pub fn silent(&self) -> bool {
        std::mem::take(&mut self.lock().voice)
    }

    /// The user's words as a request: about the mark when they are.
    pub fn claim(&self, words: String) -> String {
        let mut inner = self.lock();
        let Some(stage) = inner.mark.as_ref().map(|mark| mark.stage) else {
            return words;
        };
        // Said before this mark.
        if stage == Stage::Drawing {
            return words;
        }
        inner.voice = false;
        let wants = std::mem::take(&mut inner.wants);
        if wants || means_it(&words) {
            return format!("{MARK}{words}");
        }
        if stage == Stage::Resting {
            inner.mark = None;
        }
        words
    }

    pub fn past(&self) -> Vec<Past> {
        self.lock().past.clone()
    }

    pub fn picture(&self) -> Option<Vec<u8>> {
        self.lock().picture.clone()
    }

    /// The picture that was asked about, while it is still this mark.
    pub fn took(&self, number: u64, picture: &[u8]) {
        let mut inner = self.lock();
        if inner
            .mark
            .as_ref()
            .is_some_and(|mark| mark.number == number)
        {
            inner.picture = Some(picture.to_vec());
        }
    }

    pub fn asking(&self, now: Duration) {
        if let Some(mark) = &mut self.lock().mark {
            mark.stage = Stage::Asking;
            mark.since = now;
            mark.said.clear();
        }
    }

    /// The answer, or why there is none. Nothing for a mark that is gone.
    pub fn answered(
        &self,
        number: u64,
        request: &str,
        said: &Result<String, String>,
        now: Duration,
    ) {
        let mut inner = self.lock();
        let Some(mark) = inner.mark.as_mut().filter(|mark| mark.number == number) else {
            return;
        };
        mark.since = now;
        match said {
            Ok(said) => {
                mark.stage = Stage::Answered;
                mark.said.clone_from(said);
                inner.past.push(Past {
                    request: request.into(),
                    answer: said.clone(),
                });
                if inner.past.len() > PAST {
                    inner.past.remove(0);
                }
            }
            Err(why) => {
                mark.stage = Stage::Failed;
                mark.said.clone_from(why);
            }
        }
    }
}

/// Words in small letters, without signs, with a space around each.
fn flat(words: &str) -> String {
    let words = bangla::plain(&words.to_lowercase());
    let clean: String = words
        .chars()
        .map(|c| {
            if ".,!?;:\"'’।()".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let all: Vec<&str> = clean.split_whitespace().collect();
    format!(" {} ", all.join(" "))
}

fn has(flat: &str, words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| flat.contains(&format!(" {} ", bangla::plain(word))))
}

/// Whether words without the key speak of what is marked.
pub fn means_it(words: &str) -> bool {
    const IT: [&str; 26] = [
        "this",
        "these",
        "that",
        "it",
        "its",
        "here",
        "both",
        "them",
        "those",
        "why",
        "again",
        "shorter",
        "simpler",
        "more",
        "এটা",
        "এটি",
        "এই",
        "এগুলো",
        "এখানে",
        "ওটা",
        "এটাকে",
        "এটার",
        "কেন",
        "দুটো",
        "আরও",
        "আরো",
    ];
    has(&flat(words), &IT)
}

/// What to do with the mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Answer in words: explain, translate, add up, write a reply.
    Answer,
    Copy,
    Task,
    Remember,
    Card,
    Click,
}

pub fn wish(words: &str) -> Wish {
    let flat = flat(words);
    let first = |list: &[&str]| {
        let polite = [
            " please",
            " can you",
            " could you",
            " mikuda",
            " and",
            " now",
        ];
        let mut rest = flat.as_str();
        while let Some(next) = polite.iter().find_map(|word| rest.strip_prefix(word)) {
            rest = next;
        }
        list.iter()
            .any(|word| rest.starts_with(&format!(" {word} ")))
    };
    let short = flat.split_whitespace().count() <= 8;
    if has(&flat, &["dashboard", "ড্যাশবোর্ডে", "ড্যাশবোর্ড"])
        && first(&["put", "add", "show", "keep", "make", "এটা", "এই"])
    {
        return Wish::Card;
    }
    let list = [
        "task",
        "tasks",
        "to do",
        "todo",
        "planner",
        "plan",
        "list",
        "কাজ",
        "প্ল্যানারে",
        "তালিকায়",
    ];
    if short && first(&["make", "add", "put", "create", "save", "এটা", "এই"]) && has(&flat, &list)
    {
        return Wish::Task;
    }
    if short
        && (first(&["remember", "keep in mind"]) || has(&flat, &["মনে রাখো", "মনে রেখো", "মনে রাখ"]))
    {
        return Wish::Remember;
    }
    if short && (first(&["copy"]) || has(&flat, &["কপি"])) {
        return Wish::Copy;
    }
    if short && (first(&["click", "press", "tap", "push"]) || has(&flat, &["ক্লিক", "চাপো", "চাপ দাও"]))
    {
        return Wish::Click;
    }
    Wish::Answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(middle: (i32, i32), wide: f32, high: f32) -> Line {
        (0..=60)
            .map(|i| {
                let turn = i as f32 / 60.0 * std::f32::consts::TAU;
                (
                    middle.0 + (wide * turn.cos()) as i32,
                    middle.1 + (high * turn.sin()) as i32,
                )
            })
            .collect()
    }

    #[test]
    fn a_line_by_hand_says_what_is_meant() {
        assert_eq!(read(&[(5, 5), (8, 7)], 1.0).0, Shape::Spot);
        let under: Line = (0..40).map(|i| (100 + i * 5, 300 + i % 3)).collect();
        let (shape, area) = read(&under, 1.0);
        assert_eq!(shape, Shape::Under);
        assert!(area.contains(200, 285), "the words above it: {area:?}");
        let (shape, area) = read(&round((500, 400), 120.0, 60.0), 1.0);
        assert_eq!(shape, Shape::Around);
        assert!((area.width - 240).abs() < 4 && (area.height - 120).abs() < 4);
        // The way to the circle and from it is not marked.
        let mut long: Line = (0..50).map(|i| (i * 10, 20 + i * 7)).collect();
        long.extend(round((500, 400), 120.0, 60.0));
        long.extend((0..30).map(|i| (620 + i * 8, 400 + i * 9)));
        let (shape, area) = read(&long, 1.0);
        assert_eq!(shape, Shape::Around);
        assert!(area.x > 330 && area.width < 330, "{area:?}");
    }

    #[test]
    fn words_say_what_to_do_with_it() {
        for (words, meant) in [
            ("What is this?", Wish::Answer),
            ("write a reply to this", Wish::Answer),
            ("add these up", Wish::Answer),
            ("What does copy mean here?", Wish::Answer),
            ("explain this task to me", Wish::Answer),
            ("Copy this text", Wish::Copy),
            ("please copy it", Wish::Copy),
            ("make a task from this", Wish::Task),
            ("Add this to my planner.", Wish::Task),
            ("remember this", Wish::Remember),
            ("put this on my dashboard", Wish::Card),
            ("click this", Wish::Click),
            ("এটা কপি করো", Wish::Copy),
            ("এটা মনে রাখো", Wish::Remember),
            ("এটা কী?", Wish::Answer),
        ] {
            assert_eq!(wish(words), meant, "{words}");
        }
        assert!(means_it("and why?") && means_it("এটা অনুবাদ করো"));
        assert!(!means_it("open YouTube"));
    }

    #[test]
    fn a_mark_takes_only_words_that_belong_to_it() {
        let marks = Marks::default();
        let (now, area) = (Duration::from_secs(9), bounds(&[(0, 0), (90, 90)]));
        let about = |words: &str| marks.claim(words.into()).starts_with(MARK);
        assert!(!about("what is this"), "there is no mark");
        marks.begin(now);
        assert!(!about("what is this"), "it is still drawn");
        marks.end(area, true, now);
        assert!(marks.waits());
        assert!(about("the price in dollars"), "the first words always");
        assert!(!about("open YouTube"));
        assert!(about("and why?"));
        // Only rested somewhere: other words are a usual request.
        marks.clear();
        marks.begin(now);
        marks.end(area, false, now);
        assert!(!marks.waits());
        assert!(!about("open YouTube"));
        assert_eq!(marks.now(), None);
        // Two in a row are asked about together. After an answer it is new.
        marks.begin(now);
        marks.end(area, true, now);
        marks.begin(now + JOINS / 2);
        marks.end(area, true, now + JOINS / 2);
        let both = marks.now().unwrap();
        assert_eq!((both.areas.len(), both.lines.len()), (2, 2));
        let said = Ok("They are the same.".to_string());
        marks.answered(both.number + 1, "q", &said, now);
        assert_eq!(
            marks.now().unwrap().stage,
            Stage::Choosing,
            "another mark's"
        );
        marks.answered(both.number, "q", &said, now);
        assert_eq!(marks.past().len(), 1);
        marks.begin(now + JOINS / 2);
        assert_eq!(marks.now().unwrap().areas.len(), 0);
        assert!(marks.past().is_empty());
    }
}
