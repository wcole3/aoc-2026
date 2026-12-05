//! Day 5 visualization: the fancy microwave.
//!
//! The puzzle buttons sit on a microwave control panel. A 7-segment display
//! shows the buffer, and each button lights up in its own colour when pressed.
//!
//! Part 1 draws every 3-press sequence as a radial tree on the turntable plate.
//! Each ring is one press, and each edge takes the colour of its button. Gold
//! dots mark the presses that produce a value not seen before. A few sequences
//! are pressed slowly, then the rest sweep around the plate.
//!
//! Part 2 lights a 100 x 100 grid of buffers 0..=9999 inside the oven, one cell
//! per value. Cells fill breadth-first and are coloured by the fewest presses
//! that reach them, from pale yellow (few) to deep red (many).

use std::collections::HashSet;
use std::f64::consts::{PI, TAU};
use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::apply_action;

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const PROGRESS: u8 = 4;
const ACCENT: u8 = 5;
const BODY: u8 = 6;
const BODY_HI: u8 = 7;
const BODY_LO: u8 = 8;
const GLASS: u8 = 9;
const MESH: u8 = 10;
const OVEN: u8 = 11;
const PLATE: u8 = 12;
const RIM: u8 = 13;
const LCD_BG: u8 = 14;
const LCD_ON: u8 = 15;
const LCD_OFF: u8 = 16;
const KEY: u8 = 17;
const START_OFF: u8 = 18;
const START_ON: u8 = 19;
/// Bright colour of button `k` is `HUE + k`.
const HUE: u8 = 20;
/// Dim colour of button `k` is `DIM + k`.
const DIM: u8 = 32;
/// Heat ramp for part 2, fewest presses first.
const HEAT: u8 = 44;
const HEAT_STEPS: usize = 8;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 63;

/// Most buttons the keypad has room for (one colour each).
const MAX_BUTTONS: usize = 12;

