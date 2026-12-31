//! What the phone has of the screen: which parts of a new picture it still
//! needs, and whether what it points at is still there (`safety.md` 12zh).

use std::{collections::VecDeque, time::Duration};

use crate::{
    screen::{Monitor, Picture, Rect},
    sight::{self, Eyes, View},
    system::{Front, System},
};

/// Pictures are compared in squares of so many dots.
const CELL: i32 = 32;
/// More parts than this, or more of the picture, and all of it goes.
const PARTS_AT_MOST: usize = 6;
const MOST_OF_IT: (i64, i64) = (6, 10);
/// Kept while the phone controls: a tap may be on a picture from a moment ago.
const KEPT: usize = 6;
/// How much one colour may differ and count as the same.
const SAME_COLOUR: u8 = 8;
/// Around a tap, in dots of the small picture, to each side.
const AROUND: (i32, i32) = (32, 16);
/// Of a hundred dots there, so many may change: a blinking cursor.
const MAY_BLINK: usize = 2;
/// A step in brightness that is the edge of a letter or a button.
const EDGE: i32 = 24;
/// With fewer dots on edges there is no shape to know it by.
const SHAPE: usize = 24;
/// A place that changed in every picture for so long is a video, not a page
/// that just moved.
const VIDEO: Duration = Duration::from_secs(2);
const VIDEO_PICTURES: u32 = 4;

pub const CHANGED: &str = "The screen changed just then, so nothing was done. Try again.";

pub struct Frame {
    pub number: u64,
    pub monitor: Monitor,
    /// The window that was in front.
    pub front: Option<String>,
    view: View,
}

#[derive(Default)]
pub struct Frames {
    all: VecDeque<Frame>,
    /// For each square: since when it changes in every picture, and in how
    /// many so far.
    moves: Vec<Option<(Duration, u32)>>,
}

/// What of a new picture the phone does not have.
#[derive(Debug, PartialEq)]
pub enum News {
    Nothing,
    Parts(Vec<Rect>),
    Whole,
}

fn columns(picture: &Picture) -> i32 {
    (picture.width + CELL - 1) / CELL
}

fn differs(a: &[u8], b: &[u8]) -> bool {
    (0..3).any(|part| a[part].abs_diff(b[part]) > SAME_COLOUR)
}

/// For each square, row by row, whether it changed.
fn changed(before: &Picture, after: &Picture) -> Vec<bool> {
    let across = columns(after);
    let down = (after.height + CELL - 1) / CELL;
    let mut cells = vec![false; (across * down) as usize];
    let line = after.width as usize * 4;
    let rows = before.pixels.chunks_exact(line);
    for (y, (was, is)) in rows.zip(after.pixels.chunks_exact(line)).enumerate() {
        if was == is {
            continue;
        }
        let first = (y / CELL as usize) * across as usize;
        let wide = CELL as usize * 4;
        for (x, (was, is)) in was.chunks(wide).zip(is.chunks(wide)).enumerate() {
            let cell = &mut cells[first + x];
            if *cell || was == is {
                continue;
            }
            let dots = was.as_chunks::<4>().0.iter().zip(is.as_chunks::<4>().0);
            *cell = dots.into_iter().any(|(was, is)| differs(was, is));
        }
    }
    cells
}

/// The squares that changed, as a few areas.
fn areas(cells: &[bool], picture: &Picture) -> Vec<Rect> {
    let across = columns(picture);
    let mut found: Vec<Rect> = Vec::new();
    for (i, _) in cells.iter().enumerate().filter(|(_, changed)| **changed) {
        let i = i as i32;
        let (x, y) = (i % across * CELL, i / across * CELL);
        let cell = Rect {
            x,
            y,
            width: CELL.min(picture.width - x),
            height: CELL.min(picture.height - y),
        };
        // Into one it touches, or nearly.
        let near = found.iter_mut().find(|area| {
            cell.x <= area.x + area.width + CELL
                && area.x <= cell.x + cell.width + CELL
                && cell.y <= area.y + area.height + CELL
        });
        match near {
            Some(area) => *area = both(*area, cell),
            None => found.push(cell),
        }
    }
    if found.len() > PARTS_AT_MOST {
        let all = found.iter().copied().reduce(both);
        found = all.into_iter().collect();
    }
    found
}

