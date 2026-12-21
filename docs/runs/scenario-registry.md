# Fixed mining scenarios

```bash
cargo run -q -p autonomy-cli -- list-scenarios
cargo run -q -p autonomy-cli -- show-scenario scheduled-mining
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

| Scenario | What to look for |
| --- | --- |
| `mining-bootstrap` | Follow one load from the seam to the store. |
| `worker-failure` | Try to use a disabled worker, repair it and resume. |
| `policy-gate` | Ask for too much iron, then reduce the load. |
| `scheduled-mining` | See which action the scheduler picks for each assignment. |
| `proposal-adapter` | Compare a rejected proposal with one that becomes work. |

`show-scenario` reads the [registry](../../crates/autonomy-replay/src/scenario_registry.rs).
Each entry lists the purpose, commands, acceptance criteria and expected
results. Validation runs the scenario, checks [the evidence](../evidence/verification.md)
and compares the event count, final tick, replay, objective and capsule
fingerprint with those expectations.

For the wider grid-world catalogue, including comparisons and reports, use

```bash
cargo run -q -p autonomy-cli -- list-runs
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
```
