//! Day 10 visualization: robots crossing the ice to their shelters.
//!
//! Part 1 floods out from every robot, one step of distance at a time, until it
//! reaches a shelter. The way back is the robot's shortest path, and a region
//! costs the sum of its paths.
//!
//! Part 2 replays the shortest broadcast sequence. One instruction moves every
//! robot, and robots facing a crystal stay put. The chart tracks how far each
//! robot is from its shelter. The furthest one is highlighted: it is the lower
//! bound that steers the A* search.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fs::File;
use std::ops::Range;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{DIRS, broadcast_cost, distances, part1, part2};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const ACCENT: u8 = 4;
const CRYSTAL: u8 = 5;
const ICE: u8 = 6;
const FLOOD: u8 = 7;
const FRONT: u8 = 8;
const PATH: u8 = 9;
const TRAIL: u8 = 10;
const BLOCKED: u8 = 11;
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

/// The region is drawn centred in this box, with the colour key under it.
const MAP_Y: usize = 48;
const MAP_W: usize = W - 2 * MARGIN;
const MAP_H: usize = 346;
const MAX_TILE: usize = 24;
const KEY_Y: usize = MAP_Y + MAP_H + 8;

/// Along the bottom: stats, then a chart, then every region's cost.
const PANEL_Y: usize = KEY_Y + 26;
const PANEL_H: usize = H - FOOTER - PANEL_Y;
const STAT_ROW: usize = 38;
const ARROW: usize = 30;
const CHART_X: usize = 190;
const CHART_W: usize = 270;
const PLOT_Y: usize = PANEL_Y + 20;
const PLOT_H: usize = PANEL_H - 20 - 18;
const LEDGER_X: usize = 476;
/// Right edges of the two cost columns.
const LEDGER_P1: usize = 620;
const LEDGER_P2: usize = W - MARGIN;
const LEDGER_ROW: usize = 16;
/// Regions that fit between the column names and the products.
const MAX_REGIONS: usize = 7;
/// Robots that fit as bars in the part 1 chart.
const MAX_ROBOTS: usize = 12;

/// Most frames for one region's flood, and for tracing its paths back.
const FLOOD_FRAMES: usize = 40;
const TRACE_FRAMES: usize = 12;
/// Longer broadcasts than this show several instructions per frame.
const WALK_FRAMES: usize = 300;

