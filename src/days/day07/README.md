# Day 7: system of equations apparently

[Puzzle](https://adventofcode.com/2026/day/7)

## Approach

Got part 1, felt clever. no clue on part 2 after thinking about it for a day; knew it involved transitively solving through non-"is at"s; ai solved it in about 10 seconds

## Visualization

![Day 7 visualization](viz.gif)

The lines tie the names into two separate groups far apart on the plane: one holds SHOVEL (part 1), the other holds X (part 2). Each group gets its own panel, zoomed to fit. Faint ghost dots mark where every name the full system pins down will end up.

The lines go into the solver's elimination step in input order. After each line, any name whose row is down to a single unknown lights up: green if its own `at` line pinned it, blue if elimination did, and white in the frame it was pinned. Once every name in a line is pinned, the line is drawn: a `between` as the segment joining its two ends, an offset as the segment from its base name. The log on the right shows the latest lines and how many names each one pinned. The bar under the panels splits all names into pinned by an `at` line, pinned by elimination, linked but still free, and not seen yet.

The run pauses when SHOVEL is pinned, and again when the last line finally pins X. It ends by ringing both, with the line that places each drawn in gold. Over 300 names are never pinned, but neither answer depends on them.

Regenerate with `cargo run --release --features viz -- viz 7`.
