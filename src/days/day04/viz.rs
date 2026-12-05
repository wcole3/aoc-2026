//! Day 4 visualization: strings folded onto their shortest repeating period.
//!
//! Part 1 streams the lines in batches. The most recent lines are drawn as rows
//! of colour cells, with gold bars at each period boundary and every wildcard
//! filled with the dim colour it resolves to. Below, a histogram of minimum
//! periods grows as the lines are counted.
//!
//! Part 2 works on all lines joined into one string. A chart shows, for each
//! candidate period, how many characters the scan got through before a conflict.
//! Wrong candidates always survive their first lap, so they trace a low diagonal.
//! The grid under the chart shows the current candidate's slots, with the
//! conflicting slot in gold. At the true period the scan never fails: the grid
//! fills lap by lap and the chart spike climbs to the full string length.

use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::WILD;

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const PROGRESS: u8 = 4;
const ACCENT: u8 = 5;
/// Palette index of colour `k` (r, o, y, g, b, v) is `HUE + k`.
const HUE: u8 = 6;
/// Dim version of colour `k` is `DIM + k`.
const DIM: u8 = 12;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 31;

/// Puzzle letters in palette order.
const LETTERS: [char; 6] = ['r', 'o', 'y', 'g', 'b', 'v'];

#[rustfmt::skip]
const PALETTE: [u8; 96] = [
    0x10, 0x14, 0x18, // BG
    0x2a, 0x31, 0x3a, // FRAME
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
    0x5a, 0x1f, 0x22, // dim red
    0x5c, 0x37, 0x1a, // dim orange
    0x5c, 0x52, 0x1e, // dim yellow
    0x1f, 0x55, 0x36, // dim green
    0x1c, 0x34, 0x5e, // dim blue
    0x40, 0x26, 0x5e, // dim violet
    0x10, 0x14, 0x18, // padding up to 32 entries
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18,
    0x10, 0x14, 0x18, // CLEAR
];

const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BODY_W: usize = 640;
const BODY_H: usize = 352;
const BIG: usize = 3;
const SMALL: usize = 2;

// Part 1 layout.
/// Lines shown per column, and columns of lines.
const ROWS: usize = 8;
const COLS: usize = 2;
const LINE_PITCH: usize = 22;
const CELL1: usize = 16;
/// Cell pitch: one cell plus a 2 px gap where period bars go.
const CELL1_PITCH: usize = CELL1 + 2;
/// Cells drawn per line before clipping.
const LINE_CELLS: usize = 12;
const HIST_TOP: usize = ROWS * LINE_PITCH + 24;
const HIST_BAR_H: usize = 120;

// Part 2 layout.
const CHART_H: usize = 130;
const GRID_TOP: usize = CHART_H + 30;
const GRID_H: usize = BODY_H - GRID_TOP;

const P1_FRAMES: usize = 60;
const SEARCH_FRAMES: usize = 60;
const FOLD_FRAMES: usize = 70;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let lines: Vec<Vec<char>> = input.lines().map(|l| l.chars().collect()).collect();
    if lines.is_empty() || lines.iter().all(|l| l.is_empty()) {
        return Err("empty input".into());
    }
    if let Some(bad) = lines.iter().flatten().find(|&&c| c != WILD && hue(c).is_none()) {
        return Err(format!("bad character {bad:?}: expected one of roygbv or '?'"));
    }

    let canvas = Canvas::new();
    let mut enc = Writer::new(out, &canvas)?;
    let p1 = part1_scene(&canvas, &mut enc, &lines)?;
    let joined: Vec<char> = lines.concat();
    part2_scene(&canvas, &mut enc, &joined, p1)?;
    Ok(())
}

