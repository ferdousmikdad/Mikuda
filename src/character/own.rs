//! Each helper's own face: a shape, a colour and two simple eyes, and nothing
//! else. The shapes are in one file that the phone draws from too.
use std::{fmt::Write, sync::LazyLock};

use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, SpreadMode, Stroke, Transform,
};

use super::{face::Mood, shapes::round};

const FILE: &str = include_str!("../../phone/lib/shapes.dart");
/// Shapes for helpers and branches. The ones after them are the design team's.
pub const SHAPES: u8 = 12;
/// Every shape in every colour. From here on, the design team's.
pub const FACES: u8 = SHAPES * 12;
pub const DESIGNER: u8 = FACES;

/// An expert's face, by `skills::expert_kind`.
pub fn expert(kind: usize) -> u8 {
    DESIGNER + 1 + kind.min(4) as u8
}

const DARK: &str = "#1b1b24";
const BLUE: &str = "#3b9bff";
const AMBER: &str = "#ffb020";
/// From the light corner to the deep one.
const LIGHT: [f32; 4] = [28., 8., 68., 92.];

struct Shade {
    light: String,
    deep: String,
    dark_eyes: bool,
}

enum Step {
    Move(f32, f32),
    Line(f32, f32),
    Quad([f32; 4]),
    Cubic([f32; 6]),
    Close,
    Circle([f32; 4]),
    Box([f32; 5]),
}

struct Part {
    shade: bool,
    thick: f32,
    steps: Vec<Step>,
}

struct Shape {
    colour: u8,
    /// Left, right, and how far down.
    eyes: [f32; 3],
    parts: Vec<Part>,
}

static DRAWN: LazyLock<(Vec<Shade>, Vec<Shape>)> = LazyLock::new(read);

fn read() -> (Vec<Shade>, Vec<Shape>) {
    let (mut colours, mut shapes) = (Vec::new(), Vec::<Shape>::new());
    for line in FILE.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |at: usize| words.get(at).and_then(|one| one.parse().ok()).unwrap_or(0.);
        match words.first() {
            Some(&"colour") => colours.push(Shade {
                light: words[1].into(),
                deep: words[2].into(),
                dark_eyes: words[3] == "dark",
            }),
            Some(&"face") => shapes.push(Shape {
                colour: number(2) as u8,
                eyes: [number(3), number(4), number(5)],
                parts: Vec::new(),
            }),
            Some(&what @ ("body" | "shade")) => {
                if let Some(shape) = shapes.last_mut() {
                    shape.parts.push(Part {
                        shade: what == "shade",
                        thick: number(1),
                        steps: steps(&words[2..]),
                    });
                }
            }
            _ => {}
        }
    }
    (colours, shapes)
}

fn steps(words: &[&str]) -> Vec<Step> {
    let mut all = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let n = |i: usize| -> f32 {
            words
                .get(at + 1 + i)
                .and_then(|one| one.parse().ok())
                .unwrap_or(0.)
        };
        let (step, used) = match words[at] {
            "M" => (Step::Move(n(0), n(1)), 2),
            "L" => (Step::Line(n(0), n(1)), 2),
            "Q" => (Step::Quad([n(0), n(1), n(2), n(3)]), 4),
            "C" => (Step::Cubic([n(0), n(1), n(2), n(3), n(4), n(5)]), 6),
            "O" => (Step::Circle([n(0), n(1), n(2), n(3)]), 4),
            "R" => (Step::Box([n(0), n(1), n(2), n(3), n(4)]), 5),
            _ => (Step::Close, 0),
        };
        all.push(step);
        at += 1 + used;
    }
    all
}

