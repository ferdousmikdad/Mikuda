//! Pictures of the bar, the cursor and the outline, and the words on them.

use std::f32::consts::TAU;

use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use tiny_skia::{
    FillRule, FilterQuality, Paint, Path, PathBuilder, Pattern, Pixmap, PremultipliedColorU8,
    SpreadMode, Transform,
};
use unicode_segmentation::UnicodeSegmentation;

use super::{
    layout::{self, Button, Kind},
    song::{Cover, Song},
    wording,
};
use crate::{
    character::{
        face::{Face, Mood, character, jumping},
        shapes::{fill, line, round},
    },
    guard::{Drawing, Shape},
    screen::Picture,
};

const GLASS: Color = Color::rgba(46, 47, 50, 242);
/// The notch: as black as a real one.
const NOTCH: Color = Color::rgb(0, 0, 0);
/// Behind Stop in the notch.
const NOTCH_BUTTON: Color = Color::rgb(44, 46, 51);
const EDGE: Color = Color::rgba(190, 192, 196, 110);
const MAIN: Color = Color::rgb(247, 248, 242);
const QUIET: Color = Color::rgb(165, 170, 180);
const CREAM: Color = Color::rgb(238, 240, 226);
const DARK: Color = Color::rgb(24, 26, 30);
const RAISED: Color = Color::rgb(70, 72, 78);
const BLUE: Color = Color::rgb(14, 120, 255);
const AMBER: Color = Color::rgb(255, 176, 32);
const RED: Color = Color::rgb(255, 84, 112);
const GREEN: Color = Color::rgb(46, 208, 130);
const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: Color = Color::rgb(12, 13, 15);

/// How big the words are on the bar and in the small box. Both half bold.
pub const BAR_WORDS: f32 = 14.0;
pub const PILL_WORDS: f32 = 14.0;
/// In how many steps the ring runs down.
pub const RING_STEPS: u8 = 60;

/// How big the cursor's window is, in points. The tip is in its middle.
pub const CURSOR: f32 = 200.0;
/// Room round the outline for the line itself.
pub const OUTLINE_EDGE: f32 = 4.0;

pub fn picture(pixels: Pixmap) -> Picture {
    Picture {
        width: pixels.width() as i32,
        height: pixels.height() as i32,
        pixels: pixels.take(),
        covered: Vec::new(),
    }
}

/// Writes words, in any language, with the system's own fonts.
pub struct Writer {
    fonts: FontSystem,
    cache: SwashCache,
    family: Option<&'static str>,
}

impl Writer {
    pub fn new(family: Option<&'static str>) -> Self {
        Self {
            fonts: FontSystem::new(),
            cache: SwashCache::new(),
            family,
        }
    }

    fn set(&mut self, text: &str, size: f32, bold: bool, width: Option<f32>) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.35));
        let family = self.family.map_or(Family::SansSerif, Family::Name);
        let weight = if bold {
            Weight::SEMIBOLD
        } else {
            Weight::NORMAL
        };
        buffer.set_wrap(if width.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        });
        buffer.set_size(width, None);
        let attrs = Attrs::new().family(family).weight(weight);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    pub fn width(&mut self, text: &str, size: f32, bold: bool) -> f32 {
        self.set(text, size, bold, None)
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }

    /// Words with their top left at `at`, cut short with dots if too long.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        pixels: &mut Pixmap,
        text: &str,
        at: (f32, f32),
        width: f32,
        lines: usize,
        size: f32,
        color: Color,
        bold: bool,
    ) {
        let wrap = (lines > 1).then_some(width);
        let fits = |writer: &mut Self, text: &str| {
            let buffer = writer.set(text, size, bold, wrap);
            let runs: Vec<f32> = buffer.layout_runs().map(|run| run.line_w).collect();
            runs.len() <= lines && runs.iter().all(|w| *w <= width + 0.5)
        };
        let mut shown = text.replace('\n', " ");
        if !fits(self, &shown) {
            let mut letters: Vec<&str> = text.graphemes(true).collect();
            // Long text is halved first, so this stays quick.
            while letters.len() > 16 && {
                let half = letters[..letters.len() / 2].concat();
                !fits(self, &half)
            } {
                letters.truncate(letters.len() / 2);
            }
            while !letters.is_empty() {
                letters.pop();
                shown = format!("{}…", letters.concat().trim_end()).replace('\n', " ");
                if fits(self, &shown) {
                    break;
                }
            }
        }
        let mut buffer = self.set(&shown, size, bold, wrap);
        let (left, top) = (at.0.round() as i32, at.1.round() as i32);
        let (w, h) = (pixels.width() as i32, pixels.height() as i32);
        let data = pixels.pixels_mut();
        buffer.draw(
            &mut self.fonts,
            &mut self.cache,
            color,
            |x, y, width, height, color| {
                for row in (top + y)..(top + y + height as i32) {
                    for column in (left + x)..(left + x + width as i32) {
                        if (0..w).contains(&column) && (0..h).contains(&row) {
                            blend(&mut data[(row * w + column) as usize], color);
                        }
                    }
                }
            },
        );
    }

    /// How many lines words need when they wrap at `width`.
    pub fn lines(&mut self, text: &str, size: f32, bold: bool, width: f32) -> usize {
        self.set(&text.replace('\n', " "), size, bold, Some(width))
            .layout_runs()
            .count()
    }

    /// The end of the text that fits in `width`, for the text box.
    fn tail(&mut self, text: &str, width: f32, size: f32) -> String {
        let letters: Vec<&str> = text.graphemes(true).collect();
        // No letter is narrower than a fifth of its size.
        let most = (width / (size * 0.2)) as usize;
        let mut from = letters.len().saturating_sub(most);
        while from < letters.len() && self.width(&letters[from..].concat(), size, false) > width {
            from += 1;
        }
        letters[from..].concat()
    }
}

