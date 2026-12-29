//! The notch at the right edge of the screen: Mikuda's face and the helpers'
//! faces in a black shape that grows out of the edge. A click on a face opens
//! its chat beside it: two dots, then a bubble, as a thought. Only a real hand
//! presses here. See `look.md` 10.

use std::time::Duration;

use tiny_skia::Pixmap;

use super::{AIM, MORPH, Mood, Piece, Ui, View, draw, layout::Button};
use crate::{
    character::{art::Head, face::Face},
    guard::State,
    life::when::Moment,
    screen::Rect,
    settings,
    tongue::shown,
    window::story::{MIKUDA, Who},
};

pub const SETTING: &str = "side_bar";
/// Between two looks at who works.
const LOOKS: Duration = Duration::from_millis(400);
const HELPERS: usize = 6;
/// All of these in the size of a usual screen.
pub const WIDTH: f32 = 54.0;
/// The room of one face.
pub const CELL: f32 = 46.0;
/// Above the first face and under the plus.
pub const PAD: f32 = 7.0;
/// The soft curve where the notch meets the edge.
pub const EAR: f32 = 18.0;
/// Between the notch and the bubble, for the two dots.
pub const GAP: f32 = 30.0;
pub const BUBBLE: f32 = 320.0;
/// The bubble comes out in this many seconds, and goes faster.
const COMES: f32 = 0.42;
const GOES: f32 = 0.16;
/// It closes by itself this long after the mouse left it.
const LEFT: Duration = Duration::from_secs(10);
/// The last lines of a chat that are shown, and the letters of each.
const LINES: usize = 12;
const LETTERS: usize = 600;

/// What a click does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Open or close this one's chat beside its face.
    Chat(String),
    /// A place in the window, as `Story::open` names it.
    Open(String),
    /// Stop only this helper.
    Stop(u64),
    /// Stop all, as on the bar.
    StopAll,
    Write,
    Send,
    Close,
}

/// The round mark of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Mikuda,
    Helper(u8),
    /// So many wait for the user.
    Waits(usize),
    /// So many more helpers.
    More(usize),
    Plus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub mark: Mark,
    pub name: String,
    pub sub: String,
    pub works: bool,
    /// It left something for the user, or asks.
    pub waits: bool,
    pub stop: Option<Act>,
    pub act: Act,
}

/// One line of a chat, as the bubble shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub mine: bool,
    pub note: bool,
    pub text: String,
}

/// All that is in the bubble.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub who: Item,
    pub lines: Vec<Said>,
    /// Said when there are no lines yet.
    pub empty: String,
    pub typed: String,
    pub writes: bool,
    /// What the mouse is on.
    pub lit: Option<Act>,
}

/// A picture of the bubble, and where a click in it does something.
pub struct Drawn {
    pub pixels: Pixmap,
    pub spots: Vec<(Rect, Act)>,
}

#[derive(Default)]
pub struct Side {
    looked: Option<Duration>,
    /// Switched off, or an app fills the screen.
    pub(super) hidden: bool,
    free: Option<Rect>,
    items: Vec<Item>,
    /// How much bigger each face is, as the mouse is on it.
    lifts: Vec<f32>,
    /// Whose chat is open, and how much of it is out.
    open: Option<String>,
    out: f32,
    closing: bool,
    left: Option<Duration>,
    lines: Vec<Said>,
    empty: String,
    /// The keyboard writes in the bubble, and not on the bar.
    pub writes: bool,
    bubble: Option<(Bubble, u32, Drawn)>,
    notch: Option<Rect>,
    /// Where the bubble is, once it can be used.
    chat: Option<Rect>,
    spots: Vec<(Rect, Act)>,
    pressed: Option<Act>,
    through: Option<bool>,
    drawn: Option<Seen>,
}

/// What a picture of it was drawn from.
type Seen = (Rect, Vec<Item>, Vec<u8>, Option<usize>, Face, Mood, u16);

impl Side {
    pub fn act(&self, at: usize) -> Option<&Act> {
        self.spots.get(at).map(|spot| &spot.1)
    }

