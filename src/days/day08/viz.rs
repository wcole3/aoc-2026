//! Day 8 visualization: growing the seed, then tracing the password back.
//!
//! Part 1 grows the string one step at a time, as `gen_password` does. Step n
//! reads the n letters starting at position n, reverses them and appends them.
//! The string wraps across a grid, each letter coloured by the seed letter it
//! was first copied from. The strip above the grid spells out what the latest
//! step read and wrote, and those cells are shaded in the grid. The password's
//! cells wait as dim gold slots until the string reaches them.
//!
//! Part 2's password starts 10^14 letters further on, far too far to build.
//! Each of its letters is traced back instead, as `resolve_char` does: the
//! letter was written by some step, which copied it from an earlier position,
//! and so on until the position lands in the seed. The hops are arcs over a
//! log-scale axis of positions. Each hop takes a position p to about the square
//! root of 2p, so each arc roughly halves the remaining distance on screen.

use std::fs::File;
use std::ops::Range;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{Input, PART2_SHIFT, parse_input};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const ACCENT: u8 = 4;
const READ_BG: u8 = 5;
const WRITE_BG: u8 = 6;
const ARC: u8 = 7;
const PW_SLOT: u8 = 16;
/// First of `ORIGINS` colours, one per seed position (wrapping round).
const ORIGIN: u8 = 8;
const ORIGINS: usize = 8;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 31;
const PALETTE_LEN: usize = 32;

const W: usize = 728;
const H: usize = 416;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;
/// Top of the drawing area under the header.
const TOP: usize = 48;

// Part 1: a two-row strip for the latest step, the string grid, then a key.
const STRIP_Y: usize = TOP + 4;
const STRIP_ROW: usize = 16;
const LABEL_W: usize = 72;
/// Room on the right of the strip for the step number and length.
const STRIP_RIGHT: usize = 120;
const GRID_Y: usize = STRIP_Y + 2 * STRIP_ROW + 8;
const GRID_BOTTOM: usize = H - FOOTER - 36;
const GRID_W: usize = W - 2 * MARGIN;
const GRID_H: usize = GRID_BOTTOM - GRID_Y;
const KEY_Y: usize = GRID_BOTTOM + 12;
/// Cell sizes to try, largest first. Only the largest has room for letters.
const CELLS: [(usize, usize); 4] = [(8, 12), (4, 4), (2, 2), (1, 1)];

/// Steps shown one per frame before the run speeds up.
const SLOW_STEPS: usize = 6;
/// Most frames for the remaining steps.
const FAST_FRAMES: usize = 40;

// Part 2: the log axis with hop arcs above it, then the hop log and password.
const AX0: usize = MARGIN + 8;
const AX1: usize = W - MARGIN - 8;
const AXIS_Y: usize = 200;
const ARC_MAX: f64 = 116.0;
const HOPS_Y: usize = 236;
const HOP_ROW: usize = 13;
const HOP_ROWS: usize = (H - FOOTER - 8 - (HOPS_Y + 18)) / HOP_ROW;
const PW_X: usize = 488;

/// Most frames for the letters traced after the first.
const TRACE_FRAMES: usize = 30;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    validate(input)?;
    let pz = parse_input(input);
    let grown = Grown::new(&pz);
    let grid = Grid::fit(grown.text.len())
        .ok_or_else(|| format!("part 1 string has {} letters, too many to draw", grown.text.len()))?;
    let mut enc = Writer::new(out)?;
    let p1 = grow_scene(&pz, &grown, &grid, &mut enc)?;
    trace_scene(&pz, &p1, &mut enc)
}

/// Check the three lines so `parse_input` cannot panic and the string can grow.
fn validate(input: &str) -> Result<(), String> {
    let mut lines = input.lines();
    let seed = field(&mut lines, "Seed: ")?;
    let start = number(field(&mut lines, "Password start: ")?)?;
    let length = number(field(&mut lines, "Password length: ")?)?;
    // With 3+ letters every step can read its chunk, so the string never stalls.
    if seed.len() < 3 || !seed.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(format!("bad seed {seed:?}: expected 3 or more ASCII letters"));
    }
    if start == 0 || length == 0 {
        return Err("password start and length must be at least 1".into());
    }
    let cap = GRID_W * GRID_H;
    match (start - 1).checked_add(length) {
        Some(need) if need <= cap => Ok(()),
        _ => Err(format!("part 1 needs more letters than the grid can show ({cap})")),
    }
}

