//! Every state, to look at: on the screen, or written to a picture. Nothing is
//! clicked or typed.

use std::{f32::consts::TAU, fs, path::Path, time::Duration};

use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

use super::{
    Pill, Shown, Ui, View,
    draw::{self, Arrow, Words, Writer},
    layout::{self, Kind},
    wording,
};
use crate::{
    character::{
        art::Head,
        face::{Face, Mood, character},
        fun::{self, Fun},
    },
    guard::{Drawing, Shape},
    screen::Rect,
    system::System,
};

const EACH: Duration = Duration::from_secs(4);

const STATES: [Mood; 10] = [
    Mood::Idle,
    Mood::Listening,
    Mood::Editing,
    Mood::Thinking,
    Mood::Working,
    Mood::Asking,
    Mood::Paused,
    Mood::Error,
    Mood::Done,
    Mood::Stopped,
];

/// One state, with the character at `at`.
fn view(mood: Mood, at: (i32, i32), s: f32, time: Duration) -> View {
    let px = |points: f32| (points * s) as i32;
    let mut words = Words {
        kind: Kind::Busy,
        mood,
        main: String::new(),
        ring: 0,
        typed: String::new(),
        resume: false,
        beat: 0,
        song: None,
        crew: Vec::new(),
    };
    match mood {
        Mood::Idle => {}
        Mood::Listening => words.main = wording::LISTENING.into(),
        Mood::Editing => {
            words.kind = Kind::Typing;
            words.typed = "Write বাংলা and 😀 in Notepad".into();
        }
        Mood::Thinking => {
            words.main = wording::THINKING.into();
            words.beat = (time.as_millis() % 1100 * 1000 / 1100) as u16;
        }
        Mood::Working => words.main = wording::WORKING.into(),
        Mood::Asking => {
            words.main = wording::ASKING.into();
        }
        Mood::Paused => {
            words.kind = Kind::Paused;
            words.main = wording::PAUSED.into();
            words.resume = true;
        }
        Mood::Error => {
            words.kind = Kind::Message;
            words.main = "The screen changed, so I did not do it.".into();
            words.resume = true;
        }
        Mood::Done => words.main = wording::DONE.into(),
        Mood::Stopped => {
            words.kind = Kind::Stopped;
            words.main = wording::STOPPED.into();
        }
    }

    let spot = (at.0 - px(150.0), at.1 + px(20.0));
    let mut arrow = Arrow {
        mood,
        trail: Vec::new(),
        ring: None,
        glow: (time.as_millis() % 1600) as f32 / 1600.0,
        solid: 1.0,
    };
    let mut outline = None;
    let mut pill = None;
    let tip = match mood {
        Mood::Working => {
            // A small circle, so the trail can be seen.
            let turn = |back: f32| {
                let angle = (time.as_secs_f32() - back) * TAU / 1.6;
                (
                    (angle.cos() * 40.0 * s) as i32,
                    (angle.sin() * 25.0 * s) as i32,
                )
            };
            let now = turn(0.0);
            arrow.trail = (0..10)
                .rev()
                .map(|i| {
                    let then = turn(i as f32 * 0.012);
                    (then.0 - now.0, then.1 - now.1)
                })
                .collect();
            arrow.ring = Some((time.as_millis() % 800) as f32 / 800.0);
            Some((spot.0 + now.0, spot.1 + now.1))
        }
        Mood::Asking => {
            let area = Rect {
                x: spot.0 - px(90.0),
                y: spot.1 - px(10.0),
                width: px(90.0),
                height: px(34.0),
            };
            outline = Some(area);
            let words = wording::question("Click \"Send\"", true);
            let wide = layout::pill_width(px(80.0) as f32, true, s);
            let left = 60 - (time.as_millis() % EACH.as_millis() * 60 / EACH.as_millis()) as u8;
            // The picture of one state, as in `cell`.
            let free = Rect {
                x: at.0 - px(173.0),
                y: at.1 - px(15.0),
                width: px(470.0),
                height: px(230.0),
            };
            let room = layout::room(at, s);
            pill = layout::pill(area, wide, &[room], free, s, true).map(|area| Pill {
                words,
                area,
                asks: Some((0, left)),
            });
            Some((area.x + area.width, area.y + area.height))
        }
        Mood::Thinking | Mood::Paused | Mood::Error | Mood::Done => Some(spot),
        _ => None,
    };
    View {
        mood,
        fun: None,
        words: (mood != Mood::Idle).then_some(words),
        cursor: tip.map(|tip| Shown {
            tip,
            arrow,
            outline,
            blue: false,
        }),
        pill,
    }
}