/// Lines folding onto their periods, plus the histogram. Returns the part 1 sum.
fn part1_scene(canvas: &Canvas, enc: &mut Writer, lines: &[Vec<char>]) -> Result<usize, String> {
    let folds: Vec<Fold> = lines.iter().map(|l| Fold::min(l)).collect();
    let max_p = folds.iter().map(|f| f.period).max().unwrap_or(1).max(1);
    let mut hist = vec![0usize; max_p + 1];
    for f in &folds {
        hist[f.period] += 1;
    }
    let hist_max = hist.iter().copied().max().unwrap_or(1).max(1);
    let total: usize = folds.iter().map(|f| f.period).sum();

    let mut counts = vec![0usize; max_p + 1];
    let mut sum = 0;

    let mut px = canvas.blank();
    canvas.histogram(&mut px, &counts, hist_max);
    canvas.header(&mut px, Some((0, TEXT)), None, None);
    enc.write(px, 100)?;

    let batch = lines.len().div_ceil(P1_FRAMES);
    let mut done = 0;
    while done < lines.len() {
        let end = (done + batch).min(lines.len());
        for f in &folds[done..end] {
            counts[f.period] += 1;
            sum += f.period;
        }
        done = end;
        let shown = done.saturating_sub(ROWS * COLS);
        let mut px = canvas.blank();
        for (k, (line, f)) in lines[shown..done].iter().zip(&folds[shown..done]).enumerate() {
            canvas.line_row(&mut px, k, line, f);
        }
        canvas.histogram(&mut px, &counts, hist_max);
        canvas.header(&mut px, Some((sum, TEXT)), None, None);
        canvas.progress(&mut px, done, lines.len());
        enc.write(px, 6)?;
    }

    let mut px = canvas.blank();
    let shown = lines.len().saturating_sub(ROWS * COLS);
    for (k, (line, f)) in lines[shown..].iter().zip(&folds[shown..]).enumerate() {
        canvas.line_row(&mut px, k, line, f);
    }
    canvas.histogram(&mut px, &counts, hist_max);
    canvas.header(&mut px, Some((total, ACCENT)), None, None);
    canvas.progress(&mut px, 1, 1);
    enc.write(px, 150)?;
    Ok(total)
}

/// Candidate search on the joined string, then the fold at the true period.
fn part2_scene(canvas: &Canvas, enc: &mut Writer, s: &[char], p1: usize) -> Result<(), String> {
    let n = s.len();
    let answer = Fold::min(s);
    let period = answer.period;
    let grid = Grid::fit(period);
    let chart = Chart { n, period };

    // Persistent chart layer: one bar per failed candidate.
    let mut bars = canvas.blank();
    chart.axes(canvas, &mut bars);

    // Search: candidates 1..period fail, spaced so small periods get more frames.
    let failing = period - 1;
    let mut tried = 0;
    for k in 1..=SEARCH_FRAMES {
        if failing == 0 {
            break;
        }
        let t = k as f64 / SEARCH_FRAMES as f64;
        let upto = ((failing as f64 * t.powf(1.6)).round() as usize).clamp(tried + 1, failing);
        if upto <= tried {
            continue;
        }
        let mut last = None;
        for p in tried + 1..=upto {
            let f = Fold::scan(s, p);
            chart.bar(canvas, &mut bars, p, f.reach, PROGRESS);
            last = Some(f);
        }
        tried = upto;
        let last = last.expect("at least one candidate per frame");

        let mut px = bars.clone();
        grid.draw(canvas, &mut px, &last, |_| false);
        canvas.header(&mut px, Some((p1, ACCENT)), Some((last.period, TEXT)), None);
        canvas.progress(&mut px, tried, period);
        enc.write(px, 6)?;
        if tried == failing {
            break;
        }
    }

    // Fold: stream the whole string into the true period's slots.
    let mut fold = Fold::empty(period);
    let batch = n.div_ceil(FOLD_FRAMES).max(1);
    let mut start = 0;
    while start < n {
        let end = (start + batch).min(n);
        let mut touched = vec![false; period];
        for (i, &c) in s.iter().enumerate().take(end).skip(start) {
            if c != WILD {
                fold.slots[i % period] = c;
                touched[i % period] = true;
            }
        }
        fold.reach = end;
        start = end;

        let mut px = bars.clone();
        chart.bar(canvas, &mut px, period, end, ACCENT);
        grid.draw(canvas, &mut px, &fold, |j| touched[j]);
        grid.head(canvas, &mut px, (end - 1) % period);
        let lap = (end - 1) / period + 1;
        canvas.header(&mut px, Some((p1, ACCENT)), Some((period, TEXT)), Some(lap));
        canvas.progress(&mut px, end, n);
        enc.write(px, 6)?;
    }

    let mut px = bars.clone();
    chart.bar(canvas, &mut px, period, n, ACCENT);
    grid.draw(canvas, &mut px, &fold, |_| true);
    canvas.header(&mut px, Some((p1, ACCENT)), Some((period, ACCENT)), None);
    canvas.progress(&mut px, 1, 1);
    enc.write(px, 400)?;
    Ok(())
}