fn field<'a>(lines: &mut std::str::Lines<'a>, prefix: &str) -> Result<&'a str, String> {
    let line = lines.next().ok_or_else(|| format!("missing '{prefix}' line"))?;
    line.split(prefix).nth(1).ok_or_else(|| format!("bad line {line:?}: expected '{prefix}...'"))
}

fn number(s: &str) -> Result<usize, String> {
    s.parse().map_err(|_| format!("bad number {s:?}"))
}

/// The part 1 string, built the way `gen_password` builds it, with the seed
/// position each letter was copied from.
struct Grown {
    text: Vec<u8>,
    origin: Vec<usize>,
    seed_len: usize,
    /// Steps taken. Step n appends n letters, and every step from 1 appends.
    steps: usize,
    /// Password letters, 0-based.
    password: Range<usize>,
}

impl Grown {
    fn new(pz: &Input) -> Self {
        let seed = pz.seed.as_bytes();
        let password = pz.start - 1..pz.start - 1 + pz.length;
        let mut text = seed.to_vec();
        let mut origin: Vec<usize> = (0..seed.len()).collect();
        let mut n = 0;
        while text.len() < password.end {
            n += 1;
            for i in (n - 1..2 * n - 1).rev() {
                text.push(text[i]);
                origin.push(origin[i]);
            }
        }
        Grown { text, origin, seed_len: seed.len(), steps: n, password }
    }

    fn len_after(&self, step: usize) -> usize {
        chunk_start(self.seed_len, step + 1)
    }

    fn answer(&self) -> String {
        self.text[self.password.clone()].iter().map(|&b| b as char).collect()
    }
}

/// Where step `n` appends its chunk. Every step appends once the seed has 3+
/// letters, so chunk n follows chunks 1 to n - 1.
fn chunk_start(seed_len: usize, n: usize) -> usize {
    seed_len + n * (n - 1) / 2
}

/// The step whose chunk holds position `p`, for `p` past the seed.
fn chunk_of(seed_len: usize, p: usize) -> usize {
    let q = (p - seed_len) as f64;
    let mut n = (((1.0 + (1.0 + 8.0 * q).sqrt()) / 2.0) as usize).max(1);
    while chunk_start(seed_len, n) > p {
        n -= 1;
    }
    while chunk_start(seed_len, n + 1) <= p {
        n += 1;
    }
    n
}

/// One jump back: the letter at `from` was written by step `n`, copied from `to`.
struct Hop {
    from: usize,
    n: usize,
    to: usize,
}

/// Every jump from a position back into the seed.
struct Chain {
    start: usize,
    hops: Vec<Hop>,
    /// Seed position the chain ends on.
    end: usize,
}

impl Chain {
    fn new(seed_len: usize, start: usize) -> Self {
        let mut p = start;
        let mut hops = Vec::new();
        while p >= seed_len {
            let n = chunk_of(seed_len, p);
            let j = p - chunk_start(seed_len, n);
            // chunk[j] = string_at_step[2n - 2 - j], as in `resolve_char`
            let to = 2 * n - 2 - j;
            hops.push(Hop { from: p, n, to });
            p = to;
        }
        Chain { start, hops, end: p }
    }
}

/// Letters with the seed position each came from, for colouring.
type Letters = Vec<(u8, usize)>;

fn origin_colour(s: usize) -> u8 {
    ORIGIN + (s % ORIGINS) as u8
}

// ---------------------------------------------------------------- part 1

/// The string wrapped into rows of cells.
struct Grid {
    cw: usize,
    ch: usize,
    cols: usize,
    x0: usize,
}