fn blend(pixel: &mut PremultipliedColorU8, color: Color) {
    let a = u32::from(color.a());
    if a == 0 {
        return;
    }
    let mix =
        |over: u8, under: u8| ((u32::from(over) * a + u32::from(under) * (255 - a)) / 255) as u8;
    let alpha = (a + u32::from(pixel.alpha()) * (255 - a) / 255) as u8;
    if let Some(mixed) = PremultipliedColorU8::from_rgba(
        mix(color.r(), pixel.red()).min(alpha),
        mix(color.g(), pixel.green()).min(alpha),
        mix(color.b(), pixel.blue()).min(alpha),
        alpha,
    ) {
        *pixel = mixed;
    }
}

/// What the bar says.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub kind: Kind,
    pub mood: Mood,
    pub main: String,
    /// How much time is left for a question, up to `RING_STEPS`.
    pub ring: u8,
    /// What is in the text box.
    pub typed: String,
    /// Whether Resume is offered.
    pub resume: bool,
    /// Where the jumping dots or the sound bars are, in thousandths.
    pub beat: u16,
    /// The song, for music and the player.
    pub song: Option<Song>,
}

impl Words {
    /// Room for the jumping dots or the ring beside the words, in points.
    pub fn more(&self) -> f32 {
        match self.kind {
            Kind::Busy if self.mood == Mood::Thinking => layout::DOTS,
            Kind::Asking => layout::RING,
            Kind::Music => layout::COVER,
            _ => 0.0,
        }
    }
}

pub fn bar(
    writer: Option<&mut Writer>,
    words: &Words,
    bar: &layout::Bar,
    s: f32,
) -> Option<Pixmap> {
    if bar.ear > 0 || bar.drop > 0 {
        return notch(writer, words, bar, s);
    }
    if words.kind == Kind::Player {
        return player(writer, words, bar, s);
    }
    let (w, h) = (bar.area.width as f32, bar.area.height as f32);
    let mut pixels = Pixmap::new(bar.area.width as u32, bar.area.height as u32)?;
    let corner = 22.0 * s;
    let edge = 1.25 * s;
    back(&mut pixels, bar.face.is_some(), (w, h), corner, edge);
    let mut writer = writer;
    // A long answer in full starts on the top row, beside Stop.
    let row = match words.kind {
        Kind::Full(_) => layout::TALL * s / 2.0,
        _ => h / 2.0,
    };
    let (mut left, right) = text_room(bar, s);
    if words.kind == Kind::Asking {
        ring(&mut pixels, (left + 8.0 * s, row), words.ring, AMBER, s);
        left += layout::RING * s;
    }
    if words.kind == Kind::Music {
        let radius = 14.0 * s;
        cover(
            &mut pixels,
            words.song.as_ref().and_then(|song| song.cover.as_ref()),
            (left + radius - 4.0 * s, row),
            radius,
            radius,
        );
        left += layout::COVER * s - 4.0 * s;
        let end = w - layout::EDGE * s + 4.0 * s;
        sound_bars(&mut pixels, (end, row), words.beat, s);
    }
    let dots = words.kind == Kind::Busy && words.mood == Mood::Thinking;
    let right = right + 8.0 * s;
    // A song's name stops before its sound bars.
    let right = if words.kind == Kind::Music {
        right.min(w - (layout::SOUND_BARS + 18.0) * s)
    } else {
        right
    };
    let after = if dots { layout::DOTS + 8.0 } else { 8.0 };
    let room = right - left - after * s;

    for (button, place) in &bar.buttons {
        let (x, y) = ((place.x - bar.area.x) as f32, (place.y - bar.area.y) as f32);
        let (bw, bh) = (place.width as f32, place.height as f32);
        let (back, front, label) = match button {
            Button::Stop => {
                fill(
                    &mut pixels,
                    PathBuilder::from_circle(x + bw / 2.0, y + bh / 2.0, bw / 2.0),
                    if bar.face.is_some() {
                        NOTCH_BUTTON
                    } else {
                        DARK
                    },
                );
                let side = 12.0 * s;
                let square = round(
                    x + (bw - side) / 2.0,
                    y + (bh - side) / 2.0,
                    side,
                    side,
                    3.0 * s,
                );
                fill(&mut pixels, square, CREAM);
                continue;
            }
            Button::Resume => (CREAM, DARK, wording::RESUME),
            Button::Confirm => (CREAM, DARK, wording::CONFIRM),
            Button::DoIt => (CREAM, DARK, wording::DO_IT),
            Button::Cancel => (RAISED, MAIN, wording::CANCEL),
            Button::Close | Button::Previous | Button::PlayPause | Button::Next => continue,
        };
        fill(&mut pixels, round(x, y, bw, bh, 14.0 * s), back);
        if let Some(writer) = writer.as_deref_mut() {
            let label = &crate::tongue::shown(label);
            let wide = writer.width(label, 14.0 * s, true);
            let at = (x + (bw - wide) / 2.0, y + bh / 2.0 - 9.5 * s);
            writer.write(&mut pixels, label, at, bw, 1, 14.0 * s, front, true);
        }
    }

    let Some(writer) = writer else {
        return Some(pixels);
    };
    let top = row - 9.5 * s;
    match words.kind {
        Kind::Typing => {
            let size = 14.0 * s;
            if words.typed.is_empty() {
                writer.write(
                    &mut pixels,
                    &crate::tongue::shown(wording::EMPTY_BOX),
                    (left, top),
                    room,
                    1,
                    size,
                    QUIET,
                    false,
                );
                fill(
                    &mut pixels,
                    round(left, top + 1.0 * s, 1.5 * s, 17.0 * s, 0.0),
                    MAIN,
                );
            } else {
                let shown = writer.tail(&words.typed, room - 4.0 * s, size);
                let wide = writer.width(&shown, size, false);
                writer.write(&mut pixels, &shown, (left, top), room, 1, size, MAIN, false);
                fill(
                    &mut pixels,
                    round(left + wide + 1.0 * s, top + 1.0 * s, 1.5 * s, 17.0 * s, 0.0),
                    MAIN,
                );
            }
        }
        _ => {
            let size = BAR_WORDS * s;
            writer.write(
                &mut pixels,
                &words.main,
                (left, top),
                room,
                match words.kind {
                    Kind::Full(lines) => usize::from(lines),
                    _ => 1,
                },
                size,
                MAIN,
                true,
            );
            if dots {
                let wide = writer.width(&words.main, size, true).min(room);
                let after = left + wide + 9.0 * s;
                jumping(
                    &mut pixels,
                    (after, row + 4.0 * s),
                    words.beat,
                    6.0 * s,
                    MAIN,
                );
            }
        }
    }
    Some(pixels)
}

