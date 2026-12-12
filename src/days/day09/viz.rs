//! Day 9 visualization: repairing the circuit board, then walking its loop.
//!
//! Part 1 runs the same queue as `Board::solve`. The first pass sweeps down the
//! board in reading order, and each later pass re-checks the neighbours of tiles
//! that changed. Tiles flash white when their last side is settled. What is
//! still brown at the end cannot be settled by forced sides alone.
//!
//! Part 2 follows `search`. The first few guesses show every shape tried, with a
//! zoomed inset of the tile and what ruled each shape out. The rest are drawn in
//! batches, stopping at every dead end to show the guesses being undone.
//!
//! The last scene walks the finished loop once, coloured by distance travelled,
//! which shows that a single loop visits every trace.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{Board, Cell, Sides, shape};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const ACCENT: u8 = 4;
const WALL: u8 = 5;
const DAMAGED: u8 = 6;
const GIVEN: u8 = 7;
const FORCED: u8 = 8;
const FOLLOWS: u8 = 9;
const BAD: u8 = 10;
/// First of `HUES` colours running once round the colour wheel.
const HUE: u8 = 16;
const HUES: usize = 40;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 63;
const PALETTE_LEN: usize = 64;

const W: usize = 728;
const H: usize = 636;
const MARGIN: usize = 16;
const HEADER: usize = 40;
const FOOTER: usize = 20;
const BIG: usize = 3;
const SMALL: usize = 2;
/// Top of the drawing area under the header.
const TOP: usize = 48;

/// The board is drawn in a square this wide, with the side panel to its right.
const BOARD: usize = 560;
/// Largest tile, so small boards do not fill the square with giant tiles.
const MAX_TILE: usize = 40;
const PANEL_X: usize = MARGIN + BOARD + 16;
const PANEL_W: usize = W - MARGIN - PANEL_X;
const STAT_ROW: usize = 36;
const INSET_Y: usize = TOP + 6 * STAT_ROW + 32;
/// The inset shows this many tiles each way around the guess.
const INSET_TILES: usize = 9;
const INSET_TILE: usize = PANEL_W / INSET_TILES;
const KEY_ROW: usize = 16;

/// Frames for the first pass down the board.
const SWEEP_FRAMES: usize = 35;
/// Guessed tiles that show every shape tried before the run speeds up.
const SLOW_GUESSES: usize = 2;
/// Roughly how many frames the remaining guesses take, not counting dead ends.
const GUESS_FRAMES: usize = 50;
/// Frames for the walk round the finished loop.
const WALK_FRAMES: usize = 70;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    validate(input)?;
    let mut board = Board::new(input);
    // Solve everything first, so a board with no answer leaves no half-made GIF.
    let mut forced = board.clone();
    forced.solve(forced.cells()).map_err(|_| "the board contradicts itself")?;
    let mut tries = Vec::new();
    let solved = explore(&forced, 0, &mut tries).ok_or("no single loop fits the board")?;

    let mut enc = Writer::new(out)?;
    let p1 = forced_scene(&mut board, &mut enc)?;
    guess_scene(&board, &tries, &p1, &mut enc)?;
    walk_scene(&solved, &p1, &mut enc)
}

fn validate(input: &str) -> Result<(), String> {
    let cols = input.lines().next().map_or(0, |l| l.chars().count());
    if cols == 0 {
        return Err("empty board".into());
    }
    for (i, line) in input.lines().enumerate() {
        if line.chars().count() != cols {
            return Err(format!("line {} is not {cols} tiles wide", i + 1));
        }
        if let Some(ch) = line.chars().find(|&ch| ch != '.' && shape(ch).is_none()) {
            return Err(format!("line {}: unknown tile {ch:?}", i + 1));
        }
    }
    if cols.max(input.lines().count()) > BOARD {
        return Err(format!("board is too big to draw (limit {BOARD} x {BOARD})"));
    }
    Ok(())
}

// ---------------------------------------------------------------- search

/// One shape tried for one tile, in the order `search` tries them.
struct Try {
    /// Guesses already in place when this one was made.
    depth: usize,
    cell: Cell,
    tile: char,
    outcome: Outcome,
    /// Tiles this guess changed, with their new sides.
    changed: Vec<(Cell, Sides)>,
}

