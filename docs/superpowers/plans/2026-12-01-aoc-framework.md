# AoC 2026 Framework Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A single Rust binary that runs any of the 12 AoC 2026 days, with shared input helpers, per-day folders with READMEs, and an opt-in GIF rendering command.

**Architecture:** One crate. `src/utils.rs` loads and parses input. `src/days/dayNN/` holds each day's code, example, and README; `src/days/mod.rs` is a registry mapping day numbers to `fn(&str) -> String`. `src/main.rs` parses args by hand and dispatches. A `viz` cargo feature adds an optional GIF crate and a `viz` command.

**Tech Stack:** Rust edition 2024, cargo 1.100. No runtime dependencies. `gif` crate, optional, behind feature `viz`.

**Spec:** `docs/superpowers/specs/2026-12-01-aoc-framework-design.md`

## Global Constraints

- No dependencies in the default build. `gif` is `optional = true`, enabled only by feature `viz`.
- Real inputs live at `inputs/dayNN.txt` (two-digit day) and are gitignored.
- Examples live at `src/days/dayNN/example.txt` and are committed.
- All file paths are resolved against `env!("CARGO_MANIFEST_DIR")`, never the current working directory.
- Day numbers are 1 to 12 inclusive. Module names are `day01` to `day12`.
- Stub parts return the exact string `not solved`.
- Do not write any puzzle solution logic.
- Errors print to stderr and exit with code 1. No panics on bad user input.

## Review Focus

1. **CRLF input** pasted from a browser on Windows/WSL: `lines`, `grid`, `blocks` must not leave `\r` in results. Tests in Task 1.
2. **Running from another directory** (VS Code debugger, `cd src && cargo run`): input still found, because paths use `CARGO_MANIFEST_DIR`. Test in Task 1.
3. **Bad day argument** (`0`, `13`, `abc`, missing): clear error, exit 1, no panic. Tests in Task 3.
4. **Missing input file:** message names the expected full path. Test in Task 1.
5. **`ints` on ranges vs negatives:** `"3-4"` gives `[3, 4]`, `"x=-5"` gives `[-5]`. Test in Task 1.

---

### Task 1: utils module

**Files:**
- Create: `src/utils.rs`
- Modify: `src/main.rs` (add `mod utils;`)

**Interfaces:**
- Produces:
  - `pub fn input_path(day: u8) -> PathBuf` — `<manifest>/inputs/dayNN.txt`
  - `pub fn day_dir(day: u8) -> PathBuf` — `<manifest>/src/days/dayNN`
  - `pub fn read_input(day: u8) -> Result<String, String>`
  - `pub fn read_example(day: u8) -> Result<String, String>` — reads `day_dir(day)/example.txt`
  - `pub fn load(path: &Path) -> Result<String, String>` — reads file, trims trailing `\n`/`\r`. Error string: `could not read <full path>: <io error>`
  - `pub fn lines(input: &str) -> Vec<&str>` — no trailing `\r`
  - `pub fn grid(input: &str) -> Vec<Vec<char>>`
  - `pub fn ints(s: &str) -> Vec<i64>` — `-` is a sign only when followed by a digit and not preceded by a digit
  - `pub fn blocks(input: &str) -> Vec<&str>` — split on blank lines, CRLF-safe, each block trimmed of surrounding newlines

- [ ] **Step 1: Write failing tests** in `#[cfg(test)] mod tests` of `src/utils.rs`:

```rust
#[test] fn input_path_is_zero_padded_and_absolute() {
    let p = input_path(3);
    assert!(p.is_absolute());
    assert!(p.ends_with("inputs/day03.txt"));
}
#[test] fn day_dir_points_at_module() { assert!(day_dir(12).ends_with("src/days/day12")); }
#[test] fn load_missing_file_names_path() {
    let err = load(Path::new("/nonexistent/day99.txt")).unwrap_err();
    assert!(err.contains("/nonexistent/day99.txt"));
}
#[test] fn load_trims_trailing_newlines() { /* write "a\nb\r\n\n" to a temp file under std::env::temp_dir(), assert load == "a\nb" */ }
#[test] fn lines_strips_cr() { assert_eq!(lines("a\r\nb\r\n"), vec!["a", "b"]); }
#[test] fn grid_strips_cr() { assert_eq!(grid("ab\r\ncd"), vec![vec!['a','b'], vec!['c','d']]); }
#[test] fn ints_handles_signs_and_ranges() {
    assert_eq!(ints("x=-5, y=12"), vec![-5, 12]);
    assert_eq!(ints("3-4"), vec![3, 4]);
    assert_eq!(ints("move 10 from -2 to 7"), vec![10, -2, 7]);
    assert_eq!(ints("no numbers"), Vec::<i64>::new());
}
#[test] fn blocks_split_on_blank_lines() {
    assert_eq!(blocks("a\nb\n\nc\n"), vec!["a\nb", "c"]);
    assert_eq!(blocks("a\r\n\r\nb"), vec!["a", "b"]);
}
```

