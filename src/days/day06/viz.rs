//! Day 6 visualization: rebuilding the light grid from its connection list.
//!
//! Part 1 shows two panels. On the left every light sits in a square by ID
//! order, which says nothing about where it really is. On the right the solver
//! rebuilds the grid in its own order: a corner (a light with two connections),
//! the first row and first column (walking lights with at most three), then each
//! interior cell as the one unplaced light joined to both the cell above and
//! the cell to the left. Placed lights take a colour from their grid position,
//! so the right panel becomes a smooth gradient and the left becomes confetti.
//! A thin line links each newly placed light's ID slot to its grid cell.
//!
//! Part 2 lays the rebuilt grid on the puzzle's coordinate plane with light 1
//! pinned to its target. The grid turns through all 8 orientations the solver
//! tries. After each turn, lights 2 and 3 are checked against their targets,
//! with red lines showing any miss. Only one orientation fits. The grid then
//! settles in that orientation and light 2026 is marked where it lands.

use std::collections::HashMap;
use std::fs::File;
use std::ops::Range;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{build_grid, load_adj_list};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const PROGRESS: u8 = 4;
const ACCENT: u8 = 5;
const GOOD: u8 = 6;
const BAD: u8 = 7;
const LINK: u8 = 8;
const SLOT: u8 = 9;
/// Grid-position colour for band (`i`, `j`) is `GRAD + i * GRAD_STEPS + j`.
const GRAD: u8 = 16;
const GRAD_STEPS: usize = 8;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 127;
const PALETTE_LEN: usize = 128;

/// Gradient corner colours: top-left, top-right, bottom-left, bottom-right.
const CORNERS: [[f64; 3]; 4] = [
    [45.0, 212.0, 191.0],  // teal
    [168.0, 85.0, 247.0],  // violet
    [249.0, 138.0, 44.0],  // orange
    [239.0, 68.0, 68.0],   // red
];

const W: usize = 728;
const H: usize = 416;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;
/// Top of the drawing area under the header.
const TOP: usize = 48;
/// Baseline row for panel labels and captions.
const CAPTION_Y: usize = H - FOOTER - 14;

// Part 1 layout: two square panels side by side.
const PANEL: usize = 328;
const LEFT_X: usize = MARGIN;
const RIGHT_X: usize = W - MARGIN - PANEL;
const MAX_PITCH: usize = 24;

// Part 2 layout: the coordinate plane, with room for axis labels.
const PLANE_X: usize = MARGIN + 28;
const PLANE_Y: usize = TOP + 14;
const PLANE_W: usize = W - MARGIN - PLANE_X;
const PLANE_H: usize = CAPTION_Y - 8 - PLANE_Y;

const EDGE_FRAMES: usize = 20;
const FILL_FRAMES: usize = 60;
const TWEEN: usize = 6;

/// Puzzle targets for lights 1, 2 and 3, as in the solver.
const TARGETS: [(u32, (i64, i64)); 3] = [(1, (47, 30)), (2, (29, 59)), (3, (56, 35))];
/// Light whose position part 2 asks for.
const ASKED: u32 = 2026;

/// Swap axes, then sign of each axis. Same order the solver tries them in.
type Orient = (bool, i64, i64);
const ORIENTS: [Orient; 8] = [
    (false, 1, 1),
    (false, 1, -1),
    (false, -1, 1),
    (false, -1, -1),
    (true, 1, 1),
    (true, 1, -1),
    (true, -1, 1),
    (true, -1, -1),
];

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    validate(input)?;
    let grid = build_grid(&load_adj_list(input)).ok_or("connections do not form a square grid")?;
    let lights = Lights::new(grid);

    let mut enc = Writer::new(out)?;
    let p1 = part1_scene(&lights, &mut enc)?;
    part2_scene(&lights, &mut enc, p1)?;
    Ok(())
}

/// Check the `id-id,id,...` format so the solver's parser cannot panic.
fn validate(input: &str) -> Result<(), String> {
    let mut any = false;
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        any = true;
        let bad = || format!("bad line {line:?}: expected id-id,id,...");
        let (u, vs) = line.split_once('-').ok_or_else(bad)?;
        u.parse::<u32>().map_err(|_| bad())?;
        for v in vs.split(',') {
            v.parse::<u32>().map_err(|_| bad())?;
        }
    }
    if any { Ok(()) } else { Err("empty input".into()) }
}

