//! Day 12 visualization: measure the rooms, join them into a block, zoom out.
//!
//! First every mundane room is flooded from each of its doors. All that matters
//! afterwards is which doors connect and how far apart they are, so from then on
//! a room is drawn as a piece of pipe.
//!
//! Then one block is searched, from the door where the final route comes in. Its
//! rooms are still drawn cell by cell.
//!
//! The last scene zooms out from that block to the whole workshop, one level at
//! a time. Every level is a grid of blocks from the level before, and the gold
//! line is the part of the final route that crosses what is on screen. The white
//! box is what filled the screen one level earlier.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::path::Path;

use crate::days::gif::{DisposalMethod, Encoder, Frame, Repeat};

use super::{
    EAST, EXPANSIONS, NORTH, Ports, ROOT, Room, SOUTH, UNREACHABLE, WEST, compose, doorways,
    leaf_ports, parse, part1,
};

const BG: u8 = 0;
const FRAME: u8 = 1;
const TEXT: u8 = 2;
const MUTED: u8 = 3;
const ACCENT: u8 = 4;
const WALL: u8 = 5;
const FLOOR: u8 = 6;
const FLOOD: u8 = 7;
const EDGE: u8 = 8;
const LINK: u8 = 9;
/// Unused colour slot marking "unchanged since last frame" in delta frames.
const CLEAR: u8 = 15;
const PALETTE_LEN: usize = 16;

const MARGIN: usize = 16;
const HEADER: usize = 40;
const BIG: usize = 3;
const SMALL: usize = 2;
/// Side of the square map. Fits a real block of 361 cells at 2 pixels each.
const MAP: usize = 722;
const MAP_Y: usize = HEADER + 4;
const TEXT_Y: usize = MAP_Y + MAP + 12;
const TEXT_ROW: usize = 18;
const W: usize = MAP + 2 * MARGIN;
const H: usize = TEXT_Y + 3 * TEXT_ROW + 16;

/// Space between rooms when all of them are shown at once.
const GAP: usize = 7;
/// A block shows the rooms inside it once they are this many pixels wide.
const OPEN_AT: f64 = 10.0;
/// Thickness of the box around the block that the zoom came from.
const OUTLINE: f64 = 3.0;
/// Level of the root in part 1. Level 0 is a mundane room.
const TOP: usize = EXPANSIONS as usize + 1;

/// Rough frame counts for the first flood, the other floods and the search.
const FIRST_FLOOD: usize = 45;
const NEXT_FLOOD: usize = 10;
const SEARCH_FRAMES: u64 = 60;
/// Moving frames between two levels.
const ZOOM_FRAMES: usize = 9;

pub fn render(input: &str, out: &Path) -> Result<(), String> {
    let atlas = Atlas::new(input)?;
    let legs = atlas.legs()?;
    let answer = part1(input).to_string();
    let mut enc = Writer::new(out)?;
    measure_scene(&atlas, &mut enc)?;
    join_scene(&atlas, &legs[0], &mut enc)?;
    zoom_scene(&atlas, &legs, &answer, &mut enc)
}

// ---------------------------------------------------------------- rooms

/// Row and column, of a cell in a room or a room in a block.
type Pos = (usize, usize);

/// Part of a route that crosses one room of a block.
#[derive(Clone, Copy, Debug)]
struct Visit {
    at: Pos,
    from: usize,
    to: usize,
    /// Steps from the block's door to this room's `from` door.
    start: u64,
}

/// A block on the final route, and the doors the route uses.
#[derive(Clone, Copy, Debug)]
struct Leg {
    level: usize,
    name: char,
    from: usize,
    to: usize,
    /// Where the next smaller leg sits in this block.
    inner: Pos,
}

/// Every room type, with its door-to-door distances at every level.
struct Atlas {
    /// Cells along a room, and rooms along a block.
    n: usize,
    names: Vec<char>,
    rooms: HashMap<char, Room>,
    ports: Vec<HashMap<char, Ports>>,
}

