# What changed during a run?

```bash
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining text
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining lines
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining lines
```

A capsule collects the starting state, finishing state, event counts, replay
result, causal graph, notes and [fingerprints](fingerprinting.md) for a run.
The commands write to standard output. The last one prints just the graph.

In `scheduled-mining`, iron in the ground falls from 100 to 90. The store
goes from zero to ten. There are 14 events and only two applied actions.
The graph shows where the rest came from, including the assignment,
the scheduler's choice and the policy check.

The state summaries count workers by status, resource nodes and stores.
The event summary separates policy and proposal rejections from actions
the reducer refused. It also counts failures and recoveries. Look in the
graph for telemetry and risk events where a run records them.

Replay uses the original world and ordered events. A capsule summarises
that run, so feeding capsule text back to the CLI won't restore a world.
Use [verification](verification.md) to check the underlying run.
