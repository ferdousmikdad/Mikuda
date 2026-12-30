//! "Point and ask" on the screen: while the pointing key is held our cursor
//! goes behind the user's own and a line follows the hand. Then a small
//! bubble stands beside the mark. See `safety.md` 12zf.

use std::time::Duration;

use super::{Arrow, Mood, NOTE, Shown, Ui, draw, time_to_read};
use crate::{
    life::marks::{self, MARK, Mark, Marks, SETTING, Shape, Stage},
    screen::Rect,
    settings,
    system::{
        Piece,
        point_key::{PointKey, Pointing},
    },
    tongue,
};

/// Held at least this long before anything shows.
const HOLD: Duration = Duration::from_millis(350);
/// Resting on something this long asks about it, also with no word said.
const RESTS: Duration = Duration::from_millis(1200);
/// How long the small buttons wait.
const WAITS: Duration = Duration::from_secs(15);
/// How long an answer stays, beside the time to read it.
const STAYS: Duration = Duration::from_secs(25);
/// A question said while resting comes at the latest after this.
const SAID_BY: Duration = Duration::from_secs(12);

/// How far our cursor stands behind the user's own, in points.
pub(super) const BEHIND: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Explain,
    Translate,
    Copy,
    Ask,
    /// The answer itself goes to the clipboard.
    Keep,
}

impl Act {
    fn name(self) -> &'static str {
        match self {
            Self::Explain => "Explain",
            Self::Translate => "Translate",
            Self::Copy => "Copy text",
            Self::Ask => "Ask…",
            Self::Keep => "Copy",
        }
    }
}

/// What of the mark is on the screen.
#[derive(Default)]
pub(super) struct Marking {
    /// The key is held and the mouse draws.
    pub draws: bool,
    /// When the key went down, and whether the AI was told to get ready.
    since: Duration,
    told: bool,
    /// The press that ended or was let be: it does not begin again.
    done: Option<Duration>,
    /// The number of points drawn, and whether the line is finished.
    line: Option<(u64, usize, bool)>,
    drawn: Duration,
    note: Option<draw::Note>,
    area: Option<Rect>,
    spots: Vec<Rect>,
    acts: Vec<Act>,
}

impl Marking {
    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.area.is_some_and(|area| area.contains(x, y))
    }

    pub fn spot(&self, x: i32, y: i32) -> Option<usize> {
        self.spots.iter().position(|spot| spot.contains(x, y))
    }

    #[cfg(test)]
    pub fn button(&self, at: usize) -> (i32, i32) {
        self.spots[at].middle()
    }

    pub fn area(&self) -> Option<Rect> {
        self.area
    }
}

impl Ui {
    fn marks(&self) -> Option<&Marks> {
        self.panel.life.get().map(|life| &life.marks)
    }

    /// Once for each picture: follow the key and the hand.
    pub(super) fn mark_frame(&mut self, now: Duration) {
        let Some(life) = self.panel.life.get().cloned() else {
            return;
        };
        let marks = &life.marks;
        let Some((key, escape)) = self.system.point_key() else {
            return;
        };
        if escape && !self.typing && marks.now().is_some() {
            self.leave_mark();
            return;
        }
        let held = match key {
            Pointing::Held(key, since) if self.points_with(key) => Some(since),
            _ => None,
        };
        if self.marking.draws {
            let at = self.system.pointer();
            if held.is_some() {
                let grew = marks.draw(at);
                if grew && !self.marking.told {
                    self.marking.told = true;
                    self.asked = Some(marks::SOON.into());
                }
                return;
            }
            self.marking.draws = false;
            if key == Pointing::Up {
                self.end_mark(marks, now);
            } else {
                // It was a shortcut or a click after all.
                self.leave_mark();
            }
            return;
        }
        if let Some(since) = held
            && now.saturating_sub(since) >= HOLD
            && self.marking.done != Some(since)
        {
            self.marking.done = Some(since);
            if !self.answers || self.typing || crate::window::guide::is_open(now) {
                return;
            }
            self.marking.draws = true;
            self.marking.since = since;
            self.marking.told = false;
            marks.begin(now);
            marks.draw(self.system.pointer());
            if let Some(voice) = self.controls.get() {
                voice.talk(true);
            }
            return;
        }
        self.end_old_mark(marks, now);
    }

    fn points_with(&self, key: PointKey) -> bool {
        match settings::get(&*self.system, SETTING).as_deref() {
            Some("off") => false,
            Some("control") => key == PointKey::Control,
            _ => key == PointKey::Option,
        }
    }

