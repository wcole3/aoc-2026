//! Day 2 visualization: two walks around the colour wheel, side by side in time.
//!
//! Top panel walks the input in its given order (part 1). Bottom panel walks the
//! same colours in part 2's sorted order. Each step adds one column to the strip:
//! its colour is the colour stepped to, its height is the step's cost (1 to 6).
//! The wheel on the left shows where the walker currently stands.

use std::f64::consts::PI;
use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{COSTS, get_index};

const BG: u8 = 0;
const GRID: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const PROGRESS: u8 = 4;
const ACCENT: u8 = 5;
/// Palette index of colour `k` (0 = red .. 5 = violet) is `HUE + k`.
const HUE: u8 = 6;

#[rustfmt::skip]
const PALETTE: [u8; 48] = [
    0x10, 0x14, 0x18, // BG
    0x2a, 0x31, 0x3a, // GRID
    0xe6, 0xed, 0xf3, // TEXT
    0x5b, 0x6b, 0x7d, // MUTED
    0x60, 0xa5, 0xfa, // PROGRESS
    0xff, 0xd5, 0x4a, // ACCENT
    0xef, 0x44, 0x44, // red
    0xf9, 0x8a, 0x2c, // orange
    0xfa, 0xd7, 0x3c, // yellow
    0x4a, 0xde, 0x80, // green
    0x3b, 0x82, 0xf6, // blue
    0xa8, 0x55, 0xf7, // violet
    0x10, 0x14, 0x18, // padding up to 16 entries
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
];

const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const FONT_SCALE: usize = 3;
/// Height of the "P1 1234" line above each panel.
const LABEL_H: usize = 24;
const PANEL_GAP: usize = 14;
/// Square box the wheel is drawn in.
const WHEEL_BOX: usize = 84;
const WHEEL_R: f64 = 30.0;
const NODE_R: i64 = 7;
const RING_R: i64 = 10;
/// Target strip width. Real input wraps onto several rows.
const STRIP_W: usize = 640;
/// Pixels per unit of step cost.
const UNIT: usize = 3;
const MAX_COST: usize = 6;
const ROW_GAP: usize = 6;
/// Animation frames spent walking (before the hold frame).
const WALK_FRAMES: usize = 120;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let text = input.trim();
    if let Some(bad) = text.chars().find(|c| !"roygbv".contains(*c)) {
        return Err(format!("bad colour {bad:?}: expected only r, o, y, g, b, v"));
    }
    if text.is_empty() {
        return Err("empty input".into());
    }

    let given: Vec<usize> = text.chars().map(get_index).collect();
    // Same order as part 2: by descending cost of stepping to the colour from red.
    let mut sorted = given.clone();
    sorted.sort_by_key(|&k| -COSTS[k][0]);
    let walks = [Walk::new(given), Walk::new(sorted)];
    let n = walks[0].steps.len();

    let canvas = Canvas::new(n);
    let file = File::create(out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
    let mut enc = Encoder::new(file, canvas.w as u16, canvas.h as u16, &PALETTE)
        .map_err(|e| e.to_string())?;
    enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;

    // Walking phase: both walks advance by the same number of steps per frame.
    let batch = n.div_ceil(WALK_FRAMES);
    let mut done = 0;
    while done < n {
        done = (done + batch).min(n);
        let mut px = canvas.blank();
        for (p, walk) in walks.iter().enumerate() {
            canvas.panel(&mut px, p, walk, done, TEXT, done < n);
        }
        canvas.progress(&mut px, done, n);
        canvas.text(&mut px, MARGIN, canvas.header_y(), &format!("{done}/{n}"), TEXT);
        write(&mut enc, &canvas, px, 4)?;
    }

    // Hold on the finished walks with both totals highlighted.
    let mut px = canvas.blank();
    for (p, walk) in walks.iter().enumerate() {
        canvas.panel(&mut px, p, walk, n, ACCENT, false);
    }
    canvas.progress(&mut px, n, n);
    canvas.text(&mut px, MARGIN, canvas.header_y(), &format!("{n}/{n}"), TEXT);
    write(&mut enc, &canvas, px, 400)
}

fn write(enc: &mut Encoder<File>, c: &Canvas, px: Vec<u8>, delay: u16) -> Result<(), String> {
    let mut frame = Frame::from_indexed_pixels(c.w as u16, c.h as u16, px, None);
    frame.delay = delay;
    frame.dispose = DisposalMethod::Keep;
    enc.write_frame(&frame).map_err(|e| e.to_string())
}

/// One walk around the wheel, starting on red like `get_cost`.
struct Walk {
    /// Colour index stepped to at each step.
    steps: Vec<usize>,
    /// Cost of each step.
    costs: Vec<usize>,
    /// Running total after each step.
    totals: Vec<i32>,
}

impl Walk {
    fn new(steps: Vec<usize>) -> Self {
        let mut current = 0;
        let mut total = 0;
        let mut costs = Vec::with_capacity(steps.len());
        let mut totals = Vec::with_capacity(steps.len());
        for &next in &steps {
            let cost = COSTS[next][current];
            total += cost;
            costs.push(cost as usize);
            totals.push(total);
            current = next;
        }
        Walk { steps, costs, totals }
    }
}

/// Layout and drawing for one frame.
struct Canvas {
    w: usize,
    h: usize,
    col_w: usize,
    per_row: usize,
    rows: usize,
    strip_left: usize,
    /// Height of a panel below its label.
    body_h: usize,
}

