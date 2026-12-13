//! Registry of all days.
//!
//! Each day lives in its own folder, `src/days/dayNN/`, and exposes
//! `part1` and `part2` taking the puzzle input and returning anything printable.
//! Its `viz.rs` exposes `render`, which draws the day's GIF.

pub mod day01;
pub mod day02;
pub mod day03;
pub mod day04;
pub mod day05;
pub mod day06;
pub mod day07;
pub mod day08;
pub mod day09;
pub mod day10;
pub mod day11;
pub mod day12;

/// Number of puzzles this year.
pub const DAY_COUNT: u8 = 12;

/// A day's two parts, with answers converted to strings.
#[derive(Clone, Copy)]
pub struct Day {
    pub part1: fn(&str) -> String,
    pub part2: fn(&str) -> String,
}

/// Renders a GIF of a day's real input to the given path.
#[cfg(feature = "viz")]
pub type Render = fn(&str, &std::path::Path) -> Result<(), String>;

macro_rules! register_days {
    ($($num:literal => $module:ident),* $(,)?) => {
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

        /// Look up a day's visualization by number. `None` outside 1..=12.
        #[cfg(feature = "viz")]
        pub fn viz(day: u8) -> Option<Render> {
            match day {
                $($num => Some($module::viz::render),)*
                _ => None,
            }
        }
    };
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

    #[cfg(feature = "viz")]
    #[test]
    fn viz_covers_all_days() {
        for d in 1..=DAY_COUNT {
            assert!(viz(d).is_some(), "day {d}");
        }
    }

    #[cfg(feature = "viz")]
    #[test]
    fn viz_rejects_out_of_range() {
        assert!(viz(0).is_none());
        assert!(viz(13).is_none());
    }
}