/// Index into `LETTERS` for a puzzle letter.
fn hue(c: char) -> Option<u8> {
    LETTERS.iter().position(|&l| l == c).map(|k| k as u8)
}

/// One scan of a string against a candidate period, same rules as the solver.
struct Fold {
    period: usize,
    /// Letter fixed in each slot so far, or `WILD`.
    slots: Vec<char>,
    /// Characters read before the first conflict (the full length if none).
    reach: usize,
    /// Slot of the first conflict, if any.
    conflict: Option<usize>,
}

impl Fold {
    fn empty(period: usize) -> Self {
        Fold { period, slots: vec![WILD; period], reach: 0, conflict: None }
    }

    fn scan(s: &[char], period: usize) -> Self {
        let mut f = Fold::empty(period);
        for (i, &c) in s.iter().enumerate() {
            if c == WILD {
                continue;
            }
            let j = i % period;
            if f.slots[j] == WILD {
                f.slots[j] = c;
            } else if f.slots[j] != c {
                f.reach = i;
                f.conflict = Some(j);
                return f;
            }
        }
        f.reach = s.len();
        f
    }

    /// Fold at the shortest period that never conflicts.
    fn min(s: &[char]) -> Self {
        if s.is_empty() {
            return Fold::empty(0);
        }
        (1..=s.len())
            .map(|p| Fold::scan(s, p))
            .find(|f| f.conflict.is_none())
            .expect("the full length always fits")
    }
}

/// Survival chart: candidate period on x, characters read before a conflict on y.
struct Chart {
    n: usize,
    period: usize,
}

impl Chart {
    fn x(&self, p: usize) -> usize {
        MARGIN + (p - 1) * (BODY_W - 1) / self.period.max(2).saturating_sub(1).max(1)
    }

    fn axes(&self, c: &Canvas, px: &mut [u8]) {
        let base = HEADER + CHART_H;
        c.rect(px, MARGIN, base, BODY_W, 1, FRAME);
        // Dotted line at the full string length.
        for x in (MARGIN..MARGIN + BODY_W).step_by(4) {
            c.rect(px, x, HEADER, 2, 1, FRAME);
        }
    }

    fn bar(&self, c: &Canvas, px: &mut [u8], p: usize, reach: usize, color: u8) {
        let h = (reach * CHART_H).div_ceil(self.n.max(1)).min(CHART_H);
        let x = self.x(p);
        let w = if p == self.period { 3 } else { 1 };
        let x = x.saturating_sub(w - 1).max(MARGIN);
        c.rect(px, x, HEADER + CHART_H - h, w, h, color);
    }
}

/// Slots of a candidate period laid out row by row under the chart.
struct Grid {
    cell: usize,
    cols: usize,
}

impl Grid {
    /// Largest square cells that fit `slots` cells in the grid area.
    fn fit(slots: usize) -> Self {
        let mut cell = 24;
        while cell > 1 {
            let cols = BODY_W / cell;
            if slots.div_ceil(cols) * cell <= GRID_H {
                break;
            }
            cell -= 1;
        }
        Grid { cell, cols: BODY_W / cell }
    }

