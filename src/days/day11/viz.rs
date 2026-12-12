//! Day 11 visualization: one program run forwards, then undone backwards.
//!
//! The chart has one column per program line and the accumulator up the side, on
//! a log scale that also covers zero and negative values.
//!
//! Part 1 runs the program from 2026 and marks the accumulator after each line.
//!
//! Part 2 starts with only 2026 in the last column and undoes one line at a
//! time, so the set of values that still reach 2026 spreads to the left. Two
//! strips show the latest step on a linear scale. Where the line is skipped,
//! values stay put. Where it runs, they are shifted or mirrored, and a mirrored
//! copy next to the original doubles the set.
//!
//! The last scene runs a sample of the starts forwards to check that they all
//! end on 2026.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{BOUND, Cond, Instr, Iv, Op, clip, parse_line, part1, part2, pre_set};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const ACCENT: u8 = 4;
const PLOT: u8 = 5;
const GOAL: u8 = 6;
/// First of `SHADES` colours, from sparse to solid, for values that stay put.
const KEPT: u8 = 7;
/// The same for values the line moves.
const MOVED: u8 = 11;
const SHADES: u8 = 4;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 15;
const PALETTE_LEN: usize = 16;

const W: usize = 728;
const H: usize = 620;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;

const PLOT_X: usize = 60;
const PLOT_Y: usize = 48;
const PLOT_W: usize = W - MARGIN - PLOT_X;
const PLOT_H: usize = 300;
/// The scale is close to linear below this and logarithmic above it.
const LINEAR: f64 = 1000.0;

/// Under the chart: the program listing, then the strips in part 2.
const LIST_Y: usize = PLOT_Y + PLOT_H + 28;
const LIST_ROW: usize = 16;
/// Lines listed at once in part 1, which has no strips.
const RUN_ROWS: usize = 14;
const PANEL_Y: usize = LIST_Y + 3 * LIST_ROW + 16;
const STRIP_W: usize = W - 2 * MARGIN;
const STRIP_H: usize = 22;
const AFTER_Y: usize = PANEL_Y + 18;
const BEFORE_Y: usize = AFTER_Y + STRIP_H + 26;
/// The last scene has one taller strip instead of two.
const CHECK_H: usize = BEFORE_Y + STRIP_H - AFTER_Y;

/// Both parts start from or aim for this value.
const TARGET: i128 = 2026;
/// Starts to run in the last scene.
const SAMPLES: i128 = 60;
/// Lines shown slowly at the start of each part.
const SLOW_RUN: usize = 5;
const SLOW_UNDO: usize = 16;
/// Roughly how many frames the last scene takes.
const CHECK_FRAMES: usize = 60;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let story = Story::new(input)?;
    let mut enc = Writer::new(out)?;
    run_scene(&story, &mut enc)?;
    undo_scene(&story, &mut enc)?;
    check_scene(&story, &mut enc)
}

// ---------------------------------------------------------------- program

/// Everything the scenes draw. "State n" is the accumulator before line n,
/// counting from 0, so a program of n lines has n + 1 states.
struct Story<'a> {
    lines: Vec<&'a str>,
    instrs: Vec<Instr>,
    /// Part 1's accumulator at each state.
    run: Vec<i128>,
    /// Values at each state that end on the target.
    sets: Vec<Set>,
    /// Starts spread evenly through the first set, at each state.
    samples: Vec<Vec<i128>>,
    scale: Scale,
    /// Colour of every chart row at each state, from that state's set.
    bands: Vec<Vec<u8>>,
    p1: String,
    p2: String,
}

impl<'a> Story<'a> {
    fn new(input: &'a str) -> Result<Self, String> {
        let lines: Vec<&str> = input.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            return Err("empty program".into());
        }
        if lines.len() >= PLOT_W {
            return Err(format!("program is too long to draw (limit {} lines)", PLOT_W - 1));
        }
        let instrs: Vec<Instr> = lines.iter().map(|l| parse_line(l)).collect();