    /// Where it takes clicks: the notch, and the open chat.
    pub fn areas(&self) -> impl Iterator<Item = Rect> {
        self.notch.into_iter().chain(self.chat)
    }

    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.areas().any(|area| area.contains(x, y))
    }

    pub fn spot(&self, x: i32, y: i32) -> Option<usize> {
        self.spots.iter().position(|(r, _)| r.contains(x, y))
    }

    /// The name the open chat's words are for; `None` for Mikuda itself.
    fn written_to(&self) -> Option<String> {
        let open = self.open.as_ref()?;
        self.items
            .iter()
            .find(|one| one.act == Act::Chat(open.clone()))
            .filter(|one| one.mark != Mark::Mikuda)
            .map(|one| one.name.clone())
    }

    /// The faces of the helpers at work, for the notch at the top.
    pub fn at_work(&self) -> Vec<u8> {
        let faces = self.items.iter().filter(|one| one.works);
        faces
            .filter_map(|one| match one.mark {
                Mark::Helper(face) => Some(face),
                _ => None,
            })
            .take(3)
            .collect()
    }

    fn close(&mut self) {
        self.closing = true;
        self.chat = None;
    }
}

/// Goes a little too far and comes back, as a bubble does.
fn pops(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.3 * t * t * t + 1.3 * t * t
}

impl Ui {
    /// Who is there and what they do, from what Mikuda knows already.
    fn side_items(&self, view: &View) -> Vec<Item> {
        let state = self.guard.state();
        let title = self.panel.lock().title.clone().unwrap_or_default();
        let runs = state == State::Running;
        let sub = match state {
            State::Running if !title.is_empty() => title,
            State::Running if view.mood == Mood::Thinking => shown("Thinking"),
            State::Running => shown("Working"),
            State::Asking => shown("Asks you something"),
            State::Paused => shown("Paused"),
            State::Listening => shown("Listening"),
            _ => shown("Ready"),
        };
        let mut items = vec![Item {
            mark: Mark::Mikuda,
            name: "Mikuda".into(),
            sub,
            works: runs,
            waits: state == State::Asking,
            stop: (runs || state == State::Asking).then_some(Act::StopAll),
            act: Act::Chat(MIKUDA.into()),
        }];
        let Some(life) = self.panel.life.get() else {
            return items;
        };
        let at_work = life.crew.all();
        let all = life.team.helpers();
        let working = |id: &str| at_work.iter().find(|one| one.id == id);
        // Who works or waits is always there. The faces keep their order, so
        // that none moves away under the mouse.
        let mut first: Vec<usize> = (0..all.len()).collect();
        first.sort_by_key(|at| (working(&all[*at].id).is_none(), all[*at].waits.is_empty()));
        first.truncate(HELPERS);
        first.sort_unstable();
        for one in first.iter().map(|at| &all[*at]) {
            let now = working(&one.id);
            let sub = match now {
                Some(now) if !now.step.is_empty() => now.step.clone(),
                Some(_) if state == State::Asking => shown("Asks you something"),
                Some(_) => shown("Working"),
                None if !one.waits.is_empty() => shown("Left something for you"),
                None => shown("Ready"),
            };
            items.push(Item {
                mark: Mark::Helper(one.face),
                name: one.name.clone(),
                sub,
                works: now.is_some(),
                waits: !one.waits.is_empty(),
                stop: now.map(|now| Act::Stop(now.number)),
                act: Act::Chat(one.chat()),
            });
        }
        let place = |mark, name: &str, open: &str| Item {
            mark,
            name: shown(name),
            sub: String::new(),
            works: false,
            waits: false,
            stop: None,
            act: Act::Open(open.into()),
        };
        let more = all.len().saturating_sub(HELPERS);
        if more > 0 {
            items.push(place(Mark::More(more), "More helpers", "agents"));
        }
        let waits = Moment::now(&*self.system).map_or(0, |now| {
            // What needs a yes or a look, and not what is only suggested.
            let asks = |kind: &str| {
                matches!(
                    kind,
                    "send" | "part" | "helper" | "branch" | "duty-due" | "duty-asks" | "phone"
                )
            };
            let all = life.waiting(now, None);
            all.iter().filter(|one| asks(one.kind)).count()
        });
        if waits > 0 {
            items.push(place(Mark::Waits(waits), "Waits for you", "day"));
        }
        items.push(place(Mark::Plus, "New helper", "new helper"));
        items
    }