impl Atlas {
    fn new(input: &str) -> Result<Self, String> {
        let rooms = parse(input);
        let Some(root) = rooms.get(&ROOT) else {
            return Err(format!("no room {ROOT}"));
        };
        let n = root.mundane.len();
        let square = |g: &[Vec<char>]| g.len() == n && g.iter().all(|row| row.len() == n);
        if !rooms.values().all(|r| square(&r.mundane) && square(&r.recursive)) {
            return Err("rooms must all be squares of the same size".into());
        }
        if n < 3 || n.is_multiple_of(2) || n * n > MAP {
            return Err(format!("cannot draw rooms {n} cells wide"));
        }
        let mut names: Vec<char> = rooms.keys().copied().collect();
        names.sort_unstable();

        let mut ports: Vec<HashMap<char, Ports>> =
            vec![rooms.iter().map(|(&name, room)| (name, leaf_ports(&room.mundane))).collect()];
        for level in 0..TOP {
            let next =
                rooms.iter().map(|(&name, room)| (name, compose(&room.recursive, &ports[level])));
            ports.push(next.collect());
        }
        Ok(Atlas { n, names, rooms, ports })
    }

    /// The final route's blocks, smallest first, following the middle of the
    /// route down from the root to a block of mundane rooms.
    fn legs(&self) -> Result<Vec<Leg>, String> {
        if self.ports[TOP][&ROOT][WEST][EAST] >= UNREACHABLE {
            return Err("no route across the workshop".into());
        }
        let mut legs = Vec::new();
        let (mut name, mut from, mut to) = (ROOT, WEST, EAST);
        for level in (1..=TOP).rev() {
            let half = self.ports[level][&name][from][to] / 2;
            let route = self.route(level, name, from, to);
            let mid = route[route.partition_point(|v| v.start <= half) - 1];
            legs.push(Leg { level, name, from, to, inner: mid.at });
            name = self.rooms[&name].recursive[mid.at.0][mid.at.1];
            (from, to) = (mid.from, mid.to);
        }
        legs.reverse();
        Ok(legs)
    }

    /// Rooms crossed by the shortest route between two doors of a block.
    fn route(&self, level: usize, name: char, from: usize, to: usize) -> Vec<Visit> {
        let search = Search::new(self, level, name, from);
        let mut door = Some(self.door(to));
        let mut route = Vec::new();
        while let Some(d) = door {
            let prev = search.prev[self.node(d)];
            if let Some(p) = prev.filter(|p| p.at == d.at) {
                let start = search.dist[self.node(p)];
                route.push(Visit { at: d.at, from: p.side, to: d.side, start });
            }
            door = prev;
        }
        route.reverse();
        route
    }

    /// Cells of the shortest walk between two doors of a mundane room.
    fn walk(&self, name: char, from: usize, to: usize) -> Vec<Pos> {
        let doors = doorways(self.n, self.n);
        let dist = flood(&self.rooms[&name].mundane, doors[from]);
        let Some(mut left) = dist[doors[to].0][doors[to].1] else {
            return Vec::new();
        };
        let mut cell = doors[to];
        let mut walk = vec![cell];
        while left > 0 {
            left -= 1;
            cell = neighbours(cell, self.n)
                .find(|&(r, c)| dist[r][c] == Some(left))
                .expect("every flooded cell has a nearer neighbour");
            walk.push(cell);
        }
        walk
    }

    /// Which sides of a room lead to at least one other side.
    fn links(&self, level: usize, name: char) -> [bool; 4] {
        let ports = &self.ports[level][&name];
        std::array::from_fn(|a| (0..4).any(|b| a != b && ports[a][b] < UNREACHABLE))
    }

    /// A block's own door on one side, as a door of the room it belongs to.
    fn door(&self, side: usize) -> Door {
        Door { at: doorways(self.n, self.n)[side], side }
    }

    fn node(&self, door: Door) -> usize {
        (door.at.0 * self.n + door.at.1) * 4 + door.side
    }

    /// Cells along the edge of a block.
    fn width(&self, level: usize) -> u64 {
        (self.n as u64).pow(level as u32 + 1)
    }
}

/// One side of one room in a block.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Door {
    at: Pos,
    side: usize,
}

/// Dijkstra over the doors inside a block. The solver keeps only distances. This
/// also remembers how each door was reached.
struct Search {
    /// Indexed by `Atlas::node`.
    dist: Vec<u64>,
    prev: Vec<Option<Door>>,
    /// Doors in the order they were reached.
    order: Vec<Door>,
}