#[rustfmt::skip]
const PALETTE: [u8; 192] = [
    0x10, 0x14, 0x18, // BG
    0x2a, 0x31, 0x3a, // FRAME
    0xe6, 0xed, 0xf3, // TEXT
    0x5b, 0x6b, 0x7d, // MUTED
    0x60, 0xa5, 0xfa, // PROGRESS
    0xff, 0xd5, 0x4a, // ACCENT
    0x3b, 0x43, 0x4e, // BODY
    0x5c, 0x67, 0x75, // BODY_HI
    0x23, 0x29, 0x30, // BODY_LO
    0x14, 0x18, 0x1d, // GLASS
    0x22, 0x28, 0x2f, // MESH
    0x2b, 0x20, 0x14, // OVEN
    0x3e, 0x2e, 0x1b, // PLATE
    0x63, 0x4a, 0x2c, // RIM
    0x07, 0x0f, 0x0c, // LCD_BG
    0x4e, 0xf0, 0xa0, // LCD_ON
    0x12, 0x2a, 0x20, // LCD_OFF
    0x4b, 0x54, 0x61, // KEY
    0x1d, 0x4a, 0x2c, // START_OFF
    0x22, 0xc5, 0x5e, // START_ON
    0xef, 0x44, 0x44, // button hues
    0xf9, 0x8a, 0x2c,
    0xfa, 0xd7, 0x3c,
    0xa3, 0xe6, 0x35,
    0x4a, 0xde, 0x80,
    0x2d, 0xd4, 0xbf,
    0x38, 0xbd, 0xf8,
    0x3b, 0x82, 0xf6,
    0x81, 0x8c, 0xf8,
    0xa8, 0x55, 0xf7,
    0xec, 0x48, 0x99,
    0xfb, 0x71, 0x85,
    0x6e, 0x2e, 0x26, // dim button hues, mixed into the plate colour
    0x70, 0x47, 0x23,
    0x71, 0x5f, 0x2a,
    0x5d, 0x68, 0x2a,
    0x41, 0x66, 0x47,
    0x34, 0x63, 0x5a,
    0x37, 0x5a, 0x6e,
    0x38, 0x47, 0x6c,
    0x50, 0x4a, 0x6e,
    0x5c, 0x3b, 0x6e,
    0x6c, 0x34, 0x4f,
    0x70, 0x42, 0x48,
    0xff, 0xf3, 0xb0, // heat ramp
    0xff, 0xe0, 0x66,
    0xff, 0xc2, 0x3d,
    0xff, 0x9a, 0x2e,
    0xff, 0x6b, 0x2b,
    0xe8, 0x45, 0x2c,
    0xb8, 0x31, 0x2f,
    0x7a, 0x24, 0x30,
    0x10, 0x14, 0x18, // padding up to 64 entries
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

const W: usize = 760;
const H: usize = 470;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;

// Microwave casing.
const BODY_X: usize = 16;
const BODY_Y: usize = 48;
const BODY_W: usize = W - 2 * BODY_X;
const BODY_H: usize = 388;
const DOOR_X: usize = 28;
const DOOR_Y: usize = 60;
const DOOR_W: usize = 500;
const DOOR_H: usize = 364;
const WIN_X: usize = 44;
const WIN_Y: usize = 76;
const WIN_W: usize = 440;
const WIN_H: usize = 332;

// Control panel.
const PANEL_X: usize = 552;
const PANEL_W: usize = 172;
const LCD_Y: usize = 72;
const LCD_H: usize = 54;
const LCD_DIGITS: usize = 5;
const SEG_W: usize = 20;
const SEG_H: usize = 34;
const SEG_T: usize = 4;
const SEG_PITCH: usize = 30;
const KEY_Y: usize = 142;
const KEY_W: usize = 52;
const KEY_H: usize = 34;
const KEY_GAP: usize = 8;
const KEY_COLS: usize = 3;
const READOUT_Y: usize = 318;
const START_Y: usize = 372;
const START_H: usize = 36;

// Part 1 plate: three rings of presses around the centre.
const PLATE_CX: f64 = (WIN_X + WIN_W / 2) as f64;
const PLATE_CY: f64 = (WIN_Y + WIN_H / 2) as f64;
const PLATE_R: f64 = 158.0;
const RING: f64 = 50.0;
const PRESSES: usize = 3;
const SHOWCASE: usize = 3;
const SWEEP_FRAMES: usize = 60;

// Part 2 grid: one cell per buffer value 0..=9999.
const LIMIT: usize = 10_000;
const GRID_SIDE: usize = 100;
const CELL: usize = 3;
const GRID_X: usize = WIN_X + 70;
const GRID_Y: usize = WIN_Y + (WIN_H - GRID_SIDE * CELL) / 2;
const FILL_FRAMES: usize = 80;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let actions: Vec<&str> = input.split_whitespace().collect();
    if actions.is_empty() {
        return Err("empty input".into());
    }
    if actions.len() > MAX_BUTTONS {
        return Err(format!("{} buttons: the keypad fits at most {MAX_BUTTONS}", actions.len()));
    }
    if let Some(bad) = actions.iter().find(|a| !(a.len() > 2 && a.starts_with('[') && a.ends_with(']'))) {
        return Err(format!("bad button {bad:?}: expected [..]"));
    }

    let mw = Microwave::new(&actions);
    let mut enc = Writer::new(out)?;
    let p1 = part1_scene(&mw, &mut enc)?;
    part2_scene(&mw, &mut enc, p1)?;
    Ok(())
}

