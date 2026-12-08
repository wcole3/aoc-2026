# Day 8: Generating passwords

[Puzzle](https://adventofcode.com/2026/day/8)

## Approach

Straightforward alogorithm for part 1, then day two used some back looking logic that i don't understand

## Visualization

![Day 8 visualization](viz.gif)

Part 1 grows the seed one step at a time. Step n reads the n letters starting at position n, reverses them and appends them. The string wraps across a grid. Each letter is coloured by the seed letter it was first copied from, so the colours show where every letter came from. The strip above the grid spells out what the latest step read and wrote. The read cells are shaded blue in the grid and the written cells plum. Grey cells are still to be written, and dim gold cells are where the password will land. The run ends with the password lit gold.

Part 2's password starts 10^14 letters further on, much too far to build. Each of its letters is traced back instead. Some step wrote the letter, copying it from an earlier position, and that letter was copied from earlier still. The trace ends when a position lands in the seed. Each hop is an arc over a log-scale axis of positions. A hop takes position p to about the square root of 2p, so each arc covers about half the remaining distance on screen. The first letter is traced one hop at a time, with the log underneath listing each position, the step that wrote it and where it was copied from. The other 15 letters follow one per frame, and the password on the right fills in with each letter in its seed colour.

Regenerate with `cargo run --release --features viz -- viz 8`.