impl Search {
    fn new(atlas: &Atlas, level: usize, name: char, from: usize) -> Self {
        let n = atlas.n;
        let names = &atlas.rooms[&name].recursive;
        let mut search = Search {
            dist: vec![UNREACHABLE; n * n * 4],
            prev: vec![None; n * n * 4],
            order: Vec::new(),
        };
        let mut done = vec![false; n * n * 4];
        let mut heap = std::collections::BinaryHeap::new();
        let src = atlas.door(from);
        search.dist[atlas.node(src)] = 0;
        heap.push(std::cmp::Reverse((0, src.at, src.side)));
        while let Some(std::cmp::Reverse((d, at, side))) = heap.pop() {
            let door = Door { at, side };
            if std::mem::replace(&mut done[atlas.node(door)], true) {
                continue;
            }
            search.order.push(door);
            let across = atlas.ports[level - 1][&names[at.0][at.1]][side];
            let inside = (0..4).filter(|&to| to != side).map(|to| (Door { at, side: to }, across[to]));
            let next = beyond(at, side, n).map(|at| (Door { at, side: (side + 2) % 4 }, 1));
            for (to, w) in inside.chain(next).filter(|&(_, w)| w < UNREACHABLE) {
                let i = atlas.node(to);
                if d + w < search.dist[i] {
                    search.dist[i] = d + w;
                    search.prev[i] = Some(door);
                    heap.push(std::cmp::Reverse((d + w, to.at, to.side)));
                }
            }
        }
        search
    }
}

/// The position next to `at` on one side, if it is inside the grid.
fn beyond((r, c): Pos, side: usize, n: usize) -> Option<Pos> {
    let (r, c) = match side {
        NORTH => (r.checked_sub(1)?, c),
        EAST => (r, c + 1),
        SOUTH => (r + 1, c),
        _ => (r, c.checked_sub(1)?),
    };
    (r < n && c < n).then_some((r, c))
}

fn neighbours(at: Pos, n: usize) -> impl Iterator<Item = Pos> {
    (0..4).filter_map(move |side| beyond(at, side, n))
}

/// Steps from `start` to every floor cell of a mundane room it connects to.
fn flood(mundane: &[Vec<char>], start: Pos) -> Vec<Vec<Option<usize>>> {
    let n = mundane.len();
    let mut dist = vec![vec![None; n]; n];
    dist[start.0][start.1] = Some(0);
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((at, d)) = queue.pop_front() {
        for (r, c) in neighbours(at, n) {
            if mundane[r][c] == '.' && dist[r][c].is_none() {
                dist[r][c] = Some(d + 1);
                queue.push_back(((r, c), d + 1));
            }
        }
    }
    dist
}

// ---------------------------------------------------------------- scenes