/// How much of the notch's words is seen when it is `short` of its width.
pub fn words_seen(short: i32, s: f32) -> f32 {
    (1.0 - short.abs() as f32 / (36.0 * s)).max(0.0)
}

/// The notch: the bar in black, with a soft curve at each side where it meets
/// the screen's top edge. Round a real notch it may hang below it, with black
/// above.
fn notch(writer: Option<&mut Writer>, words: &Words, bar: &layout::Bar, s: f32) -> Option<Pixmap> {
    let mut inner = bar.clone();
    inner.area.x += bar.ear;
    inner.area.width -= 2 * bar.ear;
    inner.area.y += bar.drop;
    inner.area.height -= bar.drop;
    inner.ear = 0;
    inner.drop = 0;
    let body = self::bar(writer, words, &inner, s)?;
    let mut pixels = Pixmap::new(bar.area.width as u32, bar.area.height as u32)?;
    pixels.draw_pixmap(
        bar.ear,
        bar.drop,
        body.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    let (ear, width) = (bar.ear as f32, bar.area.width as f32);
    if bar.drop > 0 {
        let above = round(ear, 0.0, width - 2.0 * ear, bar.drop as f32, 0.0);
        fill(&mut pixels, above, NOTCH);
    }
    ears(&mut pixels, ear, width);
    Some(pixels)
}

/// The soft curve at each side: a quarter of a circle cut out of each corner.
fn ears(pixels: &mut Pixmap, ear: f32, width: f32) {
    if ear <= 0.0 {
        return;
    }
    let k = ear * 0.552_284_8;
    for (side, way) in [(0.0, 1.0), (width, -1.0)] {
        let x = |from_side: f32| side + way * from_side;
        let mut path = PathBuilder::new();
        path.move_to(x(0.0), 0.0);
        path.line_to(x(ear), 0.0);
        path.line_to(x(ear), ear);
        path.cubic_to(x(ear), ear - k, x(k), 0.0, x(0.0), 0.0);
        path.close();
        fill(pixels, path.finish(), NOTCH);
    }
}

/// The notch on its way from one size to the next, `size` now. `base` is what
/// it becomes, and `at` where that is in it. `face` draws the face on its own
/// way. `rest` is how much of it is only a thin line: 1 for all of it. `words`
/// is how much of its words is seen: they come when there is room for them.
pub fn between(
    base: &Pixmap,
    at: (i32, i32),
    size: (i32, i32),
    ear: f32,
    (rest, words): (f32, f32),
    s: f32,
    face: impl FnOnce(&mut Pixmap),
) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(size.0.max(1) as u32, size.1.max(1) as u32)?;
    let (w, h) = (size.0 as f32, size.1 as f32);
    if rest < 1.0 {
        let ear = ear.min(h / 2.0);
        let body = hanging(ear, 0.0, w - 2.0 * ear, h, 18.0 * s)?;
        fill(&mut pixels, Some(body.clone()), NOTCH);
        ears(&mut pixels, ear, w);
        let mut mask = tiny_skia::Mask::new(pixels.width(), pixels.height())?;
        mask.fill_path(&body, FillRule::Winding, true, Transform::identity());
        pixels.draw_pixmap(
            at.0,
            at.1,
            base.as_ref(),
            &tiny_skia::PixmapPaint {
                opacity: words,
                ..Default::default()
            },
            Transform::identity(),
            Some(&mask),
        );
        face(&mut pixels);
        if rest > 0.0 {
            // It fades with the line.
            for byte in pixels.data_mut() {
                *byte = (f32::from(*byte) * (1.0 - rest)) as u8;
            }
        }
    }
    if rest > 0.0 {
        let (x, y, width, height) = layout::line((w, h), s);
        // Light with a dark edge: it is seen on any wallpaper.
        let edge = 1.2 * s;
        let dark = Color::rgba(0, 0, 0, (110.0 * rest) as u8);
        let light = Color::rgba(236, 236, 236, (225.0 * rest) as u8);
        fill(
            &mut pixels,
            round(
                x - edge,
                y - edge,
                width + 2.0 * edge,
                height + 2.0 * edge,
                height / 2.0 + edge,
            ),
            dark,
        );
        fill(&mut pixels, round(x, y, width, height, height / 2.0), light);
    }
    Some(pixels)
}

