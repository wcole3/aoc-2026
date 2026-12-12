# Day 9: Peaceful PArlor

[Puzzle](https://adventofcode.com/2026/day/9)

## Approach

Grid solving with a queue walk

## Visualization

![Day 9 visualization](viz.gif)

Part 1 repairs the board using forced sides only. Grey traces were given, and brown tiles are damaged and not settled yet. The first pass sweeps down the board in reading order. Each later pass re-checks only the neighbours of tiles that changed. A tile flashes white when its last side is settled, then turns teal. The run pauses when nothing else is forced, with pockets of brown left all over the board.

Part 2 guesses its way through those pockets. The inset zooms in on the tile being guessed, and the white box shows where it is on the board. The first two guessed tiles show every shape tried and why each failed: a conflict with a neighbour, or a short loop that leaves other traces out. Gold tiles are guesses and purple tiles are the ones that follow from them. After that the guesses run in batches, stopping at each dead end to show in red the guesses being undone. Most dead ends undo only a few guesses, but the search gets stuck for a while near the bottom of the board.

The last scene walks the repaired loop once, coloured by distance from the start. It gets back to where it began after visiting every trace, which is what part 2 asks for.

Regenerate with `cargo run --release --features viz -- viz 9`.