enum Outcome {
    Fits,
    /// Tiles whose sides cannot all be right.
    Conflict(Vec<Cell>),
    /// The tiles of a loop that leaves other traces out.
    ShortLoop(Vec<Cell>),
}

/// `search`, keeping a record of every shape tried.
fn explore(board: &Board, depth: usize, tries: &mut Vec<Try>) -> Option<Board> {
    let Some((r, c)) = board.undecided() else {
        return board.single_loop().then(|| board.clone());
    };

    "|-LJF7".chars().find_map(|tile| {
        let mut next = board.clone();
        next.sides[r][c] = shape(tile).expect("trace shape").map(Some);
        let mut start = vec![(r, c)];
        start.extend(next.around(r, c));

        let outcome = if next.solve(start).is_err() {
            Outcome::Conflict(next.cells().into_iter().filter(|&(r, c)| next.check(r, c).is_err()).collect())
        } else if next.short_loop() {
            Outcome::ShortLoop(short_loop_tiles(&next))
        } else {
            Outcome::Fits
        };
        let fits = matches!(outcome, Outcome::Fits);
        let changed = board
            .cells()
            .into_iter()
            .filter(|&(r, c)| board.sides[r][c] != next.sides[r][c])
            .map(|(r, c)| ((r, c), next.sides[r][c]))
            .collect();
        tries.push(Try { depth, cell: (r, c), tile, outcome, changed });
        if fits { explore(&next, depth + 1, tries) } else { None }
    })
}

/// Tiles of the first closed loop that misses some trace.
fn short_loop_tiles(board: &Board) -> Vec<Cell> {
    let traces = board.traces();
    let mut checked = HashSet::new();
    for &start in &traces {
        if checked.contains(&start) {
            continue;
        }
        let mut seen = HashSet::new();
        let len = board.loop_len(start, &mut seen, traces.len());
        if len.is_some_and(|len| len < traces.len()) {
            return seen.into_iter().collect();
        }
        checked.extend(seen);
    }
    Vec::new()
}

/// Every tile of the loop through the first trace, in walking order.
fn walk(board: &Board) -> Vec<Cell> {
    let start = board.traces()[0];
    let mut path = vec![start];
    let mut came = None;
    loop {
        let (r, c) = path[path.len() - 1];
        let out = (0..4)
            .find(|&s| board.sides[r][c][s] == Some(true) && Some(s) != came)
            .expect("solved traces have two connections");
        let next = board.neighbor(r, c, out).expect("solved loops stay on the board");
        if next == start {
            return path;
        }
        path.push(next);
        came = Some((out + 2) % 4);
    }
}

// ---------------------------------------------------------------- scenes

/// Part 1: forced sides, pass by pass. Leaves `board` solved as far as that
/// goes and returns the part 1 answer.
fn forced_scene(board: &mut Board, enc: &mut Writer) -> Result<String, String> {
    let caption = "FILL IN FORCED SIDES";
    let frame = |board: &Board, pass: usize, fresh: &[Cell], caption: &str, p1: Option<&str>| {
        let mut px = vec![BG; W * H];
        let marks = fresh.iter().filter(|&&c| board.is_complete(c)).map(|&c| (c, TEXT)).collect();
        draw_board(&mut px, board, &marks);
        let pass = if pass == 0 { "-".to_string() } else { pass.to_string() };
        stats(&mut px, &[("PASS", pass), undecided_stat(board), time_stat(board)]);
        key(&mut px, &[(GIVEN, "GIVEN"), (FORCED, "FORCED"), (DAMAGED, "DAMAGED"), (WALL, "OBSTRUCTION")]);
        finish(&mut px, board, caption, p1, None);
        px
    };
    enc.write(frame(board, 0, &[], "REPAIR THE BOARD", None), 150)?;

    let cols = board.grid[0].len();
    let sweep = board.grid.len().div_ceil(SWEEP_FRAMES) * cols;
    let mut queue = board.cells();
    let mut pass = 0;
    while !queue.is_empty() {
        pass += 1;
        let (size, delay) = if pass == 1 { (sweep, 6) } else { (queue.len(), 25) };
        let mut next = Vec::new();
        for part in queue.chunks(size) {
            let mut fresh = Vec::new();
            for &(r, c) in part {
                if board.deduce(r, c).map_err(|_| "the board contradicts itself")? {
                    fresh.push((r, c));
                    next.extend(board.around(r, c));
                }
            }
            if !fresh.is_empty() {
                enc.write(frame(board, pass, &fresh, caption, None), delay)?;
            }
        }
        queue = next;
    }
    let p1 = board.print_time().to_string();
    enc.write(frame(board, pass, &[], "NOTHING ELSE IS FORCED", Some(&p1)), 250)?;
    Ok(p1)
}

