//! Where everything goes. Plain numbers, so it can be tested.

use crate::screen::Rect;

/// Room for the character, in points.
pub const ROOM: (f32, f32) = (124.0, 120.0);
/// The middle of the cloud in that room.
pub const CENTRE: (f32, f32) = (62.0, 58.0);
pub const CLOUD: f32 = 108.0;
/// The bar starts this far below the top, tucked under the cloud. Low enough
/// that the cloud does not cover the top of a button.
pub const BAR_TOP: f32 = 106.0;
/// The bar is one row, but for a long answer shown in full.
pub const TALL: f32 = 44.0;
/// Each more line of a long answer.
pub const FULL_LINE: f32 = 20.0;
/// As wide as its words, but never wider than this.
const WIDEST: f32 = 370.0;
/// The same for what the user must be able to read in full: a question on the
/// bar, and a message.
pub const WIDEST_ASKING: f32 = 640.0;
const WIDEST_MESSAGE: f32 = 560.0;
/// Before the words, and after them when nothing else comes.
pub const EDGE: f32 = 18.0;
/// Between the words and the first button.
const GAP: f32 = 10.0;
/// Room for the jumping dots or the ring, with the space to the words.
pub const DOTS: f32 = 28.0;
pub const RING: f32 = 26.0;
/// In the notch, each helper at work: its face, over a part of the one before.
pub const CREW: f32 = 18.0;
/// Room for a song's cover before its name, and for the sound bars after it.
pub const COVER: f32 = 36.0;
pub const SOUND_BARS: f32 = 34.0;
/// A song's bar is never narrower than this, so it looks like a player.
const MUSIC_LEAST: f32 = 250.0;
/// The player: its size, and where its buttons are from its top.
pub const PLAYER: (f32, f32) = (340.0, 150.0);
const PLAYER_BUTTONS: f32 = 108.0;
/// The first place is in the middle at the top, where a notch would be, this
/// far down.
const FIRST_DOWN: f32 = 12.0;

/// The notch while idle: only the small face.
const NOTCH_IDLE: (f32, f32) = (112.0, 36.0);
/// The room for the small face at the left of the notch.
const NOTCH_FACE: f32 = 40.0;
/// Before the face.
const NOTCH_EDGE: f32 = 10.0;
/// Between the face and the words.
pub const NOTCH_GAP: f32 = 8.0;
/// The soft curve at each side where the notch meets the screen's top edge.
const NOTCH_EAR: f32 = 10.0;

/// The notch with nothing to say is a thin line, this big and this far from
/// the edge it hangs on.
const THREAD: (f32, f32) = (96.0, 5.0);
const THREAD_DOWN: f32 = 4.0;
/// Where the mouse wakes it: a little more than the line.
const THREAD_ROOM: (f32, f32) = (150.0, 14.0);
/// Writing in the notch begins this wide, and grows with the words.
const NOTCH_TYPING: f32 = 200.0;

/// The small box beside a target or our cursor.
pub const PILL: f32 = 34.0;
/// Room round it for its shadow.
pub const PILL_EDGE: f32 = 8.0;
pub const PILL_SIDE: f32 = 14.0;
const WIDEST_PILL: f32 = 420.0;
/// Between the box and what it is about.
const PILL_GAP: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stopped,
    /// Listening, thinking, working, done.
    Busy,
    Paused,
    Typing,
    /// An error or another message.
    Message,
    /// A question that has no place on the screen to show beside.
    Asking,
    /// What the brain says.
    Reply,
    /// The song another app plays: its cover, its name and moving bars.
    Music,
    /// The same song opened into a player, while the mouse is on it.
    Player,
    /// A long answer in full, on this many lines, while the mouse is on it.
    Full(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Stop,
    Resume,
    Cancel,
    Confirm,
    /// "Now do it", after something was only shown.
    DoIt,
    Close,
    /// The player's buttons.
    Previous,
    PlayPause,
    Next,
}

fn px(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}

