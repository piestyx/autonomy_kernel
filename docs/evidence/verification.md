# Checking a fixed scenario

```bash
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- verify-scenario proposal-adapter
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

Start with `verify-scenario`. Its eleven checks cover four questions.

- Can replay rebuild the final state from the initial world and the events?
- Do event IDs increase, do ticks agree and do the task and assignment
  references point to the right records?
- Do the recorded scheduler, policy and proposal decisions occur in the
  right order?
- Do the causal graph, capsule summaries and recalculated fingerprints agree?

A run can be internally consistent and still have changed. The separate
[manifest check](../runs/scenario-registry.md) compares it with the result
we expect for that scenario. For `scheduled-mining`, that includes 14 events,
a final tick of 2 and capsule fingerprint `fp:2561cf6285eb36bc`.

The verifier works from recorded fields. It cannot infer a missing sensor
reading or tell us whether the original policy was a good idea.
