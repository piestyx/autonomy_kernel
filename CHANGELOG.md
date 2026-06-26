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
- Continuous deterministic run loop with `continuous-mining`.
- Deterministic Rust CLI commands for scenario execution and evidence export.
- Optional BEAM adapter with allowlisted Rust CLI process invocation.
- GitHub Actions CI quality gate for Rust, CLI, BEAM, and repository hygiene.
- V1 candidate release notes and tag checklist.

### Boundaries

- No live LLM/provider integration.
- No networking, HTTP, UI, dashboard, persistence system, release automation, or
  deployment.
- No NIFs, Rustler, FFI, distributed BEAM clustering, or production supervision.
- No cryptographic signing or tamper-resistance guarantee.
- No V1 tag has been created by this changelog.
