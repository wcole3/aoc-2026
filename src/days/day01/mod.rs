//! Day 1: Finding the product of the top three counts

use std::collections::HashMap;
use crate::utils;

#[cfg(feature = "viz")]
pub mod viz;

fn count_occurs(_input: &str) -> Vec<(i32, i32)> {
    // create a counter to record occurences as we loop through the input
    let mut counter = HashMap::new();

    let binding = utils::lines(_input);
    let _ = binding.iter().for_each(|s| {
        // parse the int key
        let key = s.parse::<i32>().unwrap();
        *counter.entry(key).or_insert(0) += 1;
    });
    // return the counter as a displayable string
    // print!("{:?}", counter);
    // find the three keys with the largest counts
    let top_three: Vec<_> = counter.into_iter().collect();
    top_three
}

pub fn part1(_input: &str) -> impl std::fmt::Display {
    let mut top_three = count_occurs(_input);
    top_three.sort_unstable_by(|a, b| b.1.cmp(&a.1));
    top_three.truncate(3);
    let top_three: Vec<_> = top_three.into_iter().map(|(k, _)| k).collect();
    // print!("{:?}", top_three);
    // return the product of the top three counts
    format!("{:?}", top_three[0]*top_three[1]*top_three[2])
}


pub fn part2(_input: &str) -> impl std::fmt::Display {
    let mut bottom_three = count_occurs(_input);
    bottom_three.sort_unstable_by(|a, b| a.1.cmp(&b.1));
    bottom_three.truncate(3);
    let bottom_three: Vec<_> = bottom_three.into_iter().map(|(k, _)| k).collect();
    // print!("{:?}", bottom_three);
    // return the product of the bottom three counts
    format!("{:?}", bottom_three[0]*bottom_three[1]*bottom_three[2])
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