impl Grid {
    fn fit(len: usize) -> Option<Self> {
        let &(cw, ch) = CELLS.iter().find(|&&(cw, ch)| (GRID_W / cw) * (GRID_H / ch) >= len)?;
        let cols = GRID_W / cw;
        Some(Grid { cw, ch, cols, x0: MARGIN + (GRID_W - cols * cw) / 2 })
    }

    fn letters(&self) -> bool {
        self.cw == CELLS[0].0
    }

    fn cell(&self, i: usize) -> (usize, usize) {
        (self.x0 + (i % self.cols) * self.cw, GRID_Y + (i / self.cols) * self.ch)
    }

    /// A cell filled solid, with a 1px gap when cells are big enough for one.
    fn fill(&self, px: &mut [u8], i: usize, color: u8) {
        let (x, y) = self.cell(i);
        let gap = usize::from(self.cw >= 4);
        rect(px, x, y, self.cw - gap, self.ch - gap, color);
    }
}

#[derive(Clone, Copy)]
enum Shown {
    Seed,
    Step(usize),
    Done,
}

/// Grow the string step by step. Returns the part 1 password.
fn grow_scene(pz: &Input, g: &Grown, grid: &Grid, enc: &mut Writer) -> Result<String, String> {
    let answer = g.answer();
    let frame = |shown| p1_frame(pz, g, grid, shown, &answer);
    enc.write(frame(Shown::Seed), 150)?;

    let batch = g.steps.saturating_sub(SLOW_STEPS).div_ceil(FAST_FRAMES).max(1);
    let mut step = 0;
    while step < g.steps {
        let (next, delay) = if step < SLOW_STEPS { (step + 1, 45) } else { ((step + batch).min(g.steps), 6) };
        enc.write(frame(Shown::Step(next)), delay)?;
        step = next;
    }
    enc.write(frame(Shown::Done), 300)?;
    Ok(answer)
}

fn p1_frame(pz: &Input, g: &Grown, grid: &Grid, shown: Shown, answer: &str) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    let (len, step) = match shown {
        Shown::Seed => (g.seed_len, None),
        Shown::Step(n) => (g.len_after(n), Some(n)),
        Shown::Done => (g.text.len(), None),
    };
    let done = matches!(shown, Shown::Done);
    let read = step.map_or(0..0, |n| n - 1..2 * n - 1);
    let written = step.map_or(0..0, |n| len - n..len);

    for i in 0..len.max(g.password.end) {
        let in_pw = g.password.contains(&i);
        if i >= len {
            // A cell the string has not reached yet, gold if it holds the password.
            grid.fill(&mut px, i, if in_pw { PW_SLOT } else { FRAME });
            continue;
        }
        let bg = if done && in_pw {
            Some(ACCENT)
        } else if written.contains(&i) {
            Some(WRITE_BG)
        } else if read.contains(&i) {
            Some(READ_BG)
        } else {
            None
        };
        let colour = origin_colour(g.origin[i]);
        if grid.letters() {
            let (x, y) = grid.cell(i);
            if let Some(b) = bg {
                rect(&mut px, x, y, grid.cw, grid.ch, b);
            }
            let fg = if bg == Some(ACCENT) { BG } else { colour };
            text(&mut px, x + 1, y + 1, &(g.text[i] as char).to_string(), fg, SMALL);
            if in_pw && !done {
                rect(&mut px, x, y + grid.ch - 1, grid.cw, 1, MUTED);
            }
        } else {
            let c = match bg {
                Some(ACCENT) => ACCENT,
                Some(READ_BG) => TEXT,
                _ => colour,
            };
            grid.fill(&mut px, i, c);
        }
    }

    // The strip: what the latest step read and wrote.
    let letters = |r: Range<usize>| -> Letters { r.map(|i| (g.text[i], g.origin[i])).collect() };
    let (rows, right): ([(&str, Letters); 2], [String; 2]) = match shown {
        Shown::Seed => (
            [("SEED", letters(0..g.seed_len)), ("", Vec::new())],
            [String::new(), format!("NEED {}", g.password.end)],
        ),
        Shown::Step(n) => {
            let r = letters(read.clone());
            let w = r.iter().rev().copied().collect();
            ([("READ", r), ("WRITE", w)], [format!("STEP {n}"), format!("LEN {len}")])
        }
        Shown::Done => (
            [("PASSWORD", letters(g.password.clone())), ("", Vec::new())],
            [format!("STEP {}", g.steps), format!("LEN {len}")],
        ),
    };
    for (row, ((label, chars), side)) in rows.iter().zip(&right).enumerate() {
        let y = STRIP_Y + row * STRIP_ROW;
        text(&mut px, MARGIN, y, label, MUTED, SMALL);
        strip_letters(&mut px, MARGIN + LABEL_W, y, chars);
        text(&mut px, W - MARGIN - text_w(side, SMALL), y, side, TEXT, SMALL);
    }

    draw_key(&mut px, g);

    let caption = match shown {
        Shown::Seed => "GROW THE SEED".to_string(),
        Shown::Step(_) => "READ, REVERSE, APPEND".to_string(),
        Shown::Done => format!("PASSWORD AT {}", pz.start),
    };
    centred(&mut px, &caption);
    header(&mut px, done.then_some(answer), None);
    progress(&mut px, len.min(g.password.end), g.password.end);
    px
}