/// Every 3-press sequence on the plate. Returns the part 1 sum.
fn part1_scene(mw: &Microwave, enc: &mut Writer) -> Result<u64, String> {
    let tree = Tree::new(mw);
    let total = tree.leaves;

    let mut idle = mw.chrome(false);
    mw.panel(&mut idle, &Panel::idle(&["3 PRESSES", "EACH ORDER"]));
    mw.header(&mut idle, Some((0, MUTED)), None);
    enc.write(idle, 120)?;

    let mut plate = mw.chrome(true);
    tree.plate(&mut plate);
    let mut st = Cooked::new(&tree);
    let mut done = 0;

    let start = Panel { display: Display::Num(0), pressed: None, running: true, lines: ["SEQ 0".into(), "NEW 0".into()] };
    let mut px = plate.clone();
    mw.panel(&mut px, &start);
    mw.header(&mut px, Some((0, TEXT)), None);
    enc.write(px, 50)?;

    // A few sequences pressed one button at a time.
    let showcase = tree.showcase();
    for &leaf in &showcase {
        let path = st.visit(mw, &tree, leaf, &mut plate);
        done += 1;
        for k in 1..=PRESSES {
            let mut px = plate.clone();
            tree.dots(mw, &mut px, &st.dots);
            tree.trail(mw, &mut px, &path[..k]);
            let (_, value, action) = path[k - 1];
            let panel = Panel {
                display: Display::Num(value),
                pressed: Some(action),
                running: true,
                lines: [format!("SEQ {done}"), format!("NEW {}", st.seen.len())],
            };
            mw.panel(&mut px, &panel);
            mw.header(&mut px, Some((st.sum, TEXT)), None);
            mw.progress(&mut px, done, total);
            enc.write(px, if k == PRESSES { 70 } else { 40 })?;
        }
    }

    // Then every remaining sequence in order, sweeping around the plate.
    let rest: Vec<usize> = (0..total).filter(|l| !showcase.contains(l)).collect();
    let mut taken = 0;
    for k in 1..=SWEEP_FRAMES {
        let t = k as f64 / SWEEP_FRAMES as f64;
        let upto = ((rest.len() as f64 * t.powf(1.4)).round() as usize).clamp(taken, rest.len());
        if upto == taken {
            continue;
        }
        let mut last = Vec::new();
        for &leaf in &rest[taken..upto] {
            last = st.visit(mw, &tree, leaf, &mut plate);
            done += 1;
        }
        taken = upto;
        let mut px = plate.clone();
        tree.dots(mw, &mut px, &st.dots);
        tree.trail(mw, &mut px, &last);
        let (_, value, action) = last[PRESSES - 1];
        let panel = Panel {
            display: Display::Num(value),
            pressed: Some(action),
            running: true,
            lines: [format!("SEQ {done}"), format!("NEW {}", st.seen.len())],
        };
        mw.panel(&mut px, &panel);
        mw.header(&mut px, Some((st.sum, TEXT)), None);
        mw.progress(&mut px, done, total);
        enc.write(px, 6)?;
    }

    let mut px = plate.clone();
    tree.dots(mw, &mut px, &st.dots);
    let panel = Panel {
        display: Display::End,
        pressed: None,
        running: false,
        lines: [format!("SEQ {total}"), format!("NEW {}", st.seen.len())],
    };
    mw.panel(&mut px, &panel);
    mw.header(&mut px, Some((st.sum, ACCENT)), None);
    mw.progress(&mut px, 1, 1);
    enc.write(px, 180)?;
    Ok(st.sum)
}

/// Every buffer under 10000 reachable from 0, filled breadth-first.
fn part2_scene(mw: &Microwave, enc: &mut Writer, p1: u64) -> Result<(), String> {
    let reach = Reach::new(mw);
    let heat = Heat::new(reach.max_depth);

    let mut idle = mw.chrome(false);
    mw.panel(&mut idle, &Panel::idle(&["ANY PRESSES", "UNDER 10000"]));
    mw.header(&mut idle, Some((p1, ACCENT)), Some((0, MUTED)));
    enc.write(idle, 100)?;

    let mut grid = mw.chrome(true);
    heat.backdrop(mw, &mut grid);
    let order = &reach.order;
    let mut sum = 0;
    let mut taken = 0;
    for k in 1..=FILL_FRAMES {
        let t = k as f64 / FILL_FRAMES as f64;
        let upto = ((order.len() as f64 * t.powf(1.6)).round() as usize).clamp(taken, order.len());
        if upto == taken {
            continue;
        }
        for &(value, depth, _) in &order[taken..upto] {
            heat.cell(mw, &mut grid, value, HEAT + heat.step(depth));
            sum += value as u64;
        }
        taken = upto;
        let (value, depth, action) = order[taken - 1];
        let mut px = grid.clone();
        heat.cursor(mw, &mut px, value);
        let panel = Panel {
            display: Display::Num(value as u64),
            pressed: Some(action),
            running: true,
            lines: [format!("PRESS {depth}"), format!("SEEN {taken}")],
        };
        mw.panel(&mut px, &panel);
        mw.header(&mut px, Some((p1, ACCENT)), Some((sum, TEXT)));
        mw.progress(&mut px, taken, order.len());
        enc.write(px, 6)?;
        if taken == order.len() {
            break;
        }
    }

    let mut px = grid.clone();
    let panel = Panel {
        display: Display::End,
        pressed: None,
        running: false,
        lines: [format!("PRESS {}", reach.max_depth), format!("SEEN {}", order.len())],
    };
    mw.panel(&mut px, &panel);
    mw.header(&mut px, Some((p1, ACCENT)), Some((sum, ACCENT)));
    mw.progress(&mut px, 1, 1);
    enc.write(px, 400)?;
    Ok(())
}

/// Part 1 progress: which edges are on the plate and which values are found.
struct Cooked {
    seen: HashSet<u64>,
    sum: u64,
    /// (depth, node) of each press that found a new value.
    dots: Vec<(usize, usize)>,
    drawn: Vec<Vec<bool>>,
}

