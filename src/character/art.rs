//! Mikuda's body: a glowing cloud behind a glossy head, shaded pixel by pixel so
//! it stays sharp at any size. The eyes are drawn on top, so they can move.
//!
//! Lengths here are in the units of a cloud 1400 wide, measured from the
//! reference picture.
use std::{cell::RefCell, rc::Rc};

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};

/// The cloud's width in the units used here.
pub const BOX: f32 = 1400.;
/// Room round the cloud for its shadow.
const MARGIN: f32 = 80.;
const CENTRE: (f32, f32) = (698., 702.);
/// Each lobe is the circle through two creases and its outermost point.
const LOBES: [[(f32, f32); 3]; 6] = [
    [(268., 269.), (608., 7.), (855., 107.)],
    [(855., 107.), (1163., 197.), (1285., 545.)],
    [(1285., 545.), (1395., 792.), (1123., 1129.)],
    [(1123., 1129.), (808., 1396.), (543., 1289.)],
    [(543., 1289.), (193., 1197.), (113., 857.)],
    [(113., 857.), (5., 597.), (268., 269.)],
];
const HEAD: (f32, f32) = (700., 702.);
const HEAD_RADIUS: f32 = 308.;
/// The ears, from the middle of the head.
const EARS: [(f32, f32); 2] = [(-396., 17.), (396., 17.)];
const EAR_HALF: (f32, f32) = (55., 119.);

type Rgb = [f32; 3];

/// What the cloud is coloured for. Blue unless something needs saying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Blue,
    Amber,
    Red,
    Green,
    Grey,
}

impl Tint {
    /// Swap the blue for this colour, keeping what is white white.
    fn apply(self, color: Rgb) -> Rgb {
        let to: Rgb = match self {
            Self::Blue => return color,
            Self::Amber => [255., 176., 32.],
            Self::Red => [255., 84., 112.],
            Self::Green => [46., 208., 130.],
            Self::Grey => [140., 148., 162.],
        };
        let strength = ((255. - color[0]) / 225.).clamp(0., 1.);
        mix([255.; 3], to, strength)
    }
}

/// Whose head is on the cloud.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Head {
    #[default]
    Mikuda,
    /// The designer's: a soft triangle, as an artist's set square.
    Designer,
    /// An expert under the Head of Design: the same shape, in the colour of
    /// its app (see `skills::EXPERTS`).
    Expert(u8),
}

/// Each expert's colours: light at the top, deeper below, and the edge.
const EXPERT_COLOURS: [[Rgb; 3]; 5] = [
    [[72., 178., 255.], [24., 104., 230.], [12., 60., 170.]],
    [[190., 120., 255.], [130., 64., 235.], [86., 30., 180.]],
    [[255., 186., 64.], [246., 120., 20.], [196., 76., 10.]],
    [[64., 222., 214.], [10., 160., 190.], [6., 104., 140.]],
    [[150., 220., 120.], [56., 170., 100.], [24., 116., 70.]],
];

