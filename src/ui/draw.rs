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
    side,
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

/// How big our arrow is drawn: as big as the system's own.
const ARROW: f32 = 0.7;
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
    pub fn tail(&mut self, text: &str, width: f32, size: f32) -> String {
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
    /// The helpers at work, by their faces, at the end of the notch's words.
    pub crew: Vec<u8>,
}

impl Words {
    fn crew_room(&self) -> f32 {
        match self.kind {
            Kind::Busy | Kind::Reply if !self.crew.is_empty() => {
                self.crew.len() as f32 * layout::CREW + 10.0
            }
            _ => 0.0,
        }
    }

    /// Room for the jumping dots or the ring beside the words, in points.
    pub fn more(&self) -> f32 {
        let beside = match self.kind {
            Kind::Busy if self.mood == Mood::Thinking => layout::DOTS,
            Kind::Asking => layout::RING,
            Kind::Music => layout::COVER,
            _ => 0.0,
        };
        beside + self.crew_room()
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
    // Who works, before the buttons.
    let crew = words.crew_room() * s;
    let right = right - crew;
    if crew > 0.0 {
        for (at, kind) in words.crew.iter().enumerate() {
            let middle = (right + (2.0 + (at as f32 + 0.5) * layout::CREW) * s, row);
            let ring = PathBuilder::from_circle(middle.0, middle.1, 11.0 * s);
            fill(&mut pixels, ring, NOTCH);
            helper_face(&mut pixels, *kind, Mood::Working, middle, 30.0 * s);
        }
    }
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

/// The notch at the right edge, with its top left at `at`: black, with a soft
/// curve above and below where it meets the edge, and a face for each.
pub fn side(
    pixels: &mut Pixmap,
    mut writer: Option<&mut Writer>,
    items: &[side::Item],
    lifts: &[f32],
    (face, mood): (Face, Mood),
    at: (f32, f32),
    s: f32,
) {
    let wide = side::WIDTH * s;
    let high = (items.len() as f32 * side::CELL + 2.0 * side::PAD) * s;
    let (left, top, right, bottom) = (at.0, at.1, at.0 + wide, at.1 + high);
    let (ear, corner) = (side::EAR * s, 20.0 * s);
    // How far the handles of a quarter circle are from its corner.
    let (e, c) = (ear * 0.447_7, corner * 0.447_7);
    let mut path = PathBuilder::new();
    path.move_to(right + 2.0, top - ear);
    path.line_to(right, top - ear);
    path.cubic_to(right, top - e, right - e, top, right - ear, top);
    path.line_to(left + corner, top);
    path.cubic_to(left + c, top, left, top + c, left, top + corner);
    path.line_to(left, bottom - corner);
    path.cubic_to(left, bottom - c, left + c, bottom, left + corner, bottom);
    path.line_to(right - ear, bottom);
    path.cubic_to(right - e, bottom, right, bottom + e, right, bottom + ear);
    path.line_to(right + 2.0, bottom + ear);
    path.close();
    fill(pixels, path.finish(), NOTCH);
    for (row, item) in items.iter().enumerate() {
        let lift = lifts.get(row).copied().unwrap_or(0.0);
        let middle = (
            left + wide / 2.0,
            top + (side::PAD + (row as f32 + 0.5) * side::CELL) * s,
        );
        side_mark(
            pixels,
            writer.as_deref_mut(),
            item,
            middle,
            lift,
            (face, mood),
            s,
        );
    }
}

/// A helper's own head, with no cloud.
fn helper_face(pixels: &mut Pixmap, kind: u8, mood: Mood, middle: (f32, f32), size: f32) {
    let own = Face {
        head: crate::character::art::Head::Expert(kind),
        bare: true,
        ..Face::default()
    };
    character(pixels, middle, size, mood, own, size / layout::CLOUD);
}

fn side_mark(
    pixels: &mut Pixmap,
    writer: Option<&mut Writer>,
    item: &side::Item,
    middle: (f32, f32),
    lift: f32,
    (face, mood): (Face, Mood),
    s: f32,
) {
    let big = 1.0 + 0.16 * lift;
    let count = |pixels: &mut Pixmap, text: String, back: Color, ink: Color| {
        fill(
            pixels,
            PathBuilder::from_circle(middle.0, middle.1, 13.0 * s * big),
            back,
        );
        if let Some(writer) = writer {
            let size = 12.5 * s;
            let from = (
                middle.0 - writer.width(&text, size, true) / 2.0,
                middle.1 - size * 0.66,
            );
            writer.write(pixels, &text, from, 40.0 * s, 1, size, ink, true);
        }
    };
    match item.mark {
        side::Mark::Mikuda => {
            let cloud = 31.0 * s * big;
            character(pixels, middle, cloud, mood, face, cloud / layout::CLOUD);
        }
        side::Mark::Helper(kind) => {
            let mood = if item.works {
                Mood::Working
            } else {
                Mood::Idle
            };
            helper_face(pixels, kind, mood, middle, 41.0 * s * big);
        }
        side::Mark::Waits(many) => count(pixels, many.min(99).to_string(), AMBER, DARK),
        side::Mark::More(many) => count(pixels, format!("+{}", many.min(99)), NOTCH_BUTTON, MAIN),
        side::Mark::Plus => {
            if lift > 0.0 {
                let round = PathBuilder::from_circle(middle.0, middle.1, 14.0 * s);
                fill(
                    pixels,
                    round,
                    Color::rgba(255, 255, 255, (34.0 * lift) as u8),
                );
            }
            let arm = 5.6 * s * big;
            for (dx, dy) in [(arm, 0.0), (0.0, arm)] {
                let mut plus = PathBuilder::new();
                plus.move_to(middle.0 - dx, middle.1 - dy);
                plus.line_to(middle.0 + dx, middle.1 + dy);
                line(pixels, plus.finish(), QUIET, 1.8 * s);
            }
        }
    }
    // Blue is work that runs now, amber waits for the user.
    if item.works || item.waits {
        let color = if item.waits { AMBER } else { BLUE };
        let point = (middle.0 + 12.0 * s * big, middle.1 + 11.0 * s * big);
        for (radius, color) in [(5.6, NOTCH), (3.7, color)] {
            let point = PathBuilder::from_circle(point.0, point.1, radius * s);
            fill(pixels, point, color);
        }
    }
}

/// Who it is, beside the face the mouse is on. `at` is the notch's side.
pub fn tag(
    pixels: &mut Pixmap,
    writer: Option<&mut Writer>,
    item: &side::Item,
    at: (f32, f32),
    s: f32,
) {
    let Some(writer) = writer else {
        return;
    };
    let size = 12.5 * s;
    let wide = writer.width(&item.name, size, true).min(150.0 * s);
    let (w, h) = (wide + 24.0 * s, 28.0 * s);
    let (x, y) = (at.0 - 8.0 * s - w, at.1 - h / 2.0);
    fill(pixels, round(x, y, w, h, h / 2.0), NOTCH);
    let from = (x + 12.0 * s, at.1 - size * 0.67);
    writer.write(pixels, &item.name, from, wide + 1.0, 1, size, MAIN, true);
}

/// The bubble on its way out of a face: a small dot, a bigger one, then the
/// bubble itself. `ways` is how much of each is there.
pub fn comes_out(
    pixels: &mut Pixmap,
    bubble: &Pixmap,
    at: (f32, f32),
    from: (f32, f32),
    notch: f32,
    ways: [f32; 3],
    s: f32,
) {
    let [small, bigger, whole] = ways.map(|way| way.max(0.0));
    for (way, away, radius) in [(small, 7.0, 3.2), (bigger, 18.5, 5.6)] {
        if way > 0.0 {
            // They come from behind the notch.
            let x = notch - away * way.min(1.0) * s;
            fill(
                pixels,
                PathBuilder::from_circle(x, from.1, radius * way * s),
                NOTCH,
            );
        }
    }
    if whole > 0.02 {
        let place = Transform::from_translate(at.0 - from.0, at.1 - from.1)
            .post_scale(whole, whole)
            .post_translate(from.0, from.1);
        let paint = tiny_skia::PixmapPaint {
            quality: if whole == 1.0 {
                FilterQuality::Nearest
            } else {
                FilterQuality::Bilinear
            },
            ..Default::default()
        };
        pixels.draw_pixmap(0, 0, bubble.as_ref(), &paint, place, None);
    }
}

/// How many lines of one message the bubble shows.
const SAID_LINES: usize = 8;

/// One's chat, in a black bubble: who it is, the last lines, and a box to
/// write in.
pub fn bubble(
    mut writer: Option<&mut Writer>,
    bubble: &side::Bubble,
    s: f32,
) -> Option<side::Drawn> {
    const TOP: f32 = 58.0;
    const FOOT: f32 = 56.0;
    const MOST: f32 = 270.0;
    let size = 13.0 * s;
    let high = size * 1.35;
    let w = side::BUBBLE * s;
    let edge = 16.0 * s;
    // From the newest line up, as many as there is room for.
    let empty = [side::Said {
        mine: false,
        note: true,
        text: bubble.empty.clone(),
    }];
    let all = if bubble.lines.is_empty() {
        &empty[..]
    } else {
        &bubble.lines[..]
    };
    let mut parts = Vec::new();
    let mut body = 0.0;
    for said in all.iter().rev() {
        let room = if said.mine {
            w * 0.72 - 24.0 * s
        } else {
            w - 2.0 * edge
        };
        let mut left = SAID_LINES;
        let mut words = Vec::new();
        let mut widest = 0.0_f32;
        for text in said.text.split('\n').map(str::trim) {
            if text.is_empty() || left == 0 {
                continue;
            }
            let (count, wide) = match writer.as_deref_mut() {
                Some(writer) => (
                    writer.lines(text, size, false, room).clamp(1, left),
                    writer.width(text, size, false).min(room),
                ),
                None => (1, room),
            };
            left -= count;
            widest = widest.max(wide);
            words.push((text, count));
        }
        let rows = SAID_LINES - left;
        let pad = if said.mine { 7.0 * s } else { 0.0 };
        let tall = rows as f32 * high + 2.0 * pad;
        let next = body + tall + if parts.is_empty() { 0.0 } else { 9.0 * s };
        if next > MOST * s && !parts.is_empty() {
            break;
        }
        body = next;
        parts.push((said, words, widest, room, tall, pad));
    }
    let h = (TOP + FOOT) * s + body.max(20.0 * s);
    let mut pixels = Pixmap::new(w as u32, h as u32)?;
    let half = 0.5 * s;
    let corner = 22.0 * s;
    fill(&mut pixels, round(0.0, 0.0, w, h, corner), NOTCH);
    line(
        &mut pixels,
        round(half, half, w - s, h - s, corner - half),
        Color::rgba(255, 255, 255, 30),
        s,
    );
    let mut spots = Vec::new();
    let lit = |act: &side::Act| bubble.lit.as_ref() == Some(act);

    // Who it is.
    let middle = (edge + 16.0 * s, 32.0 * s);
    let mark = side::Item {
        works: false,
        waits: false,
        ..bubble.who.clone()
    };
    let face = (Face::default(), Mood::Idle);
    side_mark(&mut pixels, None, &mark, middle, 0.0, face, s);
    let side::Act::Chat(chat) = &bubble.who.act else {
        return None;
    };
    let mut right = w - 27.0 * s;
    let mut buttons = vec![side::Act::Close, side::Act::Open(format!("chat {chat}"))];
    buttons.extend(bubble.who.stop.clone());
    for act in buttons {
        let at = (right, middle.1);
        let stops = matches!(act, side::Act::Stop(_) | side::Act::StopAll);
        if lit(&act) || stops {
            let back = if lit(&act) { RAISED } else { NOTCH_BUTTON };
            fill(
                &mut pixels,
                PathBuilder::from_circle(at.0, at.1, 12.0 * s),
                back,
            );
        }
        let mut path = PathBuilder::new();
        let d = 3.8 * s;
        match &act {
            side::Act::Close => {
                path.move_to(at.0 - d, at.1 - d);
                path.line_to(at.0 + d, at.1 + d);
                path.move_to(at.0 + d, at.1 - d);
                path.line_to(at.0 - d, at.1 + d);
                line(&mut pixels, path.finish(), QUIET, 1.6 * s);
            }
            side::Act::Open(_) => {
                path.move_to(at.0 - d, at.1 + d);
                path.line_to(at.0 + d, at.1 - d);
                path.move_to(at.0 - 0.4 * d, at.1 - d);
                path.line_to(at.0 + d, at.1 - d);
                path.line_to(at.0 + d, at.1 + 0.4 * d);
                line(&mut pixels, path.finish(), QUIET, 1.6 * s);
            }
            _ => fill(
                &mut pixels,
                round(at.0 - d, at.1 - d, 2.0 * d, 2.0 * d, 1.5 * s),
                CREAM,
            ),
        }
        spots.push((
            spot(at.0 - 14.0 * s, at.1 - 16.0 * s, 28.0 * s, 32.0 * s),
            act,
        ));
        right -= 29.0 * s;
    }
    let mut write = |pixels: &mut Pixmap, text: &str, at, wide, lines, size, color, bold| {
        if let Some(writer) = writer.as_deref_mut() {
            writer.write(pixels, text, at, wide, lines, size, color, bold);
        }
    };
    let left = edge + 42.0 * s;
    let wide = right + 12.0 * s - left;
    let name = (left, middle.1 - 18.0 * s);
    write(
        &mut pixels,
        &bubble.who.name,
        name,
        wide,
        1,
        14.0 * s,
        MAIN,
        true,
    );
    let sub = (
        left + if bubble.who.works { 11.0 * s } else { 0.0 },
        middle.1,
    );
    if bubble.who.works {
        let point = PathBuilder::from_circle(left + 3.5 * s, middle.1 + 8.0 * s, 3.2 * s);
        fill(&mut pixels, point, BLUE);
    }
    write(
        &mut pixels,
        &bubble.who.sub,
        sub,
        wide - (sub.0 - left),
        1,
        11.5 * s,
        QUIET,
        false,
    );

    // What was said, the newest at the bottom.
    let mut below = TOP * s + body;
    for (said, words, widest, room, tall, pad) in parts {
        let top = below - tall;
        let x = if said.mine {
            let back = widest + 24.0 * s;
            fill(
                &mut pixels,
                round(w - edge - back, top, back, tall, 13.0 * s),
                NOTCH_BUTTON,
            );
            w - edge - back + 12.0 * s
        } else {
            edge
        };
        let mut y = top + pad;
        let color = if said.note { QUIET } else { MAIN };
        for (text, count) in words {
            // The same width for all, or the last words would wrap elsewhere.
            write(
                &mut pixels,
                text,
                (x, y),
                room + 1.0,
                count,
                size,
                color,
                false,
            );
            y += count as f32 * high;
        }
        below = top - 9.0 * s;
    }

    // The box to write in.
    let field = (12.0 * s, h - 48.0 * s, w - 24.0 * s, 36.0 * s);
    let back = round(field.0, field.1, field.2, field.3, field.3 / 2.0);
    let lit_box = bubble.writes || lit(&side::Act::Write);
    fill(
        &mut pixels,
        back.clone(),
        if lit_box {
            Color::rgb(38, 40, 44)
        } else {
            Color::rgb(27, 28, 31)
        },
    );
    let send = (field.0 + field.2 - 18.0 * s, field.1 + field.3 / 2.0);
    let from = (field.0 + 14.0 * s, field.1 + field.3 / 2.0 - 8.6 * s);
    let room = field.2 - 54.0 * s;
    if let Some(writer) = writer {
        let text = writer.tail(&bubble.typed, room, size);
        if bubble.typed.is_empty() {
            let hint = crate::tongue::shown("Write a message");
            let at = (from.0 + if bubble.writes { 4.0 * s } else { 0.0 }, from.1);
            writer.write(&mut pixels, &hint, at, room, 1, size, QUIET, false);
        } else {
            writer.write(&mut pixels, &text, from, room + 1.0, 1, size, MAIN, false);
        }
        if bubble.writes {
            let x = from.0 + writer.width(&text, size, false) + s;
            let caret = round(x, from.1 + s, 1.6 * s, 16.0 * s, 0.8 * s);
            fill(&mut pixels, caret, BLUE);
        }
    }
    let ready = !bubble.typed.trim().is_empty();
    let (disc, ink) = if ready {
        (WHITE, DARK)
    } else {
        (NOTCH_BUTTON, QUIET)
    };
    fill(
        &mut pixels,
        PathBuilder::from_circle(send.0, send.1, 13.0 * s),
        disc,
    );
    let mut up = PathBuilder::new();
    up.move_to(send.0, send.1 + 5.0 * s);
    up.line_to(send.0, send.1 - 5.0 * s);
    up.move_to(send.0 - 4.2 * s, send.1 - 0.8 * s);
    up.line_to(send.0, send.1 - 5.0 * s);
    up.line_to(send.0 + 4.2 * s, send.1 - 0.8 * s);
    line(&mut pixels, up.finish(), ink, 1.8 * s);
    if ready {
        let area = spot(send.0 - 18.0 * s, field.1, 36.0 * s, field.3);
        spots.push((area, side::Act::Send));
    }
    let area = spot(field.0, field.1, field.2, field.3);
    spots.push((area, side::Act::Write));
    Some(side::Drawn { pixels, spots })
}

fn spot(x: f32, y: f32, width: f32, height: f32) -> crate::screen::Rect {
    crate::screen::Rect {
        x: x as i32,
        y: y as i32,
        width: width as i32,
        height: height as i32,
    }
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
            path.move_to(fx + 4.0 * s, fy + 4.0 * s);
            path.line_to(to.0 + 4.0 * s, to.1 + 4.0 * s);
            let faded = Color::rgba(14, 120, 255, (part * 120.0) as u8);
            line(&mut pixels, path.finish(), faded, part * 5.0 * s);
        }
        from = Some(to);
    }
    if let Some(ring) = look.ring {
        let alpha = ((1.0 - ring) * 200.0) as u8;
        line(
            &mut pixels,
            PathBuilder::from_circle(tip, tip, (4.0 + ring * 13.0) * s),
            Color::rgba(14, 120, 255, alpha),
            2.0 * s,
        );
    }
    if look.mood == Mood::Thinking {
        let breathe = 0.5 + 0.5 * (look.glow * TAU).sin();
        for step in 0..6 {
            let radius = (6.0 + step as f32 * 2.5) * s;
            let alpha = (6.0 + 12.0 * breathe) as u8;
            fill(
                &mut pixels,
                PathBuilder::from_circle(tip + 6.0 * s, tip + 6.0 * s, radius),
                Color::rgba(14, 120, 255, alpha),
            );
        }
    }
    // Put the shape's tip on the middle of the window.
    let s = s * ARROW;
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

/// The line of the user's own hand round what they mark: soft and blue, with
/// white under it so it can be seen on any colour. And where it goes.
pub fn hand_line(lines: &[Vec<(i32, i32)>], still: bool, s: f32) -> Option<(Pixmap, (i32, i32))> {
    let edge = (12.0 * s) as i32;
    let all = || lines.iter().flatten();
    let left = all().map(|at| at.0).min()? - edge;
    let top = all().map(|at| at.1).min()? - edge;
    let right = all().map(|at| at.0).max()? + edge;
    let bottom = all().map(|at| at.1).max()? + edge;
    let mut pixels = Pixmap::new(
        u32::try_from(right - left).ok()?,
        u32::try_from(bottom - top).ok()?,
    )?;
    for points in lines.iter().filter(|points| points.len() > 1) {
        let at = |i: usize| {
            let (x, y) = points[i];
            ((x - left) as f32, (y - top) as f32)
        };
        let mut path = PathBuilder::new();
        path.move_to(at(0).0, at(0).1);
        for i in 1..points.len() {
            // Round corners: the points only pull the line.
            let ((ax, ay), (bx, by)) = (at(i - 1), at(i));
            path.quad_to(ax, ay, (ax + bx) / 2.0, (ay + by) / 2.0);
        }
        let last = at(points.len() - 1);
        path.line_to(last.0, last.1);
        let path = path.finish();
        let glow = if still { 70 } else { 45 };
        line(
            &mut pixels,
            path.clone(),
            Color::rgba(14, 120, 255, glow),
            14.0 * s,
        );
        line(
            &mut pixels,
            path.clone(),
            Color::rgba(255, 255, 255, 210),
            5.5 * s,
        );
        line(&mut pixels, path, BLUE, 3.2 * s);
    }
    Some((pixels, (left, top)))
}

/// What the bubble beside a mark shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub words: String,
    /// It is only a sign that Mikuda looks, or a hint.
    pub quiet: bool,
    pub bad: bool,
    pub buttons: Vec<String>,
    /// The button under the mouse; the X comes after the others.
    pub lit: Option<usize>,
}

