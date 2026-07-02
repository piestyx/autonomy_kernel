# Operator Reports

WP17 adds deterministic operator reports for known scenario evidence.

An operator report is a concise markdown summary derived from existing scenario evidence. It is
intended for human inspection, demonstrations, README examples, and release review. It is not a UI,
dashboard, persistence layer, or new execution mechanism.

## Purpose

Operator reports bring the main proof surfaces together in one readable view:

- Scenario manifest metadata.
- Scenario run summary.
- Replay verification result.
- Manifest validation result.
- Evidence verification result.
- Run capsule fingerprint.
- Compact state summary.
- Compact event summary.
- Causal chain summary.
- Notable boundary events.
- Scenario acceptance criteria.

The full event stream, causal graph artifact, run capsule, and verifier output remain separate
proof artifacts. The report summarizes them; it does not replace them.

## Construction

Report generation uses existing deterministic APIs:

1. Reads the scenario manifest from the registry.
2. Runs the known deterministic scenario through existing scenario runners.
3. Builds the existing run capsule.
4. Runs manifest validation.
5. Runs evidence verification.
6. Extracts notable events from the event stream in event ID order.
7. Exports markdown or deterministic line-based text.

Generation does not append events, mutate world state, write files, include timestamps, or include
machine-specific paths.

## Notable Events

The notable event list is intentionally compact. It includes boundary events that are useful for a
human operator:

- Scheduler decisions.
- Policy rejections.
- Proposal accepted and rejected events.
- Telemetry updates and risk-blocked actions where those events are present.
- Failure and recovery lifecycle events.
- Reducer action rejections.
- Applied actions and resulting ticks.

Lifecycle setup events are summarized in the causal summary rather than repeated in full.

## CLI Usage

Generate markdown:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining markdown
```

Generate line-based output:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining lines
```

The format argument is optional. Without it, the CLI emits markdown:

```bash
cargo run -p autonomy-cli -- operator-report scheduled-mining
```

## Boundaries

Operator reports do not:

- Change execution, replay, scheduler, policy, proposal, verifier, registry, or BEAM semantics.
- Persist reports to files by default.
- Add timestamps, wall-clock metadata, or absolute paths.
- Add networking, HTTP, async runtime, UI/TUI, live model calls, NIFs, FFI, or new dependencies.
- Claim cryptographic integrity or tamper resistance.

Reports are derived summaries only. Replay remains the state reconstruction mechanism, run capsules
remain compact proof bundles, and causal graph artifacts remain the full causal export.

## Current Limitations

Reports currently support the known deterministic scenarios:

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`

The markdown format is deliberately concise. More detailed event or graph inspection should use
`export-capsule`, `export-artifact`, and `verify-scenario`.

Operator reports are suitable for fixed-scenario review and demos, but they are
not persisted by default and are not a dashboard or operational control surface.

Non-fixed runs currently expose deterministic CLI summaries, capsule
fingerprints, comparative branch summaries, and selected demo reports. They do
not have a dedicated `operator-report` command; fixed scenario reports remain
the operator-report surface, while mission-control evidence is surfaced through
comparative runs, the latency-critical evidence bundle, and regression tests.