    fn origin(&self, j: usize) -> (usize, usize) {
        let x = MARGIN + (j % self.cols) * self.cell;
        let y = HEADER + GRID_TOP + (j / self.cols) * self.cell;
        (x, y)
    }

    /// Draw every slot: bright if `bright(j)`, dim if resolved, grey if still wild,
    /// gold for the conflicting slot.
    fn draw(&self, c: &Canvas, px: &mut [u8], f: &Fold, bright: impl Fn(usize) -> bool) {
        let inner = self.cell.saturating_sub(1).max(1);
        for (j, &ch) in f.slots.iter().enumerate() {
            let (x, y) = self.origin(j);
            if y + inner > HEADER + BODY_H {
                break;
            }
            let color = if f.conflict == Some(j) {
                ACCENT
            } else {
                match hue(ch) {
                    Some(k) if bright(j) => HUE + k,
                    Some(k) => DIM + k,
                    None => FRAME,
                }
            };
            c.rect(px, x, y, inner, inner, color);
        }
    }

    /// White tick under the slot the scan just reached.
    fn head(&self, c: &Canvas, px: &mut [u8], j: usize) {
        let (x, y) = self.origin(j);
        c.rect(px, x, y + self.cell.saturating_sub(2), self.cell.max(2), 2, TEXT);
    }
}

/// GIF writer that stores each frame as a delta: only the box of pixels that
/// changed since the previous frame, with unchanged pixels left transparent.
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
}

impl Canvas {
    fn new() -> Self {
        Canvas { w: BODY_W + 2 * MARGIN, h: HEADER + BODY_H + 8 + FOOTER }
    }

    fn blank(&self) -> Vec<u8> {
        vec![BG; self.w * self.h]
    }

    /// Line `k` of the visible batch: its cells, wildcards filled dim with the
    /// letter they resolve to, gold bars at period boundaries, and the period.
    fn line_row(&self, px: &mut [u8], k: usize, line: &[char], f: &Fold) {
        let col = k / ROWS;
        let row = k % ROWS;
        if col >= COLS {
            return;
        }
        let x0 = MARGIN + col * (BODY_W / COLS);
        let y0 = HEADER + row * LINE_PITCH;
        for (i, &ch) in line.iter().enumerate().take(LINE_CELLS) {
            let x = x0 + i * CELL1_PITCH;
            let color = match (hue(ch), hue(f.slots[i % f.period])) {
                (Some(h), _) => HUE + h,
                (None, Some(h)) => DIM + h,
                (None, None) => FRAME,
            };
            self.rect(px, x, y0, CELL1, CELL1, color);
            if i > 0 && i % f.period == 0 {
                self.rect(px, x - 2, y0 - 2, 2, CELL1 + 4, ACCENT);
            }
        }
        let tx = x0 + LINE_CELLS * CELL1_PITCH + 8;
        self.text(px, tx, y0 + (CELL1 - 5 * SMALL) / 2, &f.period.to_string(), MUTED, SMALL);
    }

    /// Bars of how many lines have each minimum period, scaled to `max`.
    fn histogram(&self, px: &mut [u8], counts: &[usize], max: usize) {
        let buckets = counts.len() - 1;
        let pitch = BODY_W / buckets.max(1);
        let gap = (pitch / 5).min(16);
        let bar_w = pitch - gap;
        let base = HEADER + HIST_TOP + 14 + HIST_BAR_H;
        self.rect(px, MARGIN, base, BODY_W, 1, FRAME);
        for (p, &count) in counts.iter().enumerate().skip(1) {
            let x = MARGIN + (p - 1) * pitch + gap / 2;
            let h = count * HIST_BAR_H / max;
            self.rect(px, x, base - h, bar_w, h, PROGRESS);
            let label = p.to_string();
            let cw = 4 * SMALL;
            if label.len() * cw <= bar_w {
                let lx = x + (bar_w - label.len() * cw + SMALL) / 2;
                self.text(px, lx, base + 4, &label, MUTED, SMALL);
            }
            let num = count.to_string();
            if count > 0 && num.len() * cw <= bar_w {
                let nx = x + (bar_w - num.len() * cw + SMALL) / 2;
                self.text(px, nx, base - h - 5 * SMALL - 3, &num, TEXT, SMALL);
            }
        }
    }

