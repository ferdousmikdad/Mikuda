//! Screenshots made smaller for a brain, as JPEG.

use jpeg_encoder::{ColorType, Encoder};

use crate::screen::Picture;

const QUALITY: u8 = 85;

/// The size that fits in `longest` with the same shape. Never bigger.
pub fn smaller(width: usize, height: usize, longest: usize) -> (usize, usize) {
    let long = width.max(height).max(1);
    if long <= longest {
        return (width, height);
    }
    let fit = |side: usize| ((side * longest + long / 2) / long).max(1);
    (fit(width), fit(height))
}

/// Make it fit in `longest`, averaging so that small text stays readable.
/// The screen's blue comes first; `None` if the picture is too big for JPEG.
pub fn shrink(picture: &Picture, longest: u32) -> Option<Vec<u8>> {
    shrink_as(picture, longest, QUALITY)
}

/// The same with another quality, up to 100.
pub fn shrink_as(picture: &Picture, longest: u32, quality: u8) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (w, h) = averaged(picture, longest, |[blue, green, red]| {
        out.extend([blue, green, red]);
    });
    let mut file = Vec::new();
    Encoder::new(&mut file, quality)
        .encode(&out, w.try_into().ok()?, h.try_into().ok()?, ColorType::Bgr)
        .ok()?;
    Some(file)
}

/// The same as a picture. One that fits already stays as it is.
pub fn resize(picture: &Picture, longest: u32) -> Picture {
    let mut pixels = Vec::new();
    let (w, h) = averaged(picture, longest, |[blue, green, red]| {
        pixels.extend([blue, green, red, 255]);
    });
    Picture {
        width: w as i32,
        height: h as i32,
        pixels,
        covered: Vec::new(),
    }
}

/// A picture that has its size already, as JPEG.
pub fn file(picture: &Picture, quality: u8) -> Option<Vec<u8>> {
    let (w, h) = (
        picture.width.try_into().ok()?,
        picture.height.try_into().ok()?,
    );
    let mut file = Vec::new();
    Encoder::new(&mut file, quality)
        .encode(&picture.pixels, w, h, ColorType::Bgra)
        .ok()?;
    Some(file)
}

fn averaged(picture: &Picture, longest: u32, mut out: impl FnMut([u8; 3])) -> (usize, usize) {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let (w, h) = smaller(width, height, longest.max(1) as usize);
    for y in 0..h {
        let (top, bottom) = (y * height / h, ((y + 1) * height).div_ceil(h));
        for x in 0..w {
            let (left, right) = (x * width / w, ((x + 1) * width).div_ceil(w));
            let mut sum = [0_u32; 3];
            for row in top..bottom {
                let line = &picture.pixels[(row * width + left) * 4..(row * width + right) * 4];
                for pixel in line.as_chunks::<4>().0 {
                    for (sum, part) in sum.iter_mut().zip(pixel) {
                        *sum += u32::from(*part);
                    }
                }
            }
            let count = ((bottom - top) * (right - left)) as u32;
            out(sum.map(|sum| (sum / count) as u8));
        }
    }
    (w, h)
}

/// A picture back from its file. `None` if it cannot be read.
pub fn open(file: &[u8]) -> Option<Picture> {
    let read = image::load_from_memory(file).ok()?.to_rgba8();
    Some(Picture {
        width: read.width().try_into().ok()?,
        height: read.height().try_into().ok()?,
        pixels: read.into_raw(),
        covered: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_and_keeps_its_shape_and_never_grows() {
        assert_eq!(smaller(3840, 2160, 1024), (1024, 576));
        assert_eq!(smaller(1080, 1920, 512), (288, 512));
        assert_eq!(smaller(800, 600, 1024), (800, 600));
        let file = shrink(&Picture::plain(300, 200, 90), 100).unwrap();
        assert_eq!(file[..3], [0xFF, 0xD8, 0xFF]);
    }
}
