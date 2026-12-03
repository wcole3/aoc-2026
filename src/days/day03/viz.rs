//! Day 3 visualization: squares appearing between the trees of the grid.
//!
//! The grid's trees are drawn as green dots. First the axis-aligned squares
//! (part 1) are traced in blue, a batch per frame, in the order the solver finds
//! them. Then the tilted squares (part 2) are added in orange on top. The newest
//! batch is drawn bright with its corner trees marked in gold; older squares fade
//! to a dim outline so the overall density stays readable.

use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::TREE;

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const PROGRESS: u8 = 4;
const ACCENT: u8 = 5;
const TREE_C: u8 = 6;
const P1_DIM: u8 = 7;
const P1_NEW: u8 = 8;
const P2_DIM: u8 = 9;
const P2_NEW: u8 = 10;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 15;

#[rustfmt::skip]
const PALETTE: [u8; 48] = [
    0x10, 0x14, 0x18, // BG
    0x2a, 0x31, 0x3a, // FRAME
    0xe6, 0xed, 0xf3, // TEXT
    0x5b, 0x6b, 0x7d, // MUTED
    0x60, 0xa5, 0xfa, // PROGRESS
    0xff, 0xd5, 0x4a, // ACCENT
    0x4a, 0xde, 0x80, // TREE
    0x1e, 0x3a, 0x6a, // P1_DIM
    0x60, 0xa5, 0xfa, // P1_NEW
    0x52, 0x2c, 0x16, // P2_DIM
    0xf9, 0x8a, 0x2c, // P2_NEW
    0x10, 0x14, 0x18, // padding up to 16 entries
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18, // CLEAR
];

const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const FONT_SCALE: usize = 3;
/// Target width of the grid area in pixels.
const GRID_PX: usize = 560;
/// Frames spent adding the axis-aligned squares.
const P1_FRAMES: usize = 60;
/// Frames spent adding the tilted squares.
const P2_FRAMES: usize = 90;

/// A square as its four corners `(row, col)`, in drawing order around the edge.
type Square = [(usize, usize); 4];

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let grid: Vec<Vec<char>> = input.lines().map(|l| l.chars().collect()).collect();
    let n = grid.len();
    if n == 0 {
        return Err("empty input".into());
    }
    if let Some(r) = grid.iter().position(|row| row.len() != n) {
        return Err(format!("row {r} has {} cells, expected {n} (grid must be square)", grid[r].len()));
    }
    if let Some(bad) = grid.iter().flatten().find(|&&c| c != TREE && c != '.') {
        return Err(format!("bad cell {bad:?}: expected only '#' or '.'"));
    }

    let (straight, tilted) = squares(&grid);
    let total = straight.len() + tilted.len();

    let canvas = Canvas::new(n);
    let mut enc = Writer::new(out, &canvas)?;

    // Persistent layer of dim outlines for every square already shown.
    let mut layer = canvas.blank();
    let mut shown = 0;

    // Opening frame: just the trees.
    let mut px = layer.clone();
    canvas.trees(&mut px, &grid);
    canvas.header(&mut px, 0, 0, Phase::One);
    canvas.progress(&mut px, 0, total);
    enc.write(px, 100)?;

    let phases = [
        (&straight, P1_FRAMES, P1_DIM, P1_NEW, Phase::One),
        (&tilted, P2_FRAMES, P2_DIM, P2_NEW, Phase::Two),
    ];
    for (list, frames, dim, new, phase) in phases {
        if list.is_empty() {
            continue;
        }
        let batch = list.len().div_ceil(frames);
        for chunk in list.chunks(batch) {
            shown += chunk.len();
            let mut px = layer.clone();
            for sq in chunk {
                canvas.outline(&mut px, sq, new);
            }
            canvas.trees(&mut px, &grid);
            for sq in chunk {
                for &(r, c) in sq {
                    canvas.marker(&mut px, r, c);
                }
            }
            let p1 = shown.min(straight.len());
            canvas.header(&mut px, p1, shown, phase);
            canvas.progress(&mut px, shown, total);
            enc.write(px, 5)?;

            for sq in chunk {
                canvas.outline(&mut layer, sq, dim);
            }
        }
        // Pause on the phase result with everything faded.
        let mut px = layer.clone();
        canvas.trees(&mut px, &grid);
        canvas.header(&mut px, straight.len(), shown, phase.done());
        canvas.progress(&mut px, shown, total);
        enc.write(px, if phase == Phase::One { 150 } else { 400 })?;
    }
    Ok(())
}