pub struct Layers {
    pub cloud: Pixmap,
    /// The head and ears, the same size as the cloud and in the same place.
    pub head: Pixmap,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How strongly a spot of radius `r` at (cx, cy) colours (x, y).
fn spot(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (-((x - cx).powi(2) + (y - cy).powi(2)) / (r * r)).exp()
}

fn circle([a, b, c]: [(f32, f32); 3]) -> (f32, f32, f32) {
    let square = |p: (f32, f32)| p.0 * p.0 + p.1 * p.1;
    let d = 2. * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    let x = (square(a) * (b.1 - c.1) + square(b) * (c.1 - a.1) + square(c) * (a.1 - b.1)) / d;
    let y = (square(a) * (c.0 - b.0) + square(b) * (a.0 - c.0) + square(c) * (b.0 - a.0)) / d;
    (x, y, (a.0 - x).hypot(a.1 - y))
}

/// How far inside the cloud a point is. Negative outside.
fn depth(lobes: &[(f32, f32, f32); 6], x: f32, y: f32) -> f32 {
    let middle = 500. - (x - CENTRE.0).hypot(y - CENTRE.1);
    lobes
        .iter()
        .map(|&(cx, cy, r)| r - (x - cx).hypot(y - cy))
        .fold(middle, f32::max)
}

/// The depth with the creases between lobes rounded off.
fn softened(lobes: &[(f32, f32, f32); 6], x: f32, y: f32) -> f32 {
    const ROUND: f32 = 55.;
    let middle = 500. - (x - CENTRE.0).hypot(y - CENTRE.1);
    let sum: f32 = lobes
        .iter()
        .map(|&(cx, cy, r)| r - (x - cx).hypot(y - cy))
        .chain([middle])
        .map(|d| (d / ROUND).exp())
        .sum();
    ROUND * sum.ln()
}

/// `soft_d` is the depth with the creases rounded off, for the glow.
fn cloud_color(x: f32, y: f32, d: f32, soft_d: f32, tint: Tint) -> Rgb {
    let mut fill = [14., 164., 255.];
    for (cx, cy, r, color, strength) in [
        (330., 420., 380., [96., 206., 255.], 1.),
        (760., 220., 340., [58., 190., 255.], 0.9),
        (1010., 450., 330., [6., 180., 255.], 0.8),
        (560., 560., 300., [0., 146., 250.], 0.8),
        (420., 960., 300., [0., 110., 230.], 0.9),
        (700., 1190., 400., [24., 112., 244.], 0.9),
        (780., 1040., 210., [34., 50., 200.], 0.9),
        (1200., 1010., 300., [76., 180., 255.], 0.8),
    ] {
        fill = mix(fill, color, spot(x, y, cx, cy, r) * strength);
    }
    let white = [176., 232., 255.];
    // The soft white glow inside the edge.
    let glow = mix(white, fill, smooth(40., 165., soft_d));
    // A bluer line where the glow meets the rim.
    let edge = mix([60., 158., 255.], glow, smooth(20., 52., d));
    let left = smooth(0., 560., CENTRE.0 - x) * smooth(-500., 100., y - CENTRE.1);
    let rim = mix([140., 190., 248.], [44., 96., 200.], left);
    tint.apply(mix(rim, edge, smooth(14., 24., d)))
}

/// How far inside the rounded square of the head.
fn head_depth(x: f32, y: f32) -> f32 {
    let (dx, dy) = ((x - HEAD.0).abs(), (y - HEAD.1).abs());
    let n = 2.4;
    let f = (dx.powf(n) + dy.powf(n)).powf(1. / n);
    HEAD_RADIUS - f
}

fn ear_depth(x: f32, y: f32) -> f32 {
    EARS.iter()
        .map(|&(ex, ey)| {
            let dx = x - HEAD.0 - ex;
            let dy = (y - HEAD.1 - ey).abs() - (EAR_HALF.1 - EAR_HALF.0);
            EAR_HALF.0 - dx.hypot(dy.max(0.))
        })
        .fold(f32::MIN, f32::max)
}

/// The corners of the designer's head before they are rounded off.
const CORNERS: [(f32, f32); 3] = [(700., 478.), (922., 852.), (478., 852.)];
const CORNER: f32 = 168.;

/// How far inside the designer's soft triangle.
fn triangle_depth(x: f32, y: f32) -> f32 {
    let mut near = f32::MAX;
    let mut inside = f32::MAX;
    for at in 0..3 {
        let (from, to) = (CORNERS[at], CORNERS[(at + 1) % 3]);
        let (ex, ey) = (to.0 - from.0, to.1 - from.1);
        let (px, py) = (x - from.0, y - from.1);
        let along = ((px * ex + py * ey) / (ex * ex + ey * ey)).clamp(0., 1.);
        near = near.min((px - ex * along).hypot(py - ey * along));
        inside = inside.min(ex * py - ey * px);
    }
    CORNER + if inside > 0. { near } else { -near }
}

/// Warm coral for the designer, or an expert's colours, lit from the top
/// left as the cream head is.
fn coral(x: f32, y: f32, d: f32, whose: Head) -> Rgb {
    let [top, low, edge] = match whose {
        Head::Expert(kind) => EXPERT_COLOURS[usize::from(kind).min(EXPERT_COLOURS.len() - 1)],
        _ => [[255., 138., 92.], [240., 74., 98.], [206., 48., 92.]],
    };
    let (u, v) = ((x - 700.) / 390., (y - 715.) / 400.);
    let mut color = mix(top, low, smooth(-0.7, 0.9, v));
    let light = mix(top, [255.; 3], 0.45);
    color = mix(color, light, spot(u, v, -0.2, -0.55, 0.42) * 0.8);
    let side = 1. - smooth(0., 95., d);
    mix(color, edge, side * smooth(-0.5, 1., v) * 0.6)
}

/// Cream with light from the top left and blue light coming back from below.
fn cream(x: f32, y: f32, d: f32, centre: (f32, f32), half: (f32, f32)) -> Rgb {
    let (u, v) = ((x - centre.0) / half.0, (y - centre.1) / half.1);
    let mut color = mix([249., 249., 240.], [216., 217., 204.], smooth(-0.1, 1., v));
    color = mix(color, [255., 255., 251.], spot(u, v, -0.38, -0.5, 0.45));
    // Darker towards the sides, which curve away.
    let side = 1. - smooth(0., half.0 * 0.3, d);
    color = mix(color, [214., 216., 206.], side * 0.55);
    mix(color, [180., 214., 236.], side * smooth(0.1, 0.9, v))
}

/// Paint `shade` (colour and how solid, 0 to 1) over every pixel.
fn shaded(size: u32, k: f32, shade: impl Fn(f32, f32) -> (Rgb, f32)) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(size, size)?;
    let width = size as usize;
    for (i, pixel) in pixels.pixels_mut().iter_mut().enumerate() {
        let x = ((i % width) as f32 + 0.5) / k - MARGIN;
        let y = ((i / width) as f32 + 0.5) / k - MARGIN;
        let (color, alpha) = shade(x, y);
        let a = alpha.clamp(0., 1.);
        let part = |c: f32| (c.clamp(0., 255.) * a) as u8;
        let alpha = (255. * a) as u8;
        if let Some(value) = PremultipliedColorU8::from_rgba(
            part(color[0]).min(alpha),
            part(color[1]).min(alpha),
            part(color[2]).min(alpha),
            alpha,
        ) {
            *pixel = value;
        }
    }
    Some(pixels)
}

