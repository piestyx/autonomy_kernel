# Release Notes

## V1 Candidate

This repository is prepared for a V1 tag once the checklist in
`docs/v1-tag-checklist.md` is completed by the human operator. No V1 tag is
created by these notes.

### Summary

Autonomy Kernel V1 demonstrates a deterministic evidence spine for bounded
semi-autonomous execution. The implementation uses a toy deterministic
grid-world to prove event-sourced execution traces, replay verification, causal
lineage, policy gates, scheduler boundaries, proposal handling, and derived
evidence artifacts.

### Implemented Capabilities

- Deterministic Rust core primitives.
- Deterministic grid-world state and reducer semantics.
- Append-only in-memory event logs.
- Replay and replay verification.
- Objective, decision, task, assignment, and action causal lineage.
- Worker failure and local recovery events.
- Policy-gated worker action execution.
- Strict local proposal adapter boundary with no provider calls.
- Minimal scheduler for existing mining/deposit assignments.
- Causal graph artifacts.
- Run capsules with deterministic fingerprints.
- Evidence verification reports.
- Scenario registry manifests.
- Operator reports.
- Continuous deterministic run loop with `continuous-mining`.
- Deterministic Rust CLI boundary.
- Optional BEAM adapter invoking the Rust CLI through an allowlisted process
  boundary.
- GitHub Actions CI quality gate.

### Supported Scenarios

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`

### CLI Commands

```bash
cargo run -p autonomy-cli -- list-scenarios
cargo run -p autonomy-cli -- run-scenario scheduled-mining
cargo run -p autonomy-cli -- export-artifact scheduled-mining text
cargo run -p autonomy-cli -- export-capsule scheduled-mining lines
cargo run -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -p autonomy-cli -- show-scenario scheduled-mining
cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining
cargo run -p autonomy-cli -- operator-report scheduled-mining markdown
cargo run -p autonomy-cli -- list-continuous-runs
cargo run -p autonomy-cli -- run-continuous continuous-mining 10
```

Use `cargo run -q` to suppress Cargo wrapper output when capturing CLI stdout for
demos.

### Evidence Artifacts

V1 exports deterministic evidence to stdout:

- causal artifacts;
- run capsules;
- fingerprints over canonical line exports;
- verification reports;
- scenario manifest validation reports;
- operator reports.

These are derived artifacts. Replay remains the state reconstruction mechanism.

### Optional BEAM Adapter

The BEAM adapter is optional and adapter-level. It can supervise a scenario worker
and invoke the Rust CLI for allowlisted requests. Rust remains authoritative for
kernel state, event, replay, scheduler, policy, proposal, artifact, capsule,
verification, and report semantics.

The adapter does not use networking, shell strings, NIFs, Rustler, FFI, HTTP, or
distributed BEAM clustering.

### CI

The GitHub Actions workflow is intended to run on push and pull request. It
checks Rust formatting, tests, clippy with warnings denied, CLI smoke commands,
BEAM formatting, BEAM tests, diff whitespace, and banned private project-name
references.

Remote CI status must be observed on GitHub after pushing. These notes do not
claim a remote CI pass.

### Known Limitations

- Toy deterministic grid-world only.
- No real robot operation.
- No networking or HTTP.
- No persistence system.
- No live LLM or provider calls.
- No production distributed runtime.
- No graph viewer, dashboard, or interactive UI.
- No cryptographic signing or tamper-proof audit.
- Fingerprints are deterministic equivalence aids only.
- Scheduler is minimal and domain-specific.
- Continuous run driver is deterministic and scripted.
- No latency model or competing-world comparison is implemented yet.
- Proposal parsing is strict structured text, not natural-language
  understanding.
- Policy validation is limited to current direct worker actions.

### Validation Checklist

Before tagging V1, complete `docs/v1-tag-checklist.md`.