        let run = follow(&instrs, TARGET);
        let mut sets = vec![Set::new(vec![(TARGET, TARGET)])];
        for instr in instrs.iter().rev() {
            sets.push(Set::new(pre_set(&sets[sets.len() - 1].ranges, instr)));
        }
        sets.reverse();

        let starts = sets[0].spread(SAMPLES);
        let runs: Vec<Vec<i128>> = starts.iter().map(|&start| follow(&instrs, start)).collect();
        let samples = (0..=lines.len()).map(|n| runs.iter().map(|run| run[n]).collect()).collect();

        let ends = sets.iter().filter_map(Set::span).flat_map(|(lo, hi)| [lo, hi]);
        let scale = Scale::new(ends.chain(run.iter().copied()));
        let bands = sets.iter().map(|set| scale.band(set)).collect();
        let (p1, p2) = (part1(input).to_string(), part2(input).to_string());
        Ok(Story { lines, instrs, run, sets, samples, scale, bands, p1, p2 })
    }
}

fn runs(instr: &Instr, acc: i128) -> bool {
    match instr.cond {
        None => true,
        Some(Cond::Less(y)) => acc < y as i128,
        Some(Cond::Greater(y)) => acc > y as i128,
    }
}

fn apply(op: Op, acc: i128) -> i128 {
    match op {
        Op::Add(x) => acc + x as i128,
        Op::SubFrom(x) => x as i128 - acc,
    }
}

/// The accumulator at every state, from `start`.
fn follow(instrs: &[Instr], start: i128) -> Vec<i128> {
    let mut accs = vec![start];
    for instr in instrs {
        let acc = accs[accs.len() - 1];
        accs.push(if runs(instr, acc) { apply(instr.op, acc) } else { acc });
    }
    accs
}

/// Sorted ranges of integers that can be counted quickly.
struct Set {
    ranges: Vec<Iv>,
    /// How many integers come before each range, then the total.
    before: Vec<i128>,
}

impl Set {
    fn new(ranges: Vec<Iv>) -> Self {
        let mut before = vec![0];
        for &(lo, hi) in &ranges {
            before.push(before[before.len() - 1] + hi - lo + 1);
        }
        Set { ranges, before }
    }

    fn size(&self) -> i128 {
        self.before[self.ranges.len()]
    }

    fn span(&self) -> Option<Iv> {
        Some((self.ranges.first()?.0, self.ranges.last()?.1))
    }

    /// How many integers in the set are below `v`.
    fn below(&self, v: i128) -> i128 {
        let i = self.ranges.partition_point(|&(_, hi)| hi < v);
        self.before[i] + self.ranges.get(i).map_or(0, |&(lo, _)| (v - lo).max(0))
    }

    /// Shade for the integers `lo..hi`: how much of them the set covers.
    /// `None` if it has none of them.
    fn shade(&self, lo: i128, hi: i128) -> Option<u8> {
        let covered = self.below(hi) - self.below(lo);
        let share = covered as f64 / (hi - lo) as f64;
        match covered {
            0 => None,
            _ if share < 0.5 => Some(0),
            _ if share < 0.8 => Some(1),
            _ if share < 0.97 => Some(2),
            _ => Some(SHADES - 1),
        }
    }

    /// Up to `n` members, evenly spaced by rank, always with the first and last.
    fn spread(&self, n: i128) -> Vec<i128> {
        let n = n.min(self.size());
        (0..n)
            .map(|i| {
                let rank = i * (self.size() - 1) / (n - 1).max(1);
                let at = self.before.partition_point(|&b| b <= rank) - 1;
                self.ranges[at].0 + rank - self.before[at]
            })
            .collect()
    }
}

// ---------------------------------------------------------------- scenes

