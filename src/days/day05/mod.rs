//! Day 5: the fancy microwave
//!
//! This is gonna be interesting, the puzzle input is the
//! set of actions. We must find the all possible numbers
//! that can be generated with 3 button presses. Repeats
//! allowed, at least for part 1.
//!
//! The current buffer starts at 0
//!
//! The actions:
//! [A] - appends the number A to the current buffer; if buffer is 0, it becomes A.
//! [*A] - multiplies the current buffer by A.
//! [/A] - divides the current buffer by A rounded down.
//! [A->B] - replaces all instance of A with B in the current buffer.
//! [oct] - octal operation, converts the current buffer to its octal representation.
//! [bksp] - removes the last digit from the current buffer. If this removes the only digit, the buffer becomes 0.

#[cfg(feature = "viz")]
pub mod viz;

fn apply_action(buffer: &mut u64, action: &str) {
    if action.starts_with('[') && action.ends_with(']') {
        let inner = &action[1..action.len() - 1];
        if inner == "oct" {
            *buffer = format!("{:o}", *buffer).parse::<u64>().unwrap_or(0);
        } else if inner == "bksp" {
            *buffer /= 10;
        } else if inner.contains("->") {
            let parts: Vec<&str> = inner.split("->").collect();
            if parts.len() == 2 {
                let replaced = buffer.to_string().replace(parts[0], parts[1]);
                *buffer = replaced.parse::<u64>().unwrap_or(0);
            }
        } else if let Some(factor) = inner.strip_prefix('*') {
            let factor = factor.parse::<u64>().unwrap_or(1);
            *buffer *= factor;
        } else if let Some(divisor) = inner.strip_prefix('/') {
            let divisor = divisor.parse::<u64>().unwrap_or(1);
            // dividing by zero leaves the buffer alone
            *buffer = buffer.checked_div(divisor).unwrap_or(*buffer);
        } else {
            let number = inner.parse::<u64>().unwrap_or(0);
            if *buffer == 0 {
                *buffer = number;
            } else {
                *buffer = *buffer * 10 + number;
            }
        }
    }
}

// DFS over the press tree. Node = buffer value, children = apply each action.
// Halt: `max_steps = Some(n)` stops at depth n (part 1);
// `max_steps = None` stops at buffers with > 4 digits (part 2).
// Visited key is (buffer, steps) when depth-limited, (buffer, 0) otherwise:
// a buffer's subtree only depends on depth budget, and unbounded trees need buffer-only
// pruning or actions like [*1] loop forever.
fn explore(
    buffer: u64,
    steps: usize,
    max_steps: Option<usize>,
    actions: &[&str],
    visited: &mut std::collections::HashSet<(u64, usize)>,
    found: &mut std::collections::HashSet<u64>,
) {
    if max_steps.is_none() && buffer >= 10_000 {
        return;
    }
    let key = if max_steps.is_some() { steps } else { 0 };
    if !visited.insert((buffer, key)) {
        return;
    }
    if steps > 0 {
        found.insert(buffer);
    }
    if max_steps.is_some_and(|max| steps == max) {
        return;
    }
    for action in actions {
        let mut next = buffer;
        apply_action(&mut next, action);
        explore(next, steps + 1, max_steps, actions, visited, found);
    }
}

fn solve(input: &str, max_steps: Option<usize>) -> u64 {
    let actions: Vec<&str> = input.split_whitespace().collect();
    let mut visited = std::collections::HashSet::new();
    let mut found = std::collections::HashSet::new();
    explore(0, 0, max_steps, &actions, &mut visited, &mut found);
    // sum of distinct buffers reached by at least one press
    found.iter().sum::<u64>()
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    solve(input, Some(3))
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    // the modification for part two is to consider all possible combinations of arbitrary length
    // the halting condition is if the buffer display is > 4 digits
    // we're trying to explore the entire tree
    solve(input, None)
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
        assert_eq!(part1(&example()).to_string(), "4268");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "35332647");
    }
}