pub fn room(at: (i32, i32), scale: f32) -> Rect {
    Rect {
        x: at.0,
        y: at.1,
        width: px(ROOM.0, scale),
        height: px(ROOM.1, scale),
    }
}

/// The first place on a monitor whose free area is `free`.
pub fn first_place(free: Rect, scale: f32) -> (i32, i32) {
    let at = (
        free.x + (free.width - px(ROOM.0, scale)) / 2,
        free.y + px(FIRST_DOWN, scale),
    );
    keep_inside(at, free, scale)
}

/// Keep the character, and the bar under it, on the screen.
pub fn keep_inside(at: (i32, i32), free: Rect, scale: f32) -> (i32, i32) {
    let width = px(ROOM.0, scale);
    let height = px(BAR_TOP + TALL, scale);
    (
        at.0.min(free.x + free.width - width).max(free.x),
        at.1.min(free.y + free.height - height).max(free.y),
    )
}

/// The bar and its buttons, in real pixels on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub area: Rect,
    pub buttons: Vec<(Button, Rect)>,
    /// In the notch: where the small face is.
    pub face: Option<Rect>,
    /// Round a real notch: where the words begin, after it.
    pub words_from: Option<i32>,
    /// Round a real notch: the black room on top, with the rest below it.
    pub drop: i32,
    /// In the notch: how wide the curve at each side of its top is.
    pub ear: i32,
}

/// One row, in the middle under the character, as wide as its words. `text`
/// is how wide they are, in real pixels. Near an edge it slides inside the
/// screen. `held` is where its right end must stay: while the mouse is over
/// the bar, its buttons never move away from under the user's hand.
pub fn bar(
    kind: Kind,
    text: f32,
    resume: bool,
    at: (i32, i32),
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    if kind == Kind::Player {
        let below = at.1 + px(BAR_TOP, scale);
        return player(at.0 + px(CENTRE.0, scale), below, at.1, free, scale);
    }
    let widest = match kind {
        Kind::Asking => WIDEST_ASKING,
        Kind::Message | Kind::Full(_) => WIDEST_MESSAGE,
        _ => WIDEST,
    };
    // What the buttons need, from the right.
    let after = match kind {
        Kind::Stopped => EDGE,
        Kind::Asking => 224.0 + GAP,
        Kind::Paused | Kind::Message if resume => 124.0 + GAP,
        Kind::Reply if resume => 142.0 + GAP,
        Kind::Music => SOUND_BARS + 22.0,
        _ => 38.0 + GAP,
    };
    let widest = px(widest, scale).min(free.width);
    let width = if matches!(kind, Kind::Typing | Kind::Full(_)) {
        widest
    } else {
        (text.ceil() as i32 + 2 + px(EDGE + after, scale)).min(widest)
    };
    let width = if kind == Kind::Music {
        width.max(px(MUSIC_LEAST, scale).min(widest))
    } else {
        width
    };
    let middle = at.0 + px(CENTRE.0, scale);
    let left = match held {
        Some(right) if kind != Kind::Stopped => right - width,
        _ => middle - width / 2,
    };
    let left = left.min(free.x + free.width - width).max(free.x);
    let area = Rect {
        x: left,
        y: at.1 + px(BAR_TOP, scale),
        width,
        height: match kind {
            Kind::Full(lines) => px(TALL + f32::from(lines.max(1) - 1) * FULL_LINE, scale),
            _ => px(TALL, scale),
        },
    };
    Bar {
        buttons: buttons(kind, resume, area, scale),
        area,
        face: None,
        words_from: None,
        drop: 0,
        ear: 0,
    }
}

/// The notch: fixed at the top of the screen, in the middle. The small face
/// at the left, the words, then the buttons, as on the bar. With no words it
/// is small and shows only the face. `held` as for the bar.
pub fn notch(
    kind: Option<Kind>,
    text: f32,
    resume: bool,
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    with_ears(free, scale, held, |free, held| {
        notch_body(kind, text, resume, free, scale, held)
    })
}

