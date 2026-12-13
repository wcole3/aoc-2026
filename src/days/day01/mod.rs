//! Day 1: Finding the product of the top three counts

use crate::utils;
use std::cmp::Reverse;
use std::collections::HashMap;

#[cfg(feature = "viz")]
pub mod viz;

fn count_occurs(input: &str) -> Vec<(i32, i32)> {
    // create a counter to record occurrences as we loop through the input
    let mut counter = HashMap::new();

    for s in utils::lines(input) {
        // parse the int key
        let key = s.parse::<i32>().unwrap();
        *counter.entry(key).or_insert(0) += 1;
    }
    counter.into_iter().collect()
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    let mut top_three = count_occurs(input);
    top_three.sort_unstable_by_key(|&(_, count)| Reverse(count));
    top_three.truncate(3);
    let top_three: Vec<_> = top_three.into_iter().map(|(k, _)| k).collect();
    // return the product of the top three counts
    top_three[0] * top_three[1] * top_three[2]
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    let mut bottom_three = count_occurs(input);
    bottom_three.sort_unstable_by_key(|&(_, count)| count);
    bottom_three.truncate(3);
    let bottom_three: Vec<_> = bottom_three.into_iter().map(|(k, _)| k).collect();
    // return the product of the bottom three counts
    bottom_three[0] * bottom_three[1] * bottom_three[2]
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
        assert_eq!(part1(&example()).to_string(), "186276");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "193050");
    }
}