/// Flood every mundane room from each door, then swap the rooms for pipes.
fn measure_scene(atlas: &Atlas, enc: &mut Writer) -> Result<(), String> {
    let n = atlas.n;
    let count = atlas.names.len();
    let cols = (1..).find(|c| c * c >= count).unwrap_or(1);
    let cell = (MAP - GAP * (cols - 1)) / cols / n;
    if cell == 0 {
        return Err(format!("too many rooms to draw ({count})"));
    }
    let side = cell * n;
    let used = cols * side + (cols - 1) * GAP;
    let rows = count.div_ceil(cols);
    let left = MARGIN + (MAP - used) / 2;
    let top = MAP_Y + (MAP - (rows * (side + GAP) - GAP)) / 2;
    let corner = |i: usize| (left + i % cols * (side + GAP), top + i / cols * (side + GAP));

    let mut base = canvas("MEASURE EVERY ROOM", None);
    for (i, name) in atlas.names.iter().enumerate() {
        let (x, y) = corner(i);
        for (r, row) in atlas.rooms[name].mundane.iter().enumerate() {
            for (c, &ch) in row.iter().enumerate() {
                let color = if ch == '.' { FLOOR } else { WALL };
                rect(&mut base, x + c * cell, y + r * cell, cell, cell, color);
            }
        }
    }
    let mut px = base.clone();
    note(&mut px, 0, &format!("{count} KINDS OF ROOM, EACH WITH A DOOR IN THE MIDDLE OF EVERY SIDE"), TEXT);
    note(&mut px, 1, "ONLY THE DOORS LEAD ANYWHERE ELSE", MUTED);
    enc.write(px, 250)?;

    let turns = [(WEST, "WEST"), (NORTH, "NORTH"), (EAST, "EAST"), (SOUTH, "SOUTH")];
    for (turn, (from, side_name)) in turns.into_iter().enumerate() {
        let doors = doorways(n, n);
        let floods: Vec<_> =
            atlas.names.iter().map(|name| flood(&atlas.rooms[name].mundane, doors[from])).collect();
        let far = floods.iter().flatten().flatten().flatten().max().copied().unwrap_or(0);
        let stride = far.div_ceil(if turn == 0 { FIRST_FLOOD } else { NEXT_FLOOD }).max(1);
        for step in (0..far).step_by(stride).chain([far]) {
            let mut px = base.clone();
            for (i, dist) in floods.iter().enumerate() {
                let (x, y) = corner(i);
                for (r, c, d) in cells(dist).filter(|&(_, _, d)| d <= step) {
                    let color = if d + stride > step { EDGE } else { FLOOD };
                    rect(&mut px, x + c * cell, y + r * cell, cell, cell, color);
                }
            }
            note(&mut px, 0, &format!("FLOOD FROM THE {side_name} DOORS"), TEXT);
            note(&mut px, 1, &format!("{step} STEPS"), MUTED);
            progress(&mut px, turn * far + step, turns.len() * far);
            enc.write(px, if turn == 0 { 7 } else { 5 })?;
        }
        // Keep the shortest walks to the other doors.
        for (i, &name) in atlas.names.iter().enumerate() {
            let (x, y) = corner(i);
            for to in (0..4).filter(|&to| to != from) {
                for (r, c) in atlas.walk(name, from, to) {
                    rect(&mut base, x + c * cell, y + r * cell, cell, cell, LINK);
                }
            }
        }
        let mut px = base.clone();
        note(&mut px, 0, "KEEP THE SHORTEST WALKS TO OTHER DOORS", TEXT);
        progress(&mut px, turn + 1, turns.len());
        enc.write(px, if turn == 0 { 150 } else { 40 })?;
    }

    let mut px = base.clone();
    note(&mut px, 0, "SOME DOORS CONNECT AND SOME DO NOT", TEXT);
    note(&mut px, 1, "THE DISTANCES BETWEEN DOORS ARE ALL WE NEED", MUTED);
    enc.write(px, 250)?;
    let mut px = canvas("MEASURE EVERY ROOM", None);
    for (i, &name) in atlas.names.iter().enumerate() {
        let (x, y) = corner(i);
        pipe(&mut px, (x as f64, y as f64), side as f64, atlas.links(0, name), &[]);
    }
    note(&mut px, 0, "SO DRAW EACH ROOM AS A PIPE", TEXT);
    note(&mut px, 1, "IT JOINS THE DOORS THAT CONNECT", MUTED);
    enc.write(px, 300)
}