impl Cooked {
    fn new(tree: &Tree) -> Self {
        let drawn = (0..=PRESSES).map(|d| vec![false; tree.n.pow(d as u32)]).collect();
        Cooked { seen: HashSet::new(), sum: 0, dots: Vec::new(), drawn }
    }

    /// Press one sequence: draw its new edges, collect first-seen values.
    fn visit(&mut self, mw: &Microwave, tree: &Tree, leaf: usize, plate: &mut [u8]) -> Vec<(usize, u64, usize)> {
        let path = tree.path(leaf);
        for (d, &(node, value, action)) in path.iter().enumerate() {
            let depth = d + 1;
            if !self.drawn[depth][node] {
                self.drawn[depth][node] = true;
                tree.edge(mw, plate, depth, node, DIM + action as u8);
            }
            if self.seen.insert(value) {
                self.sum += value;
                self.dots.push((depth, node));
            }
        }
        path
    }
}

/// The full tree of `PRESSES` presses, laid out radially on the plate.
struct Tree {
    /// Buttons per node.
    n: usize,
    leaves: usize,
    /// Buffer after each press, indexed by depth then node.
    values: Vec<Vec<u64>>,
}

impl Tree {
    fn new(mw: &Microwave) -> Self {
        let n = mw.actions.len();
        let mut values = vec![vec![0]];
        for d in 1..=PRESSES {
            let prev = &values[d - 1];
            let next: Vec<u64> = (0..prev.len() * n).map(|i| mw.press(prev[i / n], i % n)).collect();
            values.push(next);
        }
        Tree { n, leaves: n.pow(PRESSES as u32), values }
    }

    /// (node, buffer, button) for each press on the way to `leaf`.
    fn path(&self, leaf: usize) -> Vec<(usize, u64, usize)> {
        (1..=PRESSES)
            .map(|d| {
                let node = leaf / self.n.pow((PRESSES - d) as u32);
                (node, self.values[d][node], node % self.n)
            })
            .collect()
    }

    /// Up to `SHOWCASE` sequences where every press changes the buffer to a new
    /// value, each starting with a different button.
    fn showcase(&self) -> Vec<usize> {
        let mut picks: Vec<usize> = Vec::new();
        for leaf in 0..self.leaves {
            if picks.len() == SHOWCASE {
                break;
            }
            let path = self.path(leaf);
            let mut vals = vec![0];
            vals.extend(path.iter().map(|p| p.1));
            let fresh = vals.windows(2).all(|w| w[0] != w[1]) && {
                let set: HashSet<_> = vals.iter().collect();
                set.len() == vals.len()
            };
            let first = path[0].2;
            if fresh && picks.iter().all(|&p| self.path(p)[0].2 != first) {
                picks.push(leaf);
            }
        }
        picks
    }

    fn point(&self, depth: usize, node: usize) -> (f64, f64) {
        if depth == 0 {
            return (PLATE_CX, PLATE_CY);
        }
        let count = self.n.pow(depth as u32) as f64;
        let angle = -PI / 2.0 + TAU * (node as f64 + 0.5) / count;
        let r = RING * depth as f64;
        (PLATE_CX + r * angle.cos(), PLATE_CY + r * angle.sin())
    }

    fn edge(&self, mw: &Microwave, px: &mut [u8], depth: usize, node: usize, color: u8) {
        let (x0, y0) = self.point(depth - 1, node / self.n);
        let (x1, y1) = self.point(depth, node);
        mw.line(px, x0, y0, x1, y1, color);
    }

    /// Turntable plate with faint guide rings, one per press.
    fn plate(&self, px: &mut [u8]) {
        let c = Canvas;
        c.disc(px, PLATE_CX, PLATE_CY, PLATE_R, PLATE);
        c.ring(px, PLATE_CX, PLATE_CY, PLATE_R - 2.0, PLATE_R, RIM);
        for d in 1..=PRESSES {
            let r = RING * d as f64;
            c.ring(px, PLATE_CX, PLATE_CY, r - 0.5, r + 0.5, OVEN);
        }
        c.disc(px, PLATE_CX, PLATE_CY, 4.0, RIM);
    }

    fn dots(&self, mw: &Microwave, px: &mut [u8], dots: &[(usize, usize)]) {
        for &(depth, node) in dots {
            let (x, y) = self.point(depth, node);
            let r = if depth == PRESSES { 1.6 } else { 2.6 };
            mw.disc(px, x, y, r, ACCENT);
        }
    }