/// Which shape and which colour. Twelve faces come before a shape comes
/// again, and then it has another colour.
fn whose(face: u8) -> (&'static Shape, usize) {
    let (colours, shapes) = &*DRAWN;
    if face >= DESIGNER {
        let shape = &shapes[usize::from(face - DESIGNER + SHAPES).min(shapes.len() - 1)];
        return (shape, usize::from(shape.colour));
    }
    let shape = &shapes[usize::from(face % SHAPES)];
    let colour = usize::from(shape.colour + 5 * (face / SHAPES)) % colours.len();
    (shape, colour)
}

/// The first face nobody of these has.
pub fn free(taken: &[u8]) -> u8 {
    (0..FACES).find(|one| !taken.contains(one)).unwrap_or(0)
}

/// Its colour's number, as the page counts it too.
#[cfg(test)]
pub fn colour(face: u8) -> usize {
    whose(face).1
}

fn rgb(text: &str) -> [u8; 3] {
    let part = |at: usize| {
        text.get(at..at + 2)
            .and_then(|two| u8::from_str_radix(two, 16).ok())
            .unwrap_or(0)
    };
    [part(1), part(3), part(5)]
}

/// The darker colour of a leaf or a cap.
fn darker(deep: &str) -> [u8; 3] {
    rgb(deep).map(|part| (f32::from(part) * 0.62) as u8)
}

/// Where the eyes are, how wide and high, and whether they smile.
fn eyes(mood: Mood) -> (f32, f32, f32, bool) {
    match mood {
        // Looking at the work.
        Mood::Working | Mood::Thinking => (-3.5, 7.5, 12., false),
        Mood::Asking => (0., 9., 16., false),
        Mood::Paused | Mood::Stopped | Mood::Error => (0., 9., 4.5, false),
        Mood::Done => (0., 0., 0., true),
        Mood::Idle | Mood::Listening | Mood::Editing => (0., 7.5, 14.5, false),
    }
}

/// Draw it with its middle at `at`. `look` moves the eyes, in hundredths of
/// its width.
pub fn paint(
    pixels: &mut Pixmap,
    face: u8,
    at: (f32, f32),
    width: f32,
    mood: Mood,
    blink: bool,
    look: (f32, f32),
) {
    let (shape, colour) = whose(face);
    let colours = &DRAWN.0[colour];
    let k = width / 100.;
    let place = Transform::from_row(k, 0., 0., k, at.0 - 50. * k, at.1 - 50. * k);
    let solid = |[r, g, b]: [u8; 3]| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        paint
    };
    for part in &shape.parts {
        let Some(path) = path(&part.steps) else {
            continue;
        };
        let mut paint = solid(darker(&colours.deep));
        if !part.shade {
            let stop = |at: f32, text: &str| {
                let [r, g, b] = rgb(text);
                GradientStop::new(at, tiny_skia::Color::from_rgba8(r, g, b, 255))
            };
            if let Some(light) = LinearGradient::new(
                Point::from_xy(LIGHT[0], LIGHT[1]),
                Point::from_xy(LIGHT[2], LIGHT[3]),
                vec![stop(0., &colours.light), stop(1., &colours.deep)],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = light;
            }
        }
        pixels.fill_path(&path, &paint, FillRule::Winding, place, None);
        if part.thick > 0. {
            pixels.stroke_path(&path, &paint, &pen(part.thick), place, None);
        }
    }
    let ink = solid(if colours.dark_eyes {
        rgb(DARK)
    } else {
        [255; 3]
    });
    let [left, right, down] = shape.eyes;
    let (aside, wide, high, smiles) = eyes(mood);
    let high = if blink { 2.5 } else { high };
    for x in [left, right] {
        let (x, y) = (x + aside + look.0, down + look.1);
        if smiles {
            if let Some(path) = path(&smile(x, y)) {
                pixels.stroke_path(&path, &ink, &pen(4.5), place, None);
            }
        } else if let Some(path) = round(x - wide / 2., y - high / 2., wide, high, wide / 2.) {
            pixels.fill_path(&path, &ink, FillRule::Winding, place, None);
        }
    }
}

