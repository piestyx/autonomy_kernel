# When the adviser suggests stopping

```bash
cargo run -q -p autonomy-cli -- list-proposal-runs
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

The worker mines a batch and deposits it. At tick 2 the terrain becomes
unsafe. The third suggestion is `Stop`. All three suggestions are accepted
and the stockpile is still short.

The [scripted adviser](../../crates/autonomy-replay/src/bounded_proposal.rs)
receives the current tick, telemetry, assessed risk, objective status and
an optional next action. It suggests stopping if the objective is met or
risk blocks the action. Otherwise it suggests the supplied action or waits
if there isn't one.

The kernel can refuse a proposed action before it reaches the reducer.
Here the adviser stops first, which explains `risk_blocks: 0` and
`stop_reason: proposal_avoided_risk`. Compare this with
[asking to dig after the ground becomes unsafe](telemetry-risk.md).
