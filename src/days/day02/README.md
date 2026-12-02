# Day 2: Matrix cost walk

[Puzzle](https://adventofcode.com/2026/day/2)

## Approach

Create a cost matrix for each step in the input sequence and accumulate cost as you walk. Part two is a sort to get max cost.

## Visualization

![Day 2 visualization](viz.gif)

Top panel walks the input in its given order (part 1); bottom panel walks the same colours in part 2's sorted order.
Each step adds one column: its colour is the colour stepped to, its height is the step's cost (1 to 6, dotted line = 6).
The wheel on the left rings the walker's current colour. Totals turn gold when both walks finish.

Regenerate with `cargo run --release --features viz -- viz 2`.
