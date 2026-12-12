//! Day 9: Peaceful Parlor
//!
//! Each tile has four sides: up, right, down, left. A side is connected
//! (`Some(true)`), not connected (`Some(false)`), or unknown (`None`).
//!
//! Part 1: a shared edge is one fact seen from two tiles, and each trace has
//! exactly two connected sides. Propagate forced sides until nothing changes.
//!
//! Part 2: every trace must form one closed loop. Guess a shape for an
//! undecided tile, propagate, and backtrack on conflict or a short loop.

#[cfg(feature = "viz")]
pub mod viz;

use std::collections::{HashSet, VecDeque};
use crate::utils;

/// Row and column step for up, right, down, left. Side `s` faces `(s + 2) % 4`.
const STEP: [(isize, isize); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

type Sides = [Option<bool>; 4];
type Cell = (usize, usize);

/// The known sides of a tile contradict the board.
#[derive(Debug)]
struct Conflict;

/// Connected sides of a fixed tile. `None` for damaged traces (`.`).
fn shape(tile: char) -> Option<[bool; 4]> {
    match tile {
        '#' => Some([false; 4]),
        '|' => Some([true, false, true, false]),
        '-' => Some([false, true, false, true]),
        'L' => Some([true, true, false, false]),
        'J' => Some([true, false, false, true]),
        'F' => Some([false, true, true, false]),
        '7' => Some([false, false, true, true]),
        _ => None,
    }
}

/// The trace with these connected sides. `None` for obstructions.
fn tile(sides: [bool; 4]) -> Option<char> {
    "|-LJF7".chars().find(|&t| shape(t) == Some(sides))
}

/// Base print time in microseconds.
fn base_time(tile: char) -> u64 {
    match tile {
        '|' => 2,
        '-' => 3,
        'F' => 5,
        '7' => 7,
        'L' => 11,
        'J' => 13,
        _ => 0,
    }
}

#[derive(Clone)]
struct Board {
    grid: Vec<Vec<char>>,
    sides: Vec<Vec<Sides>>,
}

impl Board {
    fn new(input: &str) -> Board {
        let grid = utils::grid(input);
        let sides = grid
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&t| shape(t).map_or([None; 4], |s| s.map(Some)))
                    .collect()
            })
            .collect();
        Board { grid, sides }
    }

    fn cells(&self) -> Vec<Cell> {
        (0..self.grid.len())
            .flat_map(|r| (0..self.grid[r].len()).map(move |c| (r, c)))
            .collect()
    }

    /// Tile next to `(r, c)` on `side`, if it is on the board.
    fn neighbor(&self, r: usize, c: usize, side: usize) -> Option<Cell> {
        let (dr, dc) = STEP[side];
        let (nr, nc) = (r.checked_add_signed(dr)?, c.checked_add_signed(dc)?);
        self.sides.get(nr)?.get(nc).map(|_| (nr, nc))
    }

    fn around(&self, r: usize, c: usize) -> Vec<Cell> {
        (0..4).filter_map(|s| self.neighbor(r, c, s)).collect()
    }

    /// The neighbor's side that shares this edge. Off the board is not connected.
    fn facing(&self, r: usize, c: usize, side: usize) -> Option<bool> {
        match self.neighbor(r, c, side) {
            None => Some(false),
            Some((nr, nc)) => self.sides[nr][nc][(side + 2) % 4],
        }
    }

    /// The value of an unknown side, if the board already forces it.
    fn forced(&self, r: usize, c: usize, side: usize) -> Option<bool> {
        let sides = self.sides[r][c];
        if sides[side].is_some() {
            return None;
        }

        self.facing(r, c, side).or_else(|| {
            let yes = sides.iter().filter(|s| **s == Some(true)).count();
            let no = sides.iter().filter(|s| **s == Some(false)).count();
            if yes == 2 {
                Some(false)
            } else if no == 2 {
                Some(true)
            } else {
                None
            }
        })
    }

    /// Reject a tile whose sides disagree with a neighbor, or that has too many connections.
    fn check(&self, r: usize, c: usize) -> Result<(), Conflict> {
        let sides = self.sides[r][c];
        for (side, &v) in sides.iter().enumerate() {
            if v.zip(self.facing(r, c, side)).is_some_and(|(v, w)| v != w) {
                return Err(Conflict);
            }
        }

        // Obstructions have no connections, so only traces are count-checked.
        if self.grid[r][c] != '#' {
            let yes = sides.iter().filter(|s| **s == Some(true)).count();
            let no = sides.iter().filter(|s| **s == Some(false)).count();
            if yes > 2 || no > 2 {
                return Err(Conflict);
            }
        }
        Ok(())
    }

    /// Fill every forced side of `(r, c)`. Returns true if anything changed.
    fn deduce(&mut self, r: usize, c: usize) -> Result<bool, Conflict> {
        let mut changed = false;
        while let Some((side, value)) = (0..4).find_map(|s| self.forced(r, c, s).map(|v| (s, v))) {
            self.sides[r][c][side] = Some(value);
            changed = true;
        }
        self.check(r, c)?;
        Ok(changed)
    }

    /// Check the given tiles. Re-check neighbors of any tile that changes,
    /// until nothing changes.
    fn solve(&mut self, cells: Vec<Cell>) -> Result<(), Conflict> {
        let mut queue: VecDeque<Cell> = cells.into_iter().collect();
        while let Some((r, c)) = queue.pop_front() {
            if self.deduce(r, c)? {
                queue.extend(self.around(r, c));
            }
        }
        Ok(())
    }

    /// First damaged trace with an unknown side, in reading order.
    fn undecided(&self) -> Option<Cell> {
        self.cells().into_iter().find(|&(r, c)| {
            self.grid[r][c] != '#' && self.sides[r][c].iter().any(|s| s.is_none())
        })
    }

    fn is_complete(&self, (r, c): Cell) -> bool {
        self.sides[r][c].iter().all(|s| s.is_some())
    }

    fn traces(&self) -> Vec<Cell> {
        self.cells().into_iter().filter(|&(r, c)| self.grid[r][c] != '#').collect()
    }

    /// Length of the loop through `start`, if it closes using only complete tiles.
    /// Every tile it visits goes into `seen`.
    fn loop_len(&self, start: Cell, seen: &mut HashSet<Cell>, limit: usize) -> Option<usize> {
        let mut at = start;
        let mut came = None;
        let mut steps = 0;
        loop {
            seen.insert(at);
            if !self.is_complete(at) {
                return None;
            }
            let sides = self.sides[at.0][at.1];
            let out = (0..4).find(|&s| sides[s] == Some(true) && Some(s) != came)?;
            at = self.neighbor(at.0, at.1, out)?;
            steps += 1;
            if at == start {
                return Some(steps);
            }
            if steps > limit {
                return None;
            }
            came = Some((out + 2) % 4);
        }
    }

    /// True if every trace forms one closed loop.
    fn single_loop(&self) -> bool {
        let traces = self.traces();
        let Some(&start) = traces.first() else {
            return false;
        };
        self.loop_len(start, &mut HashSet::new(), traces.len()) == Some(traces.len())
    }

    /// True if a closed loop exists that misses some trace. No completion can fix it.
    fn short_loop(&self) -> bool {
        let traces = self.traces();
        let mut seen = HashSet::new();
        traces.iter().any(|&start| {
            !seen.contains(&start)
                && self.is_complete(start)
                && self.loop_len(start, &mut seen, traces.len())
                    .is_some_and(|len| len < traces.len())
        })
    }

    /// Print time of every trace whose shape is known.
    fn print_time(&self) -> u64 {
        let mut total = 0;
        for (r, row) in self.sides.iter().enumerate() {
            for (c, sides) in row.iter().enumerate() {
                let [Some(up), Some(right), Some(down), Some(left)] = *sides else {
                    continue;
                };
                let Some(t) = tile([up, right, down, left]) else {
                    continue;
                };
                let factor = 1 + r as u64 + 1000 * c as u64;
                total += base_time(t) * factor;
            }
        }
        total
    }
}