/// Where a bar's words may go, from its left: after the notch's face, and
/// before the first button.
pub fn text_room(bar: &layout::Bar, s: f32) -> (f32, f32) {
    let left = match bar.face {
        _ if bar.words_from.is_some() => {
            (bar.words_from.unwrap_or(0) - bar.area.x) as f32 + layout::NOTCH_GAP * s
        }
        Some(face) => (face.x + face.width - bar.area.x) as f32 + layout::NOTCH_GAP * s,
        None => layout::EDGE * s,
    };
    let right = bar
        .buttons
        .iter()
        .map(|(_, r)| (r.x - bar.area.x) as f32)
        .fold((bar.area.width - bar.ear) as f32 - 8.0 * s, f32::min);
    (left, right - 8.0 * s)
}

/// What the words are on: glass with a line round it, or the plain black
/// notch, which hangs from the top of the screen.
fn back(pixels: &mut Pixmap, notch: bool, (w, h): (f32, f32), corner: f32, edge: f32) {
    if notch {
        fill(pixels, hanging(0.0, 0.0, w, h, corner), NOTCH);
        return;
    }
    fill(pixels, round(0.0, 0.0, w, h, corner), GLASS);
    line(
        pixels,
        round(edge / 2.0, edge / 2.0, w - edge, h - edge, corner - edge),
        EDGE,
        edge,
    );
}

/// A box flat on top with round corners below, as a notch. Its top edge is
/// pulled up out of sight.
fn hanging(x: f32, y: f32, width: f32, height: f32, corner: f32) -> Option<Path> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let r = corner.clamp(0.0, width.min(height) / 2.0);
    let k = r * (1.0 - 0.552_284_8);
    let (right, bottom, top) = (x + width, y + height, y - 4.0 * corner.max(1.0));
    let mut path = PathBuilder::new();
    path.move_to(x, top);
    path.line_to(right, top);
    path.line_to(right, bottom - r);
    path.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    path.close();
    path.finish()
}

/// Mikuda, small, in the notch. `pixels` is the notch's picture.
pub fn notch_face(pixels: &mut Pixmap, bar: &layout::Bar, mood: Mood, face: Face, s: f32) {
    let Some(place) = bar.face else {
        return;
    };
    let centre = (
        (place.x - bar.area.x) as f32 + place.width as f32 / 2.0,
        (place.y - bar.area.y) as f32 + place.height as f32 / 2.0,
    );
    // Everything about it is smaller, its moves too.
    let cloud = place.width.min(place.height) as f32 * 0.76;
    let small = s * cloud / (layout::CLOUD * s);
    character(pixels, centre, cloud, mood, face, small);
}

/// A song's cover, `radius` from its middle to its sides, with round corners
/// (a circle when `corner` is `radius`), or a note on blue when there is none.
fn cover(pixels: &mut Pixmap, cover: Option<&Cover>, middle: (f32, f32), radius: f32, corner: f32) {
    let shape = || {
        round(
            middle.0 - radius,
            middle.1 - radius,
            2.0 * radius,
            2.0 * radius,
            corner,
        )
    };
    let circle = shape();
    let Some(Cover(picture)) = cover else {
        fill(pixels, circle, BLUE);
        let mut note = PathBuilder::new();
        let r = radius;
        note.move_to(middle.0 - 0.15 * r, middle.1 + 0.3 * r);
        note.line_to(middle.0 - 0.15 * r, middle.1 - 0.45 * r);
        note.line_to(middle.0 + 0.35 * r, middle.1 - 0.3 * r);
        line(pixels, note.finish(), WHITE, 0.14 * r);
        let head = PathBuilder::from_circle(middle.0 - 0.3 * r, middle.1 + 0.32 * r, 0.2 * r);
        fill(pixels, head, WHITE);
        return;
    };
    let Some(circle) = circle else {
        return;
    };
    let side = picture.width().max(1) as f32;
    let k = 2.0 * radius / side;
    let transform =
        Transform::from_scale(k, k).post_translate(middle.0 - radius, middle.1 - radius);
    let paint = Paint {
        shader: Pattern::new(
            (**picture).as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            transform,
        ),
        anti_alias: true,
        ..Paint::default()
    };
    pixels.fill_path(
        &circle,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    line(pixels, shape(), Color::rgba(255, 255, 255, 40), 1.0);
}

/// One live line under the notch: an orange clock, what it is for, the time
/// left in orange, and ✕. `close` is where ✕ is, from the line's top left.
pub fn live_line(
    writer: Option<&mut Writer>,
    label: &str,
    left: &str,
    size: (i32, i32),
    close: (i32, i32, i32),
    s: f32,
) -> Option<Pixmap> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut pixels = Pixmap::new(size.0 as u32, size.1 as u32)?;
    fill(&mut pixels, round(0.0, 0.0, w, h, h / 2.0), NOTCH);
    let row = h / 2.0;
    // A small clock.
    let clock_at = (14.0 * s, row);
    line(
        &mut pixels,
        PathBuilder::from_circle(clock_at.0, clock_at.1, 6.5 * s),
        AMBER,
        2.0 * s,
    );
    let mut hands = PathBuilder::new();
    hands.move_to(clock_at.0, clock_at.1 - 3.5 * s);
    hands.line_to(clock_at.0, clock_at.1);
    hands.line_to(clock_at.0 + 2.5 * s, clock_at.1 + 1.5 * s);
    line(&mut pixels, hands.finish(), AMBER, 1.6 * s);
    let (cx, cy, side) = (close.0 as f32, close.1 as f32, close.2 as f32);
    let middle = (cx + side / 2.0, cy + side / 2.0);
    fill(
        &mut pixels,
        PathBuilder::from_circle(middle.0, middle.1, side / 2.0),
        RAISED,
    );
    let arm = 3.5 * s;
    for (dx, dy) in [(1.0, 1.0), (1.0, -1.0)] {
        let mut cross = PathBuilder::new();
        cross.move_to(middle.0 - arm * dx, middle.1 - arm * dy);
        cross.line_to(middle.0 + arm * dx, middle.1 + arm * dy);
        line(&mut pixels, cross.finish(), MAIN, 1.6 * s);
    }
    let Some(writer) = writer else {
        return Some(pixels);
    };
    let size = 13.0 * s;
    let top = row - 9.0 * s;
    let wide = writer.width(left, size, true);
    let time_x = cx - 8.0 * s - wide;
    writer.write(
        &mut pixels,
        left,
        (time_x, top),
        wide + 2.0,
        1,
        size,
        AMBER,
        true,
    );
    let from = 28.0 * s;
    let room = time_x - from - 8.0 * s;
    writer.write(&mut pixels, label, (from, top), room, 1, size, MAIN, false);
    Some(pixels)
}

