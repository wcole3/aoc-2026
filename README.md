# Advent of Code 2026

Solutions to the 12 [Advent of Code 2026](https://adventofcode.com/2026) puzzles, in Rust. Each day has its own folder with its code, notes, and a visualization.

## Commands

```sh
cargo run --release -- 3            # day 3, both parts, real input
cargo run --release -- 3 -p 2       # day 3, part 2 only
cargo run --release -- 3 -e         # day 3 on the example input
cargo run --release -- all          # every day that has an input file
cargo test                          # run all tests
cargo test day03                    # run one day's tests
cargo run --release --features viz -- viz 3   # render src/days/day03/viz.gif
```

## Inputs

Save your puzzle input as `inputs/dayNN.txt`, for example `inputs/day03.txt`.
The `inputs/` folder is gitignored: the AoC author asks that inputs not be shared publicly.

Paste the example from the puzzle text into `src/days/dayNN/example.txt`. That file is committed and used by the day's tests and by `-e`.

## Adding a solution

1. Write `part1` and `part2` in `src/days/dayNN/mod.rs`. They take the input as `&str` and can return any printable type.
2. Fill in the expected example answers in the day's tests and remove the `#[ignore]` lines.
3. Shared parsing helpers live in [`src/utils.rs`](src/utils.rs): `lines`, `grid`, `ints`, `blocks`.

## Visualizations

A day gets a GIF by adding `src/days/dayNN/viz.rs` and registering it in `days::viz` (steps are in [`src/days/mod.rs`](src/days/mod.rs)).
The render command reads your local input and writes `viz.gif` next to the code. Only the GIF is committed.

## Days

| Day | Puzzle | Notes |
|-----|--------|-------|
| 1 | [Puzzle](https://adventofcode.com/2026/day/1) | [day01](src/days/day01/README.md) |
| 2 | [Puzzle](https://adventofcode.com/2026/day/2) | [day02](src/days/day02/README.md) |
| 3 | [Puzzle](https://adventofcode.com/2026/day/3) | [day03](src/days/day03/README.md) |
| 4 | [Puzzle](https://adventofcode.com/2026/day/4) | [day04](src/days/day04/README.md) |
| 5 | [Puzzle](https://adventofcode.com/2026/day/5) | [day05](src/days/day05/README.md) |
| 6 | [Puzzle](https://adventofcode.com/2026/day/6) | [day06](src/days/day06/README.md) |
| 7 | [Puzzle](https://adventofcode.com/2026/day/7) | [day07](src/days/day07/README.md) |
| 8 | [Puzzle](https://adventofcode.com/2026/day/8) | [day08](src/days/day08/README.md) |
| 9 | [Puzzle](https://adventofcode.com/2026/day/9) | [day09](src/days/day09/README.md) |
| 10 | [Puzzle](https://adventofcode.com/2026/day/10) | [day10](src/days/day10/README.md) |
| 11 | [Puzzle](https://adventofcode.com/2026/day/11) | [day11](src/days/day11/README.md) |
| 12 | [Puzzle](https://adventofcode.com/2026/day/12) | [day12](src/days/day12/README.md) |
