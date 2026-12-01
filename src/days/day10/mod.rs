//! Day 10: <title>

pub fn part1(_input: &str) -> impl std::fmt::Display {
    "not solved"
}

pub fn part2(_input: &str) -> impl std::fmt::Display {
    "not solved"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same text `-e` would load.
    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    #[test]
    #[ignore = "fill in expected answer"]
    fn part1_example() {
        assert_eq!(part1(&example()).to_string(), "TODO");
    }

    #[test]
    #[ignore = "fill in expected answer"]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "TODO");
    }
}
