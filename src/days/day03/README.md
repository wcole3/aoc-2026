# Day 3: Searching for squares

[Puzzle](https://adventofcode.com/2026/day/3)

## Approach

Goal is to search through a grid to find valid squares. Part was interesting as it introducecd rotations. Needed some brainstorming to land on using vectors to find the valid squares, though im not sure its very efficient.

## Visualization

![Day 3 visualization](viz.gif)

Trees are green dots. Axis-aligned squares (part 1) are traced first in blue, then tilted squares (the rest of part 2) in orange, in the order the solver finds them.
Each frame's new squares are bright with their corner trees boxed in gold; older squares fade to a dim outline.
Counters turn gold when each part finishes.

Regenerate with `cargo run --release --features viz -- viz 3`.
