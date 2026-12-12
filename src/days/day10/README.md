# Day 10: Icy Expanse

[Puzzle](https://adventofcode.com/2026/day/10)

## Approach

baba is now us

## Visualization

![Day 10 visualization](viz.gif)

Part 1 takes the regions one at a time. Blue floods out from every robot at once, one step of distance per tile, and the lighter blue is the leading edge. Each flood stops when it reaches the robot's shelter, and the shortest path is then traced back in teal. The bars show each robot's path length, and their sum is the region's cost. The table on the right collects the costs and multiplies them together. Region 2 is cut between its robots and drawn in two rows so that it can be shown larger.

Part 2 replays the shortest sequence that shelters every robot at once. The arrow is the latest instruction, and every robot gets it. Robots turn red when a crystal blocks them, and gold when they are on their shelter. The chart tracks how far each robot is from its shelter. The white line is the furthest robot, and the region ends when it reaches zero. At least that many more instructions are always needed, which is the estimate the A* search uses. "States searched" counts the combinations of robot positions the search reached before finding the answer. The last region needs 542 instructions, so it shows two per frame.

Regenerate with `cargo run --release --features viz -- viz 10`.
