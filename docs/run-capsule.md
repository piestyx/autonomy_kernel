# Run Capsules

WP13 adds deterministic run capsules for known Autonomy Kernel scenarios.

A run capsule is an inspectable proof bundle for one scenario execution. It packages compact scenario evidence into deterministic text without changing execution semantics.

## Purpose

Run capsules make a scenario run easier to review as one artifact. They combine:

- Scenario metadata.
- Initial state summary.
- Final state summary.
- Event stream summary.
- Replay verification result.
- Causal artifact export.
- Execution notes.

The event log remains the source of truth. Replay remains the state reconstruction mechanism. The capsule is a derived evidence bundle, not an execution mechanism.

## Construction

Capsules are generated from existing scenario runners. The construction path:

1. Runs a known deterministic scenario.
2. Verifies replay from the scenario initial state and event stream.
3. Builds the existing causal artifact export.
4. Summarizes initial and final world state.
5. Summarizes event categories.
6. Returns deterministic text output.

Capsule generation does not write files by default and does not mutate world state.

## State Summary

The state summary is intentionally compact. It includes:

- Tick.
- Worker count.
- Active worker count.
- Disabled worker count.
- Resource node count.
- Storage count.
- Total stored iron.
- Total remaining iron in resource nodes.

It does not include full world-state debug dumps.

## Event Summary

The event summary includes:

- Total event count.
- First and last event IDs.
- Applied action count.
- Reducer-rejected action count.
- Policy rejection count.
- Proposal rejection count.
- Failure event count.
- Recovery event count.

The summary preserves the event stream as the source of truth while giving reviewers a compact index of what happened.

## Export Formats

The CLI supports two deterministic formats:

```bash
cargo run -p autonomy-cli -- export-capsule scheduled-mining text
cargo run -p autonomy-cli -- export-capsule scheduled-mining lines
```

The `text` format is intended for human review. The `lines` format is a stable line-based format intended for simple tools.

Both formats avoid:

- Wall-clock timestamps.
- Random IDs.
- Machine-specific absolute paths.
- Filesystem writes by default.

## Boundaries

Run capsules do not:

- Persist event logs or artifacts to disk by default.
- Add database storage.
- Add state hashing or cryptographic proofs.
- Add networking, HTTP, async runtime, UI, or live model calls.
- Change replay semantics.
- Change scheduler, policy, proposal, or reducer behavior.
- Replace causal graph artifacts.

## Current Limitations

Capsules currently support the known deterministic scenarios:

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`

The summaries are deliberately small and may expand later as the event model stabilizes.