/// The notch at rest: the room round its line, where the mouse wakes it.
/// Round a `real` notch the line is just below that.
pub fn resting(real: Option<Rect>, free: Rect, scale: f32) -> Bar {
    let (width, height) = (px(THREAD_ROOM.0, scale), px(THREAD_ROOM.1, scale));
    let area = match real {
        Some(real) => {
            let width = width.max(real.width);
            Rect {
                x: real.x + (real.width - width) / 2,
                y: real.y,
                width,
                height: real.height + height,
            }
        }
        None => Rect {
            x: free.x + (free.width - width) / 2,
            y: free.y,
            width,
            height,
        },
    };
    Bar {
        area,
        buttons: Vec::new(),
        face: None,
        words_from: None,
        drop: 0,
        ear: 0,
    }
}

/// The line itself, in a picture of this size: at its lower edge, in the middle.
pub fn line(size: (f32, f32), scale: f32) -> (f32, f32, f32, f32) {
    let (width, height) = (THREAD.0 * scale, THREAD.1 * scale);
    let below = THREAD_DOWN * scale;
    (
        (size.0 - width) / 2.0,
        size.1 - below - height,
        width,
        height,
    )
}

/// Leave room for the curves at both sides of what `body` makes.
fn with_ears(
    free: Rect,
    scale: f32,
    held: Option<i32>,
    body: impl FnOnce(Rect, Option<i32>) -> Bar,
) -> Bar {
    let ear = px(NOTCH_EAR, scale);
    let inner = Rect {
        x: free.x + ear,
        width: free.width - 2 * ear,
        ..free
    };
    let mut bar = body(inner, held.map(|right| right - ear));
    bar.area.x -= ear;
    bar.area.width += 2 * ear;
    bar.ear = ear;
    bar
}

fn notch_body(
    kind: Option<Kind>,
    text: f32,
    resume: bool,
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    let middle = free.x + free.width / 2;
    let Some(kind) = kind else {
        let (width, height) = (px(NOTCH_IDLE.0, scale), px(NOTCH_IDLE.1, scale));
        let area = Rect {
            x: middle - width / 2,
            y: free.y,
            width,
            height,
        };
        let side = px(NOTCH_FACE, scale).min(height);
        return Bar {
            area,
            buttons: Vec::new(),
            face: Some(Rect {
                x: middle - side / 2,
                y: free.y,
                width: side,
                height: side,
            }),
            words_from: None,
            drop: 0,
            ear: 0,
        };
    };
    if kind == Kind::Player {
        let mut player = player(middle, free.y, free.y, free, scale);
        // Mikuda dances in its top right corner.
        let side = px(NOTCH_FACE, scale);
        player.face = Some(Rect {
            x: player.area.x + player.area.width - side - px(NOTCH_EDGE, scale),
            y: player.area.y + px(6.0, scale),
            width: side,
            height: side,
        });
        return player;
    }
    let face = px(NOTCH_EDGE + NOTCH_FACE + NOTCH_GAP, scale);
    // As the bar, with the face where its first edge was.
    let mut bar = bar(
        kind,
        text + (face - px(EDGE, scale)) as f32,
        resume,
        (middle - px(CENTRE.0, scale), free.y - px(BAR_TOP, scale)),
        free,
        scale,
        held,
    );
    if kind == Kind::Typing {
        // Small at first, not at once as wide as it can be.
        let wide = (text.ceil() as i32 + face + px(38.0 + 2.0 * GAP, scale))
            .clamp(px(NOTCH_TYPING, scale).min(bar.area.width), bar.area.width);
        bar.area.x += (bar.area.width - wide) / 2;
        bar.area.width = wide;
        bar.buttons = buttons(kind, resume, bar.area, scale);
    }
    bar.face = Some(Rect {
        x: bar.area.x + px(NOTCH_EDGE, scale),
        y: bar.area.y + (px(TALL, scale) - px(NOTCH_FACE, scale)) / 2,
        width: px(NOTCH_FACE, scale),
        height: px(NOTCH_FACE, scale),
    });
    bar
}