/// The rebuilt grid plus lookups the drawing needs.
struct Lights {
    s: usize,
    grid: Vec<Vec<u32>>,
    /// Light IDs in ascending order: the left panel's layout.
    ids: Vec<u32>,
    /// Grid cell of each light.
    pos: HashMap<u32, (usize, usize)>,
    /// Cells in the order the solver fills them.
    order: Vec<(usize, usize)>,
    /// `rank[r][c]` is the index of cell (r, c) in `order`.
    rank: Vec<Vec<usize>>,
}

impl Lights {
    fn new(grid: Vec<Vec<u32>>) -> Self {
        let grid = canonical(grid);
        let s = grid.len();
        let mut ids: Vec<u32> = grid.iter().flatten().copied().collect();
        ids.sort_unstable();
        let mut pos = HashMap::new();
        for (r, row) in grid.iter().enumerate() {
            for (c, &id) in row.iter().enumerate() {
                pos.insert(id, (r, c));
            }
        }
        let order = Self::fill_order(s);
        let mut rank = vec![vec![0; s]; s];
        for (k, &(r, c)) in order.iter().enumerate() {
            rank[r][c] = k;
        }
        Lights { s, grid, ids, pos, order, rank }
    }

    /// Corner, rest of the first row, rest of the first column, then the
    /// interior row by row. Mirrors `build_grid`.
    fn fill_order(s: usize) -> Vec<(usize, usize)> {
        let mut order = vec![(0, 0)];
        order.extend((1..s).map(|c| (0, c)));
        order.extend((1..s).map(|r| (r, 0)));
        for r in 1..s {
            order.extend((1..s).map(|c| (r, c)));
        }
        order
    }

    fn n(&self) -> usize {
        self.s * self.s
    }

    /// Connections a light at (r, c) has: its in-grid neighbours.
    fn degree(&self, r: usize, c: usize) -> usize {
        let last = self.s - 1;
        4 - [r == 0, r == last, c == 0, c == last].iter().filter(|&&b| b).count()
    }

    fn grad(&self, r: usize, c: usize) -> u8 {
        let band = |v: usize| (v * GRAD_STEPS / self.s).min(GRAD_STEPS - 1);
        GRAD + (band(r) * GRAD_STEPS + band(c)) as u8
    }
}

/// The solver starts from whichever corner a `HashMap` yields first, so its grid
/// comes out in any of 8 orientations. Pick the one with the smallest ID in the
/// top-left and the smaller of its two neighbours to the right, so renders repeat.
fn canonical(grid: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
    let s = grid.len();
    let transpose = |g: &Vec<Vec<u32>>| (0..s).map(|r| (0..s).map(|c| g[c][r]).collect()).collect();
    let flip = |g: &Vec<Vec<u32>>| g.iter().rev().cloned().collect::<Vec<_>>();
    let mut best = grid;
    let mut g = best.clone();
    for k in 0..8 {
        g = if k % 2 == 0 { transpose(&g) } else { flip(&g) };
        if (g[0][0], g[0][1]) < (best[0][0], best[0][1]) {
            best = g.clone();
        }
    }
    best
}

/// Square panels for part 1, sized to the grid.
struct Panels {
    pitch: usize,
    left: (usize, usize),
    right: (usize, usize),
}

impl Panels {
    fn new(s: usize) -> Self {
        let pitch = (PANEL / s).clamp(1, MAX_PITCH);
        let pad = (PANEL - pitch * s) / 2;
        Panels { pitch, left: (LEFT_X + pad, TOP + pad), right: (RIGHT_X + pad, TOP + pad) }
    }

    /// Centre of slot (r, c) in a panel with top-left `origin`.
    fn centre(&self, origin: (usize, usize), r: usize, c: usize) -> (f64, f64) {
        let half = self.pitch as f64 / 2.0;
        (
            (origin.0 + c * self.pitch) as f64 + half,
            (origin.1 + r * self.pitch) as f64 + half,
        )
    }