/// Running totals for the guessing scene.
#[derive(Default)]
struct Tally {
    conflicts: usize,
    short_loops: usize,
    dead_ends: usize,
}

impl Tally {
    fn count(&mut self, outcome: &Outcome) {
        match outcome {
            Outcome::Fits => {}
            Outcome::Conflict(_) => self.conflicts += 1,
            Outcome::ShortLoop(_) => self.short_loops += 1,
        }
    }
}

/// Part 2: guesses on top of the part 1 board.
fn guess_scene(base: &Board, tries: &[Try], p1: &str, enc: &mut Writer) -> Result<(), String> {
    let scene = Guessing { base, p1 };
    let mut tally = Tally::default();
    // The guesses currently in place.
    let mut stack: Vec<&Try> = Vec::new();

    let slow = tries
        .iter()
        .enumerate()
        .filter(|(_, t)| matches!(t.outcome, Outcome::Fits))
        .nth(SLOW_GUESSES - 1)
        .map_or(tries.len(), |(i, _)| i + 1);
    for t in &tries[..slow] {
        tally.count(&t.outcome);
        stack.truncate(t.depth);
        stack.push(t);
        let delay = if matches!(t.outcome, Outcome::Conflict(_)) { 70 } else { 130 };
        enc.write(scene.frame(&stack, stack.len(), &tally, "GUESS A SHAPE, THEN FILL IN"), delay)?;
        if !matches!(t.outcome, Outcome::Fits) {
            stack.pop();
        }
    }

    let fits = tries[slow..].iter().filter(|t| matches!(t.outcome, Outcome::Fits)).count();
    let batch = fits.div_ceil(GUESS_FRAMES).max(1);
    let mut pending = 0;
    for t in &tries[slow..] {
        tally.count(&t.outcome);
        if !matches!(t.outcome, Outcome::Fits) {
            continue;
        }
        if t.depth < stack.len() {
            // No shape worked for the next tile. Show the guesses about to go.
            tally.dead_ends += 1;
            let undone = stack.len() - t.depth;
            let caption = format!("DEAD END: UNDO {undone} GUESS{}", if undone == 1 { "" } else { "ES" });
            enc.write(scene.frame(&stack, t.depth, &tally, &caption), 45)?;
            stack.truncate(t.depth);
            pending = 0;
        }
        stack.push(t);
        pending += 1;
        if pending == batch {
            enc.write(scene.frame(&stack, stack.len(), &tally, "GUESS A SHAPE, THEN FILL IN"), 10)?;
            pending = 0;
        }
    }
    enc.write(scene.frame(&stack, stack.len(), &tally, "EVERY TRACE DECIDED"), 150)
}

struct Guessing<'a> {
    base: &'a Board,
    p1: &'a str,
}