/// Part 1: run the program from the target value.
fn run_scene(story: &Story, enc: &mut Writer) -> Result<(), String> {
    let total = story.lines.len();
    for done in 0..=total {
        let last = done == total;
        let mut px = canvas("PART 1: START AT 2026", last.then_some(&story.p1), None);
        axes(&mut px, story);
        trace(&mut px, story, done, TEXT);
        if last {
            dot(&mut px, story, total, story.run[total], 8, ACCENT);
        }
        // Page by page rather than scrolling, which keeps the text still and the GIF small.
        let at = done.saturating_sub(1);
        listing(&mut px, story, at / RUN_ROWS * RUN_ROWS, at, RUN_ROWS, |n| {
            if n >= done {
                (String::new(), MUTED)
            } else if runs(&story.instrs[n], story.run[n]) {
                (story.run[n + 1].to_string(), TEXT)
            } else {
                ("SKIPPED".into(), MUTED)
            }
        });
        progress(&mut px, done, total);
        enc.write(px, if last { 250 } else if done <= SLOW_RUN { 70 } else { 9 })?;
    }
    Ok(())
}

/// Part 2: undo the program from the target value.
fn undo_scene(story: &Story, enc: &mut Writer) -> Result<(), String> {
    let total = story.lines.len();
    for undone in 0..=total {
        let at = total - undone;
        let last = undone == total;
        let mut px =
            canvas("PART 2: UNDO EVERY LINE", Some(&story.p1), last.then_some(&story.p2));
        axes(&mut px, story);
        bands(&mut px, story, at);
        trace(&mut px, story, total, MUTED);
        cursor(&mut px, story, at);
        let line = at.min(total - 1);
        listing(&mut px, story, line.saturating_sub(1), line, 3, |n| {
            if n >= at { ("UNDONE".into(), MUTED) } else { (String::new(), MUTED) }
        });
        strips(&mut px, story, at);
        progress(&mut px, undone, total);

        let doubled = undone > 0 && story.sets[at].size() == 2 * story.sets[at + 1].size();
        let delay = match undone {
            _ if last => 350,
            0 => 150,
            n if n <= SLOW_UNDO => if doubled { 110 } else { 60 },
            _ => if doubled { 24 } else { 11 },
        };
        enc.write(px, delay)?;
    }
    Ok(())
}

/// Run a sample of the starts forwards. They merge until only the target is left.
fn check_scene(story: &Story, enc: &mut Writer) -> Result<(), String> {
    let total = story.lines.len();
    let stride = total.div_ceil(CHECK_FRAMES);
    let count = story.samples[0].len();
    let caption = format!("CHECK: RUN {count} STARTS");
    for at in (0..total).step_by(stride).chain([total]) {
        let mut px = canvas(&caption, Some(&story.p1), Some(&story.p2));
        axes(&mut px, story);
        bands(&mut px, story, 0);
        for &acc in &story.samples[at] {
            dot(&mut px, story, at, acc, 4, ACCENT);
        }
        let line = at.min(total - 1);
        listing(&mut px, story, line.saturating_sub(1), line, 3, |_| (String::new(), MUTED));

        let set = &story.sets[at];
        let window = Window::around([set.span()]);
        let left = story.samples[at].iter().collect::<HashSet<_>>().len();
        text(&mut px, MARGIN, PANEL_Y, &state_name(at, total), MUTED, SMALL);
        right(&mut px, W - MARGIN, PANEL_Y, &format!("{left} DIFFERENT {} LEFT", if left == 1 { "VALUE" } else { "VALUES" }), TEXT);
        rect(&mut px, MARGIN, AFTER_Y, STRIP_W, CHECK_H, PLOT);
        window.fill(&mut px, AFTER_Y + CHECK_H / 2, CHECK_H / 2, set, KEPT);
        for &acc in &story.samples[at] {
            rect(&mut px, window.x(acc), AFTER_Y, 2, CHECK_H, ACCENT);
        }
        window.ends(&mut px, AFTER_Y + CHECK_H + 8);
        key(&mut px, &[(ACCENT, "SAMPLED STARTS"), (KEPT + SHADES - 1, "ALL VALUES THAT REACH 2026")]);
        progress(&mut px, at, total);
        enc.write(px, if at == total { 400 } else if at == 0 { 150 } else { 9 })?;
    }
    Ok(())
}