    fn dot(&self, px: &mut [u8], origin: (usize, usize), r: usize, c: usize, color: u8) {
        let size = self.pitch.saturating_sub(2).max(1);
        let inset = (self.pitch - size) / 2;
        rect(px, origin.0 + c * self.pitch + inset, origin.1 + r * self.pitch + inset, size, size, color);
    }
}

/// What part 1 shows in one frame.
struct P1State<'a> {
    /// Cells `order[..placed]` are filled.
    placed: usize,
    /// Cells placed this frame, drawn white and linked to their ID slot.
    fresh: Range<usize>,
    /// Colour unplaced lights by connection count.
    degrees: bool,
    caption: &'a str,
    /// Mark the centre light and show the answer.
    answer: Option<u32>,
}

/// Rebuild the grid in the solver's order. Returns the centre light.
fn part1_scene(l: &Lights, enc: &mut Writer) -> Result<u32, String> {
    let panels = Panels::new(l.s);
    let n = l.n();
    let s = l.s;
    let centre = l.grid[s / 2][s / 2];
    let frame = |st: &P1State| p1_frame(l, &panels, st);
    let idle = |placed, degrees, caption| P1State { placed, fresh: 0..0, degrees, caption, answer: None };

    enc.write(frame(&idle(0, false, "LIGHTS LAID OUT BY ID")), 120)?;
    enc.write(frame(&idle(0, true, "2 LINKS = CORNER, 3 LINKS = EDGE")), 160)?;

    let corner = P1State { placed: 1, fresh: 0..1, degrees: true, caption: "START AT A CORNER", answer: None };
    enc.write(frame(&corner), 80)?;

    let phases = [
        (1..s, EDGE_FRAMES, 5, "FIRST ROW: WALK THE EDGE LIGHTS"),
        (s..2 * s - 1, EDGE_FRAMES, 5, "FIRST COLUMN: WALK THE EDGE LIGHTS"),
        (2 * s - 1..n, FILL_FRAMES, 5, "FILL: SHARED NEIGHBOR OF UP AND LEFT"),
    ];
    for (range, frames, delay, caption) in phases {
        if range.is_empty() {
            continue;
        }
        let batch = range.len().div_ceil(frames).max(1);
        let mut k = range.start;
        while k < range.end {
            let end = (k + batch).min(range.end);
            let st = P1State { placed: end, fresh: k..end, degrees: true, caption, answer: None };
            enc.write(frame(&st), delay)?;
            k = end;
        }
        enc.write(frame(&idle(range.end, true, caption)), 40)?;
    }

    let done = P1State { placed: n, fresh: 0..0, degrees: true, caption: "CENTER LIGHT", answer: Some(centre) };
    enc.write(frame(&done), 300)?;
    Ok(centre)
}

fn p1_frame(l: &Lights, p: &Panels, st: &P1State) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    let s = l.s;
    let color = |r: usize, c: usize| {
        let k = l.rank[r][c];
        if k < st.placed {
            if st.fresh.contains(&k) { TEXT } else { l.grad(r, c) }
        } else if st.degrees {
            match l.degree(r, c) {
                2 => ACCENT,
                3 => PROGRESS,
                _ => MUTED,
            }
        } else {
            MUTED
        }
    };

    // Links behind the dots: ID slot on the left to grid cell on the right.
    for k in st.fresh.clone() {
        let (r, c) = l.order[k];
        let i = l.ids.binary_search(&l.grid[r][c]).expect("grid lights are in ids");
        let (x0, y0) = p.centre(p.left, i / s, i % s);
        let (x1, y1) = p.centre(p.right, r, c);
        line(&mut px, x0, y0, x1, y1, LINK);
    }

    for (i, id) in l.ids.iter().enumerate() {
        let (r, c) = l.pos[id];
        p.dot(&mut px, p.left, i / s, i % s, color(r, c));
    }
    for (k, &(r, c)) in l.order.iter().enumerate() {
        let col = if k < st.placed { color(r, c) } else { SLOT };
        p.dot(&mut px, p.right, r, c, col);
    }

    if let Some(id) = st.answer {
        let (r, c) = l.pos[&id];
        let i = l.ids.binary_search(&id).expect("centre light is in ids");
        let rad = p.pitch as f64 * 1.6 + 2.0;
        for (x, y) in [p.centre(p.left, i / s, i % s), p.centre(p.right, r, c)] {
            ring(&mut px, x, y, rad - 2.0, rad, ACCENT);
        }
    }

    for (x, label) in [(LEFT_X, "BY ID"), (RIGHT_X, "BY CONNECTION")] {
        let tw = text_w(label, SMALL);
        text(&mut px, x + (PANEL - tw) / 2, CAPTION_Y, label, MUTED, SMALL);
    }
    let caption = match st.answer {
        Some(id) => format!("{} {id}", st.caption),
        None => st.caption.to_string(),
    };
    let tw = text_w(&caption, SMALL);
    text(&mut px, (W - tw) / 2, (HEADER - 5 * SMALL) / 2, &caption, MUTED, SMALL);

    let p1 = st.answer.map(|id| (id.to_string(), ACCENT));
    header(&mut px, p1, None);
    progress(&mut px, st.placed, l.n());
    px
}