/// Show the next state on the real screen. False once the X was clicked.
pub fn frame(ui: &mut Ui, time: Duration) -> bool {
    let now = ui.system.now();
    ui.panel.lock().beat = now;
    ui.look_around(now);
    ui.stage.pump();
    for touch in ui.system.touches() {
        ui.demo_touch(touch);
    }
    ui.drag();
    if ui.closed {
        return false;
    }
    let step = (time.as_millis() / EACH.as_millis()) as usize;
    let shown = view(STATES[step % STATES.len()], ui.at, ui.scale, time);
    ui.render(&shown);
    true
}

fn put(on: &mut Pixmap, picture: &Pixmap, at: (i32, i32)) {
    on.draw_pixmap(
        at.0,
        at.1,
        picture.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// The bar for these words, as wide as they are.
fn place(writer: &mut Writer, words: &Words, at: (i32, i32), free: Rect, s: f32) -> layout::Bar {
    let wide = writer.width(&words.main, draw::BAR_WORDS * s, true) + words.more() * s;
    layout::bar(words.kind, wide, words.resume, at, free, s, None)
}

fn put_pill(on: &mut Pixmap, writer: &mut Writer, pill: &Pill, s: f32) -> Option<()> {
    let left = pill.asks.map(|(_, left)| left);
    let pixels = draw::pill(Some(writer), &pill.words, left, pill.area.width, s)?;
    let edge = (layout::PILL_EDGE * s).round() as i32;
    put(on, &pixels, (pill.area.x - edge, pill.area.y - edge));
    Some(())
}

/// One state on one background.
fn cell(writer: &mut Writer, mood: Mood, shade: (u8, u8, u8), s: f32) -> Option<Pixmap> {
    let px = |points: f32| (points * s) as i32;
    let free = Rect {
        x: 0,
        y: 0,
        width: px(470.0),
        height: px(230.0),
    };
    let mut cell = Pixmap::new(free.width as u32, free.height as u32)?;
    cell.fill(Color::from_rgba8(shade.0, shade.1, shade.2, 255));
    let at = (px(173.0), px(15.0));
    let shown = view(mood, at, s, Duration::from_millis(520));
    if let Some(words) = &shown.words {
        let place = place(writer, words, at, free, s);
        let bar = draw::bar(Some(writer), words, &place, s)?;
        put(&mut cell, &bar, (place.area.x, place.area.y));
    }
    let room = layout::room(at, s);
    let mut body = Pixmap::new(room.width as u32, room.height as u32)?;
    let centre = (layout::CENTRE.0 * s, layout::CENTRE.1 * s);
    let face = Face {
        beat: 130,
        ..Face::default()
    };
    character(&mut body, centre, layout::CLOUD * s, mood, face, s);
    put(&mut cell, &body, at);
    if let Some(cursor) = &shown.cursor {
        if let Some(area) = cursor.outline {
            let line = draw::outline(area.width, area.height, s, !cursor.blue)?;
            let edge = (draw::OUTLINE_EDGE * s) as i32;
            put(&mut cell, &line, (area.x - edge, area.y - edge));
        }
        let arrow = draw::cursor(&cursor.arrow, s)?;
        let half = arrow.width() as i32 / 2;
        put(
            &mut cell,
            &arrow,
            (cursor.tip.0 - half, cursor.tip.1 - half),
        );
    }
    if let Some(pill) = &shown.pill {
        put_pill(&mut cell, writer, pill, s)?;
    }
    Some(cell)
}

/// The notch from its thin line to the face, and on to writing, moment by
/// moment, on a dark and a light screen.
fn opening_sheet(writer: &mut Writer) -> Option<Pixmap> {
    let s = 2.0;
    let free = Rect {
        x: 0,
        y: 0,
        width: (420.0 * s) as i32,
        height: (56.0 * s) as i32,
    };
    let words = |kind| Words {
        kind,
        mood: Mood::Idle,
        main: String::new(),
        ring: 0,
        typed: String::new(),
        resume: false,
        beat: 0,
        song: None,
        crew: Vec::new(),
    };
    let wide = writer.width(super::wording::EMPTY_BOX, draw::BAR_WORDS * s, true);
    let rest = layout::resting(None, free, s);
    let open = layout::notch(None, 0.0, false, free, s, None);
    let write = layout::notch(Some(Kind::Typing), wide, false, free, s, None);
    let steps = [0.0, 0.3, 0.6, 0.85, 1.0];
    let mut sheet = Pixmap::new(2 * free.width as u32, (10 * free.height) as u32)?;
    for (column, back) in [(24, 26, 32), (226, 230, 238)].into_iter().enumerate() {
        for row in 0..10 {
            let (from, to, kind) = if row < 5 {
                (&rest, &open, Kind::Message)
            } else {
                (&open, &write, Kind::Typing)
            };
            let step = steps[row % 5];
            let line = if row < 5 { 1.0 - step } else { 0.0 };
            let side = |a: i32, b: i32| (a as f32 + (b - a) as f32 * step).round() as i32;
            let (x, width) = (
                side(from.area.x, to.area.x),
                side(from.area.width, to.area.width),
            );
            let height = side(from.area.height, to.area.height);
            let base = draw::bar(Some(writer), &words(kind), to, s)?;
            let middle = from.area.x + from.area.width / 2;
            let (old, new) = (
                from.face.unwrap_or(Rect {
                    x: middle,
                    y: 0,
                    width: 0,
                    height: 0,
                }),
                to.face?,
            );
            let mut moving = to.clone();
            moving.area = Rect {
                x,
                y: 0,
                width,
                height,
            };
            moving.face = Some(Rect {
                x: side(old.x, new.x),
                y: side(old.y, new.y),
                width: side(old.width, new.width),
                height: side(old.height, new.height),
            });
            let at = (to.area.x - x, (height - to.area.height).min(0));
            let now = draw::between(
                &base,
                at,
                (width, height),
                to.ear as f32,
                (line, draw::words_seen(to.area.width - width, s)),
                s,
                |pixels| draw::notch_face(pixels, &moving, Mood::Idle, Face::default(), s),
            )?;
            let corner = (column as i32 * free.width, row as i32 * free.height);
            let mut cell = Pixmap::new(free.width as u32, free.height as u32 - 4)?;
            cell.fill(Color::from_rgba8(back.0, back.1, back.2, 255));
            put(&mut cell, &now, (x, 0));
            put(&mut sheet, &cell, corner);
        }
    }
    Some(sheet)
}

/// The notch at the top while helpers work, and with a question.
fn crew_sheet(writer: &mut Writer) -> Option<Pixmap> {
    let s = 2.0;
    let free = Rect {
        x: 0,
        y: 0,
        width: 1300,
        height: 130,
    };
    let words = |kind, mood, main: &str, crew: &[u8]| Words {
        kind,
        mood,
        main: main.into(),
        ring: 44,
        typed: String::new(),
        resume: false,
        beat: 200,
        song: None,
        crew: crew.to_vec(),
    };
    let all = [
        words(Kind::Busy, Mood::Working, "Orders of today", &[0]),
        words(Kind::Busy, Mood::Thinking, "The shop's week", &[0, 2, 4]),
        words(
            Kind::Reply,
            Mood::Working,
            "Rio: reading the first page",
            &[1, 2],
        ),
        words(Kind::Asking, Mood::Asking, "Click here to send?", &[]),
    ];
    let mut sheet = Pixmap::new(1300, 130 * all.len() as u32)?;
    sheet.fill(Color::from_rgba8(226, 230, 238, 255));
    for (row, words) in all.iter().enumerate() {
        let wide = writer.width(&words.main, draw::BAR_WORDS * s, true) + words.more() * s;
        let place = layout::notch(Some(words.kind), wide, false, free, s, None);
        let mut one = draw::bar(Some(writer), words, &place, s)?;
        draw::notch_face(&mut one, &place, words.mood, Face::default(), s);
        put(&mut sheet, &one, (place.area.x, row as i32 * 130));
    }
    Some(sheet)
}

/// The notch at the right edge on dark and light: at rest, with a name, and
/// with a chat on its way out and open.
fn side_sheet(writer: &mut Writer) -> Option<Pixmap> {
    use super::side::{self, Act, Bubble, Item, Mark, Said};
    let s = 2.0;
    let item = |mark, name: &str, sub: &str, works: bool| Item {
        mark,
        name: name.into(),
        sub: sub.into(),
        works,
        waits: false,
        stop: works.then_some(Act::Stop(1)),
        act: Act::Chat(name.into()),
    };
    let items = [
        item(Mark::Mikuda, "Mikuda", "Ready", false),
        item(
            Mark::Helper(0),
            "Orla",
            "Reading the new orders of today",
            true,
        ),
        item(Mark::Helper(2), "Finn", "Writing", true),
        item(Mark::Helper(4), "Dot", "Ready", false),
        item(Mark::Waits(2), "Waits for you", "", false),
        item(Mark::Plus, "New helper", "", false),
    ];
    let said = |mine, note, text: &str| Said {
        mine,
        note,
        text: text.into(),
    };
    let chat = Bubble {
        who: items[1].clone(),
        lines: vec![
            said(true, false, "What came in today?"),
            said(false, true, "Opened the shop's orders"),
            said(
                false,
                false,
                "Three new orders. Two are paid. One waits for its address, so I wrote a short \
                 mail to ask for it.\nIt is in the Planner for your yes.",
            ),
            said(true, false, "Good. Look again at five."),
        ],
        empty: String::new(),
        typed: String::new(),
        writes: false,
        lit: None,
    };
    let bubble = draw::bubble(Some(writer), &chat, s)?;
    let cell = (900, 900);
    let mut sheet = Pixmap::new(4 * 560 + 340, 2 * cell.1)?;
    for (row, back) in [(24, 26, 32), (226, 230, 238)].into_iter().enumerate() {
        let mut left = 0;
        for (column, ways) in [[0.0; 3], [0.0; 3], [1.0, 1.05, 0.3], [1.0; 3]]
            .into_iter()
            .enumerate()
        {
            let wide = [200, 500, 900, 900][column];
            let mut part = Pixmap::new(wide, cell.1)?;
            part.fill(Color::from_rgba8(back.0, back.1, back.2, 255));
            let at = (wide as f32 - side::WIDTH * s, 100.0);
            let down = at.1 + (side::PAD + 1.5 * side::CELL) * s;
            let mut lifts = [0.0; 6];
            if column > 0 {
                lifts[1] = 1.0;
            }
            if column > 1 {
                let place = (
                    at.0 - side::GAP * s - bubble.pixels.width() as f32,
                    down - 32.0 * s,
                );
                let from = (at.0 + side::WIDTH * s / 2.0, down);
                draw::comes_out(&mut part, &bubble.pixels, place, from, at.0, ways, s);
            }
            let face = (Face::default(), Mood::Idle);
            draw::side(&mut part, Some(writer), &items, &lifts, face, at, s);
            if column == 1 {
                draw::tag(&mut part, Some(writer), &items[1], (at.0, down), s);
            }
            put(&mut sheet, &part, (left, row as i32 * cell.1 as i32));
            left += wide as i32 + 20;
        }
    }
    Some(sheet)
}

/// The idle notch with two timers under it.
fn lines_sheet(writer: &mut Writer) -> Option<Pixmap> {
    let s = 1.5;
    let free = Rect {
        x: 0,
        y: 0,
        width: (520.0 * s) as i32,
        height: (170.0 * s) as i32,
    };
    let mut sheet = Pixmap::new(free.width as u32, free.height as u32)?;
    sheet.fill(Color::from_rgba8(236, 238, 242, 255));
    let place = layout::notch(None, 0.0, false, free, s, None);
    let empty = view(Mood::Idle, (0, 0), s, Duration::ZERO).words;
    let words = empty.unwrap_or(Words {
        kind: Kind::Message,
        mood: Mood::Idle,
        main: String::new(),
        ring: 0,
        typed: String::new(),
        resume: false,
        beat: 0,
        song: None,
        crew: Vec::new(),
    });
    let mut bar = draw::bar(Some(writer), &words, &place, s)?;
    draw::notch_face(&mut bar, &place, Mood::Idle, Face::default(), s);
    put(&mut sheet, &bar, (place.area.x, place.area.y));
    let lines = layout::live_lines(place.area, 2, free, s);
    for ((area, close), (label, left)) in lines
        .iter()
        .zip([("Focus", "24:52"), ("Stay awake", "41:53")])
    {
        let close = (close.x - area.x, close.y - area.y, close.width);
        let one = draw::live_line(
            Some(writer),
            label,
            left,
            (area.width, area.height),
            close,
            s,
        )?;
        put(&mut sheet, &one, (area.x, area.y));
    }
    Some(sheet)
}

/// A song playing: floating, then in the notch, on a dark and a light screen.
fn music_sheet(writer: &mut Writer) -> Option<Pixmap> {
    let s = 1.5;
    let px = |points: f32| (points * s) as i32;
    // A made-up cover: lanterns at dusk.
    let mut art = Pixmap::new(96, 96)?;
    art.fill(Color::from_rgba8(70, 60, 130, 255));
    for (x, y, r) in [
        (30.0, 40.0, 9.0),
        (62.0, 28.0, 7.0),
        (70.0, 64.0, 10.0),
        (40.0, 72.0, 6.0),
    ] {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(255, 170, 80, 255);
        if let Some(circle) = tiny_skia::PathBuilder::from_circle(x, y, r) {
            art.fill_path(
                &circle,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    let song = Some(super::song::Song {
        title: "Paper Lanterns".into(),
        artist: "The Night Market".into(),
        cover: Some(super::song::Cover(std::sync::Arc::new(art))),
        paused: false,
        at: Some((Duration::from_secs(84), Duration::from_secs(175))),
        found: Duration::ZERO,
        only_name: false,
    });
    let words = Words {
        kind: Kind::Music,
        mood: Mood::Idle,
        main: "Paper Lanterns".into(),
        ring: 0,
        typed: String::new(),
        resume: false,
        beat: 300,
        song,
        crew: Vec::new(),
    };
    let (width, height) = (px(520.0), px(300.0));
    let mut sheet = Pixmap::new(width as u32 * 2, height as u32 * 4)?;
    for (column, shade) in [(14, 15, 18), (236, 238, 242)].into_iter().enumerate() {
        for row in 0..4 {
            let kind = if row < 2 { Kind::Music } else { Kind::Player };
            let words = Words {
                kind,
                ..words.clone()
            };
            let free = Rect {
                x: column as i32 * width,
                y: row * height,
                width,
                height,
            };
            let mut cell = Pixmap::new(width as u32, height as u32)?;
            cell.fill(Color::from_rgba8(shade.0, shade.1, shade.2, 255));
            put(&mut sheet, &cell, (free.x, free.y));
            let wide = writer.width(&words.main, draw::BAR_WORDS * s, true) + words.more() * s;
            let face = Face {
                beat: 300,
                fun: Some(Fun::Music),
                headphones: true,
                sway: 4,
                ..Face::default()
            };
            if row % 2 == 0 {
                let at = (free.x + (width - px(layout::ROOM.0)) / 2, free.y + px(20.0));
                let place = layout::bar(kind, wide, false, at, free, s, None);
                let bar = draw::bar(Some(writer), &words, &place, s)?;
                put(&mut sheet, &bar, (place.area.x, place.area.y));
                let room = layout::room(at, s);
                let mut body = Pixmap::new(room.width as u32, room.height as u32)?;
                let centre = (layout::CENTRE.0 * s, layout::CENTRE.1 * s);
                character(&mut body, centre, layout::CLOUD * s, Mood::Idle, face, s);
                put(&mut sheet, &body, at);
            } else {
                let place = layout::notch(Some(kind), wide, false, free, s, None);
                let mut bar = draw::bar(Some(writer), &words, &place, s)?;
                draw::notch_face(&mut bar, &place, Mood::Idle, face, s);
                put(&mut sheet, &bar, (place.area.x, place.area.y));
            }
        }
    }
    Some(sheet)
}

/// The notch in every state, at the top of a dark and a light screen, and
/// idle with each fun face.
fn notch_sheet(writer: &mut Writer, real: bool) -> Option<Pixmap> {
    let s = 1.5;
    let px = |points: f32| (points * s) as i32;
    let (width, height) = (px(720.0), px(if real { 90.0 } else { 70.0 }));
    let funs: Vec<(Mood, Option<Fun>)> = STATES
        .iter()
        .map(|mood| (*mood, None))
        .chain(fun::ALL.iter().map(|fun| (Mood::Idle, Some(*fun))))
        .collect();
    let mut sheet = Pixmap::new(width as u32 * 2, height as u32 * funs.len() as u32)?;
    for (row, (mood, fun)) in funs.iter().enumerate() {
        for (column, shade) in [(14, 15, 18), (236, 238, 242)].into_iter().enumerate() {
            let free = Rect {
                x: column as i32 * width,
                y: row as i32 * height,
                width,
                height,
            };
            let mut cell = Pixmap::new(width as u32, height as u32)?;
            cell.fill(Color::from_rgba8(shade.0, shade.1, shade.2, 255));
            put(&mut sheet, &cell, (free.x, free.y));
            let words = view(*mood, (0, 0), s, Duration::from_millis(520)).words;
            let wide = words.as_ref().map_or(0.0, |words| {
                writer.width(&words.main, draw::BAR_WORDS * s, true) + words.more() * s
            });
            let resume = words.as_ref().is_some_and(|words| words.resume);
            let kind = words.as_ref().map(|w| w.kind);
            let place = if real {
                let real = Rect {
                    x: free.x + (width - px(186.0)) / 2,
                    y: free.y,
                    width: px(186.0),
                    height: px(32.0),
                };
                layout::around(real, kind, wide, resume, free, s, None)
            } else {
                layout::notch(kind, wide, resume, free, s, None)
            };
            let empty = Words {
                kind: Kind::Message,
                mood: *mood,
                main: String::new(),
                ring: 0,
                typed: String::new(),
                resume: false,
                beat: 0,
                song: None,
                crew: Vec::new(),
            };
            let mut bar = draw::bar(Some(writer), words.as_ref().unwrap_or(&empty), &place, s)?;
            let face = Face {
                beat: 130,
                fun: *fun,
                ..Face::default()
            };
            draw::notch_face(&mut bar, &place, *mood, face, s);
            put(&mut sheet, &bar, (place.area.x, place.area.y));
            if real {
                let mut black = Pixmap::new(px(186.0) as u32, px(32.0) as u32)?;
                black.fill(Color::BLACK);
                put(
                    &mut sheet,
                    &black,
                    (free.x + (width - px(186.0)) / 2, free.y),
                );
            }
        }
    }
    Some(sheet)
}

/// A long answer shown in full: in the notch, and on the floating bar.
fn full_sheet(writer: &mut Writer) -> Option<Pixmap> {
    let s = 1.5;
    let px = |points: f32| (points * s) as i32;
    let (width, height) = (px(720.0), px(170.0));
    let mut sheet = Pixmap::new(width as u32 * 2, height as u32)?;
    sheet.fill(Color::from_rgba8(236, 238, 242, 255));
    let text = "The shop opens at nine in the morning and closes at six. On Fridays it \
                closes early, at four, and it is shut on Sundays. The nearest one with \
                longer hours is on the main road, ten minutes away.";
    let size = draw::BAR_WORDS * s;
    for column in 0..2 {
        let free = Rect {
            x: column * width,
            y: 0,
            width,
            height,
        };
        let mut words = Words {
            kind: Kind::Full(2),
            mood: Mood::Idle,
            main: text.into(),
            ring: 0,
            typed: String::new(),
            resume: false,
            beat: 0,
            song: None,
            crew: Vec::new(),
        };
        let wide = writer.width(text, size, true);
        let place = |kind| match column {
            0 => layout::notch(Some(kind), wide, false, free, s, None),
            _ => layout::bar(kind, wide, false, (free.x + px(40.0), 0), free, s, None),
        };
        let (left, right) = draw::text_room(&place(Kind::Full(2)), s);
        let lines = writer.lines(text, size, true, right - left).clamp(2, 8);
        words.kind = Kind::Full(lines as u8);
        let place = place(words.kind);
        let mut bar = draw::bar(Some(writer), &words, &place, s)?;
        if column == 0 {
            let face = Face {
                beat: 130,
                ..Face::default()
            };
            draw::notch_face(&mut bar, &place, Mood::Idle, face, s);
        }
        put(&mut sheet, &bar, (place.area.x, place.area.y));
    }
    Some(sheet)
}

/// An answer on the bar, and every kind of drawing.
fn answer(writer: &mut Writer) -> Option<Pixmap> {
    let s = 1.5;
    let free = Rect {
        x: 0,
        y: 0,
        width: 1100,
        height: 860,
    };
    let mut sheet = Pixmap::new(free.width as u32, free.height as u32)?;
    sheet.fill(Color::from_rgba8(225, 228, 232, 255));
    let one = |shape, from, to, words: &str| Drawing {
        shape,
        from,
        to,
        words: words.into(),
    };
    let list = [
        one(Shape::Circle, (60, 60), (220, 160), ""),
        one(Shape::Box, (280, 60), (460, 160), ""),
        one(Shape::Arrow, (140, 330), (330, 190), ""),
        one(
            Shape::Words,
            (60, 360),
            (60, 360),
            "Click here to save. বাংলা 😀",
        ),
    ];
    let (pixels, at) = draw::drawings(Some(writer), &list, s)?;
    put(&mut sheet, &pixels, at);
    // Show only and Guide point at a thing: blue, or amber when risky.
    for (i, (name, risky)) in [("Compose", false), ("Send", true)].into_iter().enumerate() {
        let area = Rect {
            x: 60 + i as i32 * 260,
            y: 560,
            width: 150,
            height: 48,
        };
        let mut button = Pixmap::new(area.width as u32, area.height as u32)?;
        button.fill(Color::from_rgba8(255, 255, 255, 255));
        put(&mut sheet, &button, (area.x, area.y));
        let label = Drawing {
            shape: Shape::Words,
            from: (area.x + 12, area.y + 8),
            to: (area.x + 12, area.y + 8),
            words: name.into(),
        };
        if let Some((pixels, at)) = draw::drawings(Some(writer), &[label], 1.0) {
            put(&mut sheet, &pixels, at);
        }
        let line = draw::outline(area.width, area.height, s, risky)?;
        let edge = (draw::OUTLINE_EDGE * s) as i32;
        put(&mut sheet, &line, (area.x - edge, area.y - edge));
        let arrow = draw::cursor(
            &Arrow {
                mood: Mood::Thinking,
                trail: Vec::new(),
                ring: None,
                glow: 0.3,
                solid: 1.0,
            },
            s,
        )?;
        let half = arrow.width() as i32 / 2;
        put(
            &mut sheet,
            &arrow,
            (area.x + area.width - half, area.y + area.height - half),
        );
    }
    for (row, (kind, text)) in [
        (Kind::Reply, "Typed hello in Notepad"),
        (Kind::Busy, "Drafting the Excalidraw sketch"),
        (
            Kind::Reply,
            "The invoice is in your Downloads folder. It is from 3 December.",
        ),
        (Kind::Asking, "Move 3 files to the Recycle Bin?"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut words = view(Mood::Thinking, (0, 0), s, EACH).words?;
        words.kind = kind;
        words.main = text.into();
        words.ring = 42;
        let place = place(writer, &words, (700, row as i32 * 90 - 120), free, s);
        let bar = draw::bar(Some(writer), &words, &place, s)?;
        put(&mut sheet, &bar, (place.area.x, place.area.y));
    }
    // The small box: a message, and questions about a place.
    for (row, (text, left)) in [
        ("What comes after Design?".to_string(), None),
        (
            wording::question("Click \"Send (Ctrl-Enter)\"", true),
            Some(50),
        ),
        (wording::question("Click \"Delete all\"", false), Some(25)),
        (wording::question("Click \"বাংলা 😀\"", false), Some(5)),
    ]
    .into_iter()
    .enumerate()
    {
        let wide = writer.width(&text, draw::PILL_WORDS * s, true);
        let pill = Pill {
            words: text,
            area: Rect {
                x: 620,
                y: 520 + row as i32 * 76,
                width: layout::pill_width(wide, left.is_some(), s),
                height: (layout::PILL * s) as i32,
            },
            asks: left.map(|left| (0, left)),
        };
        put_pill(&mut sheet, writer, &pill, s)?;
    }
    Some(sheet)
}

/// Every state beside each other, on a light and a dark background.
pub fn pictures(system: &dyn System, folder: &str) -> Result<(), String> {
    let failed = || "I could not write the pictures.".to_string();
    let mut writer = Writer::new(system.font());
    let mut sheet: Option<Pixmap> = None;
    for (row, mood) in STATES.iter().enumerate() {
        for (column, shade) in [(250, 250, 250), (14, 15, 18)].into_iter().enumerate() {
            let cell = cell(&mut writer, *mood, shade, 1.5).ok_or_else(failed)?;
            let (width, height) = (cell.width(), cell.height());
            if sheet.is_none() {
                sheet = Pixmap::new(width * 2, height * STATES.len() as u32);
            }
            let sheet = sheet.as_mut().ok_or_else(failed)?;
            put(
                sheet,
                &cell,
                (column as i32 * width as i32, row as i32 * height as i32),
            );
        }
    }
    let file = Path::new(folder).join("mikuda-states.png");
    fs::create_dir_all(folder).map_err(|_| failed())?;
    sheet
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-answer.png");
    answer(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    // The character alone, large and see-through, for the website.
    for mood in STATES {
        let name = format!("mikuda-{mood:?}.png").to_lowercase();
        let file = Path::new(folder).join(name);
        large(mood)
            .ok_or_else(failed)?
            .save_png(&file)
            .map_err(|_| failed())?;
        println!("Wrote {}", file.display());
    }
    // The designer, and Mikuda's head alone.
    for (name, mood, head, bare) in [
        (
            "designer",
            Mood::Idle,
            Head::Own(crate::character::own::DESIGNER),
            false,
        ),
        (
            "designer-working",
            Mood::Working,
            Head::Own(crate::character::own::DESIGNER),
            false,
        ),
        (
            "designer-alone",
            Mood::Idle,
            Head::Own(crate::character::own::DESIGNER),
            true,
        ),
        ("alone", Mood::Idle, Head::Mikuda, true),
    ] {
        let face = Face {
            head,
            bare,
            ..Face::default()
        };
        let file = Path::new(folder).join(format!("mikuda-{name}.png"));
        large_with(mood, face)
            .ok_or_else(failed)?
            .save_png(&file)
            .map_err(|_| failed())?;
        println!("Wrote {}", file.display());
    }
    let file = Path::new(folder).join("mikuda-music.png");
    music_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-lines.png");
    lines_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-notch-opens.png");
    opening_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-crew.png");
    crew_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-side.png");
    side_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-full.png");
    full_sheet(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-notch.png");
    notch_sheet(&mut writer, false)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-real-notch.png");
    notch_sheet(&mut writer, true)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    // The fun faces, and dancing with headphones while a song plays.
    let funs = fun::ALL
        .iter()
        .map(|fun| (fun.name().to_string(), Some(*fun), false))
        .chain([("dance-song".to_string(), Some(Fun::Dance), true)]);
    for (name, fun, headphones) in funs {
        let face = Face {
            beat: 130,
            fun,
            headphones,
            ..Face::default()
        };
        let file = Path::new(folder).join(format!("mikuda-fun-{name}.png"));
        large_with(Mood::Idle, face)
            .ok_or_else(failed)?
            .save_png(&file)
            .map_err(|_| failed())?;
        println!("Wrote {}", file.display());
    }
    Ok(())
}

fn large(mood: Mood) -> Option<Pixmap> {
    large_with(
        mood,
        Face {
            beat: 130,
            ..Face::default()
        },
    )
}

fn large_with(mood: Mood, face: Face) -> Option<Pixmap> {
    let s = 5.0;
    let mut pixels = Pixmap::new(600, 600)?;
    character(&mut pixels, (300.0, 300.0), 90.0 * s, mood, face, s);
    Some(pixels)
}