type Cell = (usize, usize);

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    // Solve everything first, so a region with no answer leaves no half-made GIF.
    let regions = parse(input)?;
    let p1 = part1(input).to_string();
    let p2 = part2(input).to_string();

    let mut enc = Writer::new(out)?;
    for at in 0..regions.len() {
        shortest_scene(&regions, at, &p1, &mut enc)?;
    }
    for at in 0..regions.len() {
        broadcast_scene(&regions, at, &p1, &p2, &mut enc)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- regions

struct Robot {
    start: Cell,
    /// Distance from the start to every tile.
    from: Vec<Vec<Option<u64>>>,
    /// Distance from every tile to the robot's shelter.
    to: Vec<Vec<Option<u64>>>,
    /// Tiles of a shortest path, from start to shelter.
    path: Vec<Cell>,
}

impl Robot {
    fn left(&self, (r, c): Cell) -> usize {
        self.to[r][c].expect("robots stay in their own area") as usize
    }

    fn cost(&self) -> usize {
        self.path.len() - 1
    }
}

struct Region {
    grid: Vec<Vec<u8>>,
    layout: Layout,
    robots: Vec<Robot>,
    /// Broadcast instructions, as indexes into `DIRS`.
    moves: Vec<usize>,
    /// Where the robots are after 0, 1, 2, ... instructions.
    steps: Vec<Vec<Cell>>,
    /// Joint positions the search reached.
    searched: usize,
}

impl Region {
    /// Part 1 cost: every robot takes its own shortest path.
    fn shortest(&self) -> usize {
        self.robots.iter().map(Robot::cost).sum()
    }

    fn longest_path(&self) -> usize {
        self.robots.iter().map(Robot::cost).max().unwrap_or(0)
    }

    /// Each robot's distance from its shelter after `n` instructions.
    fn left(&self, n: usize) -> Vec<usize> {
        self.robots.iter().zip(&self.steps[n]).map(|(robot, &cell)| robot.left(cell)).collect()
    }
}

fn parse(input: &str) -> Result<Vec<Region>, String> {
    let regions: Vec<Region> = input
        .split("\n\n")
        .enumerate()
        .map(|(i, text)| region(text).map_err(|e| format!("region {}: {e}", i + 1)))
        .collect::<Result<_, _>>()?;
    if regions.len() > MAX_REGIONS {
        return Err(format!("too many regions to draw (limit {MAX_REGIONS})"));
    }
    Ok(regions)
}

fn region(text: &str) -> Result<Region, String> {
    let grid: Vec<Vec<u8>> = text.lines().map(|l| l.as_bytes().to_vec()).collect();
    let cols = grid.first().map_or(0, Vec::len);
    if cols == 0 {
        return Err("empty".into());
    }
    if grid.iter().any(|row| row.len() != cols) {
        return Err(format!("not every line is {cols} tiles wide"));
    }
    if let Some(&b) = grid.iter().flatten().find(|b| !b"#.@S".contains(b)) {
        return Err(format!("unknown tile {:?}", b as char));
    }
    if cols > MAP_W || grid.len() > MAP_H {
        return Err(format!("too big to draw (limit {MAP_W} x {MAP_H})"));
    }
    // Also checks that each robot has an area and a shelter to itself.
    broadcast_cost(&grid).ok_or("no way to shelter every robot")?;

    let robots: Vec<Robot> = find(&grid, b'@').into_iter().map(|start| robot(&grid, start)).collect();
    if robots.len() > MAX_ROBOTS {
        return Err(format!("too many robots to draw (limit {MAX_ROBOTS})"));
    }
    let (moves, searched) = search(&grid, &robots);
    let mut steps: Vec<Vec<Cell>> = vec![robots.iter().map(|r| r.start).collect()];
    for &d in &moves {
        steps.push(broadcast(&grid, &steps[steps.len() - 1], d));
    }
    Ok(Region { layout: Layout::new(&grid), grid, robots, moves, steps, searched })
}

fn cells(grid: &[Vec<u8>]) -> impl Iterator<Item = Cell> {
    (0..grid.len()).flat_map(|r| (0..grid[r].len()).map(move |c| (r, c)))
}

fn find(grid: &[Vec<u8>], tile: u8) -> Vec<Cell> {
    cells(grid).filter(|&(r, c)| grid[r][c] == tile).collect()
}

fn robot(grid: &[Vec<u8>], start: Cell) -> Robot {
    let from = distances(grid, start);
    let shelter = find(grid, b'S')
        .into_iter()
        .find(|&(r, c)| from[r][c].is_some())
        .expect("solvable regions have a shelter per robot");
    let to = distances(grid, shelter);

    let mut path = vec![start];
    let mut at = start;
    while at != shelter {
        let left = to[at.0][at.1];
        at = (0..4)
            .map(|d| step(grid, at, d))
            .find(|&(r, c)| to[r][c] < left)
            .expect("some neighbour is closer");
        path.push(at);
    }
    Robot { start, from, to, path }
}

/// Where a robot at `cell` is after one instruction. Crystals block it.
fn step(grid: &[Vec<u8>], (r, c): Cell, d: usize) -> Cell {
    let (dr, dc) = DIRS[d];
    let target = r.checked_add_signed(dr).zip(c.checked_add_signed(dc));
    target
        .filter(|&(r, c)| grid.get(r).and_then(|row| row.get(c)).is_some_and(|&b| b != b'#'))
        .unwrap_or((r, c))
}

fn broadcast(grid: &[Vec<u8>], at: &[Cell], d: usize) -> Vec<Cell> {
    at.iter().map(|&cell| step(grid, cell, d)).collect()
}

/// The search in `broadcast_cost`, keeping the instructions. Also returns how
/// many joint positions it reached.
fn search(grid: &[Vec<u8>], robots: &[Robot]) -> (Vec<usize>, usize) {
    let furthest = |at: &[Cell]| at.iter().zip(robots).map(|(&p, r)| r.left(p)).max().unwrap_or(0);
    let start: Vec<Cell> = robots.iter().map(|r| r.start).collect();
    // Instructions used to reach each joint position, and the last of them.
    let mut best: HashMap<Vec<Cell>, (usize, usize)> = HashMap::new();
    // Where that last instruction was given.
    let mut before: HashMap<Vec<Cell>, Vec<Cell>> = HashMap::new();
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((furthest(&start), 0, start.clone())));
    best.insert(start, (0, 0));
    while let Some(Reverse((_, used, at))) = heap.pop() {
        if used > best[&at].0 {
            continue;
        }
        if furthest(&at) == 0 {
            let mut moves = Vec::new();
            let mut cur = &at;
            while let Some(prev) = before.get(cur) {
                moves.push(best[cur].1);
                cur = prev;
            }
            moves.reverse();
            return (moves, best.len());
        }
        for d in 0..4 {
            let next = broadcast(grid, &at, d);
            if best.get(&next).is_none_or(|&(b, _)| used + 1 < b) {
                heap.push(Reverse((used + 1 + furthest(&next), used + 1, next.clone())));
                best.insert(next.clone(), (used + 1, d));
                before.insert(next, at.clone());
            }
        }
    }
    unreachable!("broadcast_cost found a sequence")
}