/// Search the smallest block on the final route, room by room.
fn join_scene(atlas: &Atlas, leg: &Leg, enc: &mut Writer) -> Result<(), String> {
    let caption = "JOIN ROOMS INTO A BLOCK";
    let mut pen = Pen::new(atlas);
    let mut base = canvas(caption, None);
    pen.block(&mut base, leg, 1.0, false);
    let mut px = base.clone();
    let n = atlas.n;
    note(&mut px, 0, &format!("A BLOCK IS {n} X {n} ROOMS JOINED AT THEIR DOORS"), TEXT);
    note(&mut px, 1, "FIND THE SHORTEST ROUTE BETWEEN ITS OWN DOORS", MUTED);
    enc.write(px, 250)?;

    let search = Search::new(atlas, leg.level, leg.name, leg.from);
    let names = &atlas.rooms[&leg.name].recursive;
    let cell = pen.side / (n * n);
    let far = search.order.last().map_or(0, |&d| search.dist[atlas.node(d)]);
    let stride = far.div_ceil(SEARCH_FRAMES).max(1);
    let mut reached = search.order.iter().peekable();
    let mut step = 0;
    while step < far {
        step = (step + stride).min(far);
        let mut fresh = Vec::new();
        while let Some(&door) = reached.next_if(|&&d| search.dist[atlas.node(d)] <= step) {
            if let Some(prev) = search.prev[atlas.node(door)].filter(|p| p.at == door.at) {
                let (i, j) = door.at;
                for (r, c) in atlas.walk(names[i][j], prev.side, door.side) {
                    fresh.push((pen.x + (j * n + c) * cell, pen.y + (i * n + r) * cell));
                }
            }
        }
        let mut px = base.clone();
        for (x, y) in fresh {
            rect(&mut px, x, y, cell, cell, EDGE);
            rect(&mut base, x, y, cell, cell, FLOOD);
        }
        note(&mut px, 0, "REUSE THE ROOM DISTANCES TO JUMP FROM DOOR TO DOOR", TEXT);
        note(&mut px, 1, &format!("{} STEPS", commas(step)), MUTED);
        progress(&mut px, step as usize, far as usize);
        enc.write(px, 7)?;
    }

    // The route goes on top of the searched rooms, then the search is cleared.
    for v in atlas.route(leg.level, leg.name, leg.from, leg.to) {
        let (i, j) = v.at;
        for (r, c) in atlas.walk(names[i][j], v.from, v.to) {
            rect(&mut base, pen.x + (j * n + c) * cell, pen.y + (i * n + r) * cell, cell, cell, ACCENT);
        }
    }
    note(&mut base, 0, &format!("SHORTEST ROUTE: {} STEPS", commas(steps(atlas, leg))), ACCENT);
    note(&mut base, 1, "NOW THE BLOCK IS JUST ANOTHER ROOM WITH FOUR DOORS", TEXT);
    note(&mut base, 2, &format!("DO THIS FOR ALL {} KINDS, THEN JOIN THE BLOCKS THE SAME WAY", atlas.names.len()), MUTED);
    enc.write(base, 350)
}

/// Zoom out along the final route until the whole workshop is on screen.
fn zoom_scene(atlas: &Atlas, legs: &[Leg], answer: &String, enc: &mut Writer) -> Result<(), String> {
    let mut pen = Pen::new(atlas);
    for leg in legs {
        let last = leg.level == TOP;
        // The first leg is already on screen, so it has nothing to zoom from.
        let moving = if leg.level == 1 { 0 } else { ZOOM_FRAMES };
        for frame in (0..=moving).rev().filter(|&f| f < moving || moving == 0) {
            let mut px = canvas("ZOOM OUT", (last && frame == 0).then_some(answer));
            let zoom = (atlas.n as f64).powf(frame as f64 / ZOOM_FRAMES as f64);
            pen.block(&mut px, leg, zoom, true);
            progress(&mut px, (leg.level - 1) * ZOOM_FRAMES + moving - frame, TOP * ZOOM_FRAMES);
            let size = commas(atlas.width(leg.level));
            let (what, inside) = match leg.level {
                TOP => ("THE WHOLE WORKSHOP".into(), format!("LEVEL {} BLOCK", TOP - 1)),
                1 => (format!("LEVEL 1 OF {TOP}"), "ROOM".into()),
                level => (format!("LEVEL {level} OF {TOP}"), format!("LEVEL {} BLOCK", level - 1)),
            };
            note(&mut px, 0, &format!("{what}: {size} CELLS WIDE"), TEXT);
            note(&mut px, 1, &format!("ROUTE ACROSS: {} STEPS", commas(steps(atlas, leg))), ACCENT);
            note(&mut px, 2, &format!("EACH SQUARE IS A {inside}"), MUTED);
            let delay = match (frame, leg.level) {
                (0, _) if last => 500,
                (0, 1..=3) => 220,
                (0, _) => 120,
                _ => 7,
            };
            enc.write(px, delay)?;
        }
    }
    Ok(())
}

fn steps(atlas: &Atlas, leg: &Leg) -> u64 {
    atlas.ports[leg.level][&leg.name][leg.from][leg.to]
}