    /// The last lines of the open chat.
    fn side_lines(&mut self) {
        let Some(open) = self.side.open.clone() else {
            return;
        };
        let mut lines: Vec<Said> = self
            .panel
            .story
            .since(0)
            .into_iter()
            .filter(|line| line.chat == open)
            .map(|line| Said {
                mine: line.who == Who::You,
                note: line.who == Who::Note,
                text: line
                    .text
                    .replace("**", "")
                    .replace('`', "")
                    .chars()
                    .take(LETTERS)
                    .collect(),
            })
            .collect();
        lines.drain(..lines.len().saturating_sub(LINES));
        self.side.lines = lines;
        let helpers = self.panel.life.get().map(|life| life.team.helpers());
        self.side.empty = helpers
            .into_iter()
            .flatten()
            .find(|one| one.chat() == open)
            .map_or_else(|| shown("What can I do for you?"), |one| one.job);
    }

    fn hide_side(&mut self) {
        if self.side.drawn.take().is_none() {
            return;
        }
        if self.side.writes {
            self.stop_typing(false);
        }
        self.stage.hide(Piece::Side);
        self.side.notch = None;
        self.side.chat = None;
        self.side.open = None;
        self.side.out = 0.0;
        self.side.spots.clear();
    }

    /// One picture's worth of time for the notch at the right edge.
    pub(super) fn render_side(&mut self, view: &View, face: Face, now: Duration, elapsed: f32) {
        let s = self.scale;
        // Also while it is hidden: the notch at the top shows who works.
        let looks = self
            .side
            .looked
            .is_none_or(|at| now.saturating_sub(at) >= LOOKS);
        if looks {
            self.side.looked = Some(now);
            self.side.items = self.side_items(view);
        }
        let free = self.side.free;
        let Some(free) = free.filter(|_| !self.side.hidden && self.panel.life.get().is_some())
        else {
            self.hide_side();
            return;
        };
        if !self.typing {
            self.side.writes = false;
        }
        if looks {
            self.side_lines();
            // A helper that was taken away has no chat to show.
            let there = |open: &String| {
                let chat = Act::Chat(open.clone());
                self.side.items.iter().any(|one| one.act == chat)
            };
            if !self.side.open.as_ref().is_none_or(there) {
                self.side.open = None;
                self.side.chat = None;
            }
        }
        let count = self.side.items.len();
        let high = ((count as f32 * CELL + 2.0 * PAD) * s) as i32;
        let notch = Rect {
            x: free.x + free.width - (WIDTH * s) as i32,
            y: free.y + (free.height - high) / 2,
            width: (WIDTH * s) as i32,
            height: high,
        };
        self.side.notch = Some(notch);
        let middle = |at: usize| {
            let down = (PAD + (at as f32 + 0.5) * CELL) * s;
            (notch.x + notch.width / 2, notch.y + down as i32)
        };
        let (x, y) = self.system.pointer();
        let cell = |at: usize| Rect {
            x: notch.x,
            y: middle(at).1 - (CELL * s / 2.0) as i32,
            width: notch.width,
            height: (CELL * s) as i32,
        };
        let on = (0..count).find(|at| cell(*at).contains(x, y));

        // The face under the mouse grows a little.
        let moves = self.system.animations();
        let step = |from: f32, to: f32| {
            let next = from + (to - from) * (1.0 - (-elapsed / MORPH).exp());
            if (next - to).abs() < 0.02 || !moves {
                to
            } else {
                next
            }
        };
        let open_at = self.side.open.as_ref().and_then(|open| {
            let chat = Act::Chat(open.clone());
            self.side.items.iter().position(|one| one.act == chat)
        });
        self.side.lifts.resize(count, 0.0);
        for (at, lift) in self.side.lifts.iter_mut().enumerate() {
            let up = on == Some(at) || (open_at == Some(at) && !self.side.closing);
            *lift = step(*lift, if up { 1.0 } else { 0.0 });
        }

        // The bubble on its way out or back.
        if open_at.is_some() {
            let way = match (self.side.closing, moves) {
                (closing, false) => [1.0, -1.0][usize::from(closing)],
                (false, _) => elapsed / COMES,
                (true, _) => -elapsed / GOES,
            };
            self.side.out = (self.side.out + way).clamp(0.0, 1.0);
            if self.side.closing && self.side.out == 0.0 {
                self.side.open = None;
                self.side.closing = false;
                self.side.bubble = None;
            }
        }
        let shown_at = open_at.filter(|_| self.side.open.is_some());
        let mut spots = Vec::new();
        let mut bubble_at = None;
        if let Some(at) = shown_at {
            let who = self.side.items[at].clone();
            let lit = self.side.spot(x, y).and_then(|at| self.side.act(at));
            let bubble = Bubble {
                lit: lit.cloned().filter(|_| on.is_none()),
                who,
                lines: self.side.lines.clone(),
                empty: self.side.empty.clone(),
                typed: if self.side.writes {
                    self.typed.clone()
                } else {
                    String::new()
                },
                writes: self.side.writes,
            };
            let same =
                |(last, size, _): &(Bubble, u32, Drawn)| *last == bubble && *size == s.to_bits();
            if !self.side.bubble.as_ref().is_some_and(same) {
                self.side.bubble = draw::bubble(self.writer.as_mut(), &bubble, s)
                    .map(|drawn| (bubble, s.to_bits(), drawn));
                self.side.drawn = None;
            }
            if let Some((_, _, drawn)) = &self.side.bubble {
                let size = (drawn.pixels.width() as i32, drawn.pixels.height() as i32);
                let edge = (8.0 * s) as i32;
                let lowest = (free.y + free.height - size.1 - edge).max(free.y + edge);
                let area = Rect {
                    x: notch.x - (GAP * s) as i32 - size.0,
                    // The face is beside the bubble's upper part.
                    y: (middle(at).1 - (32.0 * s) as i32).clamp(free.y + edge, lowest),
                    width: size.0,
                    height: size.1,
                };
                let used = !self.side.closing && self.side.out > 0.6;
                self.side.chat = used.then_some(area);
                if used {
                    spots.extend(drawn.spots.iter().map(|(spot, act)| {
                        let moved = Rect {
                            x: spot.x + area.x,
                            y: spot.y + area.y,
                            ..*spot
                        };
                        (moved, act.clone())
                    }));
                }
                bubble_at = Some((area, middle(at)));
            }
        }
        for (at, item) in self.side.items.iter().enumerate() {
            spots.push((cell(at), item.act.clone()));
        }
        self.side.spots = spots;

        // Left alone, the chat goes away again.
        let stays = self.side.holds(x, y)
            || self.side.writes
            || self.side.open.is_none()
            || self.down.is_some()
            || shown_at.is_some_and(|at| self.side.items[at].works);
        if stays {
            self.side.left = Some(now);
        } else if self
            .side
            .left
            .is_some_and(|left| now.saturating_sub(left) >= LEFT)
        {
            self.side.close();
        }

        // The whole picture: the notch with its curves, the tag, the bubble.
        let ear = (EAR * s) as i32;
        let tag = on.filter(|_| self.side.open.is_none());
        let mut whole = Rect {
            y: notch.y - ear,
            height: notch.height + 2 * ear,
            ..notch
        };
        if tag.is_some() {
            let more = (190.0 * s) as i32;
            whole.x -= more;
            whole.width += more;
        }
        if let Some((area, _)) = bubble_at {
            // Room for the moment when it goes a little too far.
            let room = (16.0 * s) as i32;
            let right = whole.x + whole.width;
            let bottom = (whole.y + whole.height).max(area.y + area.height + room);
            whole.x = area.x - room;
            whole.y = whole.y.min(area.y - room);
            whole.width = right - whole.x;
            whole.height = bottom - whole.y;
        }
        // At rest nothing moves, so nothing is drawn again.
        let alive = self.side.items[0].works || shown_at == Some(0) || on == Some(0);
        let face = if alive {
            Face {
                head: Head::Mikuda,
                ..face
            }
        } else {
            Face::default()
        };
        let lifts = self.side.lifts.iter().map(|lift| (lift * 60.0) as u8);
        let seen: Seen = (
            whole,
            self.side.items.clone(),
            lifts.collect(),
            tag,
            face,
            view.mood,
            (self.side.out * 1000.0) as u16,
        );
        if self.side.drawn.as_ref() == Some(&seen) {
            return;
        }
        let Some(mut pixels) = Pixmap::new(whole.width as u32, whole.height as u32) else {
            return;
        };
        if let (Some((area, from)), Some((_, _, drawn))) = (bubble_at, &self.side.bubble) {
            let out = self.side.out;
            let part = |after: f32, takes: f32| pops((out - after) / takes);
            let place = |x: i32, y: i32| ((x - whole.x) as f32, (y - whole.y) as f32);
            draw::comes_out(
                &mut pixels,
                &drawn.pixels,
                place(area.x, area.y),
                place(from.0, from.1),
                (notch.x - whole.x) as f32,
                [part(0.0, 0.35), part(0.14, 0.4), part(0.28, 0.72)],
                s,
            );
        }
        let at = ((notch.x - whole.x) as f32, (notch.y - whole.y) as f32);
        draw::side(
            &mut pixels,
            self.writer.as_mut(),
            &self.side.items,
            &self.side.lifts,
            (face, view.mood),
            at,
            s,
        );
        if let Some(tag) = tag {
            let down = at.1 + (PAD + (tag as f32 + 0.5) * CELL) * s;
            let item = &self.side.items[tag];
            draw::tag(&mut pixels, self.writer.as_mut(), item, (at.0, down), s);
        }
        self.stage
            .show(Piece::Side, (whole.x, whole.y), &draw::picture(pixels));
        self.side.drawn = Some(seen);
    }