    /// The current sequence's presses in bright button colours.
    fn trail(&self, mw: &Microwave, px: &mut [u8], path: &[(usize, u64, usize)]) {
        for (d, &(node, _, action)) in path.iter().enumerate() {
            let depth = d + 1;
            let (x0, y0) = self.point(depth - 1, node / self.n);
            let (x1, y1) = self.point(depth, node);
            for (ox, oy) in [(0.0, 0.0), (0.7, 0.0), (0.0, 0.7)] {
                mw.line(px, x0 + ox, y0 + oy, x1 + ox, y1 + oy, HUE + action as u8);
            }
        }
        if let Some(&(node, _, _)) = path.last() {
            let (x, y) = self.point(path.len(), node);
            mw.disc(px, x, y, 3.0, TEXT);
        }
    }
}

/// Breadth-first reach of every buffer under `LIMIT`, same halting rule as part 2.
struct Reach {
    /// (value, fewest presses, button that first reached it) in discovery order.
    order: Vec<(usize, usize, usize)>,
    max_depth: usize,
}

impl Reach {
    fn new(mw: &Microwave) -> Self {
        let mut depth = vec![usize::MAX; LIMIT];
        depth[0] = 0;
        let mut order = Vec::new();
        let mut queue = std::collections::VecDeque::from([0usize]);
        while let Some(v) = queue.pop_front() {
            for a in 0..mw.actions.len() {
                let w = mw.press(v as u64, a);
                if w >= LIMIT as u64 {
                    continue;
                }
                let w = w as usize;
                if depth[w] == usize::MAX {
                    depth[w] = depth[v] + 1;
                    order.push((w, depth[w], a));
                    queue.push_back(w);
                }
            }
        }
        let max_depth = order.last().map_or(0, |o| o.1);
        Reach { order, max_depth }
    }
}

/// The 100 x 100 value grid and its heat legend.
struct Heat {
    max_depth: usize,
}

impl Heat {
    fn new(max_depth: usize) -> Self {
        Heat { max_depth: max_depth.max(1) }
    }

    /// Heat ramp step for a press count: one step each, or bucketed if deep.
    fn step(&self, depth: usize) -> u8 {
        let d = depth.clamp(1, self.max_depth) - 1;
        (d * HEAT_STEPS / self.max_depth.max(HEAT_STEPS)) as u8
    }

    fn origin(value: usize) -> (usize, usize) {
        (GRID_X + (value % GRID_SIDE) * CELL, GRID_Y + (value / GRID_SIDE) * CELL)
    }

    fn cell(&self, mw: &Microwave, px: &mut [u8], value: usize, color: u8) {
        let (x, y) = Self::origin(value);
        mw.rect(px, x, y, CELL, CELL, color);
    }

    /// White box around the newest cell.
    fn cursor(&self, mw: &Microwave, px: &mut [u8], value: usize) {
        let (x, y) = Self::origin(value);
        let (x, y) = (x.saturating_sub(2), y.saturating_sub(2));
        let s = CELL + 4;
        mw.rect(px, x, y, s, 1, TEXT);
        mw.rect(px, x, y + s - 1, s, 1, TEXT);
        mw.rect(px, x, y, 1, s, TEXT);
        mw.rect(px, x + s - 1, y, 1, s, TEXT);
    }

    /// Empty grid, row labels every thousand, and the press-count legend.
    fn backdrop(&self, mw: &Microwave, px: &mut [u8]) {
        let side = GRID_SIDE * CELL;
        mw.rect(px, GRID_X - 1, GRID_Y - 1, side + 2, side + 2, RIM);
        mw.rect(px, GRID_X, GRID_Y, side, side, PLATE);
        self.cell(mw, px, 0, TEXT);
        for k in 0..10 {
            let label = (k * 1000).to_string();
            let x = GRID_X - 6 - label.len() * 4;
            mw.text(px, x, GRID_Y + k * 10 * CELL, &label, MUTED, 1);
        }

        let lx = GRID_X + side + 14;
        mw.text(px, lx, GRID_Y, "PRESSES", MUTED, 1);
        let steps = HEAT_STEPS.min(self.max_depth);
        for s in 0..steps {
            let y = GRID_Y + 12 + s * 14;
            mw.rect(px, lx, y, 10, 10, HEAT + self.step(self.first_depth(s)));
            let lo = self.first_depth(s);
            let hi = if s + 1 < steps { self.first_depth(s + 1) - 1 } else { self.max_depth };
            let label = if lo == hi { lo.to_string() } else { format!("{lo}-{hi}") };
            mw.text(px, lx + 14, y + 3, &label, MUTED, 1);
        }
    }