/// Row, column and distance of every flooded cell.
fn cells(dist: &[Vec<Option<usize>>]) -> impl Iterator<Item = (usize, usize, usize)> {
    dist.iter().enumerate().flat_map(|(r, row)| {
        row.iter().enumerate().filter_map(move |(c, d)| d.map(|d| (r, c, d)))
    })
}

// ---------------------------------------------------------------- blocks

/// The doors a route enters and leaves a room by. Usually at most one pair.
type Crossings = Vec<(usize, usize)>;

/// Draws blocks in the map area and remembers the routes it has worked out.
struct Pen<'a> {
    atlas: &'a Atlas,
    /// The map, trimmed so that a block's cells are a whole number of pixels.
    x: usize,
    y: usize,
    side: usize,
    routes: HashMap<(usize, char, usize, usize), HashMap<Pos, Crossings>>,
}

impl<'a> Pen<'a> {
    fn new(atlas: &'a Atlas) -> Self {
        let cells = atlas.n * atlas.n;
        let side = MAP / cells * cells;
        let trim = (MAP - side) / 2;
        Pen { atlas, x: MARGIN + trim, y: MAP_Y + trim, side, routes: HashMap::new() }
    }

    /// Draw a block magnified by `zoom`: 1 shows all of it, and `n` shows only
    /// the next smaller leg.
    fn block(&mut self, px: &mut [u8], leg: &Leg, zoom: f64, show_route: bool) {
        // This point of the block stays where it is on screen during the zoom.
        let still = |i: usize| i as f64 / (self.atlas.n - 1) as f64;
        let shift = |i: usize| still(i) * self.side as f64 * (zoom - 1.0);
        let corner = (self.x as f64 - shift(leg.inner.1), self.y as f64 - shift(leg.inner.0));
        let crossings = if show_route { vec![(leg.from, leg.to)] } else { Vec::new() };
        self.room(px, leg.level, leg.name, &crossings, corner, self.side as f64 * zoom);
        // Outline the next smaller leg, which was the whole picture one level ago.
        if leg.level > 1 {
            let size = self.side as f64 * zoom / self.atlas.n as f64;
            let (x, y) = (corner.0 + leg.inner.1 as f64 * size, corner.1 + leg.inner.0 as f64 * size);
            let long = size + 2.0 * OUTLINE;
            for (x, y, w, h) in [
                (x - OUTLINE, y - OUTLINE, long, OUTLINE),
                (x - OUTLINE, y + size, long, OUTLINE),
                (x - OUTLINE, y, OUTLINE, size),
                (x + size, y, OUTLINE, size),
            ] {
                area(px, (x, y), (w, h), TEXT);
            }
        }
    }

    /// A room or block as a pipe, or with its contents if there is space.
    fn room(&mut self, px: &mut [u8], level: usize, name: char, crossings: &[(usize, usize)], (x, y): (f64, f64), size: f64) {
        let (left, top) = (self.x as f64, self.y as f64);
        let (right, bottom) = (left + self.side as f64, top + self.side as f64);
        if x >= right || y >= bottom || x + size <= left || y + size <= top {
            return;
        }
        let atlas = self.atlas;
        let inner = size / atlas.n as f64;
        if inner < if level == 0 { 2.0 } else { OPEN_AT } {
            pipe(px, (x, y), size, atlas.links(level, name), crossings);
            return;
        }
        let room = &atlas.rooms[&name];
        let mut inside: HashMap<Pos, Crossings> = HashMap::new();
        for &(from, to) in crossings {
            for (&at, pairs) in self.route(level, name, from, to) {
                inside.entry(at).or_default().extend(pairs);
            }
        }
        for r in 0..atlas.n {
            for c in 0..atlas.n {
                let corner = (x + c as f64 * inner, y + r as f64 * inner);
                let on_route = inside.get(&(r, c));
                if level > 0 {
                    let pairs = on_route.map_or(&[][..], |pairs| pairs);
                    self.room(px, level - 1, room.recursive[r][c], pairs, corner, inner);
                } else {
                    let floor = if room.mundane[r][c] == '.' { FLOOR } else { WALL };
                    let color = if on_route.is_some() { ACCENT } else { floor };
                    area(px, corner, (inner, inner), color);
                }
            }
        }
    }