fn state_name(at: usize, total: usize) -> String {
    if at == total { "AFTER THE LAST LINE".into() } else { format!("BEFORE LINE {}", at + 1) }
}

// ---------------------------------------------------------------- chart

/// Symmetric log scale from accumulator values to chart rows.
struct Scale {
    /// Largest value shown, after `squash`.
    top: f64,
}

impl Scale {
    fn new(values: impl Iterator<Item = i128>) -> Self {
        let most = values.map(i128::abs).max().unwrap_or(0).max(TARGET);
        Scale { top: Self::squash(most as f64) * 1.03 }
    }

    fn squash(v: f64) -> f64 {
        v.signum() * (v.abs() / LINEAR).ln_1p()
    }

    /// Rows from the top of the chart.
    fn row(&self, v: i128) -> usize {
        let half = PLOT_H as f64 / 2.0;
        ((half - Self::squash(v as f64) / self.top * half) as usize).min(PLOT_H - 1)
    }

    /// The value at the top edge of a row.
    fn value(&self, row: usize) -> i128 {
        let half = PLOT_H as f64 / 2.0;
        let t = (half - row as f64) / half * self.top;
        (t.signum() * t.abs().exp_m1() * LINEAR).ceil() as i128
    }

    /// Colour of every row of a chart column showing `set`.
    fn band(&self, set: &Set) -> Vec<u8> {
        (0..PLOT_H)
            .map(|row| {
                let (lo, hi) = (self.value(row + 1), self.value(row));
                set.shade(lo, hi.max(lo + 1)).map_or(PLOT, |s| KEPT + s)
            })
            .collect()
    }
}

/// Left edge and width of a state's column.
fn column(story: &Story, n: usize) -> (usize, usize) {
    let states = story.run.len();
    let x = PLOT_X + n * PLOT_W / states;
    (x, PLOT_X + (n + 1) * PLOT_W / states - x)
}

fn axes(px: &mut [u8], story: &Story) {
    rect(px, PLOT_X, PLOT_Y, PLOT_W, PLOT_H, PLOT);
    // The target first, so it wins over any tick too close to it.
    let mut used: Vec<usize> = Vec::new();
    let ticks = [(TARGET, "2026"), (1_000_000_000_000, "1T"), (1_000_000_000, "1B"), (1_000_000, "1M"), (1000, "1K")];
    for (v, name) in ticks {
        for v in [v, -v] {
            let row = story.scale.row(v);
            let fits = (6..PLOT_H - 6).contains(&row) && used.iter().all(|&u| u.abs_diff(row) >= 14);
            if v == -TARGET || !fits {
                continue;
            }
            used.push(row);
            let name = if v < 0 { format!("-{name}") } else { name.to_string() };
            let color = if v == TARGET { ACCENT } else { MUTED };
            right(px, PLOT_X - 8, PLOT_Y + row - 5, &name, color);
            rect(px, PLOT_X, PLOT_Y + row, PLOT_W, 1, if v == TARGET { GOAL } else { FRAME });
        }
    }
    let y = PLOT_Y + PLOT_H + 6;
    text(px, PLOT_X, y, "LINE 1", MUTED, SMALL);
    right(px, PLOT_X + PLOT_W, y, &format!("LINE {}", story.lines.len()), MUTED);
}

/// The sets from state `from` to the end.
fn bands(px: &mut [u8], story: &Story, from: usize) {
    for n in from..story.bands.len() {
        let (x, w) = column(story, n);
        for (row, &color) in story.bands[n].iter().enumerate().filter(|&(_, &c)| c != PLOT) {
            rect(px, x, PLOT_Y + row, w, 1, color);
        }
    }
    // Too thin to see on its own at this scale.
    if let Some(&hi) = story.sets.last().and_then(|s| s.ranges.first()).map(|(_, hi)| hi) {
        dot(px, story, story.lines.len(), hi, 6, ACCENT);
    }
}