// ---------------------------------------------------------------- layout

/// Where tiles go on screen. A wide region whose areas sit side by side between
/// full columns of crystal is cut there and stacked in rows to draw it larger.
struct Layout {
    tile: usize,
    /// Grid columns in each row of the drawing. Rows share the crystal between them.
    rows: Vec<Range<usize>>,
    /// Grid rows in each row of the drawing.
    height: usize,
}

impl Layout {
    fn new(grid: &[Vec<u8>]) -> Self {
        let cols = grid[0].len();
        let mut best = Layout::sized(vec![0..cols], grid.len());
        let cuts: Vec<usize> = (0..cols).filter(|&c| grid.iter().all(|row| row[c] == b'#')).collect();
        if cuts.first() != Some(&0) || cuts.last() != Some(&(cols - 1)) {
            return best;
        }
        let areas = cuts.len() - 1;
        for per in (1..areas).rev() {
            let rows: Vec<_> =
                (0..areas).step_by(per).map(|a| cuts[a]..cuts[(a + per).min(areas)] + 1).collect();
            if rows.len() * (grid.len() + 1) > MAP_H {
                break;
            }
            let next = Layout::sized(rows, grid.len());
            // Only worth it for a much bigger picture.
            if next.tile * 2 >= best.tile * 3 {
                best = next;
            }
        }
        best
    }

    fn sized(rows: Vec<Range<usize>>, height: usize) -> Self {
        let widest = rows.iter().map(|cols| cols.len()).max().unwrap_or(1);
        let mut layout = Layout { tile: 1, rows, height };
        layout.tile = (MAP_W / widest).min(MAP_H / layout.tall()).min(MAX_TILE);
        layout
    }

    /// Height of the drawing in tiles, with one tile of space between rows.
    fn tall(&self) -> usize {
        self.rows.len() * (self.height + 1) - 1
    }

    /// Fill a tile, everywhere it is drawn, leaving `inset` pixels round it.
    fn fill(&self, px: &mut [u8], (r, c): Cell, inset: usize, color: u8) {
        let top = MAP_Y + (MAP_H - self.tall() * self.tile) / 2;
        for (i, cols) in self.rows.iter().enumerate().filter(|(_, cols)| cols.contains(&c)) {
            let x = MARGIN + (MAP_W - cols.len() * self.tile) / 2 + (c - cols.start) * self.tile;
            let y = top + (i * (self.height + 1) + r) * self.tile;
            let size = self.tile.saturating_sub(2 * inset).max(1);
            rect(px, x + inset, y + inset, size, size, color);
        }
    }
}