/// The notch round a screen's `real` one, where nothing can be seen: the face
/// at its left, the words and buttons at its right. What is too big for that,
/// or would move the buttons away from under the user's hand, hangs below it.
pub fn around(
    real: Rect,
    kind: Option<Kind>,
    text: f32,
    resume: bool,
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    with_ears(free, scale, held, |free, held| {
        around_body(real, kind, text, resume, free, scale, held)
    })
}

fn around_body(
    real: Rect,
    kind: Option<Kind>,
    text: f32,
    resume: bool,
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    let wing = px(NOTCH_EDGE + NOTCH_FACE + NOTCH_GAP, scale);
    let left = real.x - wing;
    let after = real.x + real.width;
    let below = real.y + real.height;
    let free = Rect {
        y: below,
        height: free.y + free.height - below,
        ..free
    };
    let mut bar = notch_body(kind, text, resume, free, scale, held);
    let side = px(NOTCH_FACE, scale);
    let edge = px(NOTCH_EDGE, scale);
    let Some(kind) = kind else {
        // Only the face, and as much at the other side.
        bar.area = Rect {
            x: left,
            y: real.y,
            width: real.width + 2 * wing,
            height: real.height.max(px(NOTCH_IDLE.1, scale)),
        };
        let side = side.min(bar.area.height);
        bar.face = Some(Rect {
            x: left + edge,
            y: real.y + (bar.area.height - side) / 2,
            width: side,
            height: side,
        });
        return bar;
    };
    // The same words and buttons, with the real notch between them and the face.
    let width = bar.area.width + real.width + px(NOTCH_GAP, scale);
    let right = left + width;
    let beside = !matches!(kind, Kind::Player | Kind::Full(_))
        && right <= free.x + free.width
        && held.is_none_or(|held| right <= held);
    if beside {
        // Wider than its words, rather than moving what is under the mouse.
        let right = held.unwrap_or(right);
        let height = real.height.max(bar.area.height);
        bar.area = Rect {
            x: left,
            y: real.y,
            width: right - left,
            height,
        };
        bar.buttons = buttons(kind, resume, bar.area, scale);
        let down = (height - px(TALL, scale)) / 2;
        for (_, place) in &mut bar.buttons {
            place.y += down;
        }
        bar.face = Some(Rect {
            x: left + edge,
            y: real.y + (height - side) / 2,
            width: side,
            height: side,
        });
        bar.words_from = Some(after);
        return bar;
    }
    // At least as far as the face's side, so the mouse stays on it.
    let right = match kind {
        Kind::Player => held.unwrap_or(0).max(left + px(PLAYER.0, scale)),
        _ => bar.area.x + bar.area.width,
    }
    .min(free.x + free.width);
    let start = match kind {
        Kind::Player => left,
        _ => bar.area.x.min(left),
    };
    let old = bar.area;
    bar.area = Rect {
        x: start,
        y: real.y,
        width: right - start,
        height: old.height + real.height,
    };
    bar.drop = real.height;
    if kind == Kind::Player {
        let moved = (bar.area.x + bar.area.width / 2) - (old.x + old.width / 2);
        for (_, place) in &mut bar.buttons {
            place.x += moved;
        }
        if let Some(face) = &mut bar.face {
            face.x = right - side - edge;
        }
    } else if let Some(face) = &mut bar.face {
        face.x = start + edge;
    }
    bar
}

/// A live line under the notch: its size, the room between lines, and how
/// many there are at most.
const LINE: (f32, f32) = (240.0, 32.0);
const LINE_GAP: f32 = 6.0;
pub const LINES_AT_MOST: usize = 3;

/// The live lines under the notch, each with its ✕ at the right, inside
/// `free`.
pub fn live_lines(notch: Rect, count: usize, free: Rect, scale: f32) -> Vec<(Rect, Rect)> {
    let (width, height, gap) = (px(LINE.0, scale), px(LINE.1, scale), px(LINE_GAP, scale));
    let width = width.min(free.width);
    let x = (notch.x + notch.width / 2 - width / 2)
        .min(free.x + free.width - width)
        .max(free.x);
    let side = px(24.0, scale);
    (0..count.min(LINES_AT_MOST))
        .map(|i| {
            let line = Rect {
                x,
                y: notch.y + notch.height + gap + i as i32 * (height + gap),
                width,
                height,
            };
            let close = Rect {
                x: line.x + width - side - px(4.0, scale),
                y: line.y + (height - side) / 2,
                width: side,
                height: side,
            };
            (line, close)
        })
        .collect()
}

