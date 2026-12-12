//! Day 10: Icy Expanse
//!
//! Each region is solved on its own.
//!
//! Part 1: a robot's cost to reach a shelter is the BFS distance over
//! non-crystal tiles. Pick one shelter per robot with the lowest total cost: a
//! bitmask DP over shelters, one robot at a time.
//!
//! Part 2 (broadcast): every instruction moves all robots at once. Robots in a
//! region never share a connected area, so each robot is an independent walker
//! on its own component and its position is a function of the instruction
//! sequence alone. Search over the joint positions with A*, using the largest
//! per-robot BFS distance to its shelter as an admissible heuristic.

#[cfg(feature = "viz")]
pub mod viz;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

const INF: u64 = u64::MAX / 4;
const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// BFS over non-crystal tiles. Distance to every cell, `None` if unreachable.
fn distances(grid: &[Vec<u8>], start: (usize, usize)) -> Vec<Vec<Option<u64>>> {
    let mut dist = vec![vec![None; grid[0].len()]; grid.len()];
    let mut queue = VecDeque::new();
    dist[start.0][start.1] = Some(0);
    queue.push_back(start);
    while let Some((r, c)) = queue.pop_front() {
        let d = dist[r][c].unwrap_or(0);
        let neighbors = [
            (r.wrapping_sub(1), c),
            (r + 1, c),
            (r, c.wrapping_sub(1)),
            (r, c + 1),
        ];
        for (nr, nc) in neighbors {
            if nr >= grid.len() || nc >= grid[nr].len() {
                continue;
            }
            if grid[nr][nc] == b'#' || dist[nr][nc].is_some() {
                continue;
            }
            dist[nr][nc] = Some(d + 1);
            queue.push_back((nr, nc));
        }
    }
    dist
}

/// Fewest total instructions to put every robot on its own shelter.
/// `None` if the region has no valid assignment.
fn region_cost(grid: &[Vec<u8>]) -> Option<u64> {
    let mut robots = Vec::new();
    let mut shelters = Vec::new();
    for (r, row) in grid.iter().enumerate() {
        for (c, &tile) in row.iter().enumerate() {
            match tile {
                b'@' => robots.push((r, c)),
                b'S' => shelters.push((r, c)),
                _ => {}
            }
        }
    }
    let k = shelters.len();
    if robots.len() > k || k > 20 {
        return None;
    }

    // dp[mask]: cheapest cost with the shelters in `mask` taken by the robots so far.
    let mut dp = vec![INF; 1 << k];
    dp[0] = 0;
    for &start in &robots {
        let dist = distances(grid, start);
        let cost: Vec<Option<u64>> = shelters.iter().map(|&(r, c)| dist[r][c]).collect();
        let mut next = vec![INF; 1 << k];
        for (mask, &base) in dp.iter().enumerate() {
            if base >= INF {
                continue;
            }
            for (s, &c) in cost.iter().enumerate() {
                if mask & (1 << s) != 0 {
                    continue;
                }
                if let Some(c) = c {
                    let slot = &mut next[mask | (1 << s)];
                    *slot = (*slot).min(base + c);
                }
            }
        }
        dp = next;
    }

    dp.into_iter().min().filter(|&best| best < INF)
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    let mut product: u64 = 1;
    for region in input.split("\n\n") {
        let grid: Vec<Vec<u8>> = region.lines().map(|l| l.as_bytes().to_vec()).collect();
        match region_cost(&grid) {
            Some(cost) => product *= cost,
            None => return "unsolvable region".to_string(),
        }
    }
    product.to_string()
}

/// Neighbours of `(y, x)` inside an `h` by `w` grid.
fn neighbors(y: usize, x: usize, h: usize, w: usize) -> impl Iterator<Item = (usize, usize)> {
    [(y.wrapping_sub(1), x), (y + 1, x), (y, x.wrapping_sub(1)), (y, x + 1)]
        .into_iter()
        .filter(move |&(ny, nx)| ny < h && nx < w)
}

/// One robot on its own connected area. Positions are local indices into `cells`.
struct Walker {
    /// `step[d][p]`: position after moving in `DIRS[d]` from `p`; stays put if blocked.
    step: [Vec<u32>; 4],
    shelter: Vec<bool>,
    /// BFS distance from each position to the shelter. `u64::MAX` if unreachable.
    dist: Vec<u64>,
    start: u32,
    shift: u32,
    mask: u128,
}

impl Walker {
    fn pos(&self, state: u128) -> usize {
        ((state >> self.shift) & self.mask) as usize
    }
}