/// `over` on `under`, both a colour and how solid it is.
fn over(over: (Rgb, f32), under: (Rgb, f32)) -> (Rgb, f32) {
    let alpha = over.1 + under.1 * (1. - over.1);
    if alpha <= 0. {
        return (over.0, 0.);
    }
    (mix(under.0, over.0, over.1 / alpha), alpha)
}

/// Make both layers for a cloud `width` pixels wide.
fn make(width: f32, tint: Tint, whose: Head) -> Option<Layers> {
    let lobes = LOBES.map(circle);
    let k = width / BOX;
    let size = ((BOX + 2. * MARGIN) * k).ceil() as u32;
    // One pixel, for soft edges.
    let soft = 1. / k;
    let cloud = shaded(size, k, |x, y| {
        let d = depth(&lobes, x, y);
        let solid = (d / soft + 0.5).clamp(0., 1.);
        let glow = softened(&lobes, x, y).max(d);
        let body = (cloud_color(x, y, d.max(0.), glow, tint), solid);
        // A shadow below, so that it stands off the screen.
        let shadow = 0.34 * smooth(-MARGIN, 30., depth(&lobes, x, y - 38.));
        over(body, ([6., 24., 60.], shadow))
    })?;
    if whose != Head::Mikuda {
        let head = shaded(size, k, |x, y| {
            let d = triangle_depth(x, y);
            let cast = smooth(-105., 40., triangle_depth(x, y - 48.));
            let solid = (d / soft + 0.5).clamp(0., 1.);
            over(
                (coral(x, y, d, whose), solid),
                ([0., 52., 140.], 0.46 * cast),
            )
        })?;
        return Some(Layers { cloud, head });
    }
    let head = shaded(size, k, |x, y| {
        let (face, ears) = (head_depth(x, y), ear_depth(x, y));
        let cast = |dy: f32, reach: f32| {
            let y = y - dy;
            smooth(-reach, 40., head_depth(x, y).max(ear_depth(x, y)))
        };
        let shadow = ([0., 80., 186.], 0.46 * cast(48., 105.));
        let d = face.max(ears);
        let color = if face >= ears {
            cream(x, y, d, HEAD, (HEAD_RADIUS, HEAD_RADIUS))
        } else {
            let side = if x < HEAD.0 { EARS[0] } else { EARS[1] };
            cream(x, y, d, (HEAD.0 + side.0, HEAD.1 + side.1), EAR_HALF)
        };
        over((color, (d / soft + 0.5).clamp(0., 1.)), shadow)
    })?;
    Some(Layers { cloud, head })
}

/// The layers, made once for each size and colour.
pub fn layers(width: f32, tint: Tint, whose: Head) -> Option<Rc<Layers>> {
    type Made = Vec<(u32, Tint, Head, Rc<Layers>)>;
    thread_local!(static MADE: RefCell<Made> = const { RefCell::new(Vec::new()) });
    MADE.with_borrow_mut(|made| {
        let key = width.to_bits();
        if let Some((.., found)) = made
            .iter()
            .find(|(w, t, h, _)| (*w, *t, *h) == (key, tint, whose))
        {
            return Some(found.clone());
        }
        let new = Rc::new(make(width, tint, whose)?);
        if made.len() >= 8 {
            made.remove(0);
        }
        made.push((key, tint, whose, new.clone()));
        Some(new)
    })
}

/// Put a layer on `pixels` with its middle at `at`, grown and turned.
pub fn place(pixels: &mut Pixmap, layer: &Pixmap, at: (f32, f32), grow: f32, turn: f32) {
    let half = layer.width() as f32 / 2.;
    let transform = Transform::from_translate(-half, -half)
        .post_scale(grow, grow)
        .post_concat(Transform::from_rotate(turn))
        .post_translate(at.0, at.1);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    pixels.draw_pixmap(0, 0, layer.as_ref(), &paint, transform, None);
}