    /// Where a route goes inside a room. Cells of a mundane room have no doors,
    /// so they get an empty list.
    fn route(&mut self, level: usize, name: char, from: usize, to: usize) -> &HashMap<Pos, Crossings> {
        let atlas = self.atlas;
        self.routes.entry((level, name, from, to)).or_insert_with(|| {
            let mut inside: HashMap<Pos, Crossings> = HashMap::new();
            if level == 0 {
                inside.extend(atlas.walk(name, from, to).into_iter().map(|at| (at, Vec::new())));
            } else {
                for v in atlas.route(level, name, from, to) {
                    inside.entry(v.at).or_default().push((v.from, v.to));
                }
            }
            inside
        })
    }
}

/// A room as an arm from its centre to every side that connects to another,
/// with the route along the middle. Rooms with two separate links look joined,
/// but only the example has those.
fn pipe(px: &mut [u8], corner: (f64, f64), size: f64, links: [bool; 4], crossings: &[(usize, usize)]) {
    area(px, corner, (size, size), WALL);
    for side in (0..4).filter(|&side| links[side]) {
        arm(px, corner, size, side, 0.42, FLOOR);
    }
    for &(from, to) in crossings {
        arm(px, corner, size, from, 0.2, ACCENT);
        arm(px, corner, size, to, 0.2, ACCENT);
    }
}

/// A bar from the centre of a square to the middle of one side.
fn arm(px: &mut [u8], (x, y): (f64, f64), size: f64, side: usize, width: f64, color: u8) {
    let thick = size * width;
    let near = (size - thick) / 2.0;
    let long = size - near;
    let (dx, dy, w, h) = match side {
        NORTH => (near, 0.0, thick, long),
        EAST => (near, near, long, thick),
        SOUTH => (near, near, thick, long),
        _ => (0.0, near, long, thick),
    };
    area(px, (x + dx, y + dy), (w, h), color);
}

// ---------------------------------------------------------------- drawing

/// A blank frame with the header filled in. The answer is muted until known.
fn canvas(caption: &str, answer: Option<&String>) -> Vec<u8> {
    let mut px = vec![BG; W * H];
    let label = answer.map_or("P1".to_string(), |v| format!("P1 {v}"));
    let color = if answer.is_some() { ACCENT } else { MUTED };
    text(&mut px, MARGIN, (HEADER - 5 * BIG) / 2, &label, color, BIG);
    let x = W - MARGIN - text_w(caption, SMALL);
    text(&mut px, x, (HEADER - 5 * SMALL) / 2, caption, MUTED, SMALL);
    px
}

/// One of the three lines of text under the map.
fn note(px: &mut [u8], row: usize, s: &str, color: u8) {
    text(px, MARGIN, TEXT_Y + row * TEXT_ROW, s, color, SMALL);
}

fn progress(px: &mut [u8], done: usize, total: usize) {
    let y = H - 12;
    let w = W - 2 * MARGIN;
    rect(px, MARGIN, y, w, 4, FRAME);
    if let Some(fill) = (w * done.min(total)).checked_div(total) {
        rect(px, MARGIN, y, fill, 4, ACCENT);
    }
}

/// `1234567` as `1,234,567`.
fn commas(v: u64) -> String {
    let digits = v.to_string();
    let mut s = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(ch);
    }
    s
}

fn palette() -> Vec<u8> {
    #[rustfmt::skip]
    let base: [[u8; 3]; 10] = [
        [0x10, 0x14, 0x18], // BG
        [0x2a, 0x31, 0x3a], // FRAME
        [0xe6, 0xed, 0xf3], // TEXT
        [0x7a, 0x8a, 0x9c], // MUTED
        [0xff, 0xd5, 0x4a], // ACCENT
        [0x1c, 0x24, 0x2d], // WALL
        [0x46, 0x55, 0x66], // FLOOR
        [0x2f, 0x6f, 0xa8], // FLOOD
        [0x8f, 0xd0, 0xff], // EDGE
        [0x3f, 0xc1, 0xa8], // LINK
    ];
    let mut pal = [[0x10, 0x14, 0x18]; PALETTE_LEN];
    pal[..base.len()].copy_from_slice(&base);
    pal.concat()
}