/// The player, in the middle at `middle`, its top at `top`. If it does not
/// fit below, it goes above `above`.
fn player(middle: i32, top: i32, above: i32, free: Rect, scale: f32) -> Bar {
    let (width, height) = (px(PLAYER.0, scale), px(PLAYER.1, scale));
    let width = width.min(free.width);
    let bottom = free.y + free.height;
    let top = if top + height > bottom {
        (above - height).max(free.y)
    } else {
        top
    };
    let area = Rect {
        x: (middle - width / 2)
            .min(free.x + free.width - width)
            .max(free.x),
        y: top,
        width,
        height,
    };
    let side = px(36.0, scale);
    let centre = area.x + width / 2;
    let place = |offset: f32| Rect {
        x: centre + px(offset, scale) - side / 2,
        y: area.y + px(PLAYER_BUTTONS, scale),
        width: side,
        height: side,
    };
    Bar {
        area,
        buttons: vec![
            (Button::Previous, place(-66.0)),
            (Button::PlayPause, place(0.0)),
            (Button::Next, place(66.0)),
        ],
        face: None,
        words_from: None,
        drop: 0,
        ear: 0,
    }
}

fn buttons(kind: Kind, resume: bool, area: Rect, scale: f32) -> Vec<(Button, Rect)> {
    let p = |points: f32| px(points, scale);
    let place = |from_right: f32, width: f32| Rect {
        x: area.x + area.width - p(from_right) - p(width),
        y: area.y + p(6.0),
        width: p(width),
        height: p(32.0),
    };
    let mut buttons = Vec::new();
    // A song is only shown: nothing to stop.
    if !matches!(kind, Kind::Stopped | Kind::Music) {
        buttons.push((Button::Stop, place(6.0, 32.0)));
    }
    match kind {
        Kind::Paused | Kind::Message if resume => {
            buttons.push((Button::Resume, place(46.0, 78.0)));
        }
        Kind::Reply | Kind::Full(_) if resume => {
            buttons.push((Button::DoIt, place(46.0, 96.0)));
        }
        Kind::Asking => {
            buttons.push((Button::Confirm, place(46.0, 92.0)));
            buttons.push((Button::Cancel, place(146.0, 78.0)));
        }
        _ => {}
    }
    buttons
}

