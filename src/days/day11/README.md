# Day 11: Sprawling Warehouse

[Puzzle](https://adventofcode.com/2026/day/11)

## Approach

If only part two were as simple as part 1

## Visualization

![Day 11 visualization](viz.gif)

The chart has one column per line of the program, with the accumulator up the side. The scale is logarithmic in both directions from zero, so it fits values in the trillions and still shows 2026.

Part 1 runs the program from 2026 and marks the accumulator after each line. The listing underneath shows each result, or that the line's condition skipped it.

Part 2 starts at the right with only 2026 and undoes one line at a time. The blue area is every value that still ends on 2026 from that point, and the grey dots are the part 1 run for comparison. The two strips show the latest line on a plain linear scale, with the values after the line above the values before it. Blue values skip the line and stay where they are. Pink values run it, and the pink lines join them to where they end up. When a conditional line folds the number line in half, undoing it puts a second copy beside the first and the set doubles. Darker shades mean there are gaps between the ranges. The last step leaves 73,792 ranges, and the total size of those ranges is the answer.

The last scene checks the answer by running 60 of those starts forwards, spread evenly through the set. They stay inside the blue area and merge until only 2026 is left.

Regenerate with `cargo run --release --features viz -- viz 11`.
