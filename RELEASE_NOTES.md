# Release Notes

## v0.2.0 Candidate

This repository is prepared for a `v0.2.0` tag candidate once the checklist in
`docs/release/v0.2-tag-checklist.md` is completed by the human operator. No `v0.2.0`
tag is created by these notes.

### Summary

`v0.2.0` is the deterministic latency/risk demo milestone built on top of the
existing kernel and evidence spine. It keeps the same deterministic
grid-world-based substrate, replay model, evidence artifacts, CLI boundary, and
optional BEAM adapter, and adds a cleaner demonstration layer for explaining why
latency and changing conditions matter.

### Added Since The V1 Candidate

- bounded continuous deterministic run loop with `continuous-mining`;
- deterministic command latency model with `latency-manual-mining`;
- deterministic telemetry/risk model with `risk-shift-mining`;
- deterministic manual-vs-autonomy comparative run with
  `manual-vs-autonomy-risk`;
- deterministic bounded proposal layer with `bounded-proposal-risk`;
- deterministic demo report bundle with `latency-risk-demo`;
- demo QA and narrative pack for blog, README, and walkthrough use.

### Key Demo Command

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

This command produces the concise side-by-side markdown report for the current
latency/risk demonstration.

### Validation Before Tag

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
git diff --check
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
cd adapters/beam
mix format --check-formatted
mix test
```

Remote CI must still be observed on GitHub after pushing. These notes do not
claim a remote CI pass.

### Limitations

- toy deterministic grid-world only;
- no real robot operation;
- no real sensors or real network transport;
- no live LLM/provider calls or live AI planning;
- no persistence system;
- no dashboard or interactive UI;
- no cryptographic signing or tamper-proof audit;
- fingerprints remain deterministic equivalence aids only;
- latency is simulated as ticks, not wall-clock delay;
- local autonomy and bounded proposals are scripted deterministic control, not a
  general planner.

## V1 Candidate Baseline

The V1 candidate remains the deterministic kernel/evidence spine. It is tracked
through `docs/release/v1-tag-checklist.md` and represents the lower-level substrate on
which the `v0.2.0` demo layer is built.

### V1 Candidate Summary

Autonomy Kernel V1 demonstrates a deterministic evidence spine for bounded
semi-autonomous execution. The implementation uses a toy deterministic
grid-world to prove event-sourced execution traces, replay verification, causal
lineage, policy gates, scheduler boundaries, proposal handling, and derived
evidence artifacts.

### V1 Candidate Capabilities

- deterministic Rust core primitives;
- deterministic grid-world state and reducer semantics;
- append-only in-memory event logs;
- replay and replay verification;
- objective, decision, task, assignment, and action causal lineage;
- worker failure and local recovery events;
- policy-gated worker action execution;
- strict local proposal adapter boundary with no provider calls;
- minimal scheduler for existing mining/deposit assignments;
- causal graph artifacts;
- run capsules with deterministic fingerprints;
- evidence verification reports;
- scenario registry manifests;
- operator reports;
- deterministic Rust CLI boundary;
- optional BEAM adapter invoking the Rust CLI through an allowlisted process
  boundary;
- GitHub Actions CI quality gate.

### V1 Candidate Supported Fixed Scenarios

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`
