# The first ten units of iron

If you want to follow a single job all the way through the grid world,
I'd start here. Run these from the repository root.

```sh
cargo run -q -p autonomy-cli -- run-scenario mining-bootstrap
cargo run -q -p autonomy-cli -- export-artifact mining-bootstrap lines
```

The miner starts at `(0, 0)` with ten units of battery. There's 100 iron
at `(1, 0)` and an empty depot at `(0, 1)`. The job is to put at least
ten iron in the depot.

Follow assignment 1 in the second command's output. The miner walks to
the seam, takes ten iron, walks back to the starting square and deposits
the load. The seam has 90 left. The miner's hands are empty.

That took four ticks. Now have a look at [scheduled mining](../scheduled-mining/README.md).
Same starting positions, same delivery. Where did the other two ticks go?
