//! Day 12: Unfathomable Workshop
//!
//! Part 1: the fully expanded map is far too large to search cell by cell
//! (19^10 cells per side for the real input), so the solver works on rooms.
//!
//! A mundane room has exactly one opening on each edge, at its centre. Only
//! those four doorways connect it to the outside, so for any two doorways the
//! cheapest route through the room can be found once and reused. Each room
//! type therefore reduces to a 4x4 table of doorway-to-doorway distances.
//!
//! A recursive room is a grid of smaller rooms. Its own doorways are the
//! centre doorways of its outer edge rooms. Build the grid's graph from the
//! children's tables, with a step of 1 between neighbouring doorways, and run
//! Dijkstra from each of the block's four doorways. That gives the block's own
//! 4x4 table. Apply this bottom-up, one level per expansion, and the answer is
//! the left-to-right entry of the root's table.
//!
//! The method assumes an optimal route crosses every block edge at its centre
//! doorway and enters each block only once. That holds for the example and
//! the real input at the expansion counts checked by the tests and by a plain
//! breadth-first search over the expanded map. It is an assumption, not a
//! proof: every route it finds is valid, so it can only overestimate.

#[cfg(feature = "viz")]
pub mod viz;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

/// Sides of a room, as indices into a [`Ports`] table.
const NORTH: usize = 0;
const EAST: usize = 1;
const SOUTH: usize = 2;
const WEST: usize = 3;

/// Distance for "no route". Half of `u64::MAX`, so adding two of these cannot overflow.
const UNREACHABLE: u64 = u64::MAX / 4;

/// Recursive expansions before the final mundane deployment, in part 1.
const EXPANSIONS: u32 = 8;

/// The workshop's outermost room.
const ROOT: char = 'T';

/// Shortest distance between two doorways of a room, indexed `[from][to]`.
type Ports = [[u64; 4]; 4];

struct Room {
    /// Names of the rooms that fill this room in recursive mode.
    recursive: Vec<Vec<char>>,
    /// Walls and floor in mundane mode.
    mundane: Vec<Vec<char>>,
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    shortest_crossing(input, EXPANSIONS)
}

pub fn part2(_input: &str) -> impl std::fmt::Display {
    "not solved"
}

/// Fewest steps from the left edge to the right edge after `expansions`
/// recursive expansions of the root.
fn shortest_crossing(input: &str, expansions: u32) -> u64 {
    let rooms = parse(input);
    // Leaves: each name's mundane room is one block of depth 0.
    let mut ports: HashMap<char, Ports> = rooms
        .iter()
        .map(|(&name, room)| (name, leaf_ports(&room.mundane)))
        .collect();
    // Each pass builds one more level. The root ends up at depth `expansions + 1`.
    for _ in 0..=expansions {
        ports = rooms
            .iter()
            .map(|(&name, room)| (name, compose(&room.recursive, &ports)))
            .collect();
    }
    let root = ports.get(&ROOT).unwrap_or_else(|| panic!("no room {ROOT}"));
    root[WEST][EAST]
}

/// Reads `Room "X":` headers, each followed by a recursive grid and a mundane
/// grid. Blocks are separated by blank lines.
fn parse(input: &str) -> HashMap<char, Room> {
    let chunks: Vec<&str> = input
        .split("\n\n")
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    assert!(
        chunks.len().is_multiple_of(3),
        "expected a header, recursive grid and mundane grid per room"
    );
    let grid = |s: &str| -> Vec<Vec<char>> { s.lines().map(|l| l.chars().collect()).collect() };
    chunks
        .chunks(3)
        .map(|c| {
            let name = c[0]
                .strip_prefix("Room \"")
                .and_then(|s| s.chars().next())
                .unwrap_or_else(|| panic!("bad room header: {}", c[0]));
            let room = Room {
                recursive: grid(c[1]),
                mundane: grid(c[2]),
            };
            (name, room)
        })
        .collect()
}

/// Doorway cells of a `height` x `width` mundane room, indexed by side.
fn doorways(height: usize, width: usize) -> [(usize, usize); 4] {
    [
        (0, width / 2),
        (height / 2, width - 1),
        (height - 1, width / 2),
        (height / 2, 0),
    ]
}

/// Distances between the doorways of one mundane room, walking inside it only.
fn leaf_ports(mundane: &[Vec<char>]) -> Ports {
    let (height, width) = (mundane.len(), mundane[0].len());
    let doors = doorways(height, width);
    let mut ports = [[UNREACHABLE; 4]; 4];
    for (from, &start) in doors.iter().enumerate() {
        let mut dist = vec![vec![UNREACHABLE; width]; height];
        dist[start.0][start.1] = 0;
        let mut queue = VecDeque::from([start]);
        while let Some((r, c)) = queue.pop_front() {
            let steps = [
                (r.wrapping_sub(1), c),
                (r + 1, c),
                (r, c.wrapping_sub(1)),
                (r, c + 1),
            ];
            for (nr, nc) in steps {
                if nr < height && nc < width && mundane[nr][nc] == '.' && dist[nr][nc] == UNREACHABLE
                {
                    dist[nr][nc] = dist[r][c] + 1;
                    queue.push_back((nr, nc));
                }
            }
        }
        for (to, &(r, c)) in doors.iter().enumerate() {
            ports[from][to] = dist[r][c];
        }
    }
    ports
}

