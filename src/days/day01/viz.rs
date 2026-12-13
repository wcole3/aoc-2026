//! Day 1 visualization: a histogram that fills in as the input is read.
//!
//! One bar per distinct value, sorted by value. Bars counted in the current
//! frame flash yellow. At the end the three most common values turn green
//! (part 1) and the three least common turn red (part 2).

use std::collections::BTreeMap;
use std::path::Path;

use crate::draw::{Screen, Writer};
use crate::utils;

const BG: u8 = 0;
const GRID: u8 = 1;
const BAR: u8 = 2;
const FLASH: u8 = 3;
const TOP: u8 = 4;
const BOTTOM: u8 = 5;
const TEXT: u8 = 6;
const PROGRESS: u8 = 7;

#[rustfmt::skip]
const PALETTE: [u8; 24] = [
    0x10, 0x14, 0x18, // BG
    0x2a, 0x31, 0x3a, // GRID
    0x5b, 0x6b, 0x7d, // BAR
    0xff, 0xd5, 0x4a, // FLASH
    0x4a, 0xde, 0x80, // TOP
    0xf8, 0x71, 0x71, // BOTTOM
    0xe6, 0xed, 0xf3, // TEXT
    0x60, 0xa5, 0xfa, // PROGRESS
];

const MARGIN: usize = 16;
const HEADER: usize = 40;
const PLOT_H: usize = 180;
const MARKER_H: usize = 8;
const FOOTER: usize = 20;
const FONT_SCALE: usize = 3;
/// Animation frames spent reading the input (before the result frames).
const READ_FRAMES: usize = 120;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let values = utils::lines(input)
        .iter()
        .map(|s| s.trim().parse::<i32>().map_err(|e| format!("bad line {s:?}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    if values.is_empty() {
        return Err("empty input".into());
    }

    // Final counts fix the x axis and the y scale up front.
    let mut final_counts: BTreeMap<i32, usize> = BTreeMap::new();
    for &v in &values {
        *final_counts.entry(v).or_default() += 1;
    }
    let keys: Vec<i32> = final_counts.keys().copied().collect();
    let slot = |k: i32| keys.binary_search(&k).unwrap();
    let max_count = *final_counts.values().max().unwrap();

    // Highlighted keys. Ties break by value so the picture is deterministic.
    let mut by_count: Vec<(i32, usize)> = final_counts.iter().map(|(&k, &c)| (k, c)).collect();
    by_count.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let top: Vec<usize> = by_count.iter().take(3).map(|&(k, _)| slot(k)).collect();
    by_count.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let bottom: Vec<usize> = by_count.iter().take(3).map(|&(k, _)| slot(k)).collect();

    let canvas = Canvas::new(keys.len(), max_count);
    let mut enc = Writer::new(out, canvas.screen(), &PALETTE, None)?;

    // Reading phase.
    let mut counts = vec![0usize; keys.len()];
    let batch = values.len().div_ceil(READ_FRAMES);
    let mut read = 0;
    for chunk in values.chunks(batch) {
        let mut flashed = Vec::with_capacity(chunk.len());
        for &v in chunk {
            let i = slot(v);
            counts[i] += 1;
            flashed.push(i);
        }
        read += chunk.len();

        let mut px = canvas.blank();
        canvas.bars(&mut px, &counts, |i| if flashed.contains(&i) { FLASH } else { BAR });
        canvas.progress(&mut px, read, values.len());
        canvas.text(&mut px, MARGIN, &format!("{read}/{}", values.len()), TEXT);
        enc.write(px, 4)?;
    }

    // Result phase: reveal part 1, then part 2, then hold.
    let p1 = format!("P1 {}", super::part1(input));
    let p2 = format!("P2 {}", super::part2(input));
    let p2_x = MARGIN + (p1.len() + 2) * canvas.char_w();
    let stages: [(&[usize], &[usize], u16); 3] = [(&[], &[], 80), (&top, &[], 120), (&top, &bottom, 400)];
    for (hi_top, hi_bottom, delay) in stages {
        let mut px = canvas.blank();
        canvas.bars(&mut px, &counts, |i| {
            if hi_top.contains(&i) {
                TOP
            } else if hi_bottom.contains(&i) {
                BOTTOM
            } else {
                BAR
            }
        });
        for &i in hi_top {
            canvas.marker(&mut px, i, counts[i], TOP);
        }
        for &i in hi_bottom {
            canvas.marker(&mut px, i, counts[i], BOTTOM);
        }
        canvas.progress(&mut px, 1, 1);
        if !hi_top.is_empty() {
            canvas.text(&mut px, MARGIN, &p1, TOP);
        }
        if !hi_bottom.is_empty() {
            canvas.text(&mut px, p2_x, &p2, BOTTOM);
        }
        enc.write(px, delay)?;
    }
    Ok(())
}

/// Layout and drawing for one frame.
struct Canvas {
    w: usize,
    h: usize,
    bar_w: usize,
    unit: usize,
    plot_left: usize,
    /// y of the plot's baseline (count 0).
    base: usize,
}

impl Canvas {
    fn new(bars: usize, max_count: usize) -> Self {
        let bar_w = (1000 / bars).clamp(1, 24);
        let plot_w = bars * bar_w;
        let w = (plot_w + 2 * MARGIN).max(420);
        let unit = (PLOT_H / max_count).max(1);
        let base = HEADER + MARKER_H + 4 + unit * max_count;
        Canvas { w, h: base + FOOTER, bar_w, unit, plot_left: (w - plot_w) / 2, base }
    }

    fn blank(&self) -> Vec<u8> {
        let mut px = vec![BG; self.w * self.h];
        // Horizontal grid line at every count level.
        let levels = (self.base - HEADER - MARKER_H - 4) / self.unit;
        for level in 0..=levels {
            let y = self.base - level * self.unit;
            self.rect(&mut px, MARGIN, y, self.w - 2 * MARGIN, 1, GRID);
        }
        px
    }

    fn screen(&self) -> Screen {
        Screen { w: self.w, h: self.h }
    }

    fn rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        self.screen().rect(px, x, y, w, h, color);
    }

    fn bars(&self, px: &mut [u8], counts: &[usize], color: impl Fn(usize) -> u8) {
        // Leave a 1px gap between bars once they are wide enough to show it.
        let fill = if self.bar_w >= 4 { self.bar_w - 1 } else { self.bar_w };
        for (i, &c) in counts.iter().enumerate() {
            let h = c * self.unit;
            if h > 0 {
                self.rect(px, self.plot_left + i * self.bar_w, self.base - h, fill, h, color(i));
            }
        }
    }

    /// Downward triangle above bar `i`, so 1-2px bars are still easy to spot.
    /// Also redraws the bar 1px wider on each side.
    fn marker(&self, px: &mut [u8], i: usize, count: usize, color: u8) {
        let x = self.plot_left + i * self.bar_w;
        let h = count * self.unit;
        self.rect(px, x - 1, self.base - h, self.bar_w + 2, h, color);

        let cx = x + self.bar_w / 2;
        let tip = self.base - h - 3;
        for r in 0..MARKER_H {
            let half = MARKER_H - 1 - r;
            let y = tip - (MARKER_H - 1 - r);
            self.rect(px, cx.saturating_sub(half), y, 2 * half + 1, 1, color);
        }
    }

    fn progress(&self, px: &mut [u8], done: usize, total: usize) {
        let y = self.base + 8;
        let full = self.w - 2 * MARGIN;
        self.rect(px, MARGIN, y, full, 4, GRID);
        self.rect(px, MARGIN, y, full * done / total, 4, PROGRESS);
    }

    fn char_w(&self) -> usize {
        4 * FONT_SCALE
    }

    /// Draw `s` with the 3x5 font at the top of the frame.
    fn text(&self, px: &mut [u8], x: usize, s: &str, color: u8) {
        self.screen().text(px, x, (HEADER - 5 * FONT_SCALE) / 2, s, color, FONT_SCALE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_example() {
        let input = crate::utils::clean(include_str!("example.txt"));
        let out = std::env::temp_dir().join("aoc2026-day01-viz-test.gif");
        render(&input, &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day01-viz-bad.gif");
        assert!(render("12\nabc", &out).is_err());
    }
}