/// A rectangle cut off at the edges of the map, and rounded to whole pixels so
/// that neighbours meet without gaps.
fn area(px: &mut [u8], (x, y): (f64, f64), (w, h): (f64, f64), color: u8) {
    let cut = |v: f64, from: usize| v.round().clamp(from as f64, (from + MAP) as f64) as usize;
    let (x0, x1) = (cut(x, MARGIN), cut(x + w, MARGIN));
    let (y0, y1) = (cut(y, MAP_Y), cut(y + h, MAP_Y));
    rect(px, x0, y0, x1 - x0, y1 - y0, color);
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
/// changed since the previous frame. Unchanged pixels in the box are left
/// transparent if that makes the frame simpler.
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
        let cells = || (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| y * W + x));
        let sparse: Vec<u8> = cells().map(|i| if changed(i) { px[i] } else { CLEAR }).collect();
        let full: Vec<u8> = cells().map(|i| px[i]).collect();
        // When everything moves, holes only break up the picture and compress worse.
        let edges = |sub: &[u8]| sub.windows(2).filter(|w| w[0] != w[1]).count();
        let sub = if edges(&full) < edges(&sparse) { full } else { sparse };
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
        let out = std::env::temp_dir().join(format!("aoc2026-day12-viz-{name}.gif"));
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
    fn rejects_undrawable_maps() {
        assert!(render_to("empty", "").is_err());
        // The doors exist but nothing joins them.
        let sealed = "Room \"T\":\n\nTTT\nTTT\nTTT\n\n#.#\n.#.\n#.#";
        assert!(render_to("sealed", sealed).is_err());
        let uneven = "Room \"T\":\n\nTT\nTT\n\n#.#\n...\n#.#";
        assert!(render_to("uneven", uneven).is_err());
    }

    /// Every route is unbroken and as long as the solver says.
    #[test]
    fn routes_match_the_solver() {
        let atlas = Atlas::new(&example()).unwrap();
        for level in 1..=TOP {
            for &name in &atlas.names {
                for from in 0..4 {
                    for to in (0..4).filter(|&to| to != from) {
                        let want = atlas.ports[level][&name][from][to];
                        if want == UNREACHABLE {
                            continue;
                        }
                        let route = atlas.route(level, name, from, to);
                        let cost = |v: &Visit| {
                            let room = atlas.rooms[&name].recursive[v.at.0][v.at.1];
                            atlas.ports[level - 1][&room][v.from][v.to]
                        };
                        let (first, last) = (route[0], route[route.len() - 1]);
                        assert_eq!((first.at, first.from), (atlas.door(from).at, from));
                        assert_eq!((last.at, last.to), (atlas.door(to).at, to));
                        assert_eq!(last.start + cost(&last), want, "{level} {name} {from} {to}");
                        for pair in route.windows(2) {
                            let gap = pair[1].start - pair[0].start - cost(&pair[0]);
                            let next = beyond(pair[0].at, pair[0].to, atlas.n);
                            assert!(gap == 0 || (gap == 1 && next == Some(pair[1].at)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn walks_match_the_solver() {
        let atlas = Atlas::new(&example()).unwrap();
        for &name in &atlas.names {
            for from in 0..4 {
                for to in 0..4 {
                    let cells = atlas.walk(name, from, to).len() as u64;
                    let want = atlas.ports[0][&name][from][to];
                    assert_eq!(cells, if want == UNREACHABLE { 0 } else { want + 1 });
                }
            }
        }
    }

    #[test]
    fn legs_nest_and_end_on_the_answer() {
        let input = example();
        let atlas = Atlas::new(&input).unwrap();
        let legs = atlas.legs().unwrap();
        assert_eq!(legs.len(), TOP);
        assert_eq!(steps(&atlas, &legs[TOP - 1]).to_string(), part1(&input).to_string());
        for pair in legs.windows(2) {
            let (r, c) = pair[1].inner;
            assert_eq!(atlas.rooms[&pair[1].name].recursive[r][c], pair[0].name);
        }
    }

    #[test]
    fn commas_group_digits() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1000), "1,000");
        assert_eq!(commas(19472200), "19,472,200");
    }
}