/// A run of coloured letters, cut short with '-' if it runs out of room.
fn strip_letters(px: &mut [u8], x: usize, y: usize, chars: &[(u8, usize)]) {
    let room = (W - 2 * MARGIN - LABEL_W - STRIP_RIGHT) / (4 * SMALL);
    for (k, &(ch, origin)) in chars.iter().enumerate().take(room) {
        let (s, c) = if k + 1 == room && chars.len() > room {
            ('-', MUTED)
        } else {
            (ch as char, origin_colour(origin))
        };
        text(px, x + k * 4 * SMALL, y, &s.to_string(), c, SMALL);
    }
}

/// Seed letters in their colours on the left, shading swatches on the right.
fn draw_key(px: &mut [u8], g: &Grown) {
    let label = "FROM SEED";
    text(px, MARGIN, KEY_Y, label, MUTED, SMALL);
    let x = MARGIN + text_w(label, SMALL) + 4 * SMALL;
    let seed: Vec<(u8, usize)> = g.text[..g.seed_len].iter().copied().zip(0..).collect();
    for (k, &(ch, s)) in seed.iter().enumerate().take(ORIGINS * 2) {
        text(px, x + k * 4 * SMALL, KEY_Y, &(ch as char).to_string(), origin_colour(s), SMALL);
    }

    let mut right = W - MARGIN;
    for (colour, name) in [(ACCENT, "PASSWORD"), (WRITE_BG, "WRITTEN"), (READ_BG, "READ")] {
        let tw = text_w(name, SMALL);
        right -= tw;
        text(px, right, KEY_Y, name, MUTED, SMALL);
        right -= 16;
        rect(px, right, KEY_Y, 10, 10, colour);
        right -= 16;
    }
}

// ---------------------------------------------------------------- part 2

/// Positions to pixels: log10(p + 1) across the axis.
struct Axis {
    decades: f64,
}

impl Axis {
    fn x(&self, p: usize) -> f64 {
        AX0 as f64 + (AX1 - AX0) as f64 * ((p as f64 + 1.0).log10() / self.decades)
    }
}

/// Trace every part 2 password letter back to the seed.
fn trace_scene(pz: &Input, p1: &str, enc: &mut Writer) -> Result<(), String> {
    let seed = pz.seed.as_bytes();
    let first = pz.start - 1 + PART2_SHIFT;
    let chains: Vec<Chain> = (first..first + pz.length).map(|p| Chain::new(seed.len(), p)).collect();
    let axis = Axis { decades: ((first + pz.length) as f64).log10() };
    let scene = Trace { seed, chains: &chains, axis: &axis, p1 };

    let intro = format!("1E{} LETTERS FURTHER ON", PART2_SHIFT.ilog10());
    enc.write(scene.frame(0, 0, &intro), 150)?;
    let hops = chains[0].hops.len();
    for h in 1..=hops {
        let delay = if h == hops { 180 } else { 70 };
        enc.write(scene.frame(0, h, "FOLLOW EACH COPY BACK"), delay)?;
    }

    let batch = (chains.len() - 1).div_ceil(TRACE_FRAMES).max(1);
    let mut k = 0;
    while k + 1 < chains.len() {
        k = (k + batch).min(chains.len() - 1);
        let h = chains[k].hops.len();
        enc.write(scene.frame(k, h, "FOLLOW EACH COPY BACK"), 18)?;
    }
    let last = chains.len() - 1;
    enc.write(scene.frame(last, chains[last].hops.len(), "PASSWORD FOUND"), 400)
}

