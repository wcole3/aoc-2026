//! Day 2: traverse a matrix

#[cfg(feature = "viz")]
pub mod viz;

// precalculated cost matrix, probably a clever way to generate it
const COSTS: [[i32; 6]; 6] = [
    [6,5,4,3,2,1],
    [1,6,5,4,3,2],
    [2,1,6,5,4,3],
    [3,2,1,6,5,4],
    [4,3,2,1,6,5],
    [5,4,3,2,1,6],
];

pub fn get_index(c: char) -> usize {
    match c {
        'r' => 0,
        'o' => 1,
        'y' => 2,
        'g' => 3,
        'b' => 4,
        'v' => 5,
        _ => panic!("Invalid character"),
    }
}

fn get_cost(_input: &str) -> i32 {
    let mut total_cost = 0;
    let mut current_index = 0;
    // loop over each characters in the string
    for c in _input.chars() {
        let next_index = get_index(c);
        total_cost += COSTS[next_index][current_index];
        current_index = next_index;
    }
    total_cost
}

pub fn part1(_input: &str) -> impl std::fmt::Display {
    let total_cost = get_cost(_input);
    format!("{:?}", total_cost)
}


pub fn part2(_input: &str) -> impl std::fmt::Display {
    // sort the input from highest to lowest cost taking into account that after the first step it will follow the cost matrix pattern
    let mut chars: Vec<char> = _input.chars().collect();
    chars.sort_by_key(|&c| match c {
        'r' => -6,
        'o' => -1,
        'y' => -2,
        'g' => -3,
        'b' => -4,
        'v' => -5,
        _ => panic!("Invalid character"),
    });
    let sorted_input: String = chars.into_iter().collect();
    let total_cost = get_cost(&sorted_input);
    format!("{:?}", total_cost)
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
        assert_eq!(part1(&example()).to_string(), "23");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "103");
    }
}