/// All squares with a tree on every corner, split into axis-aligned (part 1)
/// and tilted (the rest of part 2). Same search and order as `part2`.
fn squares(grid: &[Vec<char>]) -> (Vec<Square>, Vec<Square>) {
    let n = grid.len();
    let tree = |r: usize, c: usize| r < n && c < n && grid[r][c] == TREE;
    let mut straight = Vec::new();
    let mut tilted = Vec::new();
    for i in 0..n {
        for j in 0..n {
            if !tree(i, j) {
                continue;
            }
            // Edge from this corner to the next is (dx, dy) with dx >= 1, dy >= 0,
            // which picks each square exactly once.
            for dx in 1..n {
                for dy in 0..n {
                    let (Some(r3), Some(r4)) = (i.checked_sub(dy), (i + dx).checked_sub(dy)) else {
                        continue;
                    };
                    let c1 = (i, j);
                    let c2 = (i + dx, j + dy);
                    let c4 = (r4, j + dy + dx);
                    let c3 = (r3, j + dx);
                    if [c2, c3, c4].iter().all(|&(r, c)| tree(r, c)) {
                        let sq = [c1, c2, c4, c3];
                        if dy == 0 { straight.push(sq) } else { tilted.push(sq) }
                    }
                }
            }
        }
    }
    (straight, tilted)
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    One,
    Two,
    OneDone,
    TwoDone,
}

impl Phase {
    fn done(self) -> Self {
        match self {
            Phase::One | Phase::OneDone => Phase::OneDone,
            Phase::Two | Phase::TwoDone => Phase::TwoDone,
        }
    }
}

/// GIF writer that stores each frame as a delta: only the box of pixels that
/// changed since the previous frame, with unchanged pixels left transparent.
/// The dense outline layer would otherwise be re-encoded in every frame.
struct Writer {
    enc: Encoder<File>,
    w: usize,
    h: usize,
    /// What the viewer currently shows. `None` before the first frame.
    prev: Option<Vec<u8>>,
}

impl Writer {
    fn new(out: &Path, c: &Canvas) -> Result<Self, String> {
        let file = File::create(out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
        let mut enc =
            Encoder::new(file, c.w as u16, c.h as u16, &PALETTE).map_err(|e| e.to_string())?;
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Writer { enc, w: c.w, h: c.h, prev: None })
    }

    fn write(&mut self, px: Vec<u8>, delay: u16) -> Result<(), String> {
        let mut frame = match &self.prev {
            None => Frame::from_indexed_pixels(self.w as u16, self.h as u16, px.clone(), None),
            Some(prev) => self.delta(prev, &px),
        };
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        self.enc.write_frame(&frame).map_err(|e| e.to_string())?;
        self.prev = Some(px);
        Ok(())
    }

    fn delta(&self, prev: &[u8], px: &[u8]) -> Frame<'static> {
        let changed = |i: usize| prev[i] != px[i];
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if changed(y * self.w + x) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        if x0 > x1 {
            // Nothing changed: a 1x1 transparent frame still carries the delay.
            (x0, y0, x1, y1) = (0, 0, 0, 0);
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut sub = Vec::with_capacity(bw * bh);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = y * self.w + x;
                sub.push(if changed(i) { px[i] } else { CLEAR });
            }
        }
        let mut frame = Frame::from_indexed_pixels(bw as u16, bh as u16, sub, Some(CLEAR));
        frame.left = x0 as u16;
        frame.top = y0 as u16;
        frame
    }
}

/// Layout and drawing for one frame.
struct Canvas {
    w: usize,
    h: usize,
    /// Pixel size of one grid cell.
    cell: usize,
    /// Top-left of the grid area.
    left: usize,
    top: usize,
}

impl Canvas {
    fn new(n: usize) -> Self {
        let cell = (GRID_PX / n).clamp(4, 32);
        let side = n * cell;
        let w = side + 2 * MARGIN;
        let h = HEADER + side + 8 + FOOTER;
        Canvas { w, h, cell, left: MARGIN, top: HEADER }
    }

    /// Pixel centre of cell `(r, c)`.
    fn centre(&self, r: usize, c: usize) -> (i64, i64) {
        let x = self.left + c * self.cell + self.cell / 2;
        let y = self.top + r * self.cell + self.cell / 2;
        (x as i64, y as i64)
    }

    fn blank(&self) -> Vec<u8> {
        let mut px = vec![BG; self.w * self.h];
        let side = self.w - 2 * MARGIN;
        // Thin frame around the grid.
        let (l, t) = (self.left - 2, self.top - 2);
        self.rect(&mut px, l, t, side + 4, 1, FRAME);
        self.rect(&mut px, l, t + side + 3, side + 4, 1, FRAME);
        self.rect(&mut px, l, t, 1, side + 4, FRAME);
        self.rect(&mut px, l + side + 3, t, 1, side + 4, FRAME);
        px
    }