- [ ] **Step 2: Run** `cargo test utils` — expected: compile failure, functions not defined.
- [ ] **Step 3: Implement** the functions listed in Interfaces. Add `mod utils;` to `main.rs`; add `#![allow(dead_code)]` at the top of `utils.rs` since days will use helpers later.
- [ ] **Step 4: Run** `cargo test utils` — expected: all 8 pass.
- [ ] **Step 5: Commit** `feat: add utils module for input loading and parsing`

---

### Task 2: Day registry and 12 day stubs

**Files:**
- Create: `src/days/mod.rs`
- Create, for NN in 01..=12: `src/days/dayNN/mod.rs`, `src/days/dayNN/example.txt` (empty), `src/days/dayNN/README.md`
- Modify: `src/main.rs` (add `mod days;`)

**Interfaces:**
- Consumes: `utils::read_example` (in day tests)
- Produces:
  - `pub const DAY_COUNT: u8 = 12;`
  - `pub struct Day { pub part1: fn(&str) -> String, pub part2: fn(&str) -> String }`
  - `pub fn get(day: u8) -> Option<Day>` — `None` outside 1..=12
  - Each day module: `pub fn part1(input: &str) -> impl std::fmt::Display` and `pub fn part2(...)`, same shape

Registry: write a small `macro_rules!` taking the list `day01 .. day12` that emits the `mod` declarations and the `get` match, wrapping each as a non-capturing closure `|s| dayNN::part1(s).to_string()`.

Day stub `mod.rs` (identical for each day except the number):

```rust
//! Day N: <title>

pub fn part1(_input: &str) -> impl std::fmt::Display { "not solved" }
pub fn part2(_input: &str) -> impl std::fmt::Display { "not solved" }

#[cfg(test)]
mod tests {
    use super::*;
    const EXAMPLE: &str = include_str!("example.txt");

    #[test] #[ignore = "fill in expected answer"]
    fn part1_example() { assert_eq!(part1(EXAMPLE).to_string(), "TODO"); }
    #[test] #[ignore = "fill in expected answer"]
    fn part2_example() { assert_eq!(part2(EXAMPLE).to_string(), "TODO"); }
}
```

Note: `include_str!` keeps the trailing newline; that is acceptable for tests, and the user can `.trim_end()` in their code if needed.

Day README template:

```markdown
# Day N: <title>

[Puzzle](https://adventofcode.com/2026/day/N)

## Approach

_Notes on the solution._

## Visualization

_Not rendered yet. Run `cargo run --release --features viz -- viz N` once `viz.rs` exists._
```

- [ ] **Step 1: Write failing tests** in `src/days/mod.rs`:

```rust
#[test] fn get_covers_all_days() { for d in 1..=DAY_COUNT { assert!(get(d).is_some(), "day {d}"); } }
#[test] fn get_rejects_out_of_range() { assert!(get(0).is_none()); assert!(get(13).is_none()); }
#[test] fn stubs_report_not_solved() { let d = get(1).unwrap(); assert_eq!((d.part1)(""), "not solved"); }
```

- [ ] **Step 2: Run** `cargo test days` — expected: compile failure.
- [ ] **Step 3: Generate** the 12 day folders with a shell loop from the templates above, then write the registry.
- [ ] **Step 4: Run** `cargo test` — expected: registry tests pass, 24 day tests reported as ignored, no warnings.
- [ ] **Step 5: Commit** `feat: add day registry and stubs for days 1-12`

---

### Task 3: CLI and dispatch

**Files:**
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `days::get`, `days::DAY_COUNT`, `utils::read_input`, `utils::read_example`
- Produces:
  - `enum Command { Run { day: u8, part: Option<u8>, example: bool }, All { example: bool }, Viz { day: u8 }, Help }`
  - `fn parse_args(args: &[String]) -> Result<Command, String>` — `args` excludes the program name

Grammar: `<day> [-p 1|2] [-e]`, `all [-e]`, `viz <day>`, `-h`/`--help`/no args gives `Help`. Flags may come in any order after the day.

Behavior:
- `Run`: load input (example or real), run requested part(s), print `Day 03 part 1: <answer>  (<elapsed>)` using `{:?}` of `Duration`.
- `All`: for each day 1..=12, skip with `Day NN: no input` when the file is missing, else run both parts. Print one line per part, same format as `Run`.
- `Viz` without feature `viz`: error `viz needs: cargo run --release --features viz -- viz <day>`. With the feature: handled in Task 4.
- `Help`: usage text to stdout, exit 0.
- Any `Err`: print to stderr, exit 1.