fn pen(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn smile(x: f32, y: f32) -> [Step; 2] {
    [
        Step::Move(x - 6.5, y + 3.),
        Step::Quad([x, y - 7., x + 6.5, y + 3.]),
    ]
}

fn path(steps: &[Step]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for step in steps {
        match *step {
            Step::Move(x, y) => path.move_to(x, y),
            Step::Line(x, y) => path.line_to(x, y),
            Step::Quad([a, b, x, y]) => path.quad_to(a, b, x, y),
            Step::Cubic([a, b, c, d, x, y]) => path.cubic_to(a, b, c, d, x, y),
            Step::Close => path.close(),
            Step::Circle([x, y, rx, ry]) => {
                path.push_oval(tiny_skia::Rect::from_xywh(
                    x - rx,
                    y - ry,
                    2. * rx,
                    2. * ry,
                )?);
            }
            Step::Box([x, y, w, h, r]) => path.push_path(&round(x, y, w, h, r)?),
        }
    }
    path.finish()
}

/// The same as a picture for the page. It is sharp at any size, and blinks by
/// itself where the system allows movement.
pub fn svg(face: u8, mood: Mood) -> String {
    let (shape, colour) = whose(face);
    let colours = &DRAWN.0[colour];
    let [x1, y1, x2, y2] = LIGHT;
    let [r, g, b] = darker(&colours.deep);
    let mut all = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\"><style>\
         @media (prefers-reduced-motion: no-preference) {{ \
         .e {{ animation: b {}s infinite; transform-box: fill-box; transform-origin: center }} \
         .w {{ animation: w 1.2s infinite }} }} \
         @keyframes b {{ 0%, 95%, 100% {{ transform: none }} 97.5% {{ transform: scaleY(.15) }} }} \
         @keyframes w {{ 0%, 60%, 100% {{ transform: none }} 30% {{ transform: translateY(-5px) }} }}\
         </style><defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" \
         x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\"><stop stop-color=\"{}\"/>\
         <stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs>",
        // Not all at once.
        4.6 + f32::from(face % 7) * 0.5,
        colours.light,
        colours.deep
    );
    for part in &shape.parts {
        let paint = if part.shade {
            format!("rgb({r},{g},{b})")
        } else {
            "url(#g)".into()
        };
        let thick = if part.thick > 0. {
            format!(
                " stroke=\"{paint}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
                part.thick
            )
        } else {
            String::new()
        };
        let _ = write!(
            all,
            "<path fill=\"{paint}\"{thick} d=\"{}\"/>",
            line(&part.steps)
        );
    }
    let ink = if colours.dark_eyes { DARK } else { "#fff" };
    let [left, right, down] = shape.eyes;
    let (aside, wide, high, smiles) = eyes(mood);
    all.push_str("<g class=\"e\">");
    for x in [left + aside, right + aside] {
        let _ = if smiles {
            write!(
                all,
                "<path fill=\"none\" stroke=\"{ink}\" stroke-width=\"4.5\" \
                 stroke-linecap=\"round\" d=\"{}\"/>",
                line(&smile(x, down))
            )
        } else {
            write!(
                all,
                "<path fill=\"{ink}\" d=\"{}\"/>",
                line(&[Step::Box([
                    x - wide / 2.,
                    down - high / 2.,
                    wide,
                    high,
                    wide.min(high) / 2.
                ])])
            )
        };
    }
    all.push_str("</g>");
    match mood {
        Mood::Working | Mood::Thinking => {
            for (at, x) in [70., 82., 94.].into_iter().enumerate() {
                let _ = write!(
                    all,
                    "<circle class=\"w\" style=\"animation-delay:{}ms\" cx=\"{x}\" cy=\"92\" r=\"4.5\" fill=\"{BLUE}\"/>",
                    at * 160
                );
            }
        }
        Mood::Asking => {
            let _ = write!(
                all,
                "<circle cx=\"84\" cy=\"84\" r=\"13\" fill=\"{AMBER}\"/><path d=\"M84 77v8M84 91v.1\" \
                 stroke=\"#fff\" stroke-width=\"4\" stroke-linecap=\"round\"/>"
            );
        }
        _ => {}
    }
    all.push_str("</svg>");
    all
}

