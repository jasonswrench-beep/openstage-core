//! The pictures behind the words of a slide, made small: what matters is how light and how dark they are there.

use crate::contrast::{luminance, Rgb};
use crate::zip::Zip;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Pictures larger than this, in pixels, are not read.
const MOST: u64 = 60_000_000;
/// How many squares a picture is divided into, across and down.
const GRID: usize = 96;

/// A picture as a grid of squares, each in the middle colour of the part of the picture it stands for.
#[derive(Debug)]
pub(crate) struct Grid {
    wide: usize,
    high: usize,
    squares: Vec<Rgb>,
}

impl Grid {
    /// From rows of pixels of `n` bytes each. `None` when part of it can be seen through.
    fn of(pixels: &[u8], w: usize, h: usize, n: usize) -> Option<Grid> {
        if w == 0 || h == 0 || pixels.len() < w * h * n {
            return None;
        }
        let (wide, high) = (w.min(GRID), h.min(GRID));
        let mut sums = vec![[0u64; 4]; wide * high];
        for (y, row) in pixels.chunks_exact(w * n).take(h).enumerate() {
            let line = y * high / h * wide;
            for (x, p) in row.chunks_exact(n).enumerate() {
                if (n == 2 || n == 4) && p[n - 1] < 250 {
                    return None;
                }
                let rgb = if n < 3 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
                let s = &mut sums[line + x * wide / w];
                (0..3).for_each(|i| s[i] += rgb[i] as u64);
                s[3] += 1;
            }
        }
        Some(Grid { wide, high, squares: sums.iter().map(|s| std::array::from_fn(|i| (s[i] / s[3].max(1)) as u8)).collect() })
    }

    fn read(bytes: &[u8]) -> Option<Grid> {
        if bytes.starts_with(&[0xFF, 0xD8]) {
            let options = zune_jpeg::zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::RGB);
            let mut d = zune_jpeg::JpegDecoder::new_with_options(zune_jpeg::zune_core::bytestream::ZCursor::new(bytes), options);
            d.decode_headers().ok()?;
            let (w, h) = d.dimensions()?;
            if w as u64 * h as u64 > MOST {
                return None;
            }
            return Grid::of(&d.decode().ok()?, w, h, 3);
        }
        if !bytes.starts_with(b"\x89PNG") {
            return None;
        }
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = d.read_info().ok()?;
        if r.info().width as u64 * r.info().height as u64 > MOST {
            return None;
        }
        let mut out = vec![0; r.output_buffer_size()?];
        let frame = r.next_frame(&mut out).ok()?;
        Grid::of(&out, frame.width as usize, frame.height as usize, frame.color_type.samples())
    }

    /// The darkest and the lightest colour of a part of the picture (left, top, right, bottom, from 0 to 1), but for the
    /// tenth of it that is darker and the tenth that is lighter.
    pub(crate) fn ends(&self, part: [f64; 4], change: impl Fn(Rgb) -> Rgb) -> Option<(Rgb, Rgb)> {
        let span = |from: f64, to: f64, n: usize| {
            let first = (from.clamp(0.0, 1.0) * n as f64).floor() as usize;
            let last = (to.clamp(0.0, 1.0) * n as f64).ceil() as usize;
            first.min(n - 1)..last.clamp(first.min(n - 1) + 1, n)
        };
        let mut all: Vec<Rgb> = span(part[1], part[3], self.high).flat_map(|y| span(part[0], part[2], self.wide).map(move |x| self.squares[y * self.wide + x])).map(change).collect();
        all.sort_by(|a, b| luminance(*a).total_cmp(&luminance(*b)));
        let skip = all.len() / 10;
        Some((*all.get(skip)?, *all.get(all.len() - 1 - skip)?))
    }
}

/// The pictures of one file, each read once.
pub(crate) struct Pictures<'z> {
    zip: &'z Zip<'z>,
    read: RefCell<BTreeMap<String, Option<Rc<Grid>>>>,
}

impl<'z> Pictures<'z> {
    pub(crate) fn of(zip: &'z Zip<'z>) -> Pictures<'z> {
        Pictures { zip, read: RefCell::default() }
    }

    pub(crate) fn zip(&self) -> &'z Zip<'z> {
        self.zip
    }

    pub(crate) fn get(&self, path: &str) -> Option<Rc<Grid>> {
        if let Some(known) = self.read.borrow().get(path) {
            return known.clone();
        }
        let grid = self.zip.read(path).ok().and_then(|b| Grid::read(&b)).map(Rc::new);
        self.read.borrow_mut().insert(path.to_string(), grid.clone());
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_a_part_of_a_picture() {
        // Black on the left half, light grey on the right, and one white pixel.
        let mut pixels: Vec<u8> = (0..40 * 40).flat_map(|i| if i % 40 < 20 { [0; 3] } else { [200; 3] }).collect();
        pixels[39 * 3..40 * 3].fill(255);
        let g = Grid::of(&pixels, 40, 40, 3).unwrap();
        assert_eq!(g.ends([0.5, 0.0, 1.0, 1.0], |c| c), Some(([200; 3], [200; 3])));
        assert_eq!(g.ends([0.0, 0.0, 1.0, 1.0], |c| c), Some(([0; 3], [200; 3])));
        assert!(Grid::of(&[0, 0, 0, 100], 1, 1, 4).is_none(), "it can be seen through");
        assert!(Grid::read(b"GIF89a").is_none());
    }
}
