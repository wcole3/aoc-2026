# Day 6: theres always some folding

[Puzzle](https://adventofcode.com/2026/day/6)

## Approach

todo to tired

## Visualization

![Day 6 visualization](viz.gif)

Part 1 has two panels. On the left, every light sits in a square in ID order, which tells you nothing about where it really is. Unplaced lights are coloured by how many connections they have: gold for 2 (corners) and blue for 3 (edges). On the right, the grid is rebuilt in the solver's order. It starts at a corner, walks the first row and first column along edge lights, then fills each interior cell with the one unplaced light joined to both the cell above and the cell to the left. Each placed light takes a colour from its grid position, so the right panel becomes a smooth gradient and the left turns to confetti. Thin lines link each new light's ID slot to its grid cell. The centre light is ringed at the end.

Part 2 puts the rebuilt grid on the puzzle's coordinate plane with light 1 pinned to its target. The grid turns through the 8 orientations the solver tries. After each turn, the targets for lights 2 and 3 turn green on a hit or red on a miss, with a red line from the light to the target it missed. The row of boxes in the header tracks which orientations have been tried. Only one fits. The grid ends in that orientation with light 2026 marked.

Regenerate with `cargo run --release --features viz -- viz 6`.
