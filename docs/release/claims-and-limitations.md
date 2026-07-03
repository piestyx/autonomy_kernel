# Claims and Limitations

This document records the intended public posture for the current deterministic
prototype and milestone candidates.

## Accurate Claims

It is accurate to describe the current repository as:

- a deterministic control-substrate prototype;
- a deterministic grid-world proving environment;
- an event-sourced execution trace prototype;
- a replayable scenario evidence system;
- a Rust kernel with explicit reducer, policy, scheduler, proposal, replay, and
  artifact boundaries;
- a mission-aware deterministic local control prototype with bounded mission
  goals, task execution state, allocation, controller decisions, recovery,
  phases, capabilities, dependencies, templates, risk windows, outcomes, and
  control regression tests;
- a small set of deterministic positive, degraded, and negative mission runs
  that exercise mission-loop, risk-window, recovery, and outcome paths;
- world-owned stable worker capability declarations, with transient
  availability, risk, telemetry, and adapter health remaining contextual inputs;
- a deterministic worker adapter contract spike with inert adapter evidence,
  deterministic in-process simulation, and explicit adapter-result conversion
  through kernel authority, without implementing real worker IO;
- a deterministic read-only mission snapshot shape and snapshot-driven scripted
  advisory proposals for future local intelligence/proposal inputs;
- a repository with deterministic run capsules, fingerprints, verification
  reports, scenario manifests, operator reports, a Rust CLI, an optional BEAM
  adapter, and CI quality gate with a named control invariant smoke.

## Explicit Limitations

The current repository does not implement:

- real robot control;
- real distributed control;
- networking or HTTP;
- database or file-backed persistence;
- live LLM/provider calls;
- broad natural-language planning;
- a general planner, optimizer, or learned scheduling system;
- production BEAM supervision;
- real worker adapter IO, hardware control, or external worker process
  integration;
- distributed BEAM clustering;
- NIFs, Rustler, or FFI;
- graph viewer, dashboard, UI, or TUI;
- release, deployment, publishing, or Docker automation;
- cryptographic signing, tamper resistance, or security certification.

## Evidence Limits

Replay verifies deterministic reconstruction from initial state plus events.
Verification reports check internal consistency of known scenario evidence.
Fingerprints compare canonical deterministic exports.

These mechanisms are useful for equivalence and auditability, but they are not
cryptographic proofs and do not provide tamper resistance.

## Scenario Limits

The current scenarios and runs are deterministic flows over a toy grid-world.
They prove the current kernel spine and bounded mission-control behavior, not
real-world operational readiness.

The scheduler is minimal and domain-specific. The proposal adapter parses strict
structured text and does not perform natural-language understanding. Policy
validation is limited to the current direct worker action model.

Mission-control behavior is bounded and scripted. The controller and replanning
layers emit deterministic decisions that still route through risk, policy,
reducer, event, and replay paths. Static plan templates generate candidate work
only; they are not a general planner. Worker adapter contract data, adapter
evidence events, simulated adapter results, mission snapshots, and
snapshot-driven scripted proposals are inert unless future work explicitly
routes derived actions through the existing kernel authority path.
