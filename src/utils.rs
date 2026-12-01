//! Shared helpers for loading and parsing puzzle input.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// Repo root, so paths work no matter which directory `cargo run` is called from.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `<repo>/inputs/dayNN.txt`
pub fn input_path(day: u8) -> PathBuf {
    root().join("inputs").join(format!("day{day:02}.txt"))
}

/// `<repo>/src/days/dayNN`
pub fn day_dir(day: u8) -> PathBuf {
    root().join("src").join("days").join(format!("day{day:02}"))
}

/// Real puzzle input for a day.
pub fn read_input(day: u8) -> Result<String, String> {
    load(&input_path(day))
}

/// `<repo>/src/days/dayNN/example.txt`
pub fn example_path(day: u8) -> PathBuf {
    day_dir(day).join("example.txt")
}

/// The example input from the puzzle text, stored next to the day's code.
pub fn read_example(day: u8) -> Result<String, String> {
    load(&example_path(day))
}

/// Normalize raw input: drop a UTF-8 BOM, turn CRLF into LF, trim trailing newlines.
/// Day tests run `include_str!` examples through this so they match `-e`.
pub fn clean(raw: &str) -> String {
    raw.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .trim_end_matches('\n')
        .to_string()
}

/// Read a file and [`clean`] it.
pub fn load(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map(|s| clean(&s))
        .map_err(|e| format!("could not read {}: {e}", path.display()))
}

/// Like [`load`], but a missing file is `Ok(None)`. Any other failure is still an error.
pub fn load_optional(path: &Path) -> Result<Option<String>, String> {
    if path.try_exists().is_ok_and(|exists| !exists) {
        return Ok(None);
    }
    load(path).map(Some)
}

/// Lines, CRLF-safe.
pub fn lines(input: &str) -> Vec<&str> {
    input.lines().collect()
}

/// Character grid, indexed `grid[row][col]`.
pub fn grid(input: &str) -> Vec<Vec<char>> {
    input.lines().map(|l| l.chars().collect()).collect()
}

/// Every integer in `s`. A `-` counts as a sign only when it is followed by a
/// digit and not preceded by one, so `"3-4"` gives `[3, 4]` and `"x=-5"` gives `[-5]`.
pub fn ints(s: &str) -> Vec<i64> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let neg = b[i] == b'-'
            && b.get(i + 1).is_some_and(u8::is_ascii_digit)
            && (i == 0 || !b[i - 1].is_ascii_digit());
        if neg || b[i].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            out.push(s[start..i].parse().expect("digits parse as i64"));
        } else {
            i += 1;
        }
    }
    out
}

/// Groups of lines separated by blank lines.
pub fn blocks(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut end = 0;
    let mut pos = 0;
    for raw in input.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        if line.is_empty() {
            if let Some(s) = start.take() {
                out.push(&input[s..end]);
            }
        } else {
            start.get_or_insert(pos);
            end = pos + line.len();
        }
        pos += raw.len();
    }
    if let Some(s) = start {
        out.push(&input[s..end]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn input_path_is_zero_padded_and_absolute() {
        let p = input_path(3);
        assert!(p.is_absolute());
        assert!(p.ends_with("inputs/day03.txt"));
    }

    #[test]
    fn day_dir_points_at_module() {
        assert!(day_dir(12).ends_with("src/days/day12"));
    }

    #[test]
    fn load_missing_file_names_path() {
        let err = load(Path::new("/nonexistent/day99.txt")).unwrap_err();
        assert!(err.contains("/nonexistent/day99.txt"), "{err}");
    }

    #[test]
    fn load_trims_trailing_newlines() {
        let path = std::env::temp_dir().join("aoc2026_load_trims_test.txt");
        std::fs::write(&path, "a\nb\r\n\n").unwrap();
        assert_eq!(load(&path).unwrap(), "a\nb");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn clean_normalizes_crlf_bom_and_trailing_newlines() {
        assert_eq!(clean("\u{feff}a\r\n\r\nb c\r\nd\r\n\n"), "a\n\nb c\nd");
    }

    #[test]
    fn load_applies_clean() {
        let path = std::env::temp_dir().join("aoc2026_load_clean_test.txt");
        std::fs::write(&path, "a b\r\nc d\r\n\r\ne f\r\n").unwrap();
        let text = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(text, "a b\nc d\n\ne f");
        assert_eq!(blocks(&text), vec!["a b\nc d", "e f"]);
    }

    #[test]
    fn load_optional_missing_is_none() {
        assert_eq!(load_optional(Path::new("/nonexistent/day99.txt")), Ok(None));
    }

    #[test]
    fn load_optional_other_errors_are_reported() {
        let err = load_optional(&std::env::temp_dir()).unwrap_err();
        assert!(err.contains("could not read"), "{err}");
    }

    #[test]
    fn example_path_points_at_day_folder() {
        assert!(example_path(4).ends_with("src/days/day04/example.txt"));
    }

    #[test]
    fn lines_strips_cr() {
        assert_eq!(lines("a\r\nb\r\n"), vec!["a", "b"]);
    }

    #[test]
    fn grid_strips_cr() {
        assert_eq!(grid("ab\r\ncd"), vec![vec!['a', 'b'], vec!['c', 'd']]);
    }

    #[test]
    fn ints_handles_signs_and_ranges() {
        assert_eq!(ints("x=-5, y=12"), vec![-5, 12]);
        assert_eq!(ints("3-4"), vec![3, 4]);
        assert_eq!(ints("move 10 from -2 to 7"), vec![10, -2, 7]);
        assert_eq!(ints("no numbers"), Vec::<i64>::new());
    }

    #[test]
    fn blocks_split_on_blank_lines() {
        assert_eq!(blocks("a\nb\n\nc\n"), vec!["a\nb", "c"]);
        assert_eq!(blocks("a\r\n\r\nb"), vec!["a", "b"]);
    }
}
