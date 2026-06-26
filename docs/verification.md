# Verification

WP15 adds a deterministic verification layer for known scenario evidence.

Verification is an audit step over existing evidence. It does not mutate world state, append
events, change replay semantics, write files by default, or add new execution paths.

## Purpose

Verification checks whether a known scenario run is internally consistent across:

- Replay result.
- Event stream structure.
- Lifecycle and assignment references.
- Scheduler, policy, and proposal boundary structure.
- Causal artifact metadata.
- Run capsule summaries.
- Run capsule fingerprints.
- Scenario manifest expectations.
- Operator report inputs.

Replay remains the authoritative state reconstruction mechanism. Verification checks whether the
derived evidence around that replay still agrees with itself.

## What It Checks

The current report includes deterministic checks for:

- `ReplayVerified`
- `EventIdsStrictlyMonotonic`
- `EventTicksConsistent`
- `LifecycleReferencesValid`
- `AssignmentReferencesValid`
- `SchedulerBoundaryValid`
- `PolicyBoundaryValid`
- `ProposalBoundaryValid`
- `CausalArtifactConsistent`
- `CapsuleSummariesValid`
- `CapsuleFingerprintsValid`

Failures are reported as structured deterministic categories rather than free-form logs.

## Boundaries

Verification does not:

- Re-run scheduling or proposal parsing as execution logic.
- Replace replay.
- Prove authenticity or tamper resistance.
- Add cryptographic signing.
- Add timestamps, machine-specific paths, or persistence by default.
- Add networking, UI, async runtime, or live model calls.

Fingerprint checks remain equivalence checks only. They are not security guarantees.

## Scenario Manifests

WP16 adds scenario manifest validation on top of evidence verification. Manifest validation compares
the real scenario run and capsule fingerprint against the registry's expected values. It also
requires evidence verification to pass.

Manifest validation does not change verifier semantics. It is a separate consistency check for
known scenario metadata.

## Operator Reports

WP17 adds operator reports on top of verification, manifests, and run capsules. Reports include the
evidence verification result and manifest validation result, but they do not change verifier
semantics. They are deterministic summaries for human review.

## CLI Usage

Verify a known scenario:

```bash
cargo run -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -p autonomy-cli -- verify-scenario proposal-adapter
```

Validate a known scenario manifest:

```bash
cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

Generate a report that includes verification status:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining markdown
```

The CLI returns deterministic text with scenario name, verification status, check count, failure
count, replay result, capsule fingerprint, and per-check status lines.

## Current Limitations

The verifier is intentionally conservative:

- It checks only references that are explicit in recorded event payloads.
- Boundary validation relies on deterministic event ordering, not hidden runtime state.
- Policy re-evaluation is limited to what the recorded evidence makes observable.
- It is designed for known deterministic scenarios, not arbitrary imported event logs.
- It supports V1 release review, but it is not a cryptographic audit or production safety
  certification mechanism.