/// Part 1's accumulator up to state `upto`.
fn trace(px: &mut [u8], story: &Story, upto: usize, color: u8) {
    for n in 0..=upto {
        dot(px, story, n, story.run[n], 3, color);
    }
}

fn dot(px: &mut [u8], story: &Story, n: usize, v: i128, size: usize, color: u8) {
    let (x, w) = column(story, n);
    let x = (x + w / 2).saturating_sub(size / 2).min(PLOT_X + PLOT_W - size);
    let y = (PLOT_Y + story.scale.row(v)).saturating_sub(size / 2);
    rect(px, x, y, size, size, color);
}

/// Marks the column being worked on with ticks above and below the chart.
fn cursor(px: &mut [u8], story: &Story, n: usize) {
    let (x, w) = column(story, n);
    rect(px, x, PLOT_Y - 4, w, 4, TEXT);
    rect(px, x, PLOT_Y + PLOT_H, w, 4, TEXT);
}

// ---------------------------------------------------------------- panels

/// `rows` lines of the program from line `first`, each with a note on the right.
/// Line `at` is highlighted.
fn listing(
    px: &mut [u8],
    story: &Story,
    first: usize,
    at: usize,
    rows: usize,
    note: impl Fn(usize) -> (String, u8),
) {
    let total = story.lines.len();
    let first = first.min(total.saturating_sub(rows));
    for (i, n) in (first..total.min(first + rows)).enumerate() {
        let y = LIST_Y + i * LIST_ROW;
        if n == at {
            rect(px, MARGIN, y - 3, STRIP_W, LIST_ROW, FRAME);
        }
        let color = if n == at { TEXT } else { MUTED };
        right(px, MARGIN + 32, y, &(n + 1).to_string(), MUTED);
        text(px, MARGIN + 48, y, story.lines[n], color, SMALL);
        let (note, color) = note(n);
        right(px, W - MARGIN - 6, y, &note, color);
    }
}

/// The latest undone line on a linear scale: the set after the line above the
/// set before it, with lines tying the values it moves to where they came from.
fn strips(px: &mut [u8], story: &Story, at: usize) {
    let total = story.lines.len();
    if at == total {
        text(px, MARGIN, PANEL_Y, "ONLY 2026 IS RIGHT AFTER THE LAST LINE", MUTED, SMALL);
        return;
    }
    let (instr, before, after) = (&story.instrs[at], &story.sets[at], &story.sets[at + 1]);
    let (kept, moved) = split(before, instr);
    let window = Window::around([before.span(), after.span()]);

    text(px, MARGIN, PANEL_Y, &format!("AFTER LINE {}", at + 1), MUTED, SMALL);
    right(px, W - MARGIN, PANEL_Y, &count(after), MUTED);
    for y in [AFTER_Y, BEFORE_Y] {
        rect(px, MARGIN, y, STRIP_W, STRIP_H, PLOT);
    }
    window.fill(px, AFTER_Y, STRIP_H, after, KEPT);
    window.fill(px, BEFORE_Y, STRIP_H, &kept, KEPT);
    window.fill(px, BEFORE_Y, STRIP_H, &moved, MOVED);

    let gap = (AFTER_Y + STRIP_H + 2, BEFORE_Y - 3);
    if let Some((lo, hi)) = kept.span() {
        for v in [lo, hi] {
            line(px, (window.x(v), gap.0), (window.x(v), gap.1), KEPT + 1);
        }
    }
    if let Some((lo, hi)) = moved.span() {
        for v in [lo, hi] {
            line(px, (window.x(apply(instr.op, v)), gap.0), (window.x(v), gap.1), MOVED + SHADES - 1);
        }
    }

    let y = BEFORE_Y + STRIP_H + 8;
    text(px, MARGIN, y, &format!("BEFORE LINE {}", at + 1), MUTED, SMALL);
    right(px, W - MARGIN, y, &count(before), TEXT);
    if before.size() == 2 * after.size() {
        centred(px, y + 18, "DOUBLED", ACCENT);
    }
    window.ends(px, y + 18);
    key(px, &[(KEPT + SHADES - 1, "LINE SKIPPED: SAME VALUE"), (MOVED + SHADES - 1, "LINE RUNS: VALUE MOVES")]);
}

