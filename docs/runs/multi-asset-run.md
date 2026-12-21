# Two miners, one store

```bash
cargo run -q -p autonomy-cli -- list-multi-asset-runs
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 2
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
```

Worker 1 mines node 1 and worker 2 mines node 2. After two steps each
has ten iron. The shared store is still empty. Two deposits bring it to
20 at tick 4.

The order is fixed. Each successful action advances the grid-world clock
by one tick, so the two miners take turns. Each action carries its
assignment ID. That lets you trace both loads through the same event
stream even though they end up in the same place.

The longer run records 19 events, checks replay and reports a
[capsule fingerprint](../evidence/fingerprinting.md).