impl Guessing<'_> {
    /// The board with every guess in `stack` applied. Guesses from `keep` on are
    /// about to be undone and drawn red.
    fn frame(&self, stack: &[&Try], keep: usize, tally: &Tally, caption: &str) -> Vec<u8> {
        let mut board = self.base.clone();
        let mut marks = HashMap::new();
        for (i, t) in stack.iter().enumerate() {
            for &((r, c), sides) in &t.changed {
                board.sides[r][c] = sides;
                marks.insert((r, c), if i < keep { FOLLOWS } else { BAD });
            }
            marks.insert(t.cell, if i < keep { ACCENT } else { BAD });
        }
        if let Some(Outcome::Conflict(tiles) | Outcome::ShortLoop(tiles)) = stack.last().map(|t| &t.outcome) {
            marks.extend(tiles.iter().map(|&c| (c, BAD)));
        }

        let mut px = vec![BG; W * H];
        draw_board(&mut px, &board, &marks);
        stats(
            &mut px,
            &[
                ("GUESSES", stack.len().to_string()),
                undecided_stat(&board),
                time_stat(&board),
                ("CONFLICTS", tally.conflicts.to_string()),
                ("SHORT LOOPS", tally.short_loops.to_string()),
                ("DEAD ENDS", tally.dead_ends.to_string()),
            ],
        );
        if let Some(t) = stack.last() {
            let (verdict, colour) = match t.outcome {
                _ if keep < stack.len() => ("UNDO", BAD),
                Outcome::Fits => ("FITS", FORCED),
                Outcome::Conflict(_) => ("CONFLICT", BAD),
                Outcome::ShortLoop(_) => ("SHORT LOOP", BAD),
            };
            inset(&mut px, &board, &marks, t.cell);
            text(&mut px, PANEL_X, INSET_Y - 16, &format!("TRY {}", t.tile), TEXT, SMALL);
            let y = INSET_Y + INSET_TILES * INSET_TILE + 6;
            text(&mut px, PANEL_X, y, verdict, colour, SMALL);
        }
        key(
            &mut px,
            &[
                (GIVEN, "GIVEN"),
                (FORCED, "FORCED"),
                (ACCENT, "GUESS"),
                (FOLLOWS, "FOLLOWS"),
                (BAD, "RULED OUT"),
                (DAMAGED, "DAMAGED"),
                (WALL, "OBSTRUCTION"),
            ],
        );
        finish(&mut px, &board, caption, Some(self.p1), None);
        px
    }
}

/// Walk the finished loop once, colouring it by distance from the start.
fn walk_scene(board: &Board, p1: &str, enc: &mut Writer) -> Result<(), String> {
    let path = walk(board);
    let p2 = board.print_time().to_string();
    let mut marks: HashMap<Cell, u8> = path.iter().map(|&c| (c, MUTED)).collect();
    let step = path.len().div_ceil(WALK_FRAMES);
    let mut at = 0;
    loop {
        let done = at == path.len();
        let mut px = vec![BG; W * H];
        draw_board(&mut px, board, &marks);
        if !done {
            let (x, y, tile) = tile_at(board, path[at]);
            let pad = tile.div_ceil(2).min(4);
            rect(&mut px, x - pad, y - pad, tile + 2 * pad, tile + 2 * pad, TEXT);
        }
        stats(&mut px, &[("WALKED", at.to_string()), ("TRACES", path.len().to_string()), time_stat(board)]);
        let caption = if done { "ONE LOOP, EVERY TRACE" } else { "FOLLOW THE LOOP" };
        header(&mut px, Some(p1), done.then_some(p2.as_str()));
        centred(&mut px, caption);
        progress(&mut px, at, path.len());
        enc.write(px, if done { 500 } else { 6 })?;
        if done {
            return Ok(());
        }
        let next = (at + step).min(path.len());
        for (i, &cell) in path.iter().enumerate().take(next).skip(at) {
            marks.insert(cell, HUE + (i * HUES / path.len()) as u8);
        }
        at = next;
    }
}

// ---------------------------------------------------------------- board

/// Top-left pixel and size of a tile on the main board, which is centred.
fn tile_at(board: &Board, (r, c): Cell) -> (usize, usize, usize) {
    let (rows, cols) = (board.grid.len(), board.grid[0].len());
    let tile = (BOARD / rows.max(cols)).min(MAX_TILE);
    let x = MARGIN + (BOARD - cols * tile) / 2 + c * tile;
    let y = TOP + (BOARD - rows * tile) / 2 + r * tile;
    (x, y, tile)
}

