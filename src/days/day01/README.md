# Day 1: Array counting

[Puzzle](https://adventofcode.com/2026/day/1)

## Approach

Setup a counter map to record occurrences as the list is walked. Could be more efficient to stream the data in instead of loading and then parsing.  Could also real time reorder the elements as they get counted

## Visualization

![Day 1 visualization](viz.gif)

One bar per distinct value, sorted by value, filling in as the input is read (yellow = counted this frame).
At the end the three most common values turn green (part 1) and the three least common turn red (part 2).

Regenerate with `cargo run --release --features viz -- viz 1`.
