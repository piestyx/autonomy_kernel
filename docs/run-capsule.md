# Run Capsules

WP13 adds deterministic run capsules for known Autonomy Kernel scenarios.

WP15 adds deterministic evidence verification over those capsules and their source evidence.
WP16 adds scenario manifests that store the expected capsule fingerprint for each known scenario.
WP17 adds operator reports that include capsule fingerprints and compact capsule-derived summaries.
WP22 telemetry/risk runs can also build capsules from their deterministic event streams, including
telemetry and risk audit event labels.

A run capsule is an inspectable proof bundle for one scenario execution. It packages compact scenario evidence into deterministic text without changing execution semantics.

## Purpose

Run capsules make a scenario run easier to review as one artifact. They combine:

- Scenario metadata.
- Initial state summary.
- Final state summary.
- Event stream summary.
- Replay verification result.
- Causal artifact export.
- Deterministic fingerprints.
- Execution notes.

The event log remains the source of truth. Replay remains the state reconstruction mechanism. The capsule is a derived evidence bundle, not an execution mechanism.
The verifier is a further derived audit layer over the capsule and its source evidence. It does not replace replay or the capsule export.
Operator reports are another derived layer. They summarize capsule fields for human inspection but
do not replace the full capsule export.

## Construction

Capsules are generated from existing scenario runners. The construction path:

1. Runs a known deterministic scenario.
2. Verifies replay from the scenario initial state and event stream.
3. Builds the existing causal artifact export.
4. Summarizes initial and final world state.
5. Summarizes event categories.
6. Returns deterministic text output.

Capsule generation does not write files by default and does not mutate world state.

## Fingerprints

WP14 adds grouped fingerprints to each capsule:

- Initial state summary fingerprint.
- Final state summary fingerprint.
- Event stream fingerprint.
- Event summary fingerprint.
- Causal artifact fingerprint.
- Capsule fingerprint.

Fingerprints are computed from canonical line exports. The capsule fingerprint is computed from the line-based capsule export without the capsule fingerprint line itself, avoiding recursive self-inclusion.

Fingerprints are deterministic equivalence aids. They are not cryptographic signatures and do not prove tamper resistance.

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
Telemetry/risk events are represented in the canonical event stream and causal artifact sections
rather than added to the fixed scenario event summary schema.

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
- Cryptographic signing claims.

## Boundaries

Run capsules do not:

- Persist event logs or artifacts to disk by default.
- Add database storage.
- Add state hashing or cryptographic proofs.
- Add cryptographic signing or tamper-resistance guarantees.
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

Verification can be run through the CLI:

```bash
cargo run -p autonomy-cli -- verify-scenario scheduled-mining
```

Manifest validation compares the current capsule fingerprint with the expected registry value:

```bash
cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

Operator reports include the capsule fingerprint and compact state/event summaries:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining markdown
```

For V1 tag preparation, capsule fingerprints in the scenario registry should match the current
canonical capsule exports before the human operator creates a tag.

Continuous runs can also build capsules from their initial state, final state, and event stream.
These capsules are deterministic evidence for the bounded run, but they do not alter the fixed
scenario registry or its expected fingerprints.
