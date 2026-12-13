# Day 12: Unfathomable Workshop

[Puzzle](https://adventofcode.com/2026/day/12)

## Approach

Expanding the map cell by cell is impossible. After eight expansions the real input is 19^10 cells on each side. The solver works on rooms instead.

1. **Leaves.** A mundane room has one opening on each edge, at its centre. Only those four doorways connect it to the rest of the map. A breadth-first search inside the room gives a 4x4 table of doorway-to-doorway distances. There are 36 room types, so there are 36 tables.

2. **Blocks.** A recursive room is a grid of N x N smaller rooms. Each child contributes its table. Neighbouring children join at their facing doorways with a step of 1. Dijkstra from each of the block's four edge-centre doorways gives the block's own 4x4 table. This step is `compose` in `mod.rs`.

3. **Levels.** Start from the leaf tables and apply step 2 once per expansion, plus once more for the root. Each pass builds every type's table from the previous pass. The root is `T`, so the answer is the root's west-to-east entry after `8 + 1` passes. The work is about 36 x 4 Dijkstra runs over 4 x 19^2 nodes per pass, so it is instant.

**Assumption.** The method only considers routes that cross each block edge at its centre doorway and enter each block once. The optimum appears to follow this rule. In the example, the path from the BFS check crosses every block edge at its centre, and every block is entered once. This was checked for the example up to 3 expansions and for the real input at 0 and 1 expansions. It is not proven. Every route the method builds is a real route on the expanded map, so if the assumption fails the answer will be too high, not too low.

**Checks.**

- The example gives 19472200 for eight expansions, the puzzle's stated answer.
- The example matches a full breadth-first search at 0, 1, 2 and 3 expansions (40, 222, 1168, 6006). The tests cover 0 to 2 of these.
- The real input matches a full breadth-first search at 0 and 1 expansions (1228 and 36826). The eight-expansion answer has no independent check.

Part 2 is not solved. The pasted puzzle text covers part 1 only.

## Visualization

![Day 12 visualization](viz.gif)

The first scene floods all 36 mundane rooms from each door in turn. The teal lines are the shortest walks between doors. Some doors turn out not to connect at all, and two rooms with the same pattern differ only in their distances. So each room is then redrawn as a piece of pipe that joins the doors that connect.

The second scene joins rooms into a block of 19 x 19, small enough to draw cell by cell. Blue is the search, which jumps from door to door using the distances already measured. Gold is the shortest route between the two doors that the final answer uses.

The last scene zooms out from that block to the whole workshop. Each level is 19 times wider than the one before, and each square in it is a whole block from the previous level. The white box marks the block that filled the screen one level earlier. Gold is the part of the final route that crosses what is on screen. By level 9 the map is 6,131,066,257,801 cells wide and the route across it is the answer.

In the real input, a block always connects the same doors as the mundane room with the same name. The shortest route through a block also visits the same squares at every level, and only the distances grow.

There is no scene for part 2.

Regenerate with `cargo run --release --features viz -- viz 12`.