// ---------------------------------------------------------------- scenes

/// Part 1 for one region: flood out from every robot, then trace the paths back.
fn shortest_scene(regions: &[Region], at: usize, p1: &str, enc: &mut Writer) -> Result<(), String> {
    let region = &regions[at];
    let longest = region.longest_path();
    // `reach` is how far the flood has got, `traced` how many path tiles are lit.
    let frame = |caption: &str, reach: usize, batch: usize, traced: usize, done: bool| {
        let p1 = (done && at + 1 == regions.len()).then_some(p1);
        let mut px = page(caption, p1, None, reach, longest);
        draw_map(&mut px, region, |(r, c)| {
            region.robots.iter().find_map(|robot| {
                let d = robot.from[r][c]? as usize;
                let front = d + batch > reach && reach < robot.cost();
                (d <= reach.min(robot.cost())).then_some(if front { FRONT } else { FLOOD })
            })
        });
        for robot in &region.robots {
            for &cell in robot.path.iter().rev().take(traced) {
                region.layout.fill(&mut px, cell, 0, PATH);
            }
            draw_shelter(&mut px, region, robot.path[robot.cost()]);
            draw_robot(&mut px, region, robot.start, TEXT);
        }
        key(&mut px, &[(TEXT, "ROBOT"), (ACCENT, "SHELTER"), (FLOOD, "REACHED"), (PATH, "SHORTEST PATH"), (CRYSTAL, "CRYSTAL")]);
        stats(
            &mut px,
            &[
                ("REGION", format!("{} OF {}", at + 1, regions.len())),
                ("ROBOTS", region.robots.len().to_string()),
                ("DISTANCE", reach.to_string()),
                ("SUM OF PATHS", if done { region.shortest().to_string() } else { "-".into() }),
            ],
        );
        bars(&mut px, region, reach);
        ledger(&mut px, regions, at, at + usize::from(done), 0);
        px
    };

    let batch = longest.div_ceil(FLOOD_FRAMES).max(1);
    let flood = "FLOOD OUT FROM EVERY ROBOT";
    enc.write(frame(flood, 0, batch, 0, false), 80)?;
    let mut reach = 0;
    while reach < longest {
        reach = (reach + batch).min(longest);
        enc.write(frame(flood, reach, batch, 0, false), 7)?;
    }
    let trace = (longest + 1).div_ceil(TRACE_FRAMES);
    let mut traced = 0;
    while traced <= longest {
        traced += trace;
        enc.write(frame("TRACE THE SHORTEST PATHS BACK", longest, batch, traced, false), 5)?;
    }
    let caption = format!("{} INSTRUCTIONS, ONE ROBOT AT A TIME", region.shortest());
    let hold = if at + 1 == regions.len() { 300 } else { 130 };
    enc.write(frame(&caption, longest, batch, traced, true), hold)
}

