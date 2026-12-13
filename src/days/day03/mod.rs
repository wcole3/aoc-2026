//! Day 3: Finding the squares in a grid
//!
//! For an input grid we want to find all of the possible squares that have
//! hashes (trees) on all four corners. For example, in the grid:
//!
//! #.###
//! .##.#
//! ##.##
//! .#.#.
//! .##.#
//!
//! Has 1 square with hashes on all four corners.

#[cfg(feature = "viz")]
pub mod viz;

use crate::utils;

const TREE: char = '#';

pub fn part1(input: &str) -> impl std::fmt::Display {
    // we could try scanning over the possible square sizes
    // the minimum square size is 2x2 and the max is nxn
    // where n is the size of the grid
    let grid = utils::grid(input);
    let n = grid.len();
    let mut count = 0;
    // walk until we find a square
    for i in 0..n {
        for j in 0..n {
            if grid[i][j] == TREE {
                // check for possible squares with this as the top-left corner
                // we only need to walk from 2 to n - max(i, j) for the square size
                for size in 2..=n - std::cmp::max(i, j) {
                    if i + size - 1 < n
                        && j + size - 1 < n
                        && grid[i][j + size - 1] == TREE
                        && grid[i + size - 1][j] == TREE
                        && grid[i + size - 1][j + size - 1] == TREE
                    {
                        count += 1;
                    }
                }
            }
        }
    }
    count
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    // same but allow 'rotated' squares as well
    // the concept of a rotation is a vector
    let grid = utils::grid(input);
    let n = grid.len();
    let mut count = 0;
    // walk until we find a square
    for i in 0..n {
        for j in 0..n {
            if grid[i][j] == TREE {
                // check for possible squares with this as the top-left corner
                // start by calculating the possible vectors for the first corner
                // this is bound by how close we are to the bottom right corner
                let max_vector = n - std::cmp::max(i, j);
                for dx in 1..max_vector {
                    for dy in 0..n - j {
                        // tricky bounds
                        let x2 = i + dx;
                        let y2 = j + dy;
                        if x2 < n && y2 < n && grid[x2][y2] == TREE {
                            // check the other two corners of the rotated square
                            // these need to be signed
                            let Some(x3) = i.checked_sub(dy) else { continue };
                            let Some(x4) = (i + dx).checked_sub(dy) else { continue };
                            let y3 = j + dx;
                            let y4 = j + dy + dx;
                            if x3 < n
                                && y3 < n
                                && x4 < n
                                && y4 < n
                                && grid[x3][y3] == TREE
                                && grid[x4][y4] == TREE
                            {
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same text `-e` would load.
    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    fn example2() -> String {
        crate::utils::clean(include_str!("example2.txt"))
    }

    #[test]
    fn part1_example() {
        assert_eq!(part1(&example()).to_string(), "30");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example2()).to_string(), "196");
    }
}