/// Where cell `q` (row, col) lands for orientation `o`, with light 1 pinned to
/// its target. Same arithmetic as the solver.
fn place(o: Orient, q: (i64, i64), p1: (i64, i64), t1: (i64, i64)) -> (i64, i64) {
    let (swap, sx, sy) = o;
    let orient = |(r, c): (i64, i64)| {
        let (u, v) = if swap { (c, r) } else { (r, c) };
        (sx * u, sy * v)
    };
    let (a, b) = (orient(q), orient(p1));
    (a.0 - b.0 + t1.0, a.1 - b.1 + t1.1)
}

/// Grid cell and target of lights 1, 2 and 3.
type Anchors = [((i64, i64), (i64, i64)); 3];

/// Grid cells of lights 1, 2, 3 and the targets, or `None` if a light is missing.
fn anchors(l: &Lights) -> Option<Anchors> {
    let cell = |id: u32| l.pos.get(&id).map(|&(r, c)| (r as i64, c as i64));
    Some([
        (cell(TARGETS[0].0)?, TARGETS[0].1),
        (cell(TARGETS[1].0)?, TARGETS[1].1),
        (cell(TARGETS[2].0)?, TARGETS[2].1),
    ])
}

/// Whether orientation `o` puts lights 2 and 3 on their targets.
fn fits(o: Orient, a: &Anchors) -> bool {
    a[1..].iter().all(|&(q, t)| place(o, q, a[0].0, a[0].1) == t)
}

/// Where light 2026 lands under the one fitting orientation, if exactly one fits.
fn answer(l: &Lights) -> Option<(usize, (i64, i64))> {
    let a = anchors(l)?;
    let fit: Vec<usize> = (0..ORIENTS.len()).filter(|&i| fits(ORIENTS[i], &a)).collect();
    let &[i] = fit.as_slice() else { return None };
    let &(r, c) = l.pos.get(&ASKED)?;
    Some((i, place(ORIENTS[i], (r as i64, c as i64), a[0].0, a[0].1)))
}

/// Integer plane coordinates to pixels.
struct Plane {
    min: (i64, i64),
    max: (i64, i64),
    unit: usize,
    origin: (usize, usize),
}

impl Plane {
    /// Fit every point any orientation can reach, plus the targets.
    fn fit(points: impl Iterator<Item = (i64, i64)>) -> Self {
        let (mut min, mut max) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
        for (x, y) in points {
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        }
        let span = ((max.0 - min.0 + 1) as usize, (max.1 - min.1 + 1) as usize);
        let unit = (PLANE_W / span.0).min(PLANE_H / span.1).clamp(1, MAX_PITCH);
        let origin = (
            PLANE_X + (PLANE_W - unit * span.0) / 2,
            PLANE_Y + (PLANE_H - unit * span.1) / 2,
        );
        Plane { min, max, unit, origin }
    }

