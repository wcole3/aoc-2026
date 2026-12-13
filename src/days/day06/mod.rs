//! Day 6: some kinda of adjacency matrix/list thing

use std::collections::{HashMap, HashSet};

#[cfg(feature = "viz")]
pub mod viz;

fn load_adj_list(input: &str) -> HashMap<u32, Vec<u32>> {
    let mut adj_list = HashMap::new();
    for line in input.lines() {
        let mut parts = line.split("-");
        if let (Some(u), Some(v)) = (parts.next(), parts.next()) {
            let u: u32 = u.parse().unwrap();
            // the value is comma sep
            let neighbors: Vec<u32> = v.split(",").map(|x| x.parse().unwrap()).collect();
            adj_list.insert(u, neighbors);
        }
    }
    adj_list
}

/// Rebuild the square light grid from the connection list.
/// Returns `grid[row][col]` of light IDs, or `None` if the input is not a grid.
fn build_grid(adj_list: &HashMap<u32, Vec<u32>>) -> Option<Vec<Vec<u32>>> {
    // connections are undirected but listed once, so symmetrize
    let mut adj: HashMap<u32, HashSet<u32>> = HashMap::new();
    for (&u, vs) in adj_list {
        for &v in vs {
            adj.entry(u).or_default().insert(v);
            adj.entry(v).or_default().insert(u);
        }
    }

    let n = adj.len();
    let s = (n as f64).sqrt().round() as usize;
    if s < 3 || s * s != n {
        return None;
    }

    // a corner has exactly two neighbors
    let start = *adj.iter().find(|(_, ns)| ns.len() == 2)?.0;

    let mut grid = vec![vec![0u32; s]; s];
    let mut placed: HashSet<u32> = HashSet::new();
    grid[0][0] = start;
    placed.insert(start);

    // boundary step: unplaced neighbor with degree <= 3 (edge or corner)
    let boundary_next = |cur: u32, placed: &HashSet<u32>| -> Option<u32> {
        adj[&cur].iter().copied().find(|n| !placed.contains(n) && adj[n].len() <= 3)
    };

    // first row, walking away from the corner
    for c in 1..s {
        let next = boundary_next(grid[0][c - 1], &placed)?;
        grid[0][c] = next;
        placed.insert(next);
    }

    // first column, walking the other way from the corner
    for r in 1..s {
        let next = boundary_next(grid[r - 1][0], &placed)?;
        grid[r][0] = next;
        placed.insert(next);
    }

    // interior: the only unplaced common neighbor of up and left
    for r in 1..s {
        for c in 1..s {
            let up = grid[r - 1][c];
            let left = grid[r][c - 1];
            let mut common =
                adj[&up].iter().copied().filter(|n| !placed.contains(n) && adj[&left].contains(n));
            let next = common.next()?;
            if common.next().is_some() {
                return None;
            }
            grid[r][c] = next;
            placed.insert(next);
        }
    }

    // every light's connections must match its grid neighbors exactly
    for r in 0..s {
        for c in 0..s {
            let mut expected = HashSet::new();
            if r > 0 {
                expected.insert(grid[r - 1][c]);
            }
            if r + 1 < s {
                expected.insert(grid[r + 1][c]);
            }
            if c > 0 {
                expected.insert(grid[r][c - 1]);
            }
            if c + 1 < s {
                expected.insert(grid[r][c + 1]);
            }
            if adj[&grid[r][c]] != expected {
                return None;
            }
        }
    }

    Some(grid)
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    let adj_list = load_adj_list(input);
    let grid = build_grid(&adj_list).unwrap();
    // center is the middle cell of the grid
    grid[grid.len() / 2][grid.len() / 2]
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    // place the following ids at the specified positions on the grid
    // 1: (47,30)
    // 2: (29,59)
    // 3: (56,35)
    let adj_list = load_adj_list(input);
    let grid = build_grid(&adj_list).unwrap();

    let find = |id: u32| -> (i64, i64) {
        for (r, row) in grid.iter().enumerate() {
            if let Some(c) = row.iter().position(|&x| x == id) {
                return (r as i64, c as i64);
            }
        }
        panic!("light {id} not in grid")
    };

    // puzzle targets for lights 1, 2, 3
    let targets = [(1u32, (47i64, 30i64)), (2, (29, 59)), (3, (56, 35))];
    let p: Vec<(i64, i64)> = targets.iter().map(|(id, _)| find(*id)).collect();
    let t: Vec<(i64, i64)> = targets.iter().map(|(_, t)| *t).collect();

    // try the 8 orientations (swap axes, flip each axis), then translate
    // so light 1 lands on its target; keep the one that also fits lights 2 and 3
    let place = |swap: bool, sx: i64, sy: i64, q: (i64, i64)| -> (i64, i64) {
        let orient = |(r, c): (i64, i64)| -> (i64, i64) {
            let (u, v) = if swap { (c, r) } else { (r, c) };
            (sx * u, sy * v)
        };
        let (o, o1) = (orient(q), orient(p[0]));
        (o.0 - o1.0 + t[0].0, o.1 - o1.1 + t[0].1)
    };

    let mut fits = Vec::new();
    for swap in [false, true] {
        for sx in [1i64, -1] {
            for sy in [1i64, -1] {
                if place(swap, sx, sy, p[1]) == t[1] && place(swap, sx, sy, p[2]) == t[2] {
                    fits.push((swap, sx, sy));
                }
            }
        }
    }

    // the targets are for the real input, so the small example fits none of them
    let [(swap, sx, sy)] = fits[..] else {
        return format!("expected exactly one orientation, found {}", fits.len());
    };
    let (x, y) = place(swap, sx, sy, find(2026));
    format!("{x},{y}")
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
        assert_eq!(part1(&example()).to_string(), "6");
    }

    /// The puzzle has no part 2 example. It must still run with `-e`.
    #[test]
    fn part2_example_does_not_fit() {
        assert_eq!(part2(&example()).to_string(), "expected exactly one orientation, found 0");
    }
}