    /// "P1 n" on the left, "LAP k" in the middle, "P2 m" on the right.
    fn header(
        &self,
        px: &mut [u8],
        p1: Option<(usize, u8)>,
        p2: Option<(usize, u8)>,
        lap: Option<usize>,
    ) {
        let y = (HEADER - 5 * BIG) / 2;
        let cw = 4 * BIG;
        let (n1, c1) = p1.unwrap_or((0, MUTED));
        self.text(px, MARGIN, y, &format!("P1 {n1}"), c1, BIG);
        let (n2, c2) = p2.unwrap_or((0, MUTED));
        let s2 = format!("P2 {n2}");
        self.text(px, self.w - MARGIN - s2.len() * cw + BIG, y, &s2, c2, BIG);
        if let Some(lap) = lap {
            let s = format!("LAP {lap}");
            self.text(px, (self.w - s.len() * cw + BIG) / 2, y, &s, MUTED, BIG);
        }
    }

    fn progress(&self, px: &mut [u8], done: usize, total: usize) {
        let y = self.h - FOOTER + 8;
        self.rect(px, MARGIN, y, BODY_W, 4, FRAME);
        if let Some(w) = (BODY_W * done.min(total)).checked_div(total) {
            self.rect(px, MARGIN, y, w, 4, PROGRESS);
        }
    }

    fn rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        for row in y..(y + h).min(self.h) {
            let start = row * self.w + x.min(self.w);
            let end = row * self.w + (x + w).min(self.w);
            px[start..end].fill(color);
        }
    }

    /// Draw `s` with the 3x5 font at `scale`, top-left at (`x`, `y`).
    fn text(&self, px: &mut [u8], x: usize, y: usize, s: &str, color: u8, scale: usize) {
        let char_w = 4 * scale;
        for (n, ch) in s.chars().enumerate() {
            for (r, bits) in glyph(ch).iter().enumerate() {
                for c in 0..3 {
                    if bits & (0b100 >> c) != 0 {
                        let gx = x + n * char_w + c * scale;
                        let gy = y + r * scale;
                        self.rect(px, gx, gy, scale, scale, color);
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
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<Vec<char>> {
        s.lines().map(|l| l.chars().collect()).collect()
    }

    #[test]
    fn renders_examples() {
        for (name, raw) in [("1", include_str!("example.txt")), ("2", include_str!("example2.txt"))] {
            let input = crate::utils::clean(raw);
            let out = std::env::temp_dir().join(format!("aoc2026-day04-viz-test{name}.gif"));
            render(&input, &out).unwrap();
            let bytes = std::fs::read(&out).unwrap();
            assert!(bytes.starts_with(b"GIF89a"));
            let _ = std::fs::remove_file(&out);
        }
    }

    #[test]
    fn folds_match_answers() {
        for raw in [include_str!("example.txt"), include_str!("example2.txt")] {
            let input = crate::utils::clean(raw);
            let lines = chars(&input);
            let p1: usize = lines.iter().map(|l| Fold::min(l).period).sum();
            assert_eq!(p1.to_string(), super::super::part1(&input).to_string());
            let p2 = Fold::min(&lines.concat()).period;
            assert_eq!(p2.to_string(), super::super::part2(&input).to_string());
        }
    }

    #[test]
    fn wrong_periods_conflict() {
        let s: Vec<char> = "rgbrgbr".chars().collect();
        let f = Fold::scan(&s, 2);
        assert_eq!(f.conflict, Some(0));
        assert_eq!(f.reach, 2);
        assert_eq!(Fold::min(&s).period, 3);
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day04-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("rgx", &out).is_err());
    }
}