/// Part 2 for one region: replay the shortest broadcast.
fn broadcast_scene(regions: &[Region], at: usize, p1: &str, p2: &str, enc: &mut Writer) -> Result<(), String> {
    let region = &regions[at];
    let total = region.moves.len();
    let frame = |caption: &str, n: usize, trail: &HashSet<Cell>| {
        let done = n == total;
        let p2 = (done && at + 1 == regions.len()).then_some(p2);
        let mut px = page(caption, Some(p1), p2, n, total);
        draw_map(&mut px, region, |cell| trail.contains(&cell).then_some(TRAIL));
        for robot in &region.robots {
            draw_shelter(&mut px, region, robot.path[robot.cost()]);
        }
        let left = region.left(n);
        for (i, &cell) in region.steps[n].iter().enumerate() {
            let blocked = n > 0 && region.steps[n - 1][i] == cell;
            let color = if left[i] == 0 { ACCENT } else if blocked { BLOCKED } else { TEXT };
            draw_robot(&mut px, region, cell, color);
        }
        key(&mut px, &[(TEXT, "ROBOT"), (BLOCKED, "BLOCKED"), (ACCENT, "SHELTER"), (TRAIL, "VISITED"), (CRYSTAL, "CRYSTAL")]);
        let home = left.iter().filter(|&&d| d == 0).count();
        stats(
            &mut px,
            &[
                ("REGION", format!("{} OF {}", at + 1, regions.len())),
                ("INSTRUCTION", n.to_string()),
                ("ON A SHELTER", format!("{home} OF {}", left.len())),
                ("STATES SEARCHED", region.searched.to_string()),
            ],
        );
        if n > 0 {
            arrow(&mut px, 128, PANEL_Y + STAT_ROW - 2, region.moves[n - 1]);
        }
        lines(&mut px, region, n);
        ledger(&mut px, regions, at, regions.len(), at + usize::from(done));
        px
    };

    let caption = "EVERY ROBOT GETS EVERY INSTRUCTION";
    let mut trail: HashSet<Cell> = region.steps[0].iter().copied().collect();
    enc.write(frame(caption, 0, &trail), 100)?;
    let batch = total.div_ceil(WALK_FRAMES).max(1);
    let delay = (600 / total.max(1)).clamp(4, 20) as u16;
    let mut n = 0;
    while n < total {
        let next = (n + batch).min(total);
        trail.extend(region.steps[n + 1..=next].iter().flatten());
        n = next;
        if n < total {
            enc.write(frame(caption, n, &trail), delay)?;
        }
    }
    let caption = format!("ALL SHELTERED AFTER {total} INSTRUCTIONS");
    enc.write(frame(&caption, total, &trail), if at + 1 == regions.len() { 500 } else { 150 })
}

/// A blank page with the header, caption and progress bar.
fn page(caption: &str, p1: Option<&str>, p2: Option<&str>, done: usize, total: usize) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    header(&mut px, p1, p2);
    centred(&mut px, caption);
    progress(&mut px, done, total);
    px
}

// ---------------------------------------------------------------- map

/// Crystal and ice. `color` overrides the colour of open tiles.
fn draw_map(px: &mut [u8], region: &Region, color: impl Fn(Cell) -> Option<u8>) {
    for (r, c) in cells(&region.grid) {
        let crystal = region.grid[r][c] == b'#';
        let color = if crystal { CRYSTAL } else { color((r, c)).unwrap_or(ICE) };
        region.layout.fill(px, (r, c), 0, color);
    }
}

/// A gold ring, so a robot standing on the shelter still shows.
fn draw_shelter(px: &mut [u8], region: &Region, cell: Cell) {
    region.layout.fill(px, cell, 0, ACCENT);
    region.layout.fill(px, cell, region.layout.tile.div_ceil(7), BG);
}

fn draw_robot(px: &mut [u8], region: &Region, cell: Cell, color: u8) {
    region.layout.fill(px, cell, region.layout.tile / 7, color);
}

// ---------------------------------------------------------------- panel

/// Colour key centred under the map.
fn key(px: &mut [u8], entries: &[(u8, &str)]) {
    let widths = entries.iter().map(|(_, name)| 16 + text_w(name, SMALL) + 20);
    let mut x = (W + 20 - widths.sum::<usize>()) / 2;
    for &(color, name) in entries {
        rect(px, x, KEY_Y, 10, 10, color);
        text(px, x + 16, KEY_Y, name, MUTED, SMALL);
        x += 16 + text_w(name, SMALL) + 20;
    }
}

/// Label over value, down the left of the panel.
fn stats(px: &mut [u8], rows: &[(&str, String)]) {
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = PANEL_Y + i * STAT_ROW;
        text(px, MARGIN, y, label, MUTED, SMALL);
        text(px, MARGIN, y + 14, value, TEXT, SMALL);
    }
}

/// Arrow for an instruction, in an `ARROW`-sized box at (`x`, `y`).
fn arrow(px: &mut [u8], x: usize, y: usize, d: usize) {
    let half = ARROW / 2;
    for along in 0..ARROW {
        // Half-width of the arrow this far from its tip: a head, then a shaft.
        let wide = if along < half { along } else { half / 3 };
        for across in half - wide..=half + wide {
            let (dx, dy) = match DIRS[d] {
                (-1, _) => (across, along),
                (1, _) => (across, ARROW - 1 - along),
                (_, -1) => (along, across),
                _ => (ARROW - 1 - along, across),
            };
            rect(px, x + dx, y + dy, 1, 1, TEXT);
        }
    }
}