/// "1:24", or "1:02:05" for something long.
pub fn clock(time: std::time::Duration) -> String {
    let all = time.as_secs();
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The song opened into a player: cover, name, artist, where it is, and back,
/// play or pause, and next. In the notch the small face is in its corner.
fn player(writer: Option<&mut Writer>, words: &Words, bar: &layout::Bar, s: f32) -> Option<Pixmap> {
    let (w, h) = (bar.area.width as f32, bar.area.height as f32);
    let mut pixels = Pixmap::new(bar.area.width as u32, bar.area.height as u32)?;
    let corner = 26.0 * s;
    let edge = 1.25 * s;
    back(&mut pixels, bar.face.is_some(), (w, h), corner, edge);
    let song = words.song.as_ref();
    let pad = 16.0 * s;
    let side = 64.0 * s;
    cover(
        &mut pixels,
        song.and_then(|song| song.cover.as_ref()),
        (pad + side / 2.0, pad + side / 2.0),
        side / 2.0,
        12.0 * s,
    );
    // The face, or else the moving bars, in the top right corner.
    let corner_room = 48.0 * s;
    if bar.face.is_none() {
        sound_bars(&mut pixels, (w - pad, pad + 10.0 * s), words.beat, s);
    }
    let paused = song.is_some_and(|song| song.paused);
    for (button, place) in &bar.buttons {
        let (x, y) = ((place.x - bar.area.x) as f32, (place.y - bar.area.y) as f32);
        let (bw, bh) = (place.width as f32, place.height as f32);
        let middle = (x + bw / 2.0, y + bh / 2.0);
        let triangle = |pixels: &mut Pixmap, tip: f32, back: f32, half: f32| {
            let mut path = PathBuilder::new();
            path.move_to(middle.0 + tip, middle.1);
            path.line_to(middle.0 + back, middle.1 - half);
            path.line_to(middle.0 + back, middle.1 + half);
            path.close();
            fill(pixels, path.finish(), MAIN);
        };
        let u = 5.0 * s;
        match button {
            Button::PlayPause => {
                fill(
                    &mut pixels,
                    PathBuilder::from_circle(middle.0, middle.1, bw / 2.0),
                    CREAM,
                );
                if paused {
                    let mut path = PathBuilder::new();
                    path.move_to(middle.0 + 1.6 * u, middle.1);
                    path.line_to(middle.0 - 1.0 * u, middle.1 - 1.6 * u);
                    path.line_to(middle.0 - 1.0 * u, middle.1 + 1.6 * u);
                    path.close();
                    fill(&mut pixels, path.finish(), DARK);
                } else {
                    for dx in [-0.75, 0.75] {
                        let bar_x = middle.0 + dx * u - 0.4 * u;
                        fill(
                            &mut pixels,
                            round(bar_x, middle.1 - 1.4 * u, 0.8 * u, 2.8 * u, 0.3 * u),
                            DARK,
                        );
                    }
                }
            }
            Button::Previous => {
                triangle(&mut pixels, -1.8 * u, 0.0, 1.1 * u);
                triangle(&mut pixels, 0.0, 1.8 * u, 1.1 * u);
            }
            Button::Next => {
                triangle(&mut pixels, 1.8 * u, 0.0, 1.1 * u);
                triangle(&mut pixels, 0.0, -1.8 * u, 1.1 * u);
            }
            _ => {}
        }
    }
    // Where the song is.
    let line_y = 92.0 * s;
    let (from, to) = (pad + 40.0 * s, w - pad - 44.0 * s);
    fill(
        &mut pixels,
        round(from, line_y - 2.0 * s, to - from, 4.0 * s, 2.0 * s),
        RAISED,
    );
    let time = song.and_then(|song| song.at);
    if let Some((at, length)) = time {
        let part = (at.as_secs_f32() / length.as_secs_f32().max(1.0)).clamp(0.0, 1.0);
        fill(
            &mut pixels,
            round(from, line_y - 2.0 * s, (to - from) * part, 4.0 * s, 2.0 * s),
            QUIET,
        );
    }
    let Some(writer) = writer else {
        return Some(pixels);
    };
    let text_left = pad + side + 14.0 * s;
    let room = w - text_left - corner_room;
    writer.write(
        &mut pixels,
        &words.main,
        (text_left, pad + 6.0 * s),
        room,
        1,
        16.0 * s,
        MAIN,
        true,
    );
    if let Some(song) = song {
        writer.write(
            &mut pixels,
            &song.artist,
            (text_left, pad + 30.0 * s),
            room,
            1,
            13.0 * s,
            QUIET,
            false,
        );
    }
    if let Some((at, length)) = time {
        let size = 12.0 * s;
        let top = line_y - 8.5 * s;
        writer.write(
            &mut pixels,
            &clock(at),
            (pad, top),
            40.0 * s,
            1,
            size,
            QUIET,
            false,
        );
        let left = format!("-{}", clock(length.saturating_sub(at)));
        let wide = writer.width(&left, size, false);
        writer.write(
            &mut pixels,
            &left,
            (w - pad - wide, top),
            wide + 2.0,
            1,
            size,
            QUIET,
            false,
        );
    }
    Some(pixels)
}

/// Five bars that move like music, their right end at `end`.
fn sound_bars(pixels: &mut Pixmap, end: (f32, f32), beat: u16, s: f32) {
    let turn = f32::from(beat) / 1000.0 * TAU;
    let (width, gap) = (3.0 * s, 3.4 * s);
    for bar in 0..5_u8 {
        let n = f32::from(bar);
        // Each bar its own speed, so they never move together.
        let wave = ((turn * (1.0 + n * 0.37) + n * 1.9).sin() + 1.0) / 2.0;
        let height = (5.0 + 13.0 * wave) * s;
        let x = end.0 - (5.0 - n) * (width + gap);
        let light = Color::rgba(130, 214, 255, 230);
        fill(
            pixels,
            round(x, end.1 - height / 2.0, width, height, width / 2.0),
            light,
        );
    }
}

/// The time that is left, as a ring that runs down from the top.
fn ring(pixels: &mut Pixmap, middle: (f32, f32), left: u8, color: Color, s: f32) {
    let radius = 7.0 * s;
    let faint = Color::rgba(255, 255, 255, 60);
    let round = PathBuilder::from_circle(middle.0, middle.1, radius);
    line(pixels, round, faint, 2.6 * s);
    let part = f32::from(left.min(RING_STEPS)) / f32::from(RING_STEPS);
    if part <= 0.0 {
        return;
    }
    let mut path = PathBuilder::new();
    for step in 0..=48 {
        // It empties the way a clock turns.
        let angle = TAU * (1.0 - part * (1.0 - step as f32 / 48.0)) - TAU / 4.0;
        let (x, y) = (
            middle.0 + angle.cos() * radius,
            middle.1 + angle.sin() * radius,
        );
        if step == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    line(pixels, path.finish(), color, 2.6 * s);
}

/// The small black box beside a target or our cursor. With a ring it is a
/// question. `width` is of the box; the picture has room for its shadow.
pub fn pill(
    writer: Option<&mut Writer>,
    words: &str,
    left: Option<u8>,
    width: i32,
    s: f32,
) -> Option<Pixmap> {
    let (w, h) = (width as f32, (layout::PILL * s).round());
    let edge = (layout::PILL_EDGE * s).round();
    let mut pixels = Pixmap::new((w + 2.0 * edge) as u32, (h + 2.0 * edge) as u32)?;
    for step in 1..=5 {
        let out = step as f32 * 1.2 * s;
        fill(
            &mut pixels,
            round(
                edge - out,
                edge - out + 1.5 * s,
                w + 2.0 * out,
                h + 2.0 * out,
                h / 2.0 + out,
            ),
            Color::rgba(0, 0, 0, 16),
        );
    }
    fill(&mut pixels, round(edge, edge, w, h, h / 2.0), BLACK);
    let thin = 1.25 * s;
    line(
        &mut pixels,
        round(
            edge + thin / 2.0,
            edge + thin / 2.0,
            w - thin,
            h - thin,
            (h - thin) / 2.0,
        ),
        Color::rgba(255, 255, 255, 90),
        thin,
    );
    let mut start = edge + layout::PILL_SIDE * s;
    let middle = edge + h / 2.0;
    if let Some(left) = left {
        ring(&mut pixels, (start + 7.0 * s, middle), left, WHITE, s);
        start += layout::RING * s;
    }
    if let Some(writer) = writer {
        let room = edge + w - layout::PILL_SIDE * s - start;
        let at = (start, middle - 9.5 * s);
        writer.write(
            &mut pixels,
            words,
            at,
            room + 1.0,
            1,
            PILL_WORDS * s,
            WHITE,
            true,
        );
    }
    Some(pixels)
}

/// Our cursor, the soft arrow, with its tip at (4, 4) of a 28 point shape.
fn arrow() -> Option<Path> {
    let mut p = PathBuilder::new();
    p.move_to(3.5, 5.6);
    p.cubic_to(2.9, 3.9, 4.2, 2.8, 5.9, 3.5);
    p.line_to(25.0, 11.1);
    p.cubic_to(27.0, 11.9, 26.9, 14.3, 24.9, 14.9);
    p.line_to(17.6, 17.2);
    p.line_to(15.2, 24.6);
    p.cubic_to(14.5, 26.7, 12.0, 26.8, 11.2, 24.8);
    p.close();
    p.finish()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub mood: Mood,
    /// Where the pointer has just been, from the tip, in real pixels. Oldest
    /// first.
    pub trail: Vec<(i32, i32)>,
    /// How far a click's ring has spread, 0 to 1.
    pub ring: Option<f32>,
    /// The slow glow while thinking, 0 to 1 and round again.
    pub glow: f32,
    /// From 0 (gone) to 1.
    pub solid: f32,
}

pub fn cursor(look: &Arrow, s: f32) -> Option<Pixmap> {
    let size = (CURSOR * s) as u32;
    let mut pixels = Pixmap::new(size, size)?;
    let tip = size as f32 / 2.0;
    let color = match look.mood {
        Mood::Paused => AMBER,
        Mood::Error => RED,
        Mood::Done => GREEN,
        _ => BLUE,
    };
    // A short trail that fades towards its end.
    let mut from = None;
    for (i, (x, y)) in look.trail.iter().enumerate() {
        let to = (tip + *x as f32, tip + *y as f32);
        if let Some(from) = from {
            let part = (i + 1) as f32 / look.trail.len() as f32;
            let mut path = PathBuilder::new();
            let (fx, fy): (f32, f32) = from;
            path.move_to(fx + 6.0 * s, fy + 6.0 * s);
            path.line_to(to.0 + 6.0 * s, to.1 + 6.0 * s);
            let faded = Color::rgba(14, 120, 255, (part * 120.0) as u8);
            line(&mut pixels, path.finish(), faded, part * 7.0 * s);
        }
        from = Some(to);
    }
    if let Some(ring) = look.ring {
        let alpha = ((1.0 - ring) * 200.0) as u8;
        line(
            &mut pixels,
            PathBuilder::from_circle(tip, tip, (5.0 + ring * 18.0) * s),
            Color::rgba(14, 120, 255, alpha),
            2.0 * s,
        );
    }
    if look.mood == Mood::Thinking {
        let breathe = 0.5 + 0.5 * (look.glow * TAU).sin();
        for step in 0..6 {
            let radius = (8.0 + step as f32 * 3.5) * s;
            let alpha = (6.0 + 12.0 * breathe) as u8;
            fill(
                &mut pixels,
                PathBuilder::from_circle(tip + 8.0 * s, tip + 8.0 * s, radius),
                Color::rgba(14, 120, 255, alpha),
            );
        }
    }
    // Put the shape's tip on the middle of the window.
    let place = |dx: f32, dy: f32| {
        Transform::from_scale(s, s).post_translate(tip - 4.0 * s + dx, tip - 4.0 * s + dy)
    };
    let shape = arrow()?;
    let shadow = shape.clone().transform(place(0.0, 1.8 * s))?;
    line(
        &mut pixels,
        Some(shadow.clone()),
        Color::rgba(0, 0, 0, 40),
        4.0 * s,
    );
    fill(&mut pixels, Some(shadow), Color::rgba(0, 0, 0, 55));
    let body = shape.transform(place(0.0, 0.0))?;
    line(&mut pixels, Some(body.clone()), WHITE, 2.6 * s);
    fill(&mut pixels, Some(body), color);

    let badge = (tip + 19.0 * s, tip + 19.0 * s);
    let circle = |pixels: &mut Pixmap, color: Color| {
        fill(
            pixels,
            PathBuilder::from_circle(badge.0, badge.1, 8.0 * s),
            color,
        );
    };
    let stroke = |points: &[(f32, f32)]| {
        let mut path = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            let (x, y) = (badge.0 + x * s, badge.1 + y * s);
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        path.finish()
    };
    match look.mood {
        Mood::Paused => {
            circle(&mut pixels, GLASS);
            for x in [-2.4, 2.4] {
                line(&mut pixels, stroke(&[(x, -3.5), (x, 3.5)]), WHITE, 2.2 * s);
            }
        }
        Mood::Done => {
            circle(&mut pixels, WHITE);
            let check = stroke(&[(-3.6, 0.2), (-1.0, 2.8), (3.8, -2.4)]);
            line(&mut pixels, check, Color::rgb(20, 154, 92), 2.4 * s);
        }
        _ => {}
    }
    if look.solid < 1.0 {
        for pixel in pixels.pixels_mut() {
            let fade = |c: u8| (f32::from(c) * look.solid.max(0.0)) as u8;
            let alpha = fade(pixel.alpha());
            if let Some(faded) = PremultipliedColorU8::from_rgba(
                fade(pixel.red()).min(alpha),
                fade(pixel.green()).min(alpha),
                fade(pixel.blue()).min(alpha),
                alpha,
            ) {
                *pixel = faded;
            }
        }
    }
    Some(pixels)
}

/// The amber line round what will be clicked. `width` and `height` are of the
/// thing itself.
/// Amber around what will be clicked after a question; blue around what
/// Show only and Guide point at.
pub fn outline(width: i32, height: i32, s: f32, amber: bool) -> Option<Pixmap> {
    let edge = OUTLINE_EDGE * s;
    let (w, h) = (width as f32 + 2.0 * edge, height as f32 + 2.0 * edge);
    let mut pixels = Pixmap::new(w as u32, h as u32)?;
    let half = edge / 2.0;
    line(
        &mut pixels,
        round(half, half, w - edge, h - edge, 8.0 * s),
        if amber { AMBER } else { BLUE },
        2.2 * s,
    );
    Some(pixels)
}

/// All drawings in one picture, and where it goes. Only as big as it must be.
pub fn drawings(
    mut writer: Option<&mut Writer>,
    list: &[Drawing],
    s: f32,
) -> Option<(Pixmap, (i32, i32))> {
    const SIZE: f32 = 18.0;
    const WIDEST: f32 = 420.0;
    const LINES: usize = 4;
    let (wide, size) = (4.0 * s, SIZE * s);
    let edge = (24.0 * s) as i32;
    let mut areas = Vec::new();
    for one in list {
        let (a, b) = (one.from, one.to);
        let (mut right, mut bottom) = (a.0.max(b.0), a.1.max(b.1));
        if one.shape == Shape::Words
            && let Some(writer) = writer.as_deref_mut()
        {
            let buffer = writer.set(&one.words, size, true, Some(WIDEST * s));
            let runs: Vec<f32> = buffer.layout_runs().map(|run| run.line_w).collect();
            right = a.0 + runs.iter().copied().fold(0.0, f32::max).ceil() as i32 + 1;
            bottom = a.1 + (runs.len().min(LINES) as f32 * size * 1.35).ceil() as i32;
        }
        areas.push((a.0.min(b.0), a.1.min(b.1), right, bottom));
    }
    let left = areas.iter().map(|a| a.0).min()? - edge;
    let top = areas.iter().map(|a| a.1).min()? - edge;
    let right = areas.iter().map(|a| a.2).max()? + edge;
    let bottom = areas.iter().map(|a| a.3).max()? + edge;
    let mut pixels = Pixmap::new(
        u32::try_from(right - left).ok()?,
        u32::try_from(bottom - top).ok()?,
    )?;
    for (one, area) in list.iter().zip(areas) {
        let at = |place: (i32, i32)| ((place.0 - left) as f32, (place.1 - top) as f32);
        let (from, to) = (at(one.from), at(one.to));
        let (x, y) = at((area.0, area.1));
        let (w, h) = ((area.2 - area.0) as f32, (area.3 - area.1) as f32);
        // White underneath, so it can be seen on any colour.
        let mut both = |path: Option<Path>| {
            line(&mut pixels, path.clone(), WHITE, wide * 2.0);
            line(&mut pixels, path, BLUE, wide);
        };
        match one.shape {
            Shape::Box => both(round(x, y, w.max(1.0), h.max(1.0), 8.0 * s)),
            Shape::Circle => both(
                tiny_skia::Rect::from_xywh(x, y, w.max(1.0), h.max(1.0))
                    .and_then(PathBuilder::from_oval),
            ),
            Shape::Arrow => {
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let long = dx.hypot(dy).max(1.0);
                let head = (16.0 * s).min(long);
                let (ux, uy) = (dx / long * head, dy / long * head);
                let mut path = PathBuilder::new();
                path.move_to(from.0, from.1);
                path.line_to(to.0, to.1);
                path.move_to(to.0 - ux - uy * 0.6, to.1 - uy + ux * 0.6);
                path.line_to(to.0, to.1);
                path.line_to(to.0 - ux + uy * 0.6, to.1 - uy - ux * 0.6);
                both(path.finish());
            }
            Shape::Tag => {
                let small = 13.0 * s;
                fill(&mut pixels, round(x, y, w, h, 6.0 * s), WHITE);
                let line = 1.5 * s;
                fill(
                    &mut pixels,
                    round(x + line, y + line, w - 2.0 * line, h - 2.0 * line, 5.0 * s),
                    BLUE,
                );
                if let Some(writer) = writer.as_deref_mut() {
                    let wide = writer.width(&one.words, small, true).min(w);
                    let at = (x + (w - wide) / 2.0, y + h / 2.0 - small * 0.68);
                    writer.write(&mut pixels, &one.words, at, w, 1, small, WHITE, true);
                }
            }
            Shape::Words => {
                let room = 10.0 * s;
                let back = round(x - room, y - room / 2.0, w + 2.0 * room, h + room, 12.0 * s);
                fill(&mut pixels, back, BLUE);
                if let Some(writer) = writer.as_deref_mut() {
                    let width = (WIDEST * s).max(w);
                    writer.write(
                        &mut pixels,
                        &one.words,
                        (x, y),
                        width,
                        LINES,
                        size,
                        WHITE,
                        true,
                    );
                }
            }
        }
    }
    Some((pixels, (left, top)))
}

/// The X in its circle, on the character's picture.
pub fn close(pixels: &mut Pixmap, s: f32) {
    let middle = 14.0 * s;
    fill(
        pixels,
        PathBuilder::from_circle(middle, middle, 12.0 * s),
        GLASS,
    );
    for flip in [1.0, -1.0] {
        let mut path = PathBuilder::new();
        path.move_to(middle - 4.0 * s, middle - 4.0 * s * flip);
        path.line_to(middle + 4.0 * s, middle + 4.0 * s * flip);
        line(pixels, path.finish(), MAIN, 2.0 * s);
    }
}