fn touching(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// How wide the small box is, for words this wide, in real pixels.
pub fn pill_width(text: f32, ring: bool, scale: f32) -> i32 {
    let ring = if ring { RING } else { 0.0 };
    (text.ceil() as i32 + 2 + px(2.0 * PILL_SIDE + ring, scale)).min(px(WIDEST_PILL, scale))
}

/// Where the small box goes: close to `target`, inside `free`, and never on
/// the target or on anything in `avoid`. `None` when there is no such place.
/// A question goes above its target first; a message goes beside our cursor.
pub fn pill(
    target: Rect,
    width: i32,
    avoid: &[Rect],
    free: Rect,
    scale: f32,
    above_first: bool,
) -> Option<Rect> {
    let (height, gap) = (px(PILL, scale), px(PILL_GAP, scale));
    let right = target.x + target.width;
    let above = target.y - gap - height;
    let below = target.y + target.height + gap;
    let level = target.y + (target.height - height) / 2;
    // Its left end a little before the right end of the target, as the hand
    // comes from there. Slid inside at the edge of the screen.
    let slid = |x: i32| x.min(free.x + free.width - width).max(free.x);
    let over = slid(right - px(24.0, scale).min(target.width));
    let under = slid(right - width);
    let mut places = [
        (over, above),
        (slid(target.x), above),
        (right + gap, level),
        (target.x - gap - width, level),
        (over, below),
        (under, below),
    ];
    if !above_first {
        places.rotate_left(2);
    }
    places
        .into_iter()
        .map(|(x, y)| Rect {
            x,
            y,
            width,
            height,
        })
        .find(|place| {
            let inside = place.x >= free.x
                && place.y >= free.y
                && place.x + place.width <= free.x + free.width
                && place.y + place.height <= free.y + free.height;
            inside && !touching(*place, target) && !avoid.iter().any(|a| touching(*place, *a))
        })
}

/// The X, at the top left of the character's room.
pub fn close(at: (i32, i32), scale: f32) -> Rect {
    Rect {
        x: at.0,
        y: at.1,
        width: px(28.0, scale),
        height: px(28.0, scale),
    }
}

/// Whether a place is on the cloud itself.
pub fn on_cloud(at: (i32, i32), scale: f32, x: i32, y: i32) -> bool {
    let dx = x as f32 - (at.0 as f32 + CENTRE.0 * scale);
    let dy = y as f32 - (at.1 as f32 + CENTRE.1 * scale);
    dx.hypot(dy) <= CLOUD / 2.0 * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 8] = [
        Kind::Stopped,
        Kind::Busy,
        Kind::Paused,
        Kind::Typing,
        Kind::Message,
        Kind::Asking,
        Kind::Reply,
        Kind::Music,
    ];
    /// How wide the words are: none, short, and far too long.
    const TEXTS: [f32; 3] = [0.0, 70.0, 5000.0];

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y + inner.height <= outer.y + outer.height
    }

    fn screen() -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        }
    }

    #[test]
    fn buttons_never_overlap_or_leave_the_screen() {
        let free = Rect {
            x: -1920,
            ..screen()
        };
        for scale in [1.0, 1.5, 2.0] {
            let corners = [
                first_place(free, scale),
                keep_inside((-9999, -9999), free, scale),
                keep_inside((9999, 9999), free, scale),
            ];
            for at in corners {
                assert!(inside(room(at, scale), free), "{at:?} {scale}");
                for (kind, text) in KINDS.iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
                    for (resume, held) in [(false, None), (true, None), (true, Some(-1500))] {
                        let bar = bar(kind, text, resume, at, free, scale, held);
                        assert!(inside(bar.area, free), "{kind:?} {at:?} {scale}");
                        assert_eq!(bar.area.height, px(44.0, scale), "always one row");
                        for (i, (_, a)) in bar.buttons.iter().enumerate() {
                            assert!(inside(*a, bar.area), "{kind:?} {at:?} {scale}");
                            for (_, b) in &bar.buttons[i + 1..] {
                                assert!(!touching(*a, *b), "{kind:?} {at:?} {scale}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_bar_is_as_wide_as_its_words_and_in_the_middle() {
        for scale in [1.0, 1.5, 2.0] {
            let at = (800, 300);
            let middle = at.0 + px(CENTRE.0, scale);
            let wide = |kind, text| bar(kind, text, true, at, screen(), scale, None).area;
            for (kind, text) in KINDS.iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
                let area = wide(kind, text);
                let centre = area.x + area.width / 2;
                assert!((centre - middle).abs() <= 1, "{kind:?} {scale}");
            }
            let (short, long) = (wide(Kind::Busy, 60.0), wide(Kind::Busy, 100.0));
            assert_eq!(long.width - short.width, 40);
        }
    }

    #[test]
    fn stop_stays_under_the_hand_while_the_bar_changes() {
        let at = (800, 300);
        let first = bar(Kind::Busy, 60.0, false, at, screen(), 1.5, None);
        let held = first.area.x + first.area.width;
        let stops = KINDS[1..].iter().filter(|k| **k != Kind::Music);
        for (kind, text) in stops.flat_map(|k| TEXTS.map(|t| (*k, t))) {
            let now = bar(kind, text, true, at, screen(), 1.5, Some(held));
            assert_eq!(now.buttons[0], first.buttons[0], "{kind:?} {text}");
        }
    }

    #[test]
    fn the_notch_hangs_in_the_middle_at_the_top_with_its_face_and_buttons_inside() {
        let free = Rect {
            x: -1920,
            y: 40,
            ..screen()
        };
        for scale in [1.0, 1.5, 2.0] {
            let middle = free.x + free.width / 2;
            let idle = notch(None, 0.0, false, free, scale, None);
            assert_eq!(idle.area.y, free.y, "on the top edge");
            assert!((idle.area.x + idle.area.width / 2 - middle).abs() <= 1);
            assert!(idle.buttons.is_empty());
            assert!(inside(idle.face.unwrap(), idle.area));
            for (kind, text) in KINDS.iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
                for resume in [false, true] {
                    let bar = notch(Some(kind), text, resume, free, scale, None);
                    assert_eq!(bar.area.y, free.y, "{kind:?} {scale}");
                    assert!(inside(bar.area, free), "{kind:?} {scale}");
                    assert!((bar.area.x + bar.area.width / 2 - middle).abs() <= 1);
                    let face = bar.face.unwrap();
                    assert!(inside(face, bar.area), "{kind:?} {scale}");
                    for (i, (_, a)) in bar.buttons.iter().enumerate() {
                        assert!(inside(*a, bar.area), "{kind:?} {scale}");
                        assert!(!touching(*a, face), "{kind:?} {scale}");
                        for (_, b) in &bar.buttons[i + 1..] {
                            assert!(!touching(*a, *b), "{kind:?} {scale}");
                        }
                    }
                }
            }
            // Wider words, wider notch, as on the bar.
            let short = notch(Some(Kind::Busy), 60.0, false, free, scale, None).area;
            let long = notch(Some(Kind::Busy), 100.0, false, free, scale, None).area;
            assert_eq!(long.width - short.width, 40);
        }
    }

    #[test]
    fn the_player_fits_the_screen_with_its_buttons_apart() {
        let free = screen();
        for scale in [1.0, 1.5, 2.0] {
            for at in [(800, 300), (0, 0), (1800, 950)] {
                let at = keep_inside(at, free, scale);
                let player = bar(Kind::Player, 0.0, false, at, free, scale, Some(5));
                assert!(inside(player.area, free), "{at:?} {scale}");
                assert_eq!(player.buttons.len(), 3);
                for (i, (_, a)) in player.buttons.iter().enumerate() {
                    assert!(inside(*a, player.area));
                    for (_, b) in &player.buttons[i + 1..] {
                        assert!(!touching(*a, *b));
                    }
                }
            }
            let hung = notch(Some(Kind::Player), 0.0, false, free, scale, None);
            assert_eq!(hung.area.y, free.y);
            let face = hung.face.unwrap();
            assert!(inside(face, hung.area));
            assert!(hung.buttons.iter().all(|(_, b)| !touching(*b, face)));
        }
    }

    #[test]
    fn round_a_real_notch_nothing_is_behind_it_and_buttons_stay_under_the_hand() {
        for scale in [1.0, 2.0] {
            let px = |points: f32| px(points, scale);
            let all = Rect {
                x: 100,
                y: 0,
                width: px(1470.0),
                height: px(956.0),
            };
            let real = Rect {
                x: 100 + px(642.0),
                y: 0,
                width: px(186.0),
                height: px(32.0),
            };
            let apart = |a: Rect| {
                a.x + a.width <= real.x || a.x >= real.x + real.width || a.y >= real.y + real.height
            };
            let idle = around(real, None, 0.0, false, all, scale, None);
            assert!(apart(idle.face.unwrap()));
            for kind in [
                Kind::Stopped,
                Kind::Busy,
                Kind::Paused,
                Kind::Typing,
                Kind::Message,
                Kind::Asking,
                Kind::Reply,
                Kind::Music,
                Kind::Player,
                Kind::Full(4),
            ] {
                for text in [40.0, 5000.0] {
                    for held in [None, Some(real.x + real.width + px(200.0))] {
                        let bar = around(real, Some(kind), text, true, all, scale, held);
                        let area = bar.area;
                        assert_eq!(area.y, real.y, "{kind:?}");
                        assert!(area.x >= all.x, "{kind:?}");
                        assert!(area.x + area.width <= all.x + all.width, "{kind:?}");
                        let face = bar.face.unwrap();
                        assert!(apart(face), "{kind:?} {face:?}");
                        for (button, place) in &bar.buttons {
                            assert!(apart(*place), "{kind:?} {button:?}");
                            assert!(
                                place.x >= area.x
                                    && place.x + place.width <= area.x + area.width
                                    && place.y + place.height <= area.y + area.height,
                                "{kind:?} {button:?}"
                            );
                        }
                        assert!(bar.drop > 0 || bar.words_from == Some(real.x + real.width));
                        if kind == Kind::Busy && text < 100.0 && held.is_none() {
                            let (from, to) = crate::ui::draw::text_room(&bar, scale);
                            assert!(to - from >= text, "the words are cut");
                        }
                        if let Some(held) = held
                            && !matches!(kind, Kind::Stopped | Kind::Player)
                        {
                            assert_eq!(area.x + area.width, held, "{kind:?} {text}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn live_lines_hang_under_the_notch_apart_and_on_the_screen() {
        for scale in [1.0, 1.5, 2.0] {
            let notch = notch(None, 0.0, false, screen(), scale, None).area;
            let lines = live_lines(notch, 9, screen(), scale);
            assert_eq!(lines.len(), LINES_AT_MOST);
            for (i, (line, close)) in lines.iter().enumerate() {
                assert!(inside(*line, screen()) && inside(*close, *line));
                assert!(line.y > notch.y + notch.height);
                for (other, _) in &lines[i + 1..] {
                    assert!(!touching(*line, *other));
                }
            }
        }
    }

    #[test]
    fn a_long_answer_in_full_grows_down_and_keeps_stop_at_the_top() {
        for scale in [1.0, 1.5, 2.0] {
            let at = (800, 300);
            let one = bar(Kind::Reply, 900.0, false, at, screen(), scale, None);
            let full = bar(Kind::Full(4), 900.0, false, at, screen(), scale, None);
            assert_eq!(full.area.y, one.area.y);
            assert_eq!(full.area.height, px(TALL + 3.0 * FULL_LINE, scale));
            assert_eq!(full.buttons[0].1.y, one.buttons[0].1.y, "Stop stays up");
            let hung = notch(Some(Kind::Full(4)), 900.0, false, screen(), scale, None);
            assert!(inside(hung.face.unwrap(), hung.area));
            assert!(hung.face.unwrap().y < hung.area.y + px(TALL, scale));
        }
    }

    #[test]
    fn the_first_place_is_in_the_middle_at_the_top() {
        let at = first_place(screen(), 1.0);
        assert_eq!(at, ((1920 - 124) / 2, 12));
    }

    #[test]
    fn the_small_box_never_covers_its_target_or_leaves_the_screen() {
        for scale in [1.0, 1.5, 2.0] {
            let width = pill_width(150.0 * scale, true, scale);
            for (x, y) in [(0, 0), (1840, 0), (0, 1010), (1840, 1010), (900, 500)] {
                let target = Rect {
                    x,
                    y,
                    width: 80,
                    height: 30,
                };
                for above in [true, false] {
                    let place = pill(target, width, &[], screen(), scale, above)
                        .unwrap_or_else(|| panic!("{x} {y} {scale}"));
                    assert!(inside(place, screen()) && !touching(place, target));
                    // With something there, it goes elsewhere.
                    if let Some(other) = pill(target, width, &[place], screen(), scale, above) {
                        assert!(!touching(other, place) && !touching(other, target));
                    }
                }
            }
            // A target as big as the screen leaves no place.
            assert_eq!(pill(screen(), width, &[], screen(), scale, true), None);
        }
        assert_eq!(pill_width(9999.0, false, 1.0), 420);
    }
}