struct Trace<'a> {
    seed: &'a [u8],
    chains: &'a [Chain],
    axis: &'a Axis,
    p1: &'a str,
}

impl Trace<'_> {
    /// Letters before `cur` are traced; letter `cur` shows its first `hops` hops.
    fn frame(&self, cur: usize, hops: usize, caption: &str) -> Vec<u8> {
        let mut px = vec![BG; W * H];
        let finished = |k: usize| k < cur || (k == cur && hops == self.chains[k].hops.len());
        let ax = &self.axis;

        text(&mut px, MARGIN, TOP + 4, "POSITION IN THE STRING, LOG SCALE", MUTED, SMALL);

        // Axis, decade ticks and labels.
        rect(&mut px, AX0, AXIS_Y, AX1 - AX0 + 1, 1, MUTED);
        for d in 0..=ax.decades.floor() as u32 {
            let x = ax.x(10usize.pow(d) - 1).round() as usize;
            rect(&mut px, x, AXIS_Y + 1, 1, 4, MUTED);
            if d % 2 == 0 {
                let label = format!("1E{d}");
                let lx = x.saturating_sub(text_w(&label, SMALL) / 2);
                text(&mut px, lx, AXIS_Y + 8, &label, MUTED, SMALL);
            }
        }
        text(&mut px, AX0, AXIS_Y + 22, "SEED", MUTED, SMALL);
        let pw = "PASSWORD";
        text(&mut px, AX1 + 1 - text_w(pw, SMALL), AXIS_Y + 22, pw, MUTED, SMALL);

        // Hops: traced letters dim, the current one bright, its newest hop gold.
        for chain in &self.chains[..cur] {
            for hop in &chain.hops {
                arc(&mut px, ax.x(hop.from), ax.x(hop.to), ARC);
            }
        }
        let chain = &self.chains[cur];
        for (h, hop) in chain.hops[..hops].iter().enumerate() {
            let colour = if h + 1 == hops { ACCENT } else { TEXT };
            arc(&mut px, ax.x(hop.from), ax.x(hop.to), colour);
        }

        // Seed letters on the axis, drawn over the arcs that land on them.
        for s in 0..self.seed.len() {
            let (x0, x1) = (ax.x(s), ax.x(s + 1));
            let w = (x1.round() - x0.round()).max(1.0) as usize;
            rect(&mut px, x0.round() as usize, AXIS_Y - 2, w, 5, origin_colour(s));
        }
        let start = ax.x(chain.start).round() as usize;
        rect(&mut px, start.saturating_sub(1), AXIS_Y - 4, 3, 9, ACCENT);
        if finished(cur) {
            let x = (ax.x(chain.end) + ax.x(chain.end + 1)) / 2.0;
            ring(&mut px, x, AXIS_Y as f64, 6.0, 8.0, ACCENT);
        }

        self.hop_log(&mut px, cur, hops);
        self.password(&mut px, cur, &finished);

        centred(&mut px, caption);
        let all = finished(self.chains.len() - 1);
        let p2 = all.then(|| self.chains.iter().map(|c| self.seed[c.end] as char).collect::<String>());
        header(&mut px, Some(self.p1), p2.as_deref());
        let done = (0..self.chains.len()).filter(|&k| finished(k)).count();
        progress(&mut px, done, self.chains.len());
        px
    }

    /// The current letter's hops, newest last, ending on its seed letter.
    fn hop_log(&self, px: &mut [u8], cur: usize, hops: usize) {
        let chain = &self.chains[cur];
        let title = format!("LETTER {} OF {}", cur + 1, self.chains.len());
        text(px, MARGIN, HOPS_Y, &title, TEXT, SMALL);

        let last = self.chains.last().expect("password has letters");
        let pw = digits(last.start + 1);
        let nw = digits(self.chains.iter().filter_map(|c| c.hops.first()).map(|h| h.n).max().unwrap_or(1));
        // Each row: its text, colour, and a seed letter to append in its own colour.
        type Row = (String, u8, Option<(u8, usize)>);
        let mut rows: Vec<Row> = chain.hops[..hops]
            .iter()
            .map(|hop| (format!("{:>pw$} STEP {:<nw$} FROM {}", hop.from + 1, hop.n, hop.to + 1), MUTED, None))
            .collect();
        if let Some(r) = rows.last_mut() {
            r.1 = TEXT;
        }
        if hops == 0 {
            rows.push((format!("{:>pw$}", chain.start + 1), TEXT, None));
        } else if hops == chain.hops.len() {
            let row = format!("{:>pw$} IS SEED LETTER ", chain.end + 1);
            rows.push((row, TEXT, Some((self.seed[chain.end], chain.end))));
        }
        let skip = rows.len().saturating_sub(HOP_ROWS);
        for (i, (s, colour, letter)) in rows.iter().skip(skip).enumerate() {
            let y = HOPS_Y + 18 + i * HOP_ROW;
            text(px, MARGIN, y, s, *colour, SMALL);
            if let Some((ch, origin)) = *letter {
                let x = MARGIN + s.chars().count() * 4 * SMALL;
                text(px, x, y, &(ch as char).to_string(), origin_colour(origin), SMALL);
            }
        }
    }

    /// The part 2 password so far: traced letters, '?' for the current one.
    fn password(&self, px: &mut [u8], cur: usize, finished: &dyn Fn(usize) -> bool) {
        text(px, PW_X, HOPS_Y, "PASSWORD", MUTED, SMALL);
        let pitch = 4 * BIG;
        let cols = (W - MARGIN - PW_X) / pitch;
        for (k, chain) in self.chains.iter().enumerate() {
            let (ch, colour) = if finished(k) {
                (self.seed[chain.end] as char, origin_colour(chain.end))
            } else if k == cur {
                ('?', ACCENT)
            } else {
                ('-', FRAME)
            };
            let (x, y) = (PW_X + (k % cols) * pitch, HOPS_Y + 18 + (k / cols) * (6 * BIG + 2));
            if y + 5 * BIG < H - FOOTER {
                text(px, x, y, &ch.to_string(), colour, BIG);
            }
        }
    }
}

fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}

/// Parabolic arc above the axis from `x0` down to `x1`, taller for longer hops.
fn arc(px: &mut [u8], x0: f64, x1: f64, color: u8) {
    let dx = (x0 - x1).abs();
    let h = (dx * 0.5).clamp(3.0, ARC_MAX);
    let steps = (dx as usize).max(4);
    let base = AXIS_Y as f64;
    let mut prev = (x0, base);
    for s in 1..=steps {
        let t = s as f64 / steps as f64;
        let next = (x0 + (x1 - x0) * t, base - 4.0 * h * t * (1.0 - t));
        line_px(px, prev.0, prev.1, next.0, next.1, color);
        prev = next;
    }
}

// ---------------------------------------------------------------- drawing

/// Caption centred in the header, between the two answers.
fn centred(px: &mut [u8], caption: &str) {
    let tw = text_w(caption, SMALL);
    text(px, (W - tw) / 2, (HEADER - 5 * SMALL) / 2, caption, MUTED, SMALL);
}

/// "P1 answer" on the left, "P2 answer" on the right. Muted labels until known.
fn header(px: &mut [u8], p1: Option<&str>, p2: Option<&str>) {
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

fn palette() -> Vec<u8> {
    #[rustfmt::skip]
    let base: [[u8; 3]; 17] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x5b, 0x6b, 0x7d], // MUTED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x1d, 0x35, 0x57], // READ_BG
        [0x4a, 0x25, 0x45], // WRITE_BG
        [0x39, 0x42, 0x4e], // ARC
        [0xf8, 0x71, 0x71], // ORIGIN + 0..8
        [0xfb, 0x92, 0x3c],
        [0xa3, 0xe6, 0x35],
        [0x4a, 0xde, 0x80],
        [0x2d, 0xd4, 0xbf],
        [0x60, 0xa5, 0xfa],
        [0xa7, 0x8b, 0xfa],
        [0xf4, 0x72, 0xb6],
        [0x5c, 0x4d, 0x1c], // PW_SLOT
    ];
    let mut pal = [[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    pal.concat()
}

fn rect(px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
    for row in y..(y + h).min(H) {
        let start = row * W + x.min(W);
        let end = row * W + (x + w).min(W);
        px[start..end].fill(color);
    }
}

/// Pixels whose centres lie between radius `r0` and `r1` of (`cx`, `cy`).
fn ring(px: &mut [u8], cx: f64, cy: f64, r0: f64, r1: f64, color: u8) {
    let x0 = (cx - r1).floor().max(0.0) as usize;
    let y0 = (cy - r1).floor().max(0.0) as usize;
    let x1 = ((cx + r1).ceil() as usize).min(W - 1);
    let y1 = ((cy + r1).ceil() as usize).min(H - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= r1 * r1 && d2 >= r0 * r0 {
                px[y * W + x] = color;
            }
        }
    }
}

