//! Day 11: Sprawling Warehouse
//!
//! Part 1: run the accumulator program once, top to bottom. Each line is
//! `acc = acc + X` or `acc = X - acc`, optionally guarded by `if acc < Y` or
//! `if acc > Y`. Values can exceed 32 bits, so the accumulator is `i64`.
//!
//! Part 2: run the program backwards from the target. Keep the set of
//! accumulator values that still reach 2026, as sorted integer intervals.
//! Undo each line in reverse order. The set stays small because every
//! operation maps intervals to intervals and each condition splits at one
//! threshold. The answer is the number of integers left in the set after
//! undoing the first line, since the start value is the location ID itself.

#[cfg(feature = "viz")]
pub mod viz;

#[derive(Clone, Copy)]
enum Op {
    /// `acc = acc + x`
    Add(i64),
    /// `acc = x - acc`
    SubFrom(i64),
}

#[derive(Clone, Copy)]
enum Cond {
    Less(i64),
    Greater(i64),
}

struct Instr {
    op: Op,
    cond: Option<Cond>,
}

fn parse_line(line: &str) -> Instr {
    let (body, cond) = match line.split_once(" if ") {
        Some((body, cond)) => {
            let mut parts = cond.split_whitespace();
            // we get a little lucky they always have acc be the left-hand side of the condition
            let (Some("acc"), Some(cmp), Some(y), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                panic!("bad condition: {line}");
            };
            let y: i64 = y.parse().unwrap_or_else(|_| panic!("bad number: {line}"));
            let cond = match cmp {
                "<" => Cond::Less(y),
                ">" => Cond::Greater(y),
                _ => panic!("bad comparison: {line}"),
            };
            (body, Some(cond))
        }
        None => (line, None),
    };

    let rhs = body
        .strip_prefix("acc = ")
        .unwrap_or_else(|| panic!("bad instruction: {line}"));
    let op = if let Some(x) = rhs.strip_prefix("acc + ") {
        Op::Add(x.parse().unwrap_or_else(|_| panic!("bad number: {line}")))
    } else if let Some(x) = rhs.strip_suffix(" - acc") {
        Op::SubFrom(x.parse().unwrap_or_else(|_| panic!("bad number: {line}")))
    } else {
        panic!("bad instruction: {line}");
    };

    Instr { op, cond }
}

fn run(input: &str, start: i64) -> i64 {
    let mut acc = start;
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let instr = parse_line(line.trim());
        let run_it = match instr.cond {
            None => true,
            Some(Cond::Less(y)) => acc < y,
            Some(Cond::Greater(y)) => acc > y,
        };
        if run_it {
            acc = match instr.op {
                Op::Add(x) => acc + x,
                Op::SubFrom(x) => x - acc,
            };
        }
    }
    acc
}

pub fn part1(input: &str) -> impl std::fmt::Display {
    run(input, 2026)
}

/// Inclusive integer range `(lo, hi)`.
type Iv = (i128, i128);

const BOUND: i128 = 1 << 100;

/// Sort and merge overlapping or adjacent ranges.
fn normalize(mut v: Vec<Iv>) -> Vec<Iv> {
    v.sort();
    let mut out: Vec<Iv> = Vec::new();
    for (lo, hi) in v {
        if let Some(last) = out.last_mut() {
            if lo <= last.1 + 1 {
                last.1 = last.1.max(hi);
                continue;
            }
        }
        out.push((lo, hi));
    }
    out
}

/// Keep only the part of `s` inside `[lo, hi]`.
fn clip(s: &[Iv], lo: i128, hi: i128) -> Vec<Iv> {
    s.iter()
        .filter_map(|&(a, b)| {
            let (a, b) = (a.max(lo), b.min(hi));
            (a <= b).then_some((a, b))
        })
        .collect()
}

/// All `v` with `op(v)` in `s`. Both forms are bijections, so ranges map to ranges.
fn pre_image(s: &[Iv], op: Op) -> Vec<Iv> {
    match op {
        // v + c in s  =>  v in s - c
        Op::Add(c) => s.iter().map(|&(a, b)| (a - c as i128, b - c as i128)).collect(),
        // c - v in s  =>  v in c - s
        Op::SubFrom(c) => s
            .iter()
            .map(|&(a, b)| (c as i128 - b, c as i128 - a))
            .collect(),
    }
}

/// All accumulator values before `instr` that lead into `s` after it.
fn pre_set(s: &[Iv], instr: &Instr) -> Vec<Iv> {
    let Some(cond) = instr.cond else {
        return normalize(pre_image(s, instr.op));
    };
    // Ranges where the condition holds (true) and where it does not (false).
    let (t_lo, t_hi, f_lo, f_hi) = match cond {
        Cond::Less(y) => (-BOUND, y as i128 - 1, y as i128, BOUND),
        Cond::Greater(y) => (y as i128 + 1, BOUND, -BOUND, y as i128),
    };
    // Condition true: the op ran, so the value before it maps into `s`.
    // Condition false: the op was skipped, so the value passes through.
    let mut out = clip(&pre_image(s, instr.op), t_lo, t_hi);
    out.extend(clip(s, f_lo, f_hi));
    normalize(out)
}

pub fn part2(input: &str) -> impl std::fmt::Display {
    let instrs: Vec<Instr> = input
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_line(l.trim()))
        .collect();

    let mut set: Vec<Iv> = vec![(2026, 2026)];
    for instr in instrs.iter().rev() {
        set = pre_set(&set, instr);
    }
    set.iter().map(|&(lo, hi)| hi - lo + 1).sum::<i128>()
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
        assert_eq!(part1(&example()).to_string(), "3545");
    }

    #[test]
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "40");
    }
}