/// Part 1 chart: how far each robot's flood has got, ending at its path length.
fn bars(px: &mut [u8], region: &Region, reach: usize) {
    text(px, CHART_X, PANEL_Y, "SHORTEST PATH PER ROBOT", MUTED, SMALL);
    let longest = region.longest_path().max(1);
    // The plot runs on into the space the part 2 chart uses for its axis.
    let row = ((PLOT_H + 18) / region.robots.len()).min(24);
    let label = text_w(&longest.to_string(), SMALL) + 8;
    for (i, robot) in region.robots.iter().enumerate() {
        let y = PLOT_Y + i * row;
        let d = reach.min(robot.cost());
        let w = ((CHART_W - label) * d / longest).max(1);
        rect(px, CHART_X, y, w, row.min(14) - 3, if d == robot.cost() { PATH } else { FRONT });
        text(px, CHART_X + w + 6, y + (row.min(14) - 3) / 2 - 5, &d.to_string(), TEXT, SMALL);
    }
}

/// Part 2 chart: every robot's distance from its shelter after each of the
/// first `n` instructions, with the furthest robot on top.
fn lines(px: &mut [u8], region: &Region, n: usize) {
    text(px, CHART_X, PANEL_Y, "TILES FROM SHELTER", MUTED, SMALL);
    let total = region.moves.len();
    let left: Vec<Vec<usize>> = (0..=total).map(|i| region.left(i)).collect();
    let top = left.iter().flatten().copied().max().unwrap_or(0);

    let base = PLOT_Y + PLOT_H;
    rect(px, CHART_X - 2, PLOT_Y, 1, PLOT_H + 2, FRAME);
    rect(px, CHART_X - 2, base + 1, CHART_W + 2, 1, FRAME);
    right(px, CHART_X - 7, PLOT_Y, &top.to_string(), MUTED);
    right(px, CHART_X - 7, base - 9, "0", MUTED);
    right(px, CHART_X + CHART_W, base + 7, &total.to_string(), MUTED);
    let mut x = CHART_X;
    for (color, name) in [(TEXT, "FURTHEST"), (TRAIL, "EACH ROBOT")] {
        rect(px, x, base + 11, 12, 2, color);
        text(px, x + 18, base + 7, name, MUTED, SMALL);
        x += 18 + text_w(name, SMALL) + 16;
    }

    let spot = |i: usize, d: usize| {
        let x = CHART_X + ((CHART_W - 2) * i).checked_div(total).unwrap_or(0);
        let y = base - 2 - ((PLOT_H - 2) * d).checked_div(top).unwrap_or(0);
        (x, y)
    };
    for i in 1..=n {
        for (&a, &b) in left[i - 1].iter().zip(&left[i]) {
            line(px, spot(i - 1, a), spot(i, b), TRAIL);
        }
    }
    let furthest = |i: usize| left[i].iter().copied().max().unwrap_or(0);
    for i in 1..=n {
        line(px, spot(i - 1, furthest(i - 1)), spot(i, furthest(i)), TEXT);
    }
    let (x, y) = spot(n, furthest(n));
    rect(px, x - 2, y - 2, 6, 6, ACCENT);
}

/// Two-pixel line between two points, left to right.
fn line(px: &mut [u8], (x0, y0): Cell, (x1, y1): Cell, color: u8) {
    let len = (x1 - x0).max(y0.abs_diff(y1)).max(1);
    for i in 0..=len {
        let x = (x0 * (len - i) + x1 * i) / len;
        let y = (y0 * (len - i) + y1 * i) / len;
        rect(px, x, y, 2, 2, color);
    }
}