    /// Smallest press count that lands on ramp step `s`.
    fn first_depth(&self, s: usize) -> usize {
        (1..=self.max_depth).find(|&d| self.step(d) as usize >= s).unwrap_or(self.max_depth)
    }
}

/// What the control panel shows in one frame.
struct Panel {
    display: Display,
    /// Button lit this frame.
    pressed: Option<usize>,
    /// START button glows while cooking.
    running: bool,
    lines: [String; 2],
}

impl Panel {
    fn idle(lines: &[&str; 2]) -> Self {
        Panel { display: Display::Num(0), pressed: None, running: false, lines: lines.map(String::from) }
    }
}

enum Display {
    Num(u64),
    End,
}

/// The puzzle's buttons plus all the microwave drawing.
struct Microwave<'a> {
    actions: &'a [&'a str],
    labels: Vec<String>,
}

impl std::ops::Deref for Microwave<'_> {
    type Target = Canvas;
    fn deref(&self) -> &Canvas {
        &Canvas
    }
}

impl<'a> Microwave<'a> {
    fn new(actions: &'a [&'a str]) -> Self {
        let labels = actions
            .iter()
            .map(|a| a[1..a.len() - 1].replace("->", "\u{2192}").to_uppercase())
            .collect();
        Microwave { actions, labels }
    }

    fn press(&self, buffer: u64, action: usize) -> u64 {
        let mut b = buffer;
        apply_action(&mut b, self.actions[action]);
        b
    }

    /// Casing, door and window. The window glows warm when `lit`, otherwise it
    /// shows the dark door mesh.
    fn chrome(&self, lit: bool) -> Vec<u8> {
        let mut px = vec![BG; W * H];
        // Feet, then the body with a highlight along the top and shadow below.
        for fx in [BODY_X + 40, BODY_X + BODY_W - 80] {
            self.rect(&mut px, fx, BODY_Y + BODY_H - 4, 40, 10, BODY_LO);
        }
        self.round_rect(&mut px, BODY_X, BODY_Y, BODY_W, BODY_H, 12, BODY_LO);
        self.round_rect(&mut px, BODY_X, BODY_Y, BODY_W, BODY_H - 3, 12, BODY_HI);
        self.round_rect(&mut px, BODY_X + 1, BODY_Y + 2, BODY_W - 2, BODY_H - 6, 11, BODY);

        // Door with its window and handle.
        self.round_rect(&mut px, DOOR_X, DOOR_Y, DOOR_W, DOOR_H, 8, BODY_LO);
        self.round_rect(&mut px, DOOR_X + 2, DOOR_Y + 2, DOOR_W - 4, DOOR_H - 4, 7, BODY);
        self.round_rect(&mut px, WIN_X - 3, WIN_Y - 3, WIN_W + 6, WIN_H + 6, 6, BODY_LO);
        if lit {
            self.round_rect(&mut px, WIN_X, WIN_Y, WIN_W, WIN_H, 4, OVEN);
        } else {
            self.round_rect(&mut px, WIN_X, WIN_Y, WIN_W, WIN_H, 4, GLASS);
            for y in (WIN_Y + 3..WIN_Y + WIN_H - 3).step_by(4) {
                for x in (WIN_X + 3..WIN_X + WIN_W - 3).step_by(4) {
                    px[y * W + x] = MESH;
                }
            }
        }
        let hx = WIN_X + WIN_W + 14;
        self.round_rect(&mut px, hx, WIN_Y + 40, 12, WIN_H - 80, 4, BODY_LO);
        self.round_rect(&mut px, hx, WIN_Y + 40, 10, WIN_H - 82, 4, BODY_HI);

        // Groove between the door and the panel.
        self.rect(&mut px, DOOR_X + DOOR_W + 10, DOOR_Y, 2, DOOR_H, BODY_LO);
        px
    }

    fn panel(&self, px: &mut [u8], p: &Panel) {
        // Display: ghost segments behind the lit ones, like a real VFD.
        let lcd_w = PANEL_W;
        self.round_rect(px, PANEL_X - 2, LCD_Y - 2, lcd_w + 4, LCD_H + 4, 5, BODY_LO);
        self.round_rect(px, PANEL_X, LCD_Y, lcd_w, LCD_H, 4, LCD_BG);
        let digits_w = (LCD_DIGITS - 1) * SEG_PITCH + SEG_W;
        let dx = PANEL_X + (lcd_w - digits_w) / 2;
        let dy = LCD_Y + (LCD_H - SEG_H) / 2;
        let segs = match p.display {
            Display::Num(v) => number_segments(v),
            Display::End => {
                let mut s = [0u8; LCD_DIGITS];
                s[LCD_DIGITS - 3..].copy_from_slice(&[0x79, 0x54, 0x5e]);
                s
            }
        };
        for (i, &on) in segs.iter().enumerate() {
            self.seven_seg(px, dx + i * SEG_PITCH, dy, on);
        }

        // Keypad.
        for (k, label) in self.labels.iter().enumerate() {
            let x = PANEL_X + (k % KEY_COLS) * (KEY_W + KEY_GAP);
            let y = KEY_Y + (k / KEY_COLS) * (KEY_H + KEY_GAP);
            let lit = p.pressed == Some(k);
            self.round_rect(px, x, y, KEY_W, KEY_H, 4, BODY_LO);
            if lit {
                self.round_rect(px, x, y + 2, KEY_W, KEY_H - 2, 4, HUE + k as u8);
            } else {
                self.round_rect(px, x, y, KEY_W, KEY_H - 2, 4, KEY);
                self.rect(px, x + 5, y + 4, KEY_W - 10, 2, HUE + k as u8);
            }
            let scale = if label.chars().count() * 4 * SMALL <= KEY_W - 6 { SMALL } else { 1 };
            let tw = label.chars().count() * 4 * scale - scale;
            let ty = y + if lit { 2 } else { 0 } + (KEY_H - 2 - 5 * scale) / 2 + 2;
            self.text(px, x + (KEY_W - tw) / 2, ty, label, if lit { BG } else { TEXT }, scale);
        }

        // Readout under the keypad.
        for (i, line) in p.lines.iter().enumerate() {
            self.text(px, PANEL_X + 2, READOUT_Y + i * 16, line, MUTED, SMALL);
        }

        // START button.
        let face = if p.running { START_ON } else { START_OFF };
        self.round_rect(px, PANEL_X, START_Y, PANEL_W, START_H, 5, BODY_LO);
        self.round_rect(px, PANEL_X, START_Y, PANEL_W, START_H - 2, 5, face);
        let label = "START";
        let tw = label.len() * 4 * SMALL - SMALL;
        let color = if p.running { BG } else { MUTED };
        self.text(px, PANEL_X + (PANEL_W - tw) / 2, START_Y + (START_H - 2 - 5 * SMALL) / 2, label, color, SMALL);
    }

    fn seven_seg(&self, px: &mut [u8], x: usize, y: usize, on: u8) {
        let (w, h, t) = (SEG_W, SEG_H, SEG_T);
        let h2 = h / 2;
        let side = h2 - t - t / 2;
        let segs = [
            (x + t, y, w - 2 * t, t),                       // a
            (x + w - t, y + t, t, side),                    // b
            (x + w - t, y + h2 + t / 2, t, side),           // c
            (x + t, y + h - t, w - 2 * t, t),               // d
            (x, y + h2 + t / 2, t, side),                   // e
            (x, y + t, t, side),                            // f
            (x + t, y + h2 - t / 2, w - 2 * t, t),          // g
        ];
        for (bit, &(sx, sy, sw, sh)) in segs.iter().enumerate() {
            let color = if on & (1 << bit) != 0 { LCD_ON } else { LCD_OFF };
            self.rect(px, sx, sy, sw, sh, color);
        }
    }

    /// "P1 n" on the left, "P2 m" on the right.
    fn header(&self, px: &mut [u8], p1: Option<(u64, u8)>, p2: Option<(u64, u8)>) {
        let y = (HEADER - 5 * BIG) / 2;
        let cw = 4 * BIG;
        let (n1, c1) = p1.unwrap_or((0, MUTED));
        self.text(px, MARGIN, y, &format!("P1 {n1}"), c1, BIG);
        let (n2, c2) = p2.unwrap_or((0, MUTED));
        let s2 = format!("P2 {n2}");
        self.text(px, W - MARGIN - s2.len() * cw + BIG, y, &s2, c2, BIG);
    }

    fn progress(&self, px: &mut [u8], done: usize, total: usize) {
        let y = H - FOOTER + 8;
        let w = W - 2 * MARGIN;
        self.rect(px, MARGIN, y, w, 4, FRAME);
        if let Some(fill) = (w * done.min(total)).checked_div(total) {
            self.rect(px, MARGIN, y, fill, 4, PROGRESS);
        }
    }
}