/// Split the set before a line into values that skip the line and values that run it.
fn split(before: &Set, instr: &Instr) -> (Set, Set) {
    let part = |lo, hi| Set::new(clip(&before.ranges, lo, hi));
    match instr.cond.map(|c| match c {
        Cond::Less(y) => (true, y as i128),
        Cond::Greater(y) => (false, y as i128),
    }) {
        None => (Set::new(Vec::new()), part(-BOUND, BOUND)),
        Some((true, y)) => (part(y, BOUND), part(-BOUND, y - 1)),
        Some((false, y)) => (part(-BOUND, y), part(y + 1, BOUND)),
    }
}

fn count(set: &Set) -> String {
    let plural = |n: i128, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "S" });
    format!("{} IN {}", plural(set.size(), "VALUE"), plural(set.ranges.len() as i128, "RANGE"))
}

/// The integers a strip covers, on a linear scale.
struct Window {
    lo: i128,
    /// How many integers fit across the strip.
    len: i128,
}

impl Window {
    /// Holds every span with a little room to spare.
    fn around<const N: usize>(spans: [Option<Iv>; N]) -> Self {
        let spans: Vec<Iv> = spans.into_iter().flatten().collect();
        let lo = spans.iter().map(|s| s.0).min().unwrap_or(TARGET);
        let hi = spans.iter().map(|s| s.1).max().unwrap_or(TARGET);
        let pad = ((hi - lo) / 40).max(4);
        Window { lo: lo - pad, len: hi - lo + 1 + 2 * pad }
    }

    /// Screen position of the middle of `v`.
    fn x(&self, v: i128) -> usize {
        MARGIN + ((2 * (v - self.lo) + 1) * STRIP_W as i128 / (2 * self.len)) as usize
    }

    fn fill(&self, px: &mut [u8], y: usize, h: usize, set: &Set, ramp: u8) {
        for x in 0..STRIP_W {
            let edge = |x: usize| self.lo + x as i128 * self.len / STRIP_W as i128;
            let (lo, hi) = (edge(x), edge(x + 1));
            if let Some(shade) = set.shade(lo, hi.max(lo + 1)) {
                rect(px, MARGIN + x, y, 1, h, ramp + shade);
            }
        }
    }

    /// The values at both ends of the strip.
    fn ends(&self, px: &mut [u8], y: usize) {
        text(px, MARGIN, y, &self.lo.to_string(), MUTED, SMALL);
        right(px, W - MARGIN, y, &(self.lo + self.len - 1).to_string(), MUTED);
    }
}

/// Colour key along the bottom.
fn key(px: &mut [u8], entries: &[(u8, &str)]) {
    let mut x = MARGIN;
    let y = H - FOOTER - 14;
    for &(color, name) in entries {
        rect(px, x, y, 10, 10, color);
        text(px, x + 16, y, name, MUTED, SMALL);
        x += 16 + text_w(name, SMALL) + 24;
    }
}

// ---------------------------------------------------------------- drawing

/// A blank frame with the header filled in.
fn canvas(caption: &str, p1: Option<&String>, p2: Option<&String>) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    header(&mut px, p1, p2);
    centred(&mut px, (HEADER - 5 * SMALL) / 2, caption, MUTED);
    px
}

/// "P1 answer" on the left, "P2 answer" on the right. Muted labels until known.
fn header(px: &mut [u8], p1: Option<&String>, p2: Option<&String>) {
    let y = (HEADER - 5 * BIG) / 2;
    let s1 = p1.map_or("P1".to_string(), |v| format!("P1 {v}"));
    text(px, MARGIN, y, &s1, if p1.is_some() { ACCENT } else { MUTED }, BIG);
    let s2 = p2.map_or("P2".to_string(), |v| format!("P2 {v}"));
    text(px, W - MARGIN - text_w(&s2, BIG), y, &s2, if p2.is_some() { ACCENT } else { MUTED }, BIG);
}