fn both(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

impl Frames {
    pub fn forget(&mut self) {
        self.all.clear();
        self.moves.clear();
    }

    /// Compare a new picture with the last one the phone got.
    pub fn news(&mut self, view: &View, monitor: &Monitor, now: Duration) -> News {
        let last = self.all.back().filter(|last| {
            let (was, is) = (&last.view.picture, &view.picture);
            last.monitor == *monitor && (was.width, was.height) == (is.width, is.height)
        });
        let Some(last) = last else {
            self.moves.clear();
            return News::Whole;
        };
        let cells = changed(&last.view.picture, &view.picture);
        self.moves.resize(cells.len(), None);
        for (moves, changed) in self.moves.iter_mut().zip(&cells) {
            *moves = changed.then(|| {
                let (since, count) = moves.unwrap_or((now, 0));
                (since, count + 1)
            });
        }
        let parts = areas(&cells, &view.picture);
        let size = |area: &Rect| i64::from(area.width) * i64::from(area.height);
        let whole = i64::from(view.picture.width) * i64::from(view.picture.height);
        if parts.is_empty() {
            News::Nothing
        } else if parts.iter().map(size).sum::<i64>() * MOST_OF_IT.1 > whole * MOST_OF_IT.0 {
            News::Whole
        } else {
            News::Parts(parts)
        }
    }

    /// The phone gets this picture, under this number. Only the last one is
    /// kept, or a few of them for taps.
    pub fn sent(
        &mut self,
        number: u64,
        view: View,
        monitor: &Monitor,
        front: Option<&str>,
        few: bool,
    ) {
        self.all.push_back(Frame {
            number,
            monitor: monitor.clone(),
            front: front.map(str::to_owned),
            view,
        });
        while self.all.len() > if few { KEPT } else { 1 } {
            self.all.pop_front();
        }
    }

    /// The picture the user looked at.
    pub fn on(&self, number: u64) -> Result<&Frame, String> {
        let found = self.all.iter().find(|frame| frame.number == number);
        found.ok_or_else(|| CHANGED.into())
    }

    fn is_video(&self, picture: &Picture, (x, y): (i32, i32), now: Duration) -> bool {
        let cell = (y / CELL * columns(picture) + x / CELL) as usize;
        self.moves
            .get(cell)
            .copied()
            .flatten()
            .is_some_and(|(since, count)| {
                now.saturating_sub(since) >= VIDEO && count >= VIDEO_PICTURES
            })
    }

    /// Whether at this place there still is what the user saw in that
    /// picture: the same window at the same place, looking the same there.
    /// Another colour under the same letters is only the pointer over it.
    pub fn same_at(
        &self,
        frame: &Frame,
        now: &View,
        place: (i32, i32),
        time: Duration,
    ) -> Result<(), String> {
        let (was, is) = (&frame.view.picture, &now.picture);
        if frame.view.plan.at(place)? != now.plan.at(place)?
            || (was.width, was.height) != (is.width, is.height)
        {
            return Err(CHANGED.into());
        }
        let (x, y) = frame.monitor.part(place.0, place.1);
        let at = (
            ((x * was.width as f32) as i32).clamp(0, was.width - 1),
            ((y * was.height as f32) as i32).clamp(0, was.height - 1),
        );
        if same_thing(was, is, at) || self.is_video(is, at, time) {
            Ok(())
        } else {
            Err(CHANGED.into())
        }
    }
}

/// Whether it looks the same around a dot. The edges of what was there must
/// still be there; a frame that lights up around them may be new.
fn same_thing(before: &Picture, after: &Picture, (x, y): (i32, i32)) -> bool {
    let dot = |picture: &Picture, x: i32, y: i32| -> [u8; 4] {
        let at = ((y * picture.width + x) * 4) as usize;
        picture.pixels[at..at + 4].try_into().unwrap_or_default()
    };
    let light = |[blue, green, red, _]: [u8; 4]| {
        (i32::from(blue) + 5 * i32::from(green) + 2 * i32::from(red)) / 8
    };
    let edge = |picture: &Picture, x: i32, y: i32| {
        let here = light(dot(picture, x, y));
        (here - light(dot(picture, x + 1, y))).abs() > EDGE
            || (here - light(dot(picture, x, y + 1))).abs() > EDGE
    };
    let (mut all, mut other) = (0, 0);
    let (mut had, mut has, mut both) = (0, 0, 0);
    for y in (y - AROUND.1).max(0)..(y + AROUND.1).min(before.height - 1) {
        for x in (x - AROUND.0).max(0)..(x + AROUND.0).min(before.width - 1) {
            all += 1;
            other += usize::from(differs(&dot(before, x, y), &dot(after, x, y)));
            let (was, is) = (edge(before, x, y), edge(after, x, y));
            had += usize::from(was);
            has += usize::from(is);
            both += usize::from(was && is);
        }
    }
    other * 100 <= all * MAY_BLINK || (had >= SHAPE && both * 10 >= had * 8 && has <= had * 2)
}

impl Frame {
    /// The same screen as it is now, in the same size.
    pub fn look_again(
        &self,
        system: &dyn System,
        eyes: &Eyes,
        front: Option<&Front>,
    ) -> Result<View, String> {
        let picture = &self.view.picture;
        let longest = picture.width.max(picture.height).max(1) as u32;
        sight::see_small(system, eyes, &self.monitor, front, longest)
    }
}

#[cfg(test)]
mod tests;