    /// Pixel centre of plane point (`x`, `y`): x across, y down.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let u = self.unit as f64;
        (
            self.origin.0 as f64 + (x - self.min.0 as f64) * u + u / 2.0,
            self.origin.1 as f64 + (y - self.min.1 as f64) * u + u / 2.0,
        )
    }

    /// Dotted lines and labels every 10 units.
    fn axes(&self, px: &mut [u8]) {
        let (x0, y0) = self.at(self.min.0 as f64, self.min.1 as f64);
        let (x1, y1) = self.at(self.max.0 as f64, self.max.1 as f64);
        let first = |lo: i64| lo.div_euclid(10) * 10 + if lo.rem_euclid(10) == 0 { 0 } else { 10 };
        let mut x = first(self.min.0);
        while x <= self.max.0 {
            let (sx, _) = self.at(x as f64, 0.0);
            for y in (y0 as usize..=y1 as usize).step_by(3) {
                rect(px, sx as usize, y, 1, 1, FRAME);
            }
            let label = x.to_string();
            text(px, (sx as usize).saturating_sub(text_w(&label, SMALL) / 2), self.origin.1 - 14, &label, MUTED, SMALL);
            x += 10;
        }
        let mut y = first(self.min.1);
        while y <= self.max.1 {
            let (_, sy) = self.at(0.0, y as f64);
            for x in (x0 as usize..=x1 as usize).step_by(3) {
                rect(px, x, sy as usize, 1, 1, FRAME);
            }
            let label = y.to_string();
            text(px, self.origin.0 - 8 - text_w(&label, SMALL), (sy as usize).saturating_sub(5), &label, MUTED, SMALL);
            y += 10;
        }
    }
}

/// Outcome of each orientation tried so far.
#[derive(Clone, Copy, PartialEq)]
enum Tried {
    Not,
    Current,
    Miss,
    Fit,
}

/// What part 2 shows in one frame.
struct P2State<'a> {
    /// Plane position of every light, indexed `r * s + c`.
    pts: &'a [(f64, f64)],
    /// Orientation whose hits and misses to draw, once the grid is at rest.
    check: Option<usize>,
    tried: [Tried; 8],
    caption: String,
    /// Final answer to mark.
    answer: Option<(i64, i64)>,
}

/// Turn the grid through the 8 orientations, then mark light 2026.
fn part2_scene(l: &Lights, enc: &mut Writer, p1: u32) -> Result<(), String> {
    let Some(a) = anchors(l) else {
        let mut px = vec![BG; W * H];
        header(&mut px, Some((p1.to_string(), ACCENT)), Some(("NONE".into(), MUTED)));
        let msg = "LIGHTS 1, 2 AND 3 ARE NOT ALL IN THE GRID";
        text(&mut px, (W - text_w(msg, SMALL)) / 2, H / 2, msg, MUTED, SMALL);
        return enc.write(px, 300);
    };
    let s = l.s;
    let cells: Vec<(i64, i64)> = (0..s * s).map(|k| ((k / s) as i64, (k % s) as i64)).collect();
    let layout = |o: Orient| -> Vec<(f64, f64)> {
        cells
            .iter()
            .map(|&q| {
                let (x, y) = place(o, q, a[0].0, a[0].1);
                (x as f64, y as f64)
            })
            .collect()
    };
    let corners = [(0, 0), (0, s as i64 - 1), (s as i64 - 1, 0), (s as i64 - 1, s as i64 - 1)];
    let plane = Plane::fit(
        ORIENTS
            .iter()
            .flat_map(|&o| corners.map(|q| place(o, q, a[0].0, a[0].1)))
            .chain(TARGETS.iter().map(|t| t.1)),
    );
    let sol = answer(l);
    let p1h = Some((p1.to_string(), ACCENT));
    let frame = |st: &P2State, p2: Option<(String, u8)>| p2_frame(l, &plane, &a, st, p1h.clone(), p2);

    let mut tried = [Tried::Not; 8];
    let mut cur = layout(ORIENTS[0]);
    let intro = P2State { pts: &[], check: None, tried, caption: "TARGETS FOR LIGHTS 1, 2 AND 3".into(), answer: None };
    enc.write(frame(&intro, None), 120)?;

    let tween_to = |enc: &mut Writer, cur: &mut Vec<(f64, f64)>, next: Vec<(f64, f64)>, tried, caption: &str| {
        for f in 1..=TWEEN {
            let t = f as f64 / TWEEN as f64;
            let t = t * t * (3.0 - 2.0 * t);
            let pts: Vec<(f64, f64)> =
                cur.iter().zip(&next).map(|(p, q)| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)).collect();
            let st = P2State { pts: &pts, check: None, tried, caption: caption.into(), answer: None };
            enc.write(frame(&st, None), 4)?;
        }
        *cur = next;
        Ok::<(), String>(())
    };

    for (i, &o) in ORIENTS.iter().enumerate() {
        tried[i] = Tried::Current;
        let caption = format!("TRY {}/8: {}", i + 1, describe(o));
        if i == 0 {
            let st = P2State { pts: &cur, check: None, tried, caption: caption.clone(), answer: None };
            enc.write(frame(&st, None), 60)?;
        } else {
            tween_to(enc, &mut cur, layout(o), tried, &caption)?;
        }
        let ok = fits(o, &a);
        let verdict = format!("{caption} - {}", if ok { "FITS" } else { "MISS" });
        let st = P2State { pts: &cur, check: Some(i), tried, caption: verdict, answer: None };
        enc.write(frame(&st, None), if ok { 140 } else { 70 })?;
        tried[i] = if ok { Tried::Fit } else { Tried::Miss };
    }

    let Some((best, (x, y))) = sol else {
        let st = P2State { pts: &cur, check: None, tried, caption: "NO SINGLE ORIENTATION FITS".into(), answer: None };
        return enc.write(frame(&st, Some(("NONE".into(), MUTED))), 300);
    };
    if best != ORIENTS.len() - 1 {
        tween_to(enc, &mut cur, layout(ORIENTS[best]), tried, "BACK TO THE FIT")?;
    }
    let st = P2State {
        pts: &cur,
        check: Some(best),
        tried,
        caption: format!("LIGHT {ASKED} LANDS AT {x},{y}"),
        answer: Some((x, y)),
    };
    enc.write(frame(&st, Some((format!("{x},{y}"), ACCENT))), 400)
}