    /// Clicks beside the notch and the bubble are for what is under them, and
    /// so are Mikuda's own.
    pub(super) fn side_clicks(&mut self, aimed: &[(i32, i32)]) {
        if self.side.drawn.is_none() {
            self.side.through = None;
            return;
        }
        let (x, y) = self.system.pointer();
        let under = aimed.iter().any(|(x, y)| self.side.holds(*x, *y));
        let through = under || !self.side.holds(x, y);
        if self.side.through != Some(through) {
            self.stage.pass_through(Piece::Side, through);
            self.side.through = Some(through);
        }
    }

    pub(super) fn hold_side(&mut self, at: usize) {
        self.side.pressed = self.side.act(at).cloned();
    }

    /// A real hand pressed something on it.
    pub(super) fn press_side(&mut self, at: usize) {
        let act = self.side.act(at).cloned();
        // What was there when the button went down, and nothing newer.
        if act.is_none() || self.side.pressed.take() != act {
            return;
        }
        match act {
            Some(Act::Chat(chat)) => {
                if self.side.writes {
                    self.stop_typing(false);
                }
                if self.side.open.as_ref() == Some(&chat) && !self.side.closing {
                    self.side.close();
                } else {
                    self.side.open = Some(chat);
                    self.side.out = 0.0;
                    self.side.closing = false;
                    self.side.chat = None;
                    self.side_lines();
                }
            }
            Some(Act::Open(place)) => {
                self.panel.story.open(&place);
                if self.side.writes {
                    self.stop_typing(false);
                }
                self.side.close();
            }
            Some(Act::Stop(number)) => {
                if let Some(life) = self.panel.life.get() {
                    life.crew.stop(number);
                }
                self.side.looked = None;
            }
            Some(Act::StopAll) => self.press(Button::Stop, None),
            Some(Act::Write) => {
                if self.typing && !self.side.writes {
                    // It was on the bar until now.
                    self.stop_typing(false);
                }
                self.start_typing();
                self.side.writes = self.typing;
            }
            Some(Act::Send) => self.send_typed(),
            Some(Act::Close) => {
                if self.side.writes {
                    self.stop_typing(false);
                }
                self.side.close();
            }
            None => {}
        }
    }

    /// The words as they are sent: in a helper's chat they go to the helper.
    pub(super) fn side_request(&self, words: String) -> String {
        match self.side.written_to().filter(|_| self.side.writes) {
            Some(name) if !words.starts_with('@') => format!("@{name} {words}"),
            _ => words,
        }
    }

    /// Esc ends the writing, and in the bubble the bubble too.
    pub(super) fn side_escape(&mut self) {
        if self.side.writes {
            self.side.close();
        }
    }

    /// Whether it may be there at all, looked at from time to time.
    pub(super) fn look_at_side(&mut self, free: Rect, full_screen: bool) {
        let off = settings::get(&*self.system, SETTING).as_deref() == Some("off");
        self.side.hidden = off || full_screen;
        self.side.free = Some(free);
    }

    /// Mikuda's own hand is about to click, at these places.
    pub(super) fn aimed_now(&self, now: Duration) -> Vec<(i32, i32)> {
        let shared = self.panel.lock();
        let aim = shared.aim.as_ref();
        aim.filter(|(at, ..)| now.saturating_sub(*at) < AIM)
            .map(|(_, places, _)| places.clone())
            .unwrap_or_default()
    }
}
