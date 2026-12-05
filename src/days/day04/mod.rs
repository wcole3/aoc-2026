//! Day 4: min repeating period

#[cfg(feature = "viz")]
pub mod viz;

const WILD: char = '?';

fn find_min_repeating_sequence(s: &str) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    for period in 1..=n {
        let mut slot = vec![WILD; period];
        let mut valid = true;
        for (i, &c) in chars.iter().enumerate() {
            if c == WILD {
                continue;
            }
            let j = i % period;
            if slot[j] == WILD {
                slot[j] = c;
            } else if slot[j] != c {
                valid = false;
                break;
            }
        }
        if valid {
            return period;
        }
    }
    n
}

pub fn part1(_input: &str) -> impl std::fmt::Display {
    // loop over each line and find min repeating sequence
    // add
    let mut total = 0;
    _input.lines().for_each(|s| {
        // find min repeating sequence for line s
        let min_period = find_min_repeating_sequence(s);
        total += min_period;
    });
    total
}

pub fn part2(_input: &str) -> impl std::fmt::Display {
    // append all lines into a single string
    let mut combined = String::new();
    _input.lines().for_each(|s| {
        combined.push_str(s);
    });
    find_min_repeating_sequence(&combined)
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
        assert_eq!(part1(&example()).to_string(), "16");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example2()).to_string(), "16");
    }
}