fn describe(o: Orient) -> String {
    let mut parts = Vec::new();
    if o.0 {
        parts.push("SWAP");
    }
    if o.1 < 0 {
        parts.push("FLIP X");
    }
    if o.2 < 0 {
        parts.push("FLIP Y");
    }
    if parts.is_empty() { "AS IS".into() } else { parts.join(", ") }
}

fn p2_frame(
    l: &Lights,
    plane: &Plane,
    a: &Anchors,
    st: &P2State,
    p1: Option<(String, u8)>,
    p2: Option<(String, u8)>,
) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    let s = l.s;
    let unit = plane.unit;
    plane.axes(&mut px);

    // Lights, coloured by grid cell.
    let size = unit.saturating_sub(1).max(1);
    let square = |px: &mut [u8], (x, y): (f64, f64), size: usize, color: u8| {
        let (cx, cy) = plane.at(x, y);
        let half = size as f64 / 2.0;
        rect(px, (cx - half).round().max(0.0) as usize, (cy - half).round().max(0.0) as usize, size, size, color);
    };
    for (k, &p) in st.pts.iter().enumerate() {
        square(&mut px, p, size, l.grad(k / s, k % s));
    }

    // Targets: a cross with the light's number. Green once hit, red if missed.
    let arm = (2 * unit + 3) as f64;
    for (n, &(q, t)) in a.iter().enumerate() {
        let hit = st.check.map(|i| place(ORIENTS[i], q, a[0].0, a[0].1) == t);
        let color = match hit {
            Some(true) => GOOD,
            Some(false) => BAD,
            None => TEXT,
        };
        let (tx, ty) = plane.at(t.0 as f64, t.1 as f64);
        line(&mut px, tx - arm, ty, tx + arm, ty, color);
        line(&mut px, tx, ty - arm, tx, ty + arm, color);
        let label = TARGETS[n].0.to_string();
        let (lx, ly) = ((tx + arm) as usize + 3, (ty - arm).max(0.0) as usize);
        rect(&mut px, lx - 2, ly.saturating_sub(2), text_w(&label, SMALL) + 4, 5 * SMALL + 4, BG);
        text(&mut px, lx, ly, &label, color, SMALL);
        if !st.pts.is_empty() {
            let k = q.0 as usize * s + q.1 as usize;
            if hit == Some(false) {
                let (lx, ly) = plane.at(st.pts[k].0, st.pts[k].1);
                line(&mut px, lx, ly, tx, ty, BAD);
            }
            square(&mut px, st.pts[k], unit + 3, TEXT);
        }
    }

    if let Some((x, y)) = st.answer {
        let (cx, cy) = plane.at(x as f64, y as f64);
        let rad = (2 * unit + 4) as f64;
        ring(&mut px, cx, cy, rad - 2.0, rad, ACCENT);
        square(&mut px, (x as f64, y as f64), unit + 3, ACCENT);
        let label = format!("{ASKED}");
        let lx = (cx + rad + 4.0) as usize;
        let ly = (cy - 5.0).max(0.0) as usize;
        rect(&mut px, lx - 2, ly - 2, text_w(&label, SMALL) + 4, 5 * SMALL + 4, BG);
        text(&mut px, lx, ly, &label, ACCENT, SMALL);
    }

    // Orientation tracker in the header.
    let (bw, gap) = (12, 6);
    let x0 = (W - (8 * (bw + gap) - gap)) / 2;
    let y0 = (HEADER - bw) / 2;
    for (i, t) in st.tried.iter().enumerate() {
        let x = x0 + i * (bw + gap);
        match t {
            Tried::Not => rect(&mut px, x, y0, bw, bw, FRAME),
            Tried::Current => {
                rect(&mut px, x, y0, bw, bw, TEXT);
                rect(&mut px, x + 2, y0 + 2, bw - 4, bw - 4, BG);
            }
            Tried::Miss => rect(&mut px, x, y0, bw, bw, BAD),
            Tried::Fit => rect(&mut px, x, y0, bw, bw, GOOD),
        }
    }

    let tw = text_w(&st.caption, SMALL);
    let color = if st.answer.is_some() { ACCENT } else { MUTED };
    text(&mut px, (W - tw) / 2, CAPTION_Y, &st.caption, color, SMALL);
    header(&mut px, p1, p2);
    let done = st.tried.iter().filter(|t| matches!(t, Tried::Miss | Tried::Fit)).count();
    progress(&mut px, done, 8);
    px
}