- [ ] **Step 1: Write failing tests** for `parse_args` (helper `fn a(s: &str) -> Vec<String>` splitting on spaces):

```rust
assert!(matches!(parse_args(&a("3")), Ok(Command::Run { day: 3, part: None, example: false })));
assert!(matches!(parse_args(&a("3 -p 2 -e")), Ok(Command::Run { day: 3, part: Some(2), example: true })));
assert!(matches!(parse_args(&a("12 -e -p 1")), Ok(Command::Run { day: 12, part: Some(1), example: true })));
assert!(matches!(parse_args(&a("all -e")), Ok(Command::All { example: true })));
assert!(matches!(parse_args(&a("viz 5")), Ok(Command::Viz { day: 5 })));
assert!(matches!(parse_args(&[]), Ok(Command::Help)));
for bad in ["0", "13", "abc", "3 -p 3", "3 -p", "3 --bogus", "viz", "viz 99"] {
    assert!(parse_args(&a(bad)).is_err(), "{bad}");
}
```

- [ ] **Step 2: Run** `cargo test parse_args` — expected: compile failure.
- [ ] **Step 3: Implement** `Command`, `parse_args`, and `main` per Behavior.
- [ ] **Step 4: Run** `cargo test` — expected: all pass.
- [ ] **Step 5: Manual check.**
  - `cargo run -- 1 -e` prints two `not solved` lines.
  - `cargo run -- 1` prints `could not read .../inputs/day01.txt: ...` and exits 1 (`echo $?` gives 1).
  - `cargo run -- 13` errors, exit 1.
  - `cargo run -- all` prints `Day NN: no input` for all 12.
- [ ] **Step 6: Commit** `feat: add CLI to run days, all days, and examples`

---

### Task 4: viz feature

**Files:**
- Modify: `Cargo.toml`, `src/days/mod.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `utils::read_input`, `utils::day_dir`
- Produces:
  - Feature `viz = ["dep:gif"]`; dependency added with `cargo add gif --optional` (latest version)
  - `#[cfg(feature = "viz")] pub fn viz(day: u8) -> Option<fn(&str, &Path) -> Result<(), String>>` in `days/mod.rs` — all `None` initially
  - Convention for future days: `src/days/dayNN/viz.rs` with `pub fn render(input: &str, out: &Path) -> Result<(), String>`, declared in `dayNN/mod.rs` as `#[cfg(feature = "viz")] pub mod viz;`, and registered by adding one arm to `days::viz`

Behavior with the feature on: `Viz { day }` reads the real input, looks up `days::viz(day)`, and writes `day_dir(day).join("viz.gif")`. When `None`: error `day NN has no viz.rs yet`, exit 1. On success print the output path.

- [ ] **Step 1: Write failing test** in `days/mod.rs`: `#[cfg(feature = "viz")] #[test] fn viz_none_until_written() { assert!(viz(1).is_none()); }`
- [ ] **Step 2: Run** `cargo test --features viz viz_none` — expected: compile failure.
- [ ] **Step 3: Implement** per Interfaces and Behavior. Add a comment above `days::viz` describing the registration convention.
- [ ] **Step 4: Verify.**
  - `cargo test` and `cargo test --features viz` both pass.
  - `cargo tree -e normal` shows no dependencies.
  - `cargo run -- viz 1` gives the "needs --features viz" error.
  - `cargo run --features viz -- viz 1` with an input present gives `day 01 has no viz.rs yet`.
- [ ] **Step 5: Commit** `feat: add opt-in viz feature for rendering GIFs`

---

### Task 5: Repo hygiene and root README

**Files:**
- Modify: `.gitignore`
- Create: `inputs/.gitkeep`, `README.md`

- [ ] **Step 1: Update `.gitignore`.** Add `inputs/*`, `!inputs/.gitkeep`, and `.vscode/dostuff/`.
- [ ] **Step 2: Write `README.md`.** Include:
  - one-line description
  - a commands section with run, part, example, all, test, and viz commands
  - where to put inputs, and that they must not be committed
  - a table of days 1 to 12, each linking to `src/days/dayNN/README.md`
- [ ] **Step 3: Verify.**
  - `touch inputs/day01.txt && git status --porcelain inputs/` shows only `inputs/.gitkeep`.
  - `cargo build` gives no warnings.
- [ ] **Step 4: Commit** `docs: add README and gitignore inputs`, including the spec and plan docs.