/// Segment bits (a = bit 0 .. g = bit 6) for `v`, right-aligned, leading
/// digits blank. Shows the low digits if `v` is too long.
fn number_segments(v: u64) -> [u8; LCD_DIGITS] {
    const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    let mut out = [0u8; LCD_DIGITS];
    let mut v = v;
    for slot in out.iter_mut().rev() {
        *slot = DIGITS[(v % 10) as usize];
        v /= 10;
        if v == 0 {
            break;
        }
    }
    out
}

/// Pixel drawing on a `W` x `H` indexed buffer.
struct Canvas;

impl Canvas {
    fn rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
        for row in y..(y + h).min(H) {
            let start = row * W + x.min(W);
            let end = row * W + (x + w).min(W);
            px[start..end].fill(color);
        }
    }

    /// Rectangle with corners rounded to radius `r`.
    #[allow(clippy::too_many_arguments)] // a rect plus radius and colour
    fn round_rect(&self, px: &mut [u8], x: usize, y: usize, w: usize, h: usize, r: usize, color: u8) {
        let r = r.min(w / 2).min(h / 2);
        for dy in 0..h {
            let edge = dy.min(h - 1 - dy);
            let inset = if edge < r {
                let k = r as f64 - edge as f64 - 0.5;
                (r as f64 - (r as f64 * r as f64 - k * k).max(0.0).sqrt()).round() as usize
            } else {
                0
            };
            self.rect(px, x + inset, y + dy, w - 2 * inset, 1, color);
        }
    }

    /// Pixels whose centres lie between radius `r0` and `r1` of (`cx`, `cy`).
    fn ring(&self, px: &mut [u8], cx: f64, cy: f64, r0: f64, r1: f64, color: u8) {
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

    fn disc(&self, px: &mut [u8], cx: f64, cy: f64, r: f64, color: u8) {
        self.ring(px, cx, cy, 0.0, r, color);
    }

    /// Bresenham line between two points, rounded to pixel centres.
    fn line(&self, px: &mut [u8], x0: f64, y0: f64, x1: f64, y1: f64, color: u8) {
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
        let mut enc = Encoder::new(file, W as u16, H as u16, &PALETTE).map_err(|e| e.to_string())?;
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
        '*' => [0b000, 0b101, 0b010, 0b101, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '\u{2192}' => [0b010, 0b001, 0b111, 0b001, 0b010],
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
        let out = std::env::temp_dir().join("aoc2026-day05-viz-test.gif");
        render(&example(), &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn tree_and_reach_match_answers() {
        let input = example();
        let actions: Vec<&str> = input.split_whitespace().collect();
        let mw = Microwave::new(&actions);

        let tree = Tree::new(&mw);
        let found: HashSet<u64> = tree.values[1..].iter().flatten().copied().collect();
        assert_eq!(found.iter().sum::<u64>().to_string(), super::super::part1(&input).to_string());

        let reach = Reach::new(&mw);
        let p2: usize = reach.order.iter().map(|o| o.0).sum();
        assert_eq!(p2.to_string(), super::super::part2(&input).to_string());
    }

    #[test]
    fn showcase_presses_change_the_buffer() {
        let input = example();
        let actions: Vec<&str> = input.split_whitespace().collect();
        let mw = Microwave::new(&actions);
        let tree = Tree::new(&mw);
        let picks = tree.showcase();
        assert!(!picks.is_empty());
        for leaf in picks {
            let path = tree.path(leaf);
            assert_ne!(path[0].1, 0);
            assert!(path.windows(2).all(|w| w[0].1 != w[1].1));
        }
    }

    #[test]
    fn heat_steps_cover_the_ramp() {
        let deep = Heat::new(20);
        assert_eq!(deep.step(1), 0);
        assert_eq!(deep.step(20) as usize, HEAT_STEPS - 1);
        let shallow = Heat::new(4);
        assert_eq!((1..=4).map(|d| shallow.step(d)).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    }

    #[test]
    fn rejects_bad_input() {
        let out = std::env::temp_dir().join("aoc2026-day05-viz-bad.gif");
        assert!(render("", &out).is_err());
        assert!(render("[1] nope", &out).is_err());
        assert!(render(&"[1] ".repeat(MAX_BUTTONS + 1), &out).is_err());
    }
}