    /// The key was let go.
    fn end_mark(&mut self, marks: &Marks, now: Duration) {
        let line = marks.now().and_then(|mark| mark.lines.last().cloned());
        let line = line.unwrap_or_default();
        let (x, y) = self.system.pointer();
        let s = self.scale_at(x, y);
        let (shape, area) = marks::read(&line, s);
        let (area, shows) = match shape {
            Shape::Spot => {
                let (wide, high) = ((240.0 * s) as i32, (120.0 * s) as i32);
                let around = Rect {
                    x: x - wide / 2,
                    y: y - high / 2,
                    width: wide,
                    height: high,
                };
                // The thing itself, unless it is as good as the whole window.
                let thing = self.system.area_at(x, y).filter(|area| {
                    area.width as f32 <= 900.0 * s && area.height as f32 <= 500.0 * s
                });
                let rested = now.saturating_sub(self.marking.since) >= RESTS;
                (thing.unwrap_or(around), rested)
            }
            Shape::Under | Shape::Around => (area, true),
        };
        marks.end(area, shows, now);
        if let Some(voice) = self.controls.get() {
            voice.talk(false);
        }
    }

    fn scale_at(&self, x: i32, y: i32) -> f32 {
        self.system
            .monitors()
            .ok()
            .and_then(|all| all.into_iter().find(|one| one.area.contains(x, y)))
            .map_or(self.scale, |one| one.dpi as f32 / 96.0)
    }

    /// Nothing of the mark stays, and nothing said for it counts.
    pub(super) fn leave_mark(&mut self) {
        self.marking.draws = false;
        if let Some(marks) = self.marks() {
            marks.clear();
        }
        if let Some(voice) = self.controls.get() {
            voice.drop_held();
        }
        if let Some(mouth) = self.panel.mouth.get() {
            mouth.cut();
        }
    }

    /// A mark nobody uses any more goes away by itself.
    fn end_old_mark(&mut self, marks: &Marks, now: Duration) {
        let Some(mark) = marks.now() else { return };
        let (x, y) = self.system.pointer();
        let speaks = self.panel.mouth.get().is_some_and(|mouth| mouth.busy());
        let hears = self.panel.lock().hearing.is_some();
        let used = self.typing || speaks || self.marking.holds(x, y) || hears;
        let stays = match mark.stage {
            Stage::Drawing | Stage::Asking => return,
            Stage::Resting => SAID_BY,
            Stage::Choosing if used => return,
            Stage::Choosing => WAITS,
            Stage::Answered | Stage::Failed if used => return,
            Stage::Answered | Stage::Failed => STAYS + time_to_read(&mark.said),
        };
        if now.saturating_sub(mark.since) > stays {
            marks.clear();
        }
    }

    /// The bubble says the answer, so the bar need not.
    pub(super) fn mark_speaks(&self) -> bool {
        self.marks()
            .and_then(Marks::now)
            .is_some_and(|mark| matches!(mark.stage, Stage::Asking | Stage::Answered))
    }

    /// Our cursor behind the user's own while they draw.
    pub(super) fn mark_cursor(&self) -> Option<Shown> {
        let s = self.scale;
        self.marking.draws.then(|| {
            let (x, y) = self.system.pointer();
            Shown {
                tip: (x + (BEHIND * s) as i32, y + (BEHIND * s) as i32),
                arrow: Arrow {
                    mood: Mood::Working,
                    trail: Vec::new(),
                    ring: None,
                    glow: 0.0,
                    solid: 1.0,
                },
                outline: None,
                blue: false,
            }
        })
    }

    /// Show the line and the bubble. True while a line of the user's is where
    /// the drawings go.
    pub(super) fn render_mark(&mut self, now: Duration) -> bool {
        let mark = self
            .marks()
            .and_then(Marks::now)
            .filter(|mark| mark.stage != Stage::Resting);
        self.render_line(mark.as_ref(), now);
        self.render_note(mark.filter(|mark| mark.stage != Stage::Drawing));
        self.marking.line.is_some()
    }

    fn render_line(&mut self, mark: Option<&Mark>, now: Duration) {
        /// A big picture is not made anew for each point.
        const RESTS: Duration = Duration::from_millis(33);
        let key = mark.map(|mark| {
            let points = mark.lines.iter().map(Vec::len).sum();
            (mark.number, points, mark.stage != Stage::Drawing)
        });
        if key == self.marking.line {
            return;
        }
        let Some((mark, key)) = mark.zip(key) else {
            self.stage.hide(Piece::Drawing);
            self.marking.line = None;
            return;
        };
        let soon = now.saturating_sub(self.marking.drawn) < RESTS;
        if !key.2 && soon && self.marking.line.is_some() {
            return;
        }
        self.marking.drawn = now;
        self.marking.line = Some(key);
        let at = mark.lines.last().and_then(|line| line.last());
        let s = at.map_or(self.scale, |at| self.scale_at(at.0, at.1));
        if let Some((pixels, at)) = draw::hand_line(&mark.lines, key.2, s) {
            self.stage.show(Piece::Drawing, at, &draw::picture(pixels));
        }
    }

