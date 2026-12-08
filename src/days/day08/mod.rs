//! Day 8: password hashing
//!
//! We get a seed string, a password start, and password length field
//!
//! We loop over the seed from n=1 and do the following:
//! take the n characters starting at n, reverse them, and append them
//! to the end of the seed
//!
//! We repeat until we have at least start + length characters
//! then the pw is at start with the given length

#[cfg(feature = "viz")]
pub mod viz;

/// How much further on part 2's password starts.
const PART2_SHIFT: usize = 100_000_000_000_000;

struct Input {
    seed: String,
    start: usize,
    length: usize,
}

fn parse_input(input: &str) -> Input {
    let mut lines = input.lines();
    let seed = lines.next().unwrap().to_string().split("Seed: ").nth(1).unwrap().to_string();
    let start = lines.next().unwrap().split("Password start: ").nth(1).unwrap().parse().unwrap();
    let length = lines.next().unwrap().split("Password length: ").nth(1).unwrap().parse().unwrap();
    Input { seed, start, length }
}

fn gen_password(input: Input) -> String {
    let mut seed = input.seed.clone();
    let mut n = 1;
    while seed.len() < input.start + input.length {
        if n + n <= seed.len() {
            let index = n - 1;
            let mut chunk: Vec<char> = seed[index..index + n].chars().collect();
            chunk.reverse();
            seed.push_str(&chunk.into_iter().collect::<String>());
        }
        n += 1;
    }
    let final_index = input.start - 1;
    seed[final_index..final_index + input.length].to_string()
}

/// Same output as `gen_password`, without building the string.
///
/// Simulate step lengths only, recording where each appended chunk starts.
/// Then resolve each target position backward to a seed index.
fn gen_password_lazy(input: Input) -> String {
    let seed = input.seed.as_bytes();
    let first = input.start - 1;
    let end = first + input.length;

    // (append offset, n) for every step that appended a chunk
    let mut chunks: Vec<(usize, usize)> = Vec::new();
    let mut len = seed.len();
    let mut n = 1;
    while len < end {
        if n + n <= len {
            chunks.push((len, n));
            len += n;
        }
        n += 1;
    }

    let bytes: Vec<u8> = (first..end).map(|p| resolve_char(seed, &chunks, p)).collect();
    String::from_utf8(bytes).unwrap()
}

/// Final-string char at `p`, found by following chunk sources back into the seed.
fn resolve_char(seed: &[u8], chunks: &[(usize, usize)], mut p: usize) -> u8 {
    loop {
        if p < seed.len() {
            return seed[p];
        }
        // chunks are contiguous and sorted by offset
        let i = chunks.partition_point(|&(o, _)| o <= p) - 1;
        let (o, n) = chunks[i];
        let j = p - o;
        // chunk[j] = seed_at_step[2n-2-j]
        p = 2 * n - 2 - j;
    }
}

pub fn part1(_input: &str) -> impl std::fmt::Display {
    let input = parse_input(_input);
    gen_password(input)
}


pub fn part2(_input: &str) -> impl std::fmt::Display {
    let mut input = parse_input(_input);
    input.start += PART2_SHIFT;
    gen_password_lazy(input)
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
        assert_eq!(part1(&example()).to_string(), "dceacbed");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "edebcaac");
    }

}
