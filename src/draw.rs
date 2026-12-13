//! Drawing and GIF output shared by every day's `viz.rs`.
//!
//! A frame is a `Vec<u8>` of palette indices, one per pixel, row by row.

use std::fs::File;
use std::path::Path;

use gif::{DisposalMethod, Encoder, Frame, Repeat};

/// Size of every frame in a GIF, in pixels.
#[derive(Clone, Copy)]
pub struct Screen {
    pub w: usize,
    pub h: usize,
}

impl Screen {
    /// Filled rectangle, cut off at the right and bottom edges.
    pub fn rect(self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        for row in y..(y + h).min(self.h) {
            let start = row * self.w + x.min(self.w);
            let end = row * self.w + (x + w).min(self.w);
            px[start..end].fill(color);
        }
    }

    /// Draw `s` with the 3x5 font at `scale`, top-left at (`x`, `y`). Letters are
    /// drawn as capitals.
    pub fn text(self, px: &mut [u8], x: usize, y: usize, s: &str, color: u8, scale: usize) {
        let char_w = 4 * scale;
        for (n, ch) in s.chars().enumerate() {
            for (r, bits) in glyph(ch.to_ascii_uppercase()).iter().enumerate() {
                for c in 0..3 {
                    if bits & (0b100 >> c) != 0 {
                        self.rect(px, x + n * char_w + c * scale, y + r * scale, scale, scale, color);
                    }
                }
            }
        }
    }
}

/// Pixel width of `s` in the 3x5 font at `scale`.
pub fn text_w(s: &str, scale: usize) -> usize {
    (s.chars().count() * 4 * scale).saturating_sub(scale)
}

/// GIF writer that stores each frame as a delta: only the box of pixels that
/// changed since the previous frame.
pub struct Writer {
    enc: Encoder<File>,
    screen: Screen,
    /// Palette index that no frame draws with. Marks unchanged pixels.
    clear: Option<u8>,
    /// What the viewer currently shows. `None` before the first frame.
    prev: Option<Vec<u8>>,
}

impl Writer {
    /// `palette` is RGB triples. `clear` is a palette index that is never drawn,
    /// if there is one to spare.
    pub fn new(out: &Path, screen: Screen, palette: &[u8], clear: Option<u8>) -> Result<Self, String> {
        let file = File::create(out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
        let mut enc =
            Encoder::new(file, screen.w as u16, screen.h as u16, palette).map_err(|e| e.to_string())?;
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Writer { enc, screen, clear, prev: None })
    }

    /// Show `px` for `delay` hundredths of a second.
    pub fn write(&mut self, px: Vec<u8>, delay: u16) -> Result<(), String> {
        let mut frame = match &self.prev {
            None => Frame::from_indexed_pixels(self.screen.w as u16, self.screen.h as u16, px.clone(), None),
            Some(prev) => self.delta(prev, &px),
        };
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        self.enc.write_frame(&frame).map_err(|e| e.to_string())?;
        self.prev = Some(px);
        Ok(())
    }

    fn delta(&self, prev: &[u8], px: &[u8]) -> Frame<'static> {
        let Screen { w, h } = self.screen;
        let changed = |i: usize| prev[i] != px[i];
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if changed(y * w + x) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        if x0 > x1 {
            // Nothing changed: a 1x1 frame still carries the delay.
            (x0, y0, x1, y1) = (0, 0, 0, 0);
        }
        let cells = || (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| y * w + x));
        let full: Vec<u8> = cells().map(|i| px[i]).collect();
        let sparse = self
            .clear
            .map(|clear| -> Vec<u8> { cells().map(|i| if changed(i) { px[i] } else { clear }).collect() });
        // Leave unchanged pixels transparent, unless that makes the frame busier.
        // When everything moves, the holes only break up the picture and compress worse.
        let edges = |sub: &[u8]| sub.windows(2).filter(|w| w[0] != w[1]).count();
        let (sub, clear) = match sparse {
            Some(sparse) if edges(&sparse) <= edges(&full) => (sparse, self.clear),
            _ => (full, None),
        };
        let mut frame = Frame::from_indexed_pixels((x1 - x0 + 1) as u16, (y1 - y0 + 1) as u16, sub, clear);
        frame.left = x0 as u16;
        frame.top = y0 as u16;
        frame
    }
}

/// 3x5 bitmap glyphs, one row per entry, high bit on the left.
fn glyph(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b110, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '*' => [0b000, 0b101, 0b010, 0b101, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '<' => [0b001, 0b010, 0b100, 0b010, 0b001],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        '>' => [0b100, 0b010, 0b001, 0b010, 0b100],
        '?' => [0b111, 0b001, 0b010, 0b000, 0b010],
        '\u{2192}' => [0b010, 0b001, 0b111, 0b001, 0b010],
        '|' => [0b010, 0b010, 0b010, 0b010, 0b010],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Screen = Screen { w: 8, h: 6 };

    #[test]
    fn rect_is_cut_off_at_the_edges() {
        let mut px = vec![0; 48];
        SCREEN.rect(&mut px, 6, 5, 9, 9, 1);
        SCREEN.rect(&mut px, 20, 20, 1, 1, 1);
        assert_eq!(px.iter().filter(|&&p| p == 1).count(), 2);
        assert_eq!(px[46..], [1, 1]);
    }

    #[test]
    fn text_width_has_no_trailing_gap() {
        assert_eq!(text_w("", 3), 0);
        assert_eq!(text_w("A", 3), 9);
        assert_eq!(text_w("AB", 2), 14);
    }

    /// Frames written as deltas play back as the frames that were drawn.
    #[test]
    fn frames_play_back_as_drawn() {
        let noisy: Vec<u8> = (0..48).map(|i| (i % 3) as u8).collect();
        let mut dot = noisy.clone();
        dot[20] = 0;
        let frames = [vec![0; 48], noisy, dot.clone(), dot, vec![2; 48]];
        for (name, clear) in [("clear", Some(3)), ("none", None)] {
            let out = std::env::temp_dir().join(format!("aoc2026-draw-{name}.gif"));
            let mut writer = Writer::new(&out, SCREEN, &[0; 12], clear).unwrap();
            for px in &frames {
                writer.write(px.clone(), 5).unwrap();
            }
            drop(writer);

            let mut reader = gif::DecodeOptions::new().read_info(File::open(&out).unwrap()).unwrap();
            let mut shown = vec![0; 48];
            for want in &frames {
                let frame = reader.read_next_frame().unwrap().unwrap();
                assert_eq!(frame.delay, 5);
                for (i, &p) in frame.buffer.iter().enumerate() {
                    let (x, y) = (i % frame.width as usize, i / frame.width as usize);
                    if Some(p) != frame.transparent {
                        shown[(frame.top as usize + y) * SCREEN.w + frame.left as usize + x] = p;
                    }
                }
                assert_eq!(&shown, want);
            }
            assert!(reader.read_next_frame().unwrap().is_none());
            let _ = std::fs::remove_file(&out);
        }
    }
}