/// Bresenham line between two points, rounded to pixel centres.
fn line_px(px: &mut [u8], x0: f64, y0: f64, x1: f64, y1: f64, color: u8) {
    let (mut x, mut y) = (x0.round() as i64, y0.round() as i64);
    let (xe, ye) = (x1.round() as i64, y1.round() as i64);
    let (dx, dy) = ((xe - x).abs(), -(ye - y).abs());
    let (sx, sy) = (if x < xe { 1 } else { -1 }, if y < ye { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        if (0..W as i64).contains(&x) && (0..H as i64).contains(&y) {
            px[y as usize * W + x as usize] = color;
        }
        if x == xe && y == ye {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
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
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '?' => [0b111, 0b001, 0b010, 0b000, 0b010],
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
        let out = std::env::temp_dir().join("aoc2026-day08-viz-test.gif");
        render(&example(), &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn grown_matches_part1() {
        let input = example();
        let g = Grown::new(&parse_input(&input));
        assert_eq!(g.answer(), super::super::part1(&input).to_string());
        assert_eq!(g.text.len(), g.len_after(g.steps));
    }

    #[test]
    fn chains_match_grown_string() {
        for seed in ["abc", "abcde", "fbgqtsvj"] {
            let pz = Input { seed: seed.into(), start: 1, length: 3000 };
            let g = Grown::new(&pz);
            for (p, &ch) in g.text.iter().enumerate() {
                let chain = Chain::new(seed.len(), p);
                assert_eq!(seed.as_bytes()[chain.end], ch, "{seed} at {p}");
                assert_eq!(chain.end, g.origin[p], "{seed} at {p}");
            }
        }
    }

    #[test]
    fn chains_match_part2() {
        let input = example();
        let pz = parse_input(&input);
        let first = pz.start - 1 + PART2_SHIFT;
        let got: String = (first..first + pz.length)
            .map(|p| pz.seed.as_bytes()[Chain::new(pz.seed.len(), p).end] as char)
            .collect();
        assert_eq!(got, super::super::part2(&input).to_string());
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day08-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("Seed: abcde\nPassword start: 60", &out).is_err());
        assert!(render("Seed: ab\nPassword start: 1\nPassword length: 5", &out).is_err());
        assert!(render("Seed: abc\nPassword start: 0\nPassword length: 5", &out).is_err());
        assert!(render("Seed: abc\nPassword start: x\nPassword length: 5", &out).is_err());
        assert!(render("Seed: abc\nPassword start: 9999999\nPassword length: 5", &out).is_err());
    }
}