fn line(steps: &[Step]) -> String {
    let mut all = String::new();
    for step in steps {
        let _ = match *step {
            Step::Move(x, y) => write!(all, "M{x} {y}"),
            Step::Line(x, y) => write!(all, "L{x} {y}"),
            Step::Quad([a, b, x, y]) => write!(all, "Q{a} {b} {x} {y}"),
            Step::Cubic([a, b, c, d, x, y]) => write!(all, "C{a} {b} {c} {d} {x} {y}"),
            Step::Close => write!(all, "Z"),
            Step::Circle([x, y, rx, ry]) => write!(
                all,
                "M{} {y}a{rx} {ry} 0 1 1 {} 0a{rx} {ry} 0 1 1 {} 0Z",
                x - rx,
                2. * rx,
                -2. * rx
            ),
            Step::Box([x, y, w, h, r]) => write!(
                all,
                "M{} {y}h{}a{r} {r} 0 0 1 {r} {r}v{}a{r} {r} 0 0 1 -{r} {r}h{}a{r} {r} 0 0 1 -{r} -{r}v{}a{r} {r} 0 0 1 {r} -{r}Z",
                x + r,
                w - 2. * r,
                h - 2. * r,
                2. * r - w,
                2. * r - h
            ),
        };
    }
    all
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn drawn(face: u8, mood: Mood) -> Pixmap {
        let mut pixels = Pixmap::new(88, 88).unwrap();
        paint(&mut pixels, face, (44., 44.), 88., mood, false, (0., 0.));
        pixels
    }

    #[test]
    fn no_two_faces_are_alike() {
        let (colours, shapes) = &*DRAWN;
        assert_eq!((colours.len(), shapes.len()), (12, 18));
        let all: BTreeSet<Vec<u8>> = (0..DESIGNER + 6)
            .map(|face| drawn(face, Mood::Idle).data().to_vec())
            .collect();
        assert_eq!(all.len(), usize::from(DESIGNER) + 6);
        let pages: BTreeSet<String> = (0..FACES).map(|face| svg(face, Mood::Idle)).collect();
        assert_eq!(pages.len(), usize::from(FACES));
        // The first twelve differ in shape and in colour.
        let twelve: BTreeSet<usize> = (0..12).map(colour).collect();
        assert_eq!(twelve.len(), 12);
        for face in [DESIGNER, expert(0), expert(99), u8::MAX] {
            assert!(svg(face, Mood::Idle).ends_with("</svg>"));
        }
    }

    #[test]
    fn a_new_one_gets_a_face_nobody_has() {
        assert_eq!(free(&[]), 0);
        assert_eq!(free(&[0, 1, 3]), 2);
        let first: Vec<u8> = (0..12).collect();
        assert_eq!(free(&first), 12);
        assert_ne!(colour(12), colour(0));
    }

    #[test]
    fn the_eyes_are_on_the_face_and_say_what_it_does() {
        for face in 0..DESIGNER + 6 {
            let (shape, _) = whose(face);
            let bare = drawn(face, Mood::Idle);
            let [left, right, down] = shape.eyes;
            assert!(left < right);
            for x in [left - 6., right + 6.] {
                // Beside each eye is still the face.
                let at = bare.pixel((x * 0.88) as u32, (down * 0.88) as u32);
                assert_eq!(at.unwrap().alpha(), 255, "{face}");
            }
            for mood in [Mood::Working, Mood::Asking, Mood::Done, Mood::Paused] {
                assert_ne!(drawn(face, mood).data(), bare.data(), "{face} {mood:?}");
            }
        }
    }
}
