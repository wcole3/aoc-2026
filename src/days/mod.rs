//! Registry of all days.
//!
//! Each day lives in its own folder, `src/days/dayNN/`, and exposes
//! `part1` and `part2` taking the puzzle input and returning anything printable.

/// Number of puzzles this year.
pub const DAY_COUNT: u8 = 12;

/// A day's two parts, with answers converted to strings.
#[derive(Clone, Copy)]
pub struct Day {
    pub part1: fn(&str) -> String,
    pub part2: fn(&str) -> String,
}

macro_rules! register_days {
    ($($num:literal => $module:ident),* $(,)?) => {
        $(pub mod $module;)*

        /// Look up a day by number. `None` outside 1..=12.
        pub fn get(day: u8) -> Option<Day> {
            match day {
                $($num => Some(Day {
                    part1: |s| $module::part1(s).to_string(),
                    part2: |s| $module::part2(s).to_string(),
                }),)*
                _ => None,
            }
        }
    };
}

/// GIF encoder for `viz.rs` files: `use crate::days::gif;`
#[cfg(feature = "viz")]
#[allow(unused_imports)] // used once a day has a viz.rs
pub use gif;

/// Renders a GIF of a day's real input to the given path.
#[cfg(feature = "viz")]
pub type Render = fn(&str, &std::path::Path) -> Result<(), String>;

/// Visualizations, looked up by day. `None` until a day has one.
///
/// To add one for day NN:
/// 1. Write `src/days/dayNN/viz.rs` with
///    `pub fn render(input: &str, out: &Path) -> Result<(), String>`.
/// 2. Declare it in `src/days/dayNN/mod.rs`: `#[cfg(feature = "viz")] pub mod viz;`
/// 3. Add an arm below, e.g. `3 => Some(day03::viz::render),`
#[cfg(feature = "viz")]
pub fn viz(day: u8) -> Option<Render> {
    match day {
        1 => Some(day01::viz::render),
        2 => Some(day02::viz::render),
        3 => Some(day03::viz::render),
        4 => Some(day04::viz::render),
        5 => Some(day05::viz::render),
        6 => Some(day06::viz::render),
        7 => Some(day07::viz::render),
        8 => Some(day08::viz::render),
        9 => Some(day09::viz::render),
        10 => Some(day10::viz::render),
        11 => Some(day11::viz::render),
        _ => None,
    }
}

register_days! {
    1 => day01,
    2 => day02,
    3 => day03,
    4 => day04,
    5 => day05,
    6 => day06,
    7 => day07,
    8 => day08,
    9 => day09,
    10 => day10,
    11 => day11,
    12 => day12,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_covers_all_days() {
        for d in 1..=DAY_COUNT {
            assert!(get(d).is_some(), "day {d}");
        }
    }

    #[test]
    fn get_rejects_out_of_range() {
        assert!(get(0).is_none());
        assert!(get(13).is_none());
    }

    #[test]
    fn stubs_report_not_solved() {
        let d = get(12).unwrap();
        assert_eq!((d.part1)(""), "not solved");
        assert_eq!((d.part2)(""), "not solved");
    }

    #[cfg(feature = "viz")]
    #[test]
    fn viz_rejects_out_of_range() {
        assert!(viz(0).is_none());
        assert!(viz(13).is_none());
    }
}