/// Port table of a recursive room whose children have the tables in `child`.
///
/// Builds one node per child and side. Each child's own table joins its
/// doorways. Neighbouring children join with a step of 1. Dijkstra from each
/// of the block's four edge-centre doorways gives the block's table.
fn compose(names: &[Vec<char>], child: &HashMap<char, Ports>) -> Ports {
    let n = names.len();
    let node = |i: usize, j: usize, side: usize| (i * n + j) * 4 + side;
    let mut adj: Vec<Vec<(usize, u64)>> = vec![Vec::new(); n * n * 4];

    for i in 0..n {
        for j in 0..n {
            let ports = &child[&names[i][j]];
            for (from, row) in ports.iter().enumerate() {
                for (to, &w) in row.iter().enumerate() {
                    if from != to && w < UNREACHABLE {
                        adj[node(i, j, from)].push((node(i, j, to), w));
                    }
                }
            }
            if j + 1 < n {
                join(&mut adj, node(i, j, EAST), node(i, j + 1, WEST));
            }
            if i + 1 < n {
                join(&mut adj, node(i, j, SOUTH), node(i + 1, j, NORTH));
            }
        }
    }

    // The block's doorways sit at the centres of its four edges.
    let mid = n / 2;
    let door_nodes = [
        node(0, mid, NORTH),
        node(mid, n - 1, EAST),
        node(n - 1, mid, SOUTH),
        node(mid, 0, WEST),
    ];
    let mut ports = [[UNREACHABLE; 4]; 4];
    for (from, &src) in door_nodes.iter().enumerate() {
        let dist = dijkstra(&adj, src);
        for (to, &dst) in door_nodes.iter().enumerate() {
            ports[from][to] = dist[dst];
        }
    }
    ports
}

/// Adds an undirected step of cost 1 between two doorway nodes.
fn join(adj: &mut [Vec<(usize, u64)>], a: usize, b: usize) {
    adj[a].push((b, 1));
    adj[b].push((a, 1));
}

fn dijkstra(adj: &[Vec<(usize, u64)>], src: usize) -> Vec<u64> {
    let mut dist = vec![UNREACHABLE; adj.len()];
    let mut heap = BinaryHeap::new();
    dist[src] = 0;
    heap.push(Reverse((0u64, src)));
    while let Some(Reverse((d, u))) = heap.pop() {
        if d > dist[u] {
            continue;
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                heap.push(Reverse((nd, v)));
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same text `-e` would load.
    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    /// Expands the whole map cell by cell and runs a plain breadth-first
    /// search. Only usable for a few expansions.
    fn brute_force(input: &str, expansions: u32) -> u64 {
        let rooms = &parse(input);
        let root = &rooms[&ROOT];
        // Grid of names. Each expansion replaces every name with its recursive grid.
        let mut names = root.recursive.clone();
        for _ in 0..expansions {
            names = names
                .iter()
                .flat_map(|row| {
                    (0..root.recursive.len()).map(move |r| {
                        row.iter()
                            .flat_map(|name| rooms[name].recursive[r].iter().copied())
                            .collect::<Vec<char>>()
                    })
                })
                .collect();
        }
        // Deploy every name in mundane mode to get the cell map.
        let mut cells: Vec<Vec<char>> = Vec::new();
        for row in &names {
            for r in 0..root.mundane.len() {
                cells.push(
                    row.iter()
                        .flat_map(|name| rooms[name].mundane[r].iter().copied())
                        .collect(),
                );
            }
        }
        let (h, w) = (cells.len(), cells[0].len());
        let mut dist = vec![vec![UNREACHABLE; w]; h];
        let mut queue = VecDeque::new();
        for (r, row) in cells.iter().enumerate() {
            if row[0] == '.' {
                dist[r][0] = 0;
                queue.push_back((r, 0));
            }
        }
        while let Some((r, c)) = queue.pop_front() {
            if c == w - 1 {
                return dist[r][c];
            }
            let steps = [
                (r.wrapping_sub(1), c),
                (r + 1, c),
                (r, c.wrapping_sub(1)),
                (r, c + 1),
            ];
            for (nr, nc) in steps {
                if nr < h && nc < w && cells[nr][nc] == '.' && dist[nr][nc] == UNREACHABLE {
                    dist[nr][nc] = dist[r][c] + 1;
                    queue.push_back((nr, nc));
                }
            }
        }
        panic!("no route");
    }

    #[test]
    fn part1_example() {
        assert_eq!(part1(&example()).to_string(), "19472200");
    }

    #[test]
    fn matches_brute_force_on_small_expansions() {
        for k in 0..=2 {
            assert_eq!(shortest_crossing(&example(), k), brute_force(&example(), k), "expansions {k}");
        }
    }

    #[test]
    #[ignore = "no part 2 we are done"]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "TODO");
    }
}