fn draw_board(px: &mut [u8], board: &Board, marks: &HashMap<Cell, u8>) {
    for cell in board.cells() {
        let (x, y, tile) = tile_at(board, cell);
        draw_tile(px, board, marks, cell, x, y, tile);
    }
}

/// Connected sides as lines from the centre. Tiles with an unknown side get a
/// brown background. `marks` overrides a tile's line colour.
fn draw_tile(px: &mut [u8], board: &Board, marks: &HashMap<Cell, u8>, cell: Cell, x: usize, y: usize, tile: usize) {
    let (r, c) = cell;
    let gap = usize::from(tile >= 4);
    let ch = board.grid[r][c];
    let mark = marks.get(&cell).copied();
    if ch == '#' {
        rect(px, x, y, tile - gap, tile - gap, mark.unwrap_or(WALL));
        return;
    }
    if !board.is_complete(cell) {
        rect(px, x, y, tile - gap, tile - gap, DAMAGED);
    }
    let colour = mark.unwrap_or(if ch == '.' { FORCED } else { GIVEN });
    let t = tile.div_ceil(3);
    let a = (tile - t) / 2;
    let [up, right, down, left] = board.sides[r][c].map(|s| s == Some(true));
    if up {
        rect(px, x + a, y, t, a + t, colour);
    }
    if right {
        rect(px, x + a, y + a, tile - a, t, colour);
    }
    if down {
        rect(px, x + a, y + a, t, tile - a, colour);
    }
    if left {
        rect(px, x, y + a, a + t, t, colour);
    }
}

/// Zoomed view around `cell` in the side panel, outlined on the main board too.
fn inset(px: &mut [u8], board: &Board, marks: &HashMap<Cell, u8>, (r, c): Cell) {
    let window = |at: usize, len: usize| {
        let n = INSET_TILES.min(len);
        (at.saturating_sub(n / 2).min(len - n), n)
    };
    let (r0, rows) = window(r, board.grid.len());
    let (c0, cols) = window(c, board.grid[0].len());
    for i in 0..rows {
        for j in 0..cols {
            let (x, y) = (PANEL_X + j * INSET_TILE, INSET_Y + i * INSET_TILE);
            draw_tile(px, board, marks, (r0 + i, c0 + j), x, y, INSET_TILE);
        }
    }
    outline(px, PANEL_X - 2, INSET_Y - 2, cols * INSET_TILE + 4, rows * INSET_TILE + 4, MUTED);
    let (x, y, tile) = tile_at(board, (r0, c0));
    outline(px, x - 2, y - 2, cols * tile + 4, rows * tile + 4, TEXT);
}

fn outline(px: &mut [u8], x: usize, y: usize, w: usize, h: usize, color: u8) {
    rect(px, x, y, w, 1, color);
    rect(px, x, y + h - 1, w, 1, color);
    rect(px, x, y, 1, h, color);
    rect(px, x + w - 1, y, 1, h, color);
}

// ---------------------------------------------------------------- panel

fn undecided(board: &Board) -> usize {
    board.traces().into_iter().filter(|&c| !board.is_complete(c)).count()
}

fn undecided_stat(board: &Board) -> (&'static str, String) {
    ("UNDECIDED", undecided(board).to_string())
}

fn time_stat(board: &Board) -> (&'static str, String) {
    ("PRINT TIME", board.print_time().to_string())
}

/// Label over value, down the side panel.
fn stats(px: &mut [u8], rows: &[(&str, String)]) {
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = TOP + i * STAT_ROW;
        text(px, PANEL_X, y, label, MUTED, SMALL);
        text(px, PANEL_X, y + 14, value, TEXT, SMALL);
    }
}

/// Colour key at the bottom of the side panel.
fn key(px: &mut [u8], rows: &[(u8, &str)]) {
    let top = TOP + BOARD - rows.len() * KEY_ROW;
    for (i, &(colour, name)) in rows.iter().enumerate() {
        let y = top + i * KEY_ROW;
        rect(px, PANEL_X, y, 10, 10, colour);
        text(px, PANEL_X + 18, y, name, MUTED, SMALL);
    }
}