    fn trees(&self, px: &mut [u8], grid: &[Vec<char>]) {
        let s = (self.cell / 2).max(2) as i64;
        for (r, row) in grid.iter().enumerate() {
            for (c, &ch) in row.iter().enumerate() {
                if ch == TREE {
                    let (x, y) = self.centre(r, c);
                    self.square(px, x - s / 2, y - s / 2, s, TREE_C);
                }
            }
        }
    }

    /// Gold box around a corner tree of a newly found square.
    fn marker(&self, px: &mut [u8], r: usize, c: usize) {
        let s = (self.cell / 2).max(2) as i64 + 2;
        let (x, y) = self.centre(r, c);
        self.square(px, x - s / 2, y - s / 2, s, ACCENT);
    }

    fn outline(&self, px: &mut [u8], sq: &Square, color: u8) {
        for k in 0..4 {
            let (r0, c0) = sq[k];
            let (r1, c1) = sq[(k + 1) % 4];
            self.line(px, self.centre(r0, c0), self.centre(r1, c1), color);
        }
    }

    /// "P1 n" on the left and "P2 m" on the right. The running count is white,
    /// a finished part is gold, a part not started yet is grey.
    fn header(&self, px: &mut [u8], p1: usize, p2: usize, phase: Phase) {
        let y = (HEADER - 5 * FONT_SCALE) / 2;
        let (c1, c2) = match phase {
            Phase::One => (TEXT, MUTED),
            Phase::OneDone => (ACCENT, MUTED),
            Phase::Two => (ACCENT, TEXT),
            Phase::TwoDone => (ACCENT, ACCENT),
        };
        self.text(px, MARGIN, y, &format!("P1 {p1}"), c1);
        let s2 = format!("P2 {p2}");
        let x2 = self.w - MARGIN - s2.len() * 4 * FONT_SCALE + FONT_SCALE;
        self.text(px, x2, y, &s2, c2);
    }

    fn progress(&self, px: &mut [u8], done: usize, total: usize) {
        let y = self.h - FOOTER + 8;
        let full = self.w - 2 * MARGIN;
        self.rect(px, MARGIN, y, full, 4, FRAME);
        if total > 0 {
            self.rect(px, MARGIN, y, full * done / total, 4, PROGRESS);
        }
    }

    fn rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        for row in y..(y + h).min(self.h) {
            let start = row * self.w + x.min(self.w);
            let end = row * self.w + (x + w).min(self.w);
            px[start..end].fill(color);
        }
    }

    /// Filled `s` x `s` square with top-left at (`x`, `y`), clipped to the canvas.
    fn square(&self, px: &mut [u8], x: i64, y: i64, s: i64, color: u8) {
        for dy in 0..s {
            for dx in 0..s {
                self.dot(px, x + dx, y + dy, color);
            }
        }
    }

    fn dot(&self, px: &mut [u8], x: i64, y: i64, color: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            px[y as usize * self.w + x as usize] = color;
        }
    }

    fn line(&self, px: &mut [u8], (x0, y0): (i64, i64), (x1, y1): (i64, i64), color: u8) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for s in 0..=steps {
            let x = x0 + (x1 - x0) * s / steps;
            let y = y0 + (y1 - y0) * s / steps;
            self.dot(px, x, y, color);
        }
    }

    /// Draw `s` with the 3x5 font, top-left at (`x`, `y`).
    fn text(&self, px: &mut [u8], x: usize, y: usize, s: &str, color: u8) {
        let char_w = 4 * FONT_SCALE;
        for (n, ch) in s.chars().enumerate() {
            for (r, bits) in glyph(ch).iter().enumerate() {
                for c in 0..3 {
                    if bits & (0b100 >> c) != 0 {
                        let gx = x + n * char_w + c * FONT_SCALE;
                        let gy = y + r * FONT_SCALE;
                        self.rect(px, gx, gy, FONT_SCALE, FONT_SCALE, color);
                    }
                }
            }
        }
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
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(s: &str) -> Vec<Vec<char>> {
        s.lines().map(|l| l.chars().collect()).collect()
    }

    #[test]
    fn renders_example() {
        let input = crate::utils::clean(include_str!("example.txt"));
        let out = std::env::temp_dir().join("aoc2026-day03-viz-test.gif");
        render(&input, &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn squares_match_answers() {
        for raw in [include_str!("example.txt"), include_str!("example2.txt")] {
            let input = crate::utils::clean(raw);
            let (straight, tilted) = squares(&grid(&input));
            assert_eq!(straight.len().to_string(), super::super::part1(&input).to_string());
            assert_eq!(
                (straight.len() + tilted.len()).to_string(),
                super::super::part2(&input).to_string()
            );
        }
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day03-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("##\n#", &out).is_err());
        assert!(render("#x\n##", &out).is_err());
    }
}