fn progress(px: &mut [u8], done: usize, total: usize) {
    let y = H - FOOTER + 8;
    let w = W - 2 * MARGIN;
    rect(px, MARGIN, y, w, 4, FRAME);
    if let Some(fill) = (w * done.min(total)).checked_div(total) {
        rect(px, MARGIN, y, fill, 4, ACCENT);
    }
}

fn centred(px: &mut [u8], y: usize, s: &str, color: u8) {
    text(px, (W - text_w(s, SMALL)) / 2, y, s, color, SMALL);
}

/// Small text ending at `x`.
fn right(px: &mut [u8], x: usize, y: usize, s: &str, color: u8) {
    text(px, x - text_w(s, SMALL), y, s, color, SMALL);
}

fn palette() -> Vec<u8> {
    #[rustfmt::skip]
    let base: [[u8; 3]; 15] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x7a, 0x8a, 0x9c], // MUTED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x1a, 0x21, 0x29], // PLOT
        [0x9a, 0x80, 0x30], // GOAL
        [0x22, 0x40, 0x5c], // KEPT, sparse to solid
        [0x2a, 0x5a, 0x84],
        [0x33, 0x76, 0xaf],
        [0x3d, 0x94, 0xdc],
        [0x58, 0x30, 0x48], // MOVED, sparse to solid
        [0x7e, 0x3f, 0x62],
        [0xa6, 0x4f, 0x7d],
        [0xd0, 0x60, 0x9a],
    ];
    let mut pal = [[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    pal.concat()
}

/// Two-pixel line between two points.
fn line(px: &mut [u8], (x0, y0): (usize, usize), (x1, y1): (usize, usize), color: u8) {
    let len = x0.abs_diff(x1).max(y0.abs_diff(y1)).max(1);
    for i in 0..=len {
        let x = (x0 * (len - i) + x1 * i) / len;
        let y = (y0 * (len - i) + y1 * i) / len;
        rect(px, x, y, 2, 2, color);
    }
}

fn rect(px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
    for row in y..(y + h).min(H) {
        let start = row * W + x.min(W);
        let end = row * W + (x + w).min(W);
        px[start..end].fill(color);
    }
}

/// Pixel width of `s` in the 3x5 font at `scale`.
fn text_w(s: &str, scale: usize) -> usize {
    (s.chars().count() * 4 * scale).saturating_sub(scale)
}

/// Draw `s` with the 3x5 font at `scale`, top-left at (`x`, `y`). Letters are
/// drawn as capitals.
fn text(px: &mut [u8], x: usize, y: usize, s: &str, color: u8, scale: usize) {
    let char_w = 4 * scale;
    for (n, ch) in s.chars().enumerate() {
        for (r, bits) in glyph(ch.to_ascii_uppercase()).iter().enumerate() {
            for c in 0..3 {
                if bits & (0b100 >> c) != 0 {
                    rect(px, x + n * char_w + c * scale, y + r * scale, scale, scale, color);
                }
            }
        }
    }
}

/// GIF writer that stores each frame as a delta: only the box of pixels that
/// changed since the previous frame, with unchanged pixels left transparent.
struct Writer {
    enc: Encoder<File>,
    /// What the viewer currently shows. `None` before the first frame.
    prev: Option<Vec<u8>>,
}

impl Writer {
    fn new(out: &Path) -> Result<Self, String> {
        let file = File::create(out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
        let mut enc = Encoder::new(file, W as u16, H as u16, &palette()).map_err(|e| e.to_string())?;
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Writer { enc, prev: None })
    }

    fn write(&mut self, px: Vec<u8>, delay: u16) -> Result<(), String> {
        let mut frame = match &self.prev {
            None => Frame::from_indexed_pixels(W as u16, H as u16, px.clone(), None),
            Some(prev) => Self::delta(prev, &px),
        };
        frame.delay = delay;
        frame.dispose = DisposalMethod::Keep;
        self.enc.write_frame(&frame).map_err(|e| e.to_string())?;
        self.prev = Some(px);
        Ok(())
    }

    fn delta(prev: &[u8], px: &[u8]) -> Frame<'static> {
        let changed = |i: usize| prev[i] != px[i];
        let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0, 0);
        for y in 0..H {
            for x in 0..W {
                if changed(y * W + x) {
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
                let i = y * W + x;
                sub.push(if changed(i) { px[i] } else { CLEAR });
            }
        }
        let mut frame = Frame::from_indexed_pixels(bw as u16, bh as u16, sub, Some(CLEAR));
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
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '|' => [0b010, 0b010, 0b010, 0b010, 0b010],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        '<' => [0b001, 0b010, 0b100, 0b010, 0b001],
        '>' => [0b100, 0b010, 0b001, 0b010, 0b100],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    fn render_to(name: &str, input: &str) -> Result<Vec<u8>, String> {
        let out = std::env::temp_dir().join(format!("aoc2026-day11-viz-{name}.gif"));
        let result = render(input, &out);
        let bytes = std::fs::read(&out).unwrap_or_default();
        let _ = std::fs::remove_file(&out);
        result.map(|()| bytes)
    }

    #[test]
    fn renders_example() {
        assert!(render_to("example", &example()).unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn renders_one_line() {
        assert!(render_to("one", "acc = acc + 5").unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn renders_unreachable_target() {
        // 2026 would need a start of 2026, which gets moved, or -2974, which does not.
        let input = "acc = acc + 1\nacc = acc + 5000 if acc > -2000";
        assert_eq!(Story::new(input).unwrap().sets[0].size(), 0);
        assert!(render_to("unreachable", input).unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn rejects_undrawable_programs() {
        assert!(render_to("empty", "").is_err());
        assert!(render_to("long", &"acc = acc + 1\n".repeat(PLOT_W)).is_err());
    }

    #[test]
    fn scenes_match_both_parts() {
        let input = example();
        let story = Story::new(&input).unwrap();
        assert_eq!(story.run.last().unwrap().to_string(), part1(&input).to_string());
        assert_eq!(story.sets[0].size().to_string(), part2(&input).to_string());
    }

    #[test]
    fn samples_are_distinct_and_all_reach_the_target() {
        let input = example();
        let story = Story::new(&input).unwrap();
        // The example has fewer starts than the sample size, so it uses them all.
        assert_eq!(story.samples[0].iter().collect::<HashSet<_>>().len(), 40);
        assert!(story.samples.last().unwrap().iter().all(|&acc| acc == TARGET));
        for (set, samples) in story.sets.iter().zip(&story.samples) {
            assert!(samples.iter().all(|&acc| set.below(acc + 1) > set.below(acc)));
        }
    }

    #[test]
    fn below_counts_members() {
        let set = Set::new(vec![(-3, -1), (5, 5), (8, 10)]);
        let members = [-3, -2, -1, 5, 8, 9, 10];
        for v in -5..13 {
            assert_eq!(set.below(v), members.iter().filter(|&&m| m < v).count() as i128, "{v}");
        }
        assert_eq!(set.spread(7), members);
        assert_eq!(set.spread(2), [-3, 10]);
    }

    #[test]
    fn split_follows_the_condition() {
        let before = Set::new(vec![(0, 9)]);
        for (line, kept, moved) in [
            ("acc = acc + 1", 0, 10),
            ("acc = acc + 1 if acc < 3", 7, 3),
            ("acc = 5 - acc if acc > 3", 4, 6),
        ] {
            let (k, m) = split(&before, &parse_line(line));
            assert_eq!((k.size(), m.size()), (kept, moved), "{line}");
        }
    }
}