/// How wide the bubble beside a mark is.
pub const NOTE_WIDE: f32 = 356.0;
const NOTE_LINES: usize = 14;

/// The bubble beside a mark, and where its buttons are. The last one is the
/// X.
pub fn note(
    mut writer: Option<&mut Writer>,
    note: &Note,
    s: f32,
) -> Option<(Pixmap, Vec<crate::screen::Rect>)> {
    let (side, size, small) = (16.0 * s, 14.0 * s, 13.0 * s);
    let high = size * 1.35;
    let w = NOTE_WIDE * s;
    let room = w - 2.0 * side - 26.0 * s;
    let mut left = NOTE_LINES;
    let mut parts = Vec::new();
    for text in note.words.lines().map(str::trim) {
        if text.is_empty() || left == 0 {
            continue;
        }
        let count = writer.as_deref_mut().map_or(1, |writer| {
            writer.lines(text, size, false, room).clamp(1, left)
        });
        left -= count;
        parts.push((text, count));
    }
    let rows = (NOTE_LINES - left) as f32;
    // The buttons, in as many rows as they need.
    let (tall, gap) = (30.0 * s, 7.0 * s);
    let first = 14.0 * s + rows * high + if rows > 0.0 { 11.0 * s } else { 0.0 };
    // Beside the X there is less room when nothing stands above.
    let end = w - side - if rows > 0.0 { 0.0 } else { 20.0 * s };
    let (mut x, mut y) = (side, first);
    let mut places = Vec::new();
    for words in &note.buttons {
        let wide = writer.as_deref_mut().map_or(60.0 * s, |writer| {
            writer.width(words, small, true) + 24.0 * s
        });
        if x > side && x + wide > end {
            (x, y) = (side, y + tall + gap);
        }
        places.push((x, y, wide));
        x += wide + gap;
    }
    let h = if places.is_empty() {
        first + 3.0 * s
    } else {
        y + tall + 14.0 * s
    };
    let mut pixels = Pixmap::new(w as u32, h as u32)?;
    let half = 0.5 * s;
    let corner = 20.0 * s;
    fill(&mut pixels, round(0.0, 0.0, w, h, corner), NOTCH);
    line(
        &mut pixels,
        round(half, half, w - s, h - s, corner - half),
        Color::rgba(255, 255, 255, 40),
        s,
    );
    let color = match (note.bad, note.quiet) {
        (true, _) => RED,
        (_, true) => QUIET,
        _ => MAIN,
    };
    let mut top = 14.0 * s;
    for (text, count) in parts {
        if let Some(writer) = writer.as_deref_mut() {
            let at = (side, top);
            writer.write(&mut pixels, text, at, room + 1.0, count, size, color, false);
        }
        top += count as f32 * high;
    }
    let mut spots = Vec::new();
    for (i, (words, (x, y, wide))) in note.buttons.iter().zip(places).enumerate() {
        let lit = note.lit == Some(i);
        let back = if lit { RAISED } else { NOTCH_BUTTON };
        fill(&mut pixels, round(x, y, wide, tall, tall / 2.0), back);
        if let Some(writer) = writer.as_deref_mut() {
            let at = (x + 12.0 * s, y + tall / 2.0 - small * 0.68);
            writer.write(&mut pixels, words, at, wide, 1, small, MAIN, true);
        }
        spots.push(spot(x, y, wide, tall));
    }
    let close = (w - 20.0 * s, 24.0 * s);
    if note.lit == Some(note.buttons.len()) {
        let circle = PathBuilder::from_circle(close.0, close.1, 11.0 * s);
        fill(&mut pixels, circle, RAISED);
    }
    let d = 3.8 * s;
    let mut path = PathBuilder::new();
    path.move_to(close.0 - d, close.1 - d);
    path.line_to(close.0 + d, close.1 + d);
    path.move_to(close.0 + d, close.1 - d);
    path.line_to(close.0 - d, close.1 + d);
    line(&mut pixels, path.finish(), QUIET, 1.6 * s);
    let edge = 14.0 * s;
    spots.push(spot(close.0 - edge, close.1 - edge, 2.0 * edge, 2.0 * edge));
    Some((pixels, spots))
}