/// "P1 n" on the left, "P2 m" on the right. Muted labels until known.
fn header(px: &mut [u8], p1: Option<(String, u8)>, p2: Option<(String, u8)>) {
    let y = (HEADER - 5 * BIG) / 2;
    let s1 = p1.as_ref().map_or("P1".to_string(), |(v, _)| format!("P1 {v}"));
    text(px, MARGIN, y, &s1, p1.map_or(MUTED, |p| p.1), BIG);
    let s2 = p2.as_ref().map_or("P2".to_string(), |(v, _)| format!("P2 {v}"));
    text(px, W - MARGIN - text_w(&s2, BIG), y, &s2, p2.map_or(MUTED, |p| p.1), BIG);
}

fn progress(px: &mut [u8], done: usize, total: usize) {
    let y = H - FOOTER + 8;
    let w = W - 2 * MARGIN;
    rect(px, MARGIN, y, w, 4, FRAME);
    if let Some(fill) = (w * done.min(total)).checked_div(total) {
        rect(px, MARGIN, y, fill, 4, PROGRESS);
    }
}

fn palette() -> Vec<u8> {
    #[rustfmt::skip]
    let base: [[u8; 3]; 10] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x5b, 0x6b, 0x7d], // MUTED
        [0x60, 0xa5, 0xfa], // PROGRESS
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x4a, 0xde, 0x80], // GOOD
        [0xef, 0x44, 0x44], // BAD
        [0x3a, 0x44, 0x52], // LINK
        [0x1c, 0x22, 0x29], // SLOT
    ];
    let mut pal = vec![[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    let last = (GRAD_STEPS - 1) as f64;
    for i in 0..GRAD_STEPS {
        for j in 0..GRAD_STEPS {
            let (v, u) = (i as f64 / last, j as f64 / last);
            let mut rgb = [0u8; 3];
            for (ch, out) in rgb.iter_mut().enumerate() {
                let top = CORNERS[0][ch] * (1.0 - u) + CORNERS[1][ch] * u;
                let bottom = CORNERS[2][ch] * (1.0 - u) + CORNERS[3][ch] * u;
                *out = (top * (1.0 - v) + bottom * v).round() as u8;
            }
            pal[GRAD as usize + i * GRAD_STEPS + j] = rgb;
        }
    }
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
fn line(px: &mut [u8], x0: f64, y0: f64, x1: f64, y1: f64, color: u8) {
    let (mut x, mut y) = (x0.floor() as i64, y0.floor() as i64);
    let (xe, ye) = (x1.floor() as i64, y1.floor() as i64);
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

/// Draw `s` with the 3x5 font at `scale`, top-left at (`x`, `y`).
fn text(px: &mut [u8], x: usize, y: usize, s: &str, color: u8, scale: usize) {
    let char_w = 4 * scale;
    for (n, ch) in s.chars().enumerate() {
        for (r, bits) in glyph(ch).iter().enumerate() {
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
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        _ => [0; 5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    /// An `s` x `s` grid input with lights 1, 2, 3 at the given cells and the
    /// other IDs filled in row by row, each connection listed once.
    fn synthetic(s: usize, special: [(usize, usize); 3]) -> String {
        let mut ids = vec![vec![0u32; s]; s];
        for (n, &(r, c)) in special.iter().enumerate() {
            ids[r][c] = n as u32 + 1;
        }
        let mut next = 4;
        for row in ids.iter_mut() {
            for id in row.iter_mut().filter(|id| **id == 0) {
                *id = next;
                next += 1;
            }
        }
        let mut out = String::new();
        for r in 0..s {
            for c in 0..s {
                let mut ns = Vec::new();
                if r + 1 < s {
                    ns.push(ids[r + 1][c].to_string());
                }
                if c + 1 < s {
                    ns.push(ids[r][c + 1].to_string());
                }
                if !ns.is_empty() {
                    out += &format!("{}-{}\n", ids[r][c], ns.join(","));
                }
            }
        }
        out
    }

    #[test]
    fn renders_example() {
        let out = std::env::temp_dir().join("aoc2026-day06-viz-test.gif");
        render(&example(), &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn canonical_is_the_same_from_every_orientation() {
        let g: Vec<Vec<u32>> = vec![vec![5, 3, 9], vec![4, 1, 8], vec![7, 2, 6]];
        let want = canonical(g.clone());
        assert_eq!((want[0][0], want[0][1]), (5, 3));
        let rot = |g: &Vec<Vec<u32>>| (0..3).map(|r| (0..3).map(|c| g[2 - c][r]).collect()).collect();
        let mut h = g;
        for _ in 0..4 {
            h = rot(&h);
            assert_eq!(canonical(h.clone()), want);
            let flipped: Vec<Vec<u32>> = h.iter().rev().cloned().collect();
            assert_eq!(canonical(flipped), want);
        }
    }

    #[test]
    fn centre_matches_part1() {
        let input = example();
        let lights = Lights::new(build_grid(&load_adj_list(&input)).unwrap());
        let centre = lights.grid[lights.s / 2][lights.s / 2];
        assert_eq!(centre.to_string(), super::super::part1(&input).to_string());
    }

    #[test]
    fn fill_order_covers_every_cell_once() {
        let l = Lights::new(build_grid(&load_adj_list(&example())).unwrap());
        let mut seen = l.order.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), l.n());
    }

    #[test]
    fn answer_matches_part2() {
        // Targets differ from light 1's by (-18, 29) and (9, 5), so these cells
        // fit the unrotated grid. Light 2026 is somewhere in the 50 x 50 grid.
        let input = synthetic(50, [(20, 20), (2, 49), (29, 25)]);
        let l = Lights::new(build_grid(&load_adj_list(&input)).unwrap());
        let (i, (x, y)) = answer(&l).expect("one orientation fits");
        assert_eq!(i, 0);
        assert_eq!(format!("{x},{y}"), super::super::part2(&input).to_string());
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day06-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("1-x", &out).is_err());
        assert!(render("1-2\n2-3", &out).is_err());
    }
}