/// Fewest broadcast instructions until every robot sits on a shelter at once.
/// `None` if no sequence works, or if a connected area does not hold exactly
/// one robot and one shelter (the independent-walker model needs that).
fn broadcast_cost(grid: &[Vec<u8>]) -> Option<u64> {
    let (h, w) = (grid.len(), grid[0].len());

    // Connected areas of non-crystal tiles.
    let mut label = vec![vec![usize::MAX; w]; h];
    let mut areas: Vec<Vec<(usize, usize)>> = Vec::new();
    for r in 0..h {
        for c in 0..w {
            if grid[r][c] == b'#' || label[r][c] != usize::MAX {
                continue;
            }
            let id = areas.len();
            let mut cells = vec![(r, c)];
            label[r][c] = id;
            let mut i = 0;
            while i < cells.len() {
                let (y, x) = cells[i];
                i += 1;
                for (ny, nx) in neighbors(y, x, h, w) {
                    if grid[ny][nx] != b'#' && label[ny][nx] == usize::MAX {
                        label[ny][nx] = id;
                        cells.push((ny, nx));
                    }
                }
            }
            areas.push(cells);
        }
    }

    let mut walkers: Vec<Walker> = Vec::new();
    let mut shift = 0u32;
    for cells in &areas {
        let robots: Vec<usize> = (0..cells.len())
            .filter(|&i| grid[cells[i].0][cells[i].1] == b'@')
            .collect();
        if robots.is_empty() {
            continue;
        }
        let shelters = (0..cells.len())
            .filter(|&i| grid[cells[i].0][cells[i].1] == b'S')
            .count();
        if robots.len() != 1 || shelters != 1 {
            return None;
        }

        let index: HashMap<(usize, usize), usize> =
            cells.iter().enumerate().map(|(i, &p)| (p, i)).collect();
        let step: [Vec<u32>; 4] = std::array::from_fn(|d| {
            let (dy, dx) = DIRS[d];
            cells
                .iter()
                .enumerate()
                .map(|(i, &(y, x))| {
                    let target = match (y.checked_add_signed(dy), x.checked_add_signed(dx)) {
                        (Some(ny), Some(nx)) => index.get(&(ny, nx)).copied().unwrap_or(i),
                        _ => i,
                    };
                    target as u32
                })
                .collect()
        });
        let shelter: Vec<bool> = cells.iter().map(|&(y, x)| grid[y][x] == b'S').collect();

        // Reverse BFS from the shelter (moves are symmetric within the area).
        let mut dist = vec![u64::MAX; cells.len()];
        let mut queue = VecDeque::new();
        for (p, &is_shelter) in shelter.iter().enumerate() {
            if is_shelter {
                dist[p] = 0;
                queue.push_back(p);
            }
        }
        while let Some(p) = queue.pop_front() {
            for d in 0..4 {
                let np = step[d][p] as usize;
                if dist[np] == u64::MAX {
                    dist[np] = dist[p] + 1;
                    queue.push_back(np);
                }
            }
        }

        let bits = usize::BITS - (cells.len() - 1).leading_zeros();
        walkers.push(Walker {
            step,
            shelter,
            dist,
            start: robots[0] as u32,
            shift,
            mask: (1u128 << bits) - 1,
        });
        shift += bits;
    }
    if shift > 128 || walkers.is_empty() {
        return None;
    }
    if walkers.iter().any(|wk| wk.dist[wk.start as usize] == u64::MAX) {
        return None;
    }

    let pack = |f: &dyn Fn(&Walker) -> u32| -> u128 {
        walkers
            .iter()
            .fold(0u128, |acc, wk| acc | ((f(wk) as u128) << wk.shift))
    };
    let start = pack(&|wk| wk.start);
    let heuristic = |s: u128| -> u64 {
        walkers
            .iter()
            .map(|wk| wk.dist[wk.pos(s)])
            .max()
            .unwrap_or(0)
    };
    let done = |s: u128| walkers.iter().all(|wk| wk.shelter[wk.pos(s)]);

    // A*: g = instructions so far, f = g + heuristic. The heuristic is admissible:
    // one instruction moves each robot at most one tile.
    let mut best: HashMap<u128, u64> = HashMap::new();
    let mut heap = BinaryHeap::new();
    best.insert(start, 0);
    heap.push(Reverse((heuristic(start), 0u64, start)));
    while let Some(Reverse((_, g, s))) = heap.pop() {
        if g > best[&s] {
            continue;
        }
        if done(s) {
            return Some(g);
        }
        for step in 0..4 {
            let next = pack(&|wk| wk.step[step][wk.pos(s)]);
            if next == s {
                continue;
            }
            let ng = g + 1;
            if best.get(&next).map_or(true, |&b| ng < b) {
                best.insert(next, ng);
                heap.push(Reverse((ng + heuristic(next), ng, next)));
            }
        }
    }
    None
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    let mut product: u64 = 1;
    for region in input.split("\n\n") {
        let grid: Vec<Vec<u8>> = region.lines().map(|l| l.as_bytes().to_vec()).collect();
        match broadcast_cost(&grid) {
            Some(cost) => product *= cost,
            None => return "unsolvable region".to_string(),
        }
    }
    product.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same text `-e` would load.
    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    #[test]
    fn part1_example() {
        assert_eq!(part1(&example()).to_string(), "48384");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "11424");
    }
}