impl Canvas {
    fn new(steps: usize) -> Self {
        let col_w = (STRIP_W / steps).clamp(2, 24);
        let per_row = STRIP_W / col_w;
        let rows = steps.div_ceil(per_row);
        let body_h = (rows * (MAX_COST * UNIT + ROW_GAP)).max(WHEEL_BOX);
        let strip_left = MARGIN + WHEEL_BOX + 12;
        let w = strip_left + per_row * col_w + MARGIN;
        let h = HEADER + 2 * (LABEL_H + body_h) + PANEL_GAP + FOOTER;
        Canvas { w, h, col_w, per_row, rows, strip_left, body_h }
    }

    fn header_y(&self) -> usize {
        (HEADER - 5 * FONT_SCALE) / 2
    }

    /// y of the top of panel `p`'s label line.
    fn panel_top(&self, p: usize) -> usize {
        HEADER + p * (LABEL_H + self.body_h + PANEL_GAP)
    }

    /// y of strip row `r`'s baseline (cost 0) in a panel whose body starts at `top`.
    fn row_base(&self, top: usize, r: usize) -> usize {
        let used = self.rows * (MAX_COST * UNIT + ROW_GAP) - ROW_GAP;
        let offset = (self.body_h - used) / 2;
        top + offset + r * (MAX_COST * UNIT + ROW_GAP) + MAX_COST * UNIT
    }

    fn blank(&self) -> Vec<u8> {
        let mut px = vec![BG; self.w * self.h];
        let strip_w = self.per_row * self.col_w;
        for p in 0..2 {
            let top = self.panel_top(p) + LABEL_H;
            for r in 0..self.rows {
                let base = self.row_base(top, r);
                // Baseline, plus a dotted line at the maximum cost of 6.
                self.rect(&mut px, self.strip_left, base, strip_w, 1, GRID);
                let ceil = base - MAX_COST * UNIT;
                for x in (self.strip_left..self.strip_left + strip_w).step_by(4) {
                    self.rect(&mut px, x, ceil, 2, 1, GRID);
                }
            }
        }
        px
    }

    /// Draw panel `p` showing the first `done` steps of `walk`.
    fn panel(&self, px: &mut [u8], p: usize, walk: &Walk, done: usize, label: u8, cursor: bool) {
        let top = self.panel_top(p);
        let total = if done == 0 { 0 } else { walk.totals[done - 1] };
        self.text(px, MARGIN, top, &format!("P{} {total}", p + 1), label);

        let body = top + LABEL_H;
        let fill = if self.col_w >= 4 { self.col_w - 1 } else { self.col_w };
        for i in 0..done {
            let (x, base) = self.column(body, i);
            let h = walk.costs[i] * UNIT;
            self.rect(px, x, base - h, fill, h, HUE + walk.steps[i] as u8);
        }
        if cursor && done < walk.steps.len() {
            let (x, base) = self.column(body, done);
            self.rect(px, x, base - MAX_COST * UNIT, 1, MAX_COST * UNIT, TEXT);
        }

        let current = if done == 0 { 0 } else { walk.steps[done - 1] };
        self.wheel(px, body, current);
    }

    /// Left x and baseline y of step `i`'s column.
    fn column(&self, body: usize, i: usize) -> (usize, usize) {
        let x = self.strip_left + (i % self.per_row) * self.col_w;
        (x, self.row_base(body, i / self.per_row))
    }

    /// Six colour nodes in order around a circle, with the current one ringed
    /// and a pointer from the centre to it.
    fn wheel(&self, px: &mut [u8], body: usize, current: usize) {
        let cx = (MARGIN + WHEEL_BOX / 2) as i64;
        let cy = (body + self.body_h / 2) as i64;
        let node = |k: usize| {
            let a = -PI / 2.0 + k as f64 * PI / 3.0;
            (cx + (WHEEL_R * a.cos()).round() as i64, cy + (WHEEL_R * a.sin()).round() as i64)
        };
        for k in 0..6 {
            let (a, b) = (node(k), node((k + 1) % 6));
            self.line(px, a, b, GRID);
        }
        let (nx, ny) = node(current);
        self.line(px, (cx, cy), (nx, ny), MUTED);
        self.disk(px, cx, cy, 2, MUTED);
        self.disk(px, nx, ny, RING_R, TEXT);
        for k in 0..6 {
            let (x, y) = node(k);
            self.disk(px, x, y, NODE_R, HUE + k as u8);
        }
    }

    fn rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        for row in y..(y + h).min(self.h) {
            let start = row * self.w + x.min(self.w);
            let end = row * self.w + (x + w).min(self.w);
            px[start..end].fill(color);
        }
    }

    fn dot(&self, px: &mut [u8], x: i64, y: i64, color: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            px[y as usize * self.w + x as usize] = color;
        }
    }

    fn disk(&self, px: &mut [u8], cx: i64, cy: i64, r: i64, color: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.dot(px, cx + dx, cy + dy, color);
                }
            }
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

    fn progress(&self, px: &mut [u8], done: usize, total: usize) {
        let y = self.h - FOOTER + 8;
        let full = self.w - 2 * MARGIN;
        self.rect(px, MARGIN, y, full, 4, GRID);
        self.rect(px, MARGIN, y, full * done / total, 4, PROGRESS);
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
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    #[test]
    fn renders_example() {
        let out = std::env::temp_dir().join("aoc2026-day02-viz-test.gif");
        render(&example(), &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn walks_match_answers() {
        let input = example();
        let given: Vec<usize> = input.chars().map(get_index).collect();
        let mut sorted = given.clone();
        sorted.sort_by_key(|&k| -COSTS[k][0]);
        let p1 = Walk::new(given).totals.last().copied().unwrap();
        let p2 = Walk::new(sorted).totals.last().copied().unwrap();
        assert_eq!(p1.to_string(), super::super::part1(&input).to_string());
        assert_eq!(p2.to_string(), super::super::part2(&input).to_string());
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day02-viz-bad.gif");
        assert!(render("rox", &out).is_err());
        assert!(render("", &out).is_err());
    }
}
