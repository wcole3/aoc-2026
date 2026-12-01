# AoC 2026 framework — design

## Intent

One Rust repo for the 12 Advent of Code 2026 puzzles. The user writes every solution by hand, for fun. The framework removes the boilerplate: loading input, choosing a day, timing, testing against the example. Later, AI writes a visualization per day, which renders a GIF that is embedded in that day's README.

## Goals

- Run any day with one command: `cargo run --release -- <day>`.
- Each day is its own module folder with its own `README.md`.
- Shared input loading and parsing helpers live in a `utils` module.
- Real puzzle inputs stay local and gitignored. Only GIFs rendered from them are committed.

## Non-goals

- Downloading inputs or submitting answers. The user pastes inputs into files.
- Writing any puzzle solution logic. Day stubs stay empty for the user.

## Anti-goals

- Heavy setup per day. Starting a new day means opening its folder and coding.
- Visualization dependencies slowing down or bloating the normal build.

## Approaches considered

1. **Single crate, one folder per day (chosen).** `src/days/dayNN/` holds the code, README, example and GIF. `main.rs` dispatches by day number. Lowest boilerplate. All days compile together, which is fine at 12 days.
2. Cargo workspace with one crate per day plus a `utils` crate. Full isolation, but 13 manifests and more setup.
3. Existing template (`cargo-aoc` and similar). Free input download, but it uses `src/bin/NN.rs` files, so per-day folders and READMEs fight the template.

The user picked 1.

## Layout

```
Cargo.toml
README.md                 # index: one row per day, links to day READMEs
inputs/                   # gitignored
  day01.txt ... day12.txt
src/
  main.rs                 # CLI and dispatch
  utils.rs                # input loading and parsing helpers
  days/
    mod.rs                # registry of all 12 days
    day01/
      mod.rs              # part1, part2, tests
      example.txt         # example input from puzzle text, committed
      README.md           # notes, approach, embedded viz.gif
      viz.rs              # added later, only built with the `viz` feature
      viz.gif             # rendered locally, committed
    ...
    day12/
```

## Decided by the user

- Approach 1.
- Loading helpers are shared in a `utils` module.
- Real inputs are gitignored.
- GIFs are rendered locally from real input and committed as static files, embedded in each day's README.

## Builder's calls (user can override)

- **Day interface.** Each day exposes `pub fn part1(input: &str) -> impl Display` and `pub fn part2(input: &str) -> impl Display`. The registry converts results to `String`, so a day can return any number or string type.
- **Pre-scaffold all 12 days now.** Every day folder exists from the start with stub parts, an empty `example.txt`, and a README template. No `new` command needed. A stub part returns a placeholder such as `"not solved"`, so unsolved days still run.
- **CLI, no dependencies.** Arguments are parsed by hand:
  - `cargo run --release -- 3` runs day 3, both parts, against `inputs/day03.txt`.
  - `-p 1` or `-p 2` runs one part.
  - `-e` uses the day's `example.txt` in place of the real input.
  - `all` runs every day and prints a summary table.
  - Each part prints its answer and elapsed time.
- **Missing input file.** The program prints the expected path and exits with an error, without panicking.
- **utils.rs.** `read_input(day)`, `read_example(day)`, plus common parsing helpers: `lines`, `grid` (`Vec<Vec<char>>`), `ints` (all signed integers in a string), `blocks` (split on blank lines). Inputs have their trailing newline trimmed.
- **Tests.** Each day has a `#[cfg(test)]` module reading `example.txt` with `include_str!`. The expected answers start as `#[ignore]`d placeholders that the user fills in.
- **Visualization.** A `viz` cargo feature pulls in an optional GIF crate. A day's `viz.rs` exposes `pub fn render(input: &str, out: &Path)`. `cargo run --release --features viz -- viz 3` reads the real input and writes `src/days/day03/viz.gif`. The viz code may reuse the day's parsing and solution functions, so those can be `pub`. The framework ships the command and feature wiring; days have no `viz.rs` until one is written.

## Left to the builder

- Exact GIF crate (`gif`, or `image` with its GIF encoder).
- Output formatting of the run and `all` table.
- How the registry is expressed (array of function pointers, or a small macro).