/// Cost of every region in both parts and the products so far. `p1` and `p2`
/// are how many regions each part has finished.
fn ledger(px: &mut [u8], regions: &[Region], at: usize, p1: usize, p2: usize) {
    text(px, LEDGER_X, PANEL_Y, "REGION", MUTED, SMALL);
    right(px, LEDGER_P1, PANEL_Y, "PART 1", MUTED);
    right(px, LEDGER_P2, PANEL_Y, "PART 2", MUTED);
    for (i, region) in regions.iter().enumerate() {
        let y = PLOT_Y + i * LEDGER_ROW;
        let color = if i == at { TEXT } else { MUTED };
        text(px, LEDGER_X, y, &(i + 1).to_string(), color, SMALL);
        if i < p1 {
            right(px, LEDGER_P1, y, &region.shortest().to_string(), color);
        }
        if i < p2 {
            right(px, LEDGER_P2, y, &region.moves.len().to_string(), color);
        }
    }
    let y = PLOT_Y + regions.len() * LEDGER_ROW;
    rect(px, LEDGER_X, y, LEDGER_P2 - LEDGER_X, 1, FRAME);
    text(px, LEDGER_X, y + 8, "PRODUCT", MUTED, SMALL);
    if p1 > 0 {
        let product: u64 = regions[..p1].iter().map(|r| r.shortest() as u64).product();
        right(px, LEDGER_P1, y + 24, &product.to_string(), TEXT);
    }
    if p2 > 0 {
        let product: u64 = regions[..p2].iter().map(|r| r.moves.len() as u64).product();
        right(px, LEDGER_P2, y + 24, &product.to_string(), TEXT);
    }
}

/// Small text ending at `x`.
fn right(px: &mut [u8], x: usize, y: usize, s: &str, color: u8) {
    text(px, x - text_w(s, SMALL), y, s, color, SMALL);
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
    let base: [[u8; 3]; 12] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x7a, 0x8a, 0x9c], // MUTED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x4a, 0x57, 0x68], // CRYSTAL
        [0x1a, 0x21, 0x29], // ICE
        [0x1d, 0x4a, 0x70], // FLOOD
        [0x5a, 0xa9, 0xe6], // FRONT
        [0x2d, 0xb8, 0xa5], // PATH
        [0x2a, 0x78, 0x8c], // TRAIL
        [0xff, 0x5c, 0x5c], // BLOCKED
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
        let out = std::env::temp_dir().join(format!("aoc2026-day10-viz-{name}.gif"));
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
    fn renders_smallest_region() {
        assert!(render_to("small", "@S").unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn costs_match_both_parts() {
        let input = example();
        let regions = parse(&input).unwrap();
        let p1: usize = regions.iter().map(Region::shortest).product();
        let p2: usize = regions.iter().map(|r| r.moves.len()).product();
        assert_eq!(p1.to_string(), part1(&input).to_string());
        assert_eq!(p2.to_string(), part2(&input).to_string());
    }

    #[test]
    fn broadcast_ends_with_every_robot_on_a_shelter() {
        for region in parse(&example()).unwrap() {
            let end = region.steps.last().unwrap();
            assert!(end.iter().all(|&(r, c)| region.grid[r][c] == b'S'));
        }
    }

    #[test]
    fn wide_regions_are_stacked_in_rows() {
        let wide: Vec<String> = ["####", "#@S.", "####"].iter().map(|row| row.repeat(12) + "#").collect();
        let wide = wide.iter().map(|row| row.replace("S.#", "S##")).collect::<Vec<_>>().join("\n");
        let region = region(&wide).unwrap();
        assert!(region.layout.rows.len() > 1);
        // Every tile is still drawn somewhere.
        let drawn: HashSet<usize> = region.layout.rows.iter().cloned().flatten().collect();
        assert_eq!(drawn.len(), region.grid[0].len());
    }

    #[test]
    fn rejects_bad_input() {
        for (name, input) in [
            ("empty", ""),
            ("ragged", "@S\n."),
            ("tile", "@Sx"),
            ("walled-off", "@#S"),
            ("no-robots", "..S"),
        ] {
            assert!(render_to(name, input).is_err(), "{name}");
        }
    }
}
