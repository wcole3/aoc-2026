# Day 4: Minimum repeating sequence

[Puzzle](https://adventofcode.com/2026/day/4)

## Approach

Looping over strings to find the smallest repeating segment subject to some wildcard and period spillover

## Visualization

![Day 4 visualization](viz.gif)

Part 1 streams the lines in batches. The latest 16 lines are drawn as colour cells: bright cells are real letters, dim cells are wildcards filled with the letter their slot resolves to, and gold bars mark each period boundary. The histogram below counts lines by minimum period.

Part 2 joins every line into one 20000-character string. The chart plots, for each candidate period, how many characters the scan reads before its first conflict. Wrong candidates always get through their first lap for free, so they trace a low ramp. The grid shows the current candidate's slots, with the conflicting slot in gold.
At period 1912 the scan never fails: the grid fills lap by lap (the bright band is the slots touched that frame), and the gold spike climbs to the full length. The 26 grey slots at the end only ever saw wildcards.

Regenerate with `cargo run --release --features viz -- viz 4`.