/// Header, caption and a bar of how many traces are decided.
fn finish(px: &mut [u8], board: &Board, caption: &str, p1: Option<&str>, p2: Option<&str>) {
    centred(px, caption);
    header(px, p1, p2);
    let total = board.traces().len();
    progress(px, total - undecided(board), total);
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
    let base: [[u8; 3]; 11] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x5b, 0x6b, 0x7d], // MUTED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x33, 0x3c, 0x48], // WALL
        [0x6b, 0x3f, 0x1d], // DAMAGED
        [0x6f, 0x80, 0x94], // GIVEN
        [0x2d, 0xb8, 0xa5], // FORCED
        [0xc0, 0x84, 0xfc], // FOLLOWS
        [0xff, 0x5c, 0x5c], // BAD
    ];
    let mut pal = [[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    for (i, slot) in pal[HUE as usize..][..HUES].iter_mut().enumerate() {
        *slot = hue(i as f64 / HUES as f64);
    }
    pal.concat()
}

/// A bright colour at `turn` (0 to 1) round the colour wheel, starting at red.
fn hue(turn: f64) -> [u8; 3] {
    [0.0, 2.0 / 3.0, 1.0 / 3.0].map(|shift| {
        let d = ((turn + shift).fract() * 6.0 - 3.0).abs() - 1.0;
        (70.0 + 185.0 * d.clamp(0.0, 1.0)) as u8
    })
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
        let out = std::env::temp_dir().join(format!("aoc2026-day09-viz-{name}.gif"));
        let result = render(input, &out);
        let bytes = std::fs::read(&out).unwrap_or_default();
        let _ = std::fs::remove_file(&out);
        result.map(|()| bytes)
    }

    fn forced(input: &str) -> Board {
        let mut board = Board::new(input);
        board.solve(board.cells()).unwrap();
        board
    }

    #[test]
    fn renders_example() {
        assert!(render_to("example", &example()).unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn renders_board_with_nothing_to_guess() {
        assert!(render_to("forced", "F7\nL.").unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn renders_board_that_fills_the_square() {
        // 14 tiles at the largest size reach the edges of the board area.
        let top = format!("F{}7", "-".repeat(12));
        let bottom = format!("L{}J", "-".repeat(12));
        assert!(render_to("wide", &format!("{top}\n{bottom}")).unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn explore_matches_part2() {
        let input = example();
        let mut tries = Vec::new();
        let solved = explore(&forced(&input), 0, &mut tries).unwrap();
        assert_eq!(solved.print_time().to_string(), super::super::part2(&input).to_string());

        // Replaying the guesses still in place at the end gives the same board.
        let mut stack: Vec<&Try> = Vec::new();
        for t in tries.iter().filter(|t| matches!(t.outcome, Outcome::Fits)) {
            stack.truncate(t.depth);
            stack.push(t);
        }
        let mut board = forced(&input);
        for ((r, c), sides) in stack.iter().flat_map(|t| t.changed.iter().copied()) {
            board.sides[r][c] = sides;
        }
        assert_eq!(board.sides, solved.sides);
    }

    #[test]
    fn ruled_out_shapes_have_tiles_to_show() {
        let mut tries = Vec::new();
        explore(&forced(&example()), 0, &mut tries).unwrap();
        for t in &tries {
            if let Outcome::Conflict(tiles) | Outcome::ShortLoop(tiles) = &t.outcome {
                assert!(!tiles.is_empty(), "{} at {:?}", t.tile, t.cell);
            }
        }
    }

    #[test]
    fn walk_visits_every_trace_once() {
        let solved = explore(&forced(&example()), 0, &mut Vec::new()).unwrap();
        let path = walk(&solved);
        assert_eq!(path.iter().collect::<HashSet<_>>().len(), path.len());
        assert_eq!(path.len(), solved.traces().len());
    }

    #[test]
    fn rejects_bad_input() {
        for (name, input) in [
            ("empty", ""),
            ("ragged", "F7\nL"),
            ("tile", "F7\nLx"),
            ("contradiction", "--\n--"),
            ("walls", "##\n##"),
            ("two-loops", "F7F7\nLJLJ"),
        ] {
            assert!(render_to(name, input).is_err(), "{name}");
        }
    }
}
