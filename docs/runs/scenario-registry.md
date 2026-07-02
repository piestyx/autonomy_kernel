# Scenario Registry

WP16 adds a deterministic scenario registry and manifest model.
WP29 adds a separate unified run catalog that covers non-scenario run families
as well.

The registry is the single source of truth for known scenario metadata. It formalizes which
scenarios are supported, what each scenario is intended to prove, which CLI commands apply, and
which high-level outcomes are expected.

## Purpose

Scenario manifests make scenario evidence reviewable without changing execution semantics. They
record:

- Scenario name and title.
- Scenario category.
- Purpose.
- Supported CLI commands.
- Expected replay verification result.
- Expected objective satisfaction result.
- Expected event count.
- Expected final tick.
- Expected run capsule fingerprint.
- Acceptance criteria.

The registry is metadata. It does not execute scenarios by itself and does not replace scenario
runners, replay, verification, or run capsules.

The registry remains fixed-scenario-specific. Continuous, latency, risk,
comparative, proposal, and demo-report surfaces are catalogued separately in the
unified run catalog.

## Supported Scenarios

The registry currently covers:

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`

The order is deterministic and is used by the CLI scenario listing.

## Manifest Validation

Manifest validation runs existing scenario evidence paths and compares the observed result with the
manifest expectations. It checks:

- Event count.
- Final tick.
- Replay verification result.
- Objective satisfaction.
- Run capsule fingerprint.
- Evidence verification result.

Validation is deterministic and non-mutating. It does not write files and does not add new replay
or execution semantics.

## CLI Usage

Show a manifest:

```bash
cargo run -p autonomy-cli -- show-scenario scheduled-mining
```

Validate a manifest:

```bash
cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

The existing scenario list is backed by the registry:

```bash
cargo run -p autonomy-cli -- list-scenarios
```

For unified discovery across all run families, use:

```bash
cargo run -q -p autonomy-cli -- list-runs
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
```

## Fingerprints

Manifest capsule fingerprints are expected values for the current canonical run capsule format. If
a scenario or canonical export format intentionally changes, the manifest fingerprint should be
updated in the same change.

Fingerprints are deterministic equivalence aids only. They are not cryptographic signatures and do
not prove tamper resistance.

## Boundaries

The scenario registry does not:

- Change scenario behavior.
- Change replay, scheduler, policy, proposal, reducer, verifier, or BEAM semantics.
- Persist manifests or evidence to files by default.
- Add timestamps, networking, UI, async runtime, live model calls, NIFs, FFI, or new dependencies.
- Validate arbitrary externally supplied scenario definitions.

The registry prepares known scenarios for CI checks, operator reports, and release review without
creating a new execution layer.

## Operator Reports

WP17 uses scenario manifests as the metadata source for operator reports. The report includes the
manifest title, category, purpose, expected acceptance criteria, and the result of manifest
validation. It does not modify registry entries or treat manifests as executable scenario
definitions.

Generate a report from a registered scenario:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining markdown
```

For V1 tag preparation, the registry provides expected event counts, final ticks, replay results,
objective satisfaction flags, and capsule fingerprints used by manifest validation.