    fn render_note(&mut self, mark: Option<Mark>) {
        let Some((mark, area)) = mark
            .and_then(|mark| Some((mark.areas.last().copied()?, mark)))
            .map(|(area, mark)| (mark, area))
        else {
            if self.marking.note.take().is_some() {
                self.stage.hide(Piece::Mark);
                self.marking.area = None;
                self.marking.spots.clear();
                self.marking.acts.clear();
            }
            return;
        };
        let (mut note, acts) = self.note_of(&mark);
        let (x, y) = self.system.pointer();
        note.lit = self.marking.spot(x, y);
        if self.marking.note.as_ref() == Some(&note) {
            return;
        }
        let (mx, my) = area.middle();
        let s = self.scale_at(mx, my);
        let Some((pixels, spots)) = draw::note(self.writer.as_mut(), &note, s) else {
            return;
        };
        let size = (pixels.width() as i32, pixels.height() as i32);
        let free = self
            .system
            .monitors()
            .ok()
            .and_then(|all| all.into_iter().find(|one| one.area.contains(mx, my)))
            .map_or(self.free, |one| self.system.free_area(&one));
        let at = beside(area, size, free, (10.0 * s) as i32);
        if !self.stage.show(Piece::Mark, at, &draw::picture(pixels)) {
            return;
        }
        self.stage.pass_through(Piece::Mark, false);
        self.marking.area = Some(Rect {
            x: at.0,
            y: at.1,
            width: size.0,
            height: size.1,
        });
        self.marking.spots = spots
            .into_iter()
            .map(|spot| Rect {
                x: spot.x + at.0,
                y: spot.y + at.1,
                ..spot
            })
            .collect();
        self.marking.acts = acts;
        self.marking.note = Some(note);
    }

    fn note_of(&self, mark: &Mark) -> (draw::Note, Vec<Act>) {
        let mut note = draw::Note::default();
        let acts = match mark.stage {
            Stage::Asking => {
                // The answer as far as it has come.
                let said = self
                    .panel
                    .lock()
                    .said
                    .as_ref()
                    .map(|said| said.words.clone());
                note.quiet = said.is_none();
                note.words = said.unwrap_or_else(|| tongue::shown("Looking …"));
                Vec::new()
            }
            Stage::Failed => {
                note.bad = true;
                note.words = tongue::shown(&mark.said);
                vec![Act::Ask]
            }
            Stage::Answered => {
                note.words.clone_from(&mark.said);
                vec![Act::Ask, Act::Keep]
            }
            _ => vec![Act::Explain, Act::Translate, Act::Copy, Act::Ask],
        };
        note.buttons = acts.iter().map(|act| tongue::shown(act.name())).collect();
        (note, acts)
    }

    /// A real hand clicked a button of the bubble; the last one is the X.
    pub(super) fn press_mark(&mut self, at: usize) {
        let Some(act) = self.marking.acts.get(at).copied() else {
            self.leave_mark();
            return;
        };
        if let Some(voice) = self.controls.get() {
            voice.drop_held();
        }
        let bangla = tongue::chosen(&*self.system);
        let words = match act {
            Act::Explain if bangla => "এটা কী, বুঝিয়ে বলো",
            Act::Explain => "Explain this",
            Act::Translate if bangla => "এটা অনুবাদ করো",
            Act::Translate => "Translate this",
            Act::Copy if bangla => "এটা কপি করো",
            Act::Copy => "Copy this text",
            Act::Ask => {
                if let Some(marks) = self.marks() {
                    marks.wants(true);
                }
                self.start_typing();
                return;
            }
            Act::Keep => {
                let said = self.marks().and_then(Marks::now).map(|mark| mark.said);
                let done = said.is_some_and(|said| self.system.copy(&said).is_ok());
                let told = if done {
                    "Copied."
                } else {
                    "I could not copy it."
                };
                self.note = Some((told, self.system.now() + NOTE));
                return;
            }
        };
        self.asked = Some(format!("{MARK}{words}"));
    }
}

/// Under the mark, else above it, else beside it, and always on the screen.
fn beside(mark: Rect, size: (i32, i32), free: Rect, gap: i32) -> (i32, i32) {
    let (right, bottom) = (free.x + free.width, free.y + free.height);
    let keep = |at: i32, long: i32, from: i32, to: i32| at.min(to - long).max(from);
    let x = keep(mark.x, size.0, free.x, right);
    let below = mark.y + mark.height + gap;
    if below + size.1 <= bottom {
        return (x, below);
    }
    let above = mark.y - gap - size.1;
    if above >= free.y {
        return (x, above);
    }
    let after = mark.x + mark.width + gap;
    let x = if after + size.0 <= right {
        after
    } else {
        keep(mark.x - gap - size.0, size.0, free.x, right)
    };
    (x, keep(mark.y, size.1, free.y, bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bubble_is_beside_the_mark_and_on_the_screen() {
        let area = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let (free, size) = (area(0, 25, 1000, 700), (300, 120));
        assert_eq!(beside(area(100, 100, 200, 90), size, free, 10), (100, 200));
        // At the bottom it stands above, at the right edge further left.
        assert_eq!(beside(area(900, 600, 90, 90), size, free, 10), (700, 470));
        // Round nearly everything: beside it.
        assert_eq!(beside(area(10, 30, 500, 690), size, free, 10), (520, 30));
        let full = beside(area(0, 25, 1000, 700), size, free, 10);
        assert!(full.0 >= 0 && full.1 >= 25);
    }
}
