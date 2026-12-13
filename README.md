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

## Layout

Each day lives in `src/days/dayNN/`:

| File | Contents |
|------|----------|
| `mod.rs` | `part1` and `part2`, which take the input as `&str` and return any printable type, plus tests |
| `viz.rs` | `render`, which draws the GIF |
| `README.md` | Notes on the solution and the GIF |
| `example.txt` | Example input from the puzzle |

Shared code is in [`src/utils.rs`](src/utils.rs) (loading and parsing input) and [`src/draw.rs`](src/draw.rs) (shapes, text and GIF output). Days are registered in [`src/days/mod.rs`](src/days/mod.rs).

## Visualizations

The render command reads your local input and writes `viz.gif` next to the day's code. Only the GIF is committed. The GIF code is behind the `viz` feature, so a normal build has no dependencies.

## Days

| Day | Puzzle | Notes |
|-----|--------|-------|
| 1 | [Array counting](https://adventofcode.com/2026/day/1) | [day01](src/days/day01/README.md) |
| 2 | [Matrix cost walk](https://adventofcode.com/2026/day/2) | [day02](src/days/day02/README.md) |
| 3 | [Searching for squares](https://adventofcode.com/2026/day/3) | [day03](src/days/day03/README.md) |
| 4 | [Minimum repeating sequence](https://adventofcode.com/2026/day/4) | [day04](src/days/day04/README.md) |
| 5 | [Microwave](https://adventofcode.com/2026/day/5) | [day05](src/days/day05/README.md) |
| 6 | [Theres always some folding](https://adventofcode.com/2026/day/6) | [day06](src/days/day06/README.md) |
| 7 | [System of equations apparently](https://adventofcode.com/2026/day/7) | [day07](src/days/day07/README.md) |
| 8 | [Generating passwords](https://adventofcode.com/2026/day/8) | [day08](src/days/day08/README.md) |
| 9 | [Peaceful Parlor](https://adventofcode.com/2026/day/9) | [day09](src/days/day09/README.md) |
| 10 | [Icy Expanse](https://adventofcode.com/2026/day/10) | [day10](src/days/day10/README.md) |
| 11 | [Sprawling Warehouse](https://adventofcode.com/2026/day/11) | [day11](src/days/day11/README.md) |
| 12 | [Unfathomable Workshop](https://adventofcode.com/2026/day/12) | [day12](src/days/day12/README.md) |
