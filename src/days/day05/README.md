# Day 5: <title>

[Puzzle](https://adventofcode.com/2026/day/5)

## Approach

_Notes on the solution._

## Visualization

![Day 5 visualization](viz.gif)

The puzzle buttons sit on a microwave control panel. The display shows the buffer, and each button lights up in its own colour when pressed.

Part 1 draws every 3-press sequence as a radial tree on the turntable plate. Each ring is one press, and each edge takes the colour of the button that made it. Gold dots mark presses that produce a value not seen before. Three sequences are pressed one button at a time, then the other 726 sweep around the plate.

Part 2 lights a 100 x 100 grid inside the oven, one cell per buffer value from 0 to 9999 (rows are hundreds). Cells fill breadth-first and are coloured by the fewest presses that reach them, from pale yellow to deep red. The solver uses DFS, but both search orders reach the same set of values. The dark gaps are values no button sequence can reach while the buffer stays under 10000.

Regenerate with `cargo run --release --features viz -- viz 5`.
