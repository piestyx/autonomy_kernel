# Why did the miner stop?

```bash
cargo run -q -p autonomy-cli -- list-risk-runs
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
```

The miner deposits one batch, then stops at tick 2. Why does the report
show one risk block and zero telemetry updates?

This run uses a timed restriction on that worker mining that node.
The window opens at tick 2 and ends just before tick 4. The first two
actions succeed. The third assessment blocks the dig before the reducer
gets a request. The run ends there with the stockpile short.

The [risk checks](../../crates/autonomy-replay/src/risk.rs) also handle
changes in terrain and power. Readings due on the same tick are applied
in input order.

| Reading | Caution | Block | Actions affected |
| --- | --- | --- | --- |
| Terrain | Degraded | Unsafe | Mining |
| Power margin | Low | Critical | Moving and mining |

The log distinguishes a reading (`TelemetryUpdated`), a judgement
(`RiskAssessed`) and a refusal (`RiskBlockedAction`). Policy checks
configured limits and the reducer checks physical constraints such as
position and available stock. Knowing which check stopped the work
helps decide whether a different order could have made any difference.