/// Depth-first search over the shapes of undecided traces. Returns the first board
/// where every trace is decided and forms a single loop.
fn search(board: &Board) -> Option<Board> {
    let Some((r, c)) = board.undecided() else {
        return board.single_loop().then(|| board.clone());
    };

    "|-LJF7".chars().find_map(|t| {
        let mut next = board.clone();
        next.sides[r][c] = shape(t).expect("trace shape").map(Some);

        let mut start = vec![(r, c)];
        start.extend(next.around(r, c));
        next.solve(start).ok()?;
        if next.short_loop() {
            return None;
        }
        search(&next)
    })
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    let mut board = Board::new(input);
    let cells = board.cells();
    board.solve(cells).expect("consistent board");
    board.print_time()
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    let mut board = Board::new(input);
    let cells = board.cells();
    board.solve(cells).expect("consistent board");
    search(&board).expect("board has a single loop").print_time()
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
        assert_eq!(part1(&example()).to_string(), "1853455");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "2663193");
    }

    /// Partly repaired board from the puzzle text. Its single loop prints as `662985`.
    #[test]
    fn part2_small_example() {
        let input = "F-7#F7\nL.....\nF..JF.\nL..7..\nF.....\nL-J#LJ";
        assert_eq!(part2(input).to_string(), "662985");
    }
}
