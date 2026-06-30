# Changelog

## Unreleased

### Added

- Deterministic Rust workspace with `autonomy-core`, `autonomy-sim`,
  `autonomy-replay`, and `autonomy-cli`.
- Typed deterministic IDs, ticks, positions, quantities, errors, and
  fingerprints.
- Deterministic grid-world state, entities, worker actions, worker status, and
  pure reducer semantics.
- In-memory event logs, event envelopes, action events, replay, and replay
  verification.
- Objective, decision, task, assignment, and assigned-action causal lineage.
- Deterministic mining, failure/recovery, policy-gate, scheduled-mining, and
  proposal-adapter scenarios.
- Deterministic policy gates for direct worker actions.
- Minimal deterministic scheduler for existing mining/deposit assignments.
- Strict constrained proposal adapter boundary with accepted/rejected proposal
  events.
- Causal graph artifact exports.
- Run capsules with state summaries, event summaries, replay metadata, causal
  artifacts, notes, and fingerprints.
- Evidence verification reports.
- Scenario registry manifests and manifest validation.
- Operator reports in markdown and line-based formats.
- Bounded continuous deterministic run loop with `continuous-mining`.
- Deterministic delayed-command latency queue with `latency-manual-mining`.
- Deterministic telemetry/risk model with `risk-shift-mining`.
- Deterministic manual-vs-autonomy comparative run with
  `manual-vs-autonomy-risk`.
- Deterministic bounded proposal layer with `bounded-proposal-risk`.
- Deterministic demo report bundle with `latency-risk-demo`.
- Demo QA and narrative pack for screenshots, walkthroughs, and README/blog use.
- Deterministic Rust CLI commands for scenario execution and evidence export.
- Optional BEAM adapter with allowlisted Rust CLI process invocation.
- GitHub Actions CI quality gate for Rust, CLI, BEAM, and repository hygiene.
- V1 candidate and `v0.2.0` candidate release-prep materials.

### Release Candidates

- V1 candidate: deterministic kernel/evidence spine.
- `v0.2.0` candidate: deterministic latency/risk demo layer built on top of the
  kernel/evidence spine.

### Boundaries

- No live LLM/provider integration.
- No networking, HTTP, UI, dashboard, persistence system, release automation, or
  deployment.
- No NIFs, Rustler, FFI, distributed BEAM clustering, or production supervision.
- No cryptographic signing or tamper-resistance guarantee.
- No production-readiness claim for robotics or autonomy control.
- No tag has been created by this changelog.
