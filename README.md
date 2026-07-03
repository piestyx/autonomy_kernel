# Autonomy Kernel

Autonomy Kernel is a deterministic control-substrate prototype for AI-operated
distributed systems.

It demonstrates how high-level intent can be decomposed into bounded,
traceable, semi-autonomous execution while preserving replayability,
auditability, failure isolation, and constraint enforcement.

## What This Is

Autonomy Kernel demonstrates the deterministic evidence spine for bounded
semi-autonomous execution:

- proposals are parsed and validated before they become kernel work;
- objectives, decisions, tasks, assignments, scheduler outputs, policy decisions,
  actions, failures, recoveries, and rejections are recorded as events;
- world state changes flow through reducer semantics;
- replay reconstructs final state from the initial state plus the event stream;
- derived artifacts make recorded execution inspectable.

The current implementation is a prototype over a deterministic grid-world
simulation. It is not a production robotics system, a general agent framework, a
distributed runtime, or a live LLM integration.

## Core Principle

```text
LLMs may propose.
The kernel decides.
Workers execute.
Events prove what happened.
```

Reasoning and execution are separate concerns. A model, operator, deterministic
rule, or future planner may propose work, but state changes must flow through the
kernel and be represented by events.

## Capabilities

The repository currently includes:

- deterministic Rust primitives for IDs, ticks, positions, quantities, errors,
  and fingerprints;
- a deterministic grid-world state model and pure reducer;
- in-memory append-only event logs and replay verification;
- causal lineage for objectives, decisions, tasks, assignments, and assigned
  worker actions;
- deterministic local worker failure and recovery semantics;
- policy-gated worker action execution;
- a constrained local proposal adapter boundary with no live model calls;
- a minimal deterministic scheduler for existing mining and deposit assignments;
- deterministic causal graph artifacts;
- deterministic run capsules with equivalence fingerprints;
- non-mutating evidence verification reports;
- deterministic scenario registry manifests;
- deterministic operator reports;
- deterministic demo report bundles;
- deterministic mission goals, task phases, task recovery semantics, and bounded
  controller decisions for local autonomy prototypes;
- a deterministic controller execution harness that routes bounded controller
  decisions through risk, policy, reducer, and event recording paths;
- a shared deterministic mission execution loop, capability/dependency gates,
  static plan-template candidates, mission outcomes, and negative mission
  scenarios for bounded control-path regression;
- world-owned stable worker capability facts while transient availability, risk,
  telemetry, and adapter health remain contextual inputs;
- a deterministic worker adapter contract spike, inert adapter evidence events,
  a tiny in-process worker contract simulation harness, and explicit
  adapter-result conversion through kernel authority without real worker IO;
- deterministic read-only `MissionSnapshot` facts and snapshot-driven scripted
  advisory proposals for future local intelligence/proposal inputs;
- a bounded deterministic continuous run loop with `continuous-mining`;
- a deterministic delayed-command latency run with `latency-manual-mining`;
- a deterministic telemetry/risk run with `risk-shift-mining`;
- a deterministic comparative run with `manual-vs-autonomy-risk`;
- a deterministic bounded proposal run with `bounded-proposal-risk`;
- a deterministic multi-worker/multi-asset run with `multi-worker-mining`;
- a Rust CLI boundary for scenario execution and evidence export;
- an optional BEAM adapter that supervises and invokes the Rust CLI through an
  allowlisted process boundary;
- a GitHub Actions CI workflow intended to check Rust, BEAM, CLI smoke commands,
  and repository hygiene on push and pull request.

## Supported Scenarios

The known deterministic scenarios are:

- `mining-bootstrap`: records objective, decision, task, assignment, worker
  action, event, state change, and replay linkage.
- `worker-failure`: records local worker failure, rejected disabled-worker
  action, explicit repair, resumed work, and replay linkage.
- `policy-gate`: records policy rejection before reducer execution, then records
  corrected bounded action execution and replay linkage.
- `scheduled-mining`: records scheduler output for existing tasks and
  assignments, policy-gated execution, and replay linkage.
- `proposal-adapter`: records rejected and accepted constrained proposal input,
  converts the accepted proposal into lifecycle records, then executes through
  scheduler and policy gates.

## Quick Start

From the repository root:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Run BEAM adapter checks if Elixir tooling is available:

```bash
cd adapters/beam
mix format --check-formatted
mix test
```

## CLI Examples

List scenarios:

```bash
cargo run -q -p autonomy-cli -- list-scenarios
```

List all supported runs from one catalog:

```bash
cargo run -q -p autonomy-cli -- list-runs
```

Run a known scenario:

```bash
cargo run -q -p autonomy-cli -- run-scenario scheduled-mining
```

Export evidence:

```bash
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining text
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining lines
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- show-scenario scheduled-mining
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
cargo run -q -p autonomy-cli -- operator-report scheduled-mining markdown
cargo run -q -p autonomy-cli -- list-continuous-runs
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
cargo run -q -p autonomy-cli -- list-latency-runs
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
cargo run -q -p autonomy-cli -- list-risk-runs
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
cargo run -q -p autonomy-cli -- list-comparative-runs
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3
cargo run -q -p autonomy-cli -- run-comparative multi-risk-mission 14 3
cargo run -q -p autonomy-cli -- run-comparative terminal-blocked-mission 10 3
cargo run -q -p autonomy-cli -- list-proposal-runs
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
cargo run -q -p autonomy-cli -- list-multi-asset-runs
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
cargo run -q -p autonomy-cli -- list-demo-reports
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

The examples use `cargo run -q` so captured stdout contains only CLI output.
The demo narrative pack in `docs/demos/demo-script.md`, `docs/demos/demo-walkthrough.md`,
and `docs/demos/demo-commands.md` gives a conservative presentation path for the
latency/risk demo.
The control milestone review in `docs/release/control-readiness-review.md` summarizes
current control capability, evidence, limitations, and next engineering risks.
The `docs/release/v0.3-tag-checklist.md` file records the mission-aware deterministic
local control prototype checklist for a human-managed `v0.3.0` tag candidate.
The `docs/release/v0.4-tag-checklist.md` file records the control-path hardening
checklist after mission-loop, risk-window, template, outcome, negative-scenario,
worker-adapter-contract, and CI-control-smoke work.
The `docs/release/v0.5-tag-checklist.md` file records the adapter-prep and
local-intelligence-input boundary checklist after stable capability ownership,
adapter evidence, in-process adapter simulation, adapter-result conversion,
MissionSnapshot, and scripted advisory proposal work.

## Evidence Artifacts

Autonomy Kernel provides several derived evidence formats:

- **Causal artifacts**: compact graph exports derived from event streams.
- **Run capsules**: deterministic proof bundles containing scenario metadata,
  state summaries, event summaries, replay verification, causal artifact output,
  notes, and fingerprints.
- **Fingerprints**: dependency-free FNV-1a fingerprints over canonical line
  exports. They are deterministic equivalence aids, not cryptographic
  signatures.
- **Verification reports**: non-mutating checks over replay results, event
  structure, lifecycle references, boundary structure, artifacts, capsules, and
  fingerprints.
- **Operator reports**: concise markdown or line-based summaries for human
  inspection, demos, and release review.
- **Continuous run results**: bounded multi-step deterministic runs with replay
  verification and capsule fingerprints.
- **Latency run results**: bounded deterministic delayed-command runs with
  tick-based eligibility, replay verification, and capsule fingerprints.
- **Risk run results**: bounded deterministic telemetry/risk runs where changing
  tick-based conditions can block an action before reducer mutation.
- **Comparative run results**: paired deterministic branch summaries comparing
  delayed manual control with bounded local autonomy under the same risk shift.
- **Proposal run results**: deterministic scripted suggestion summaries showing
  advisory stop/wait/action proposals under kernel authority.
- **Multi-asset run results**: deterministic scripted summaries for two-worker,
  multi-resource execution with replay verification and capsule fingerprints.
- **Demo reports**: concise side-by-side summaries for demos and README snippets,
  derived from existing comparative and proposal evidence.

Artifacts and reports are exported to stdout by default. The current repository
does not implement a persistence system.

## Optional BEAM Adapter

The optional BEAM adapter under `adapters/beam` is a supervision-boundary
experiment. It can supervise a scenario worker and invoke the Rust CLI for
allowlisted scenario and artifact requests using argument-list process calls.

Rust remains authoritative for world state, reducer semantics, policy gates,
scheduler output, proposal validation, replay, event semantics, artifacts,
capsules, verification, and reports.

The BEAM adapter does not use NIFs, Rustler, FFI, HTTP, networking, shell
strings, or distributed BEAM clustering.

## CI Quality Gate

The repository includes `.github/workflows/ci.yml`, intended to run on push and
pull request. It checks:

- Rust formatting, tests, and clippy with warnings denied;
- a named control invariant regression smoke and flagship comparative mission
  smokes;
- deterministic CLI smoke commands;
- Elixir formatting and BEAM adapter tests;
- diff whitespace;
- banned private project-name references.

The workflow is a quality gate only. It does not publish packages, deploy
services, upload coverage, create tags, or release artifacts. A remote CI pass is
not claimed until GitHub Actions has actually run.

## Claims and Limitations

V1 deliberately does not claim:

- production readiness;
- real robot operation;
- real distributed control;
- live LLM or provider integration;
- broad natural-language understanding;
- a general planner or scheduler;
- networking, persistence, UI, dashboard, or interactive operator console;
- production BEAM supervision or distributed BEAM runtime;
- cryptographic proof, signing, tamper resistance, or security certification.

Current limitations:

- the world model is a toy deterministic grid-world;
- the scheduler is minimal and domain-specific;
- the continuous run driver is deterministic and scripted;
- the multi-worker and mission-control runs are deterministic and bounded; they
  do not implement general planning, optimization, or swarm intelligence;
- the latency model is deterministic ticks only, with no real-time delay,
  networking, or operator transport;
- bounded proposal sources are deterministic and scripted, not live intelligence;
- proposal parsing is strict structured text, not natural-language planning;
- policy validation is limited to current direct worker actions;
- mission-control decisions still route through risk, policy, reducer, event,
  and replay paths;
- stable worker capabilities are world-owned facts, but transient
  availability, risk, telemetry, and adapter health remain contextual inputs;
- worker adapter contract data, adapter evidence events, in-process simulated
  adapter results, and snapshot-driven scripted proposals are inert unless
  explicitly converted and routed through existing kernel authority paths;
- the worker adapter contract and simulation harness do not implement real
  worker IO, networking, hardware, or external process integration;
- event logs and capsules are in-memory/stdout workflows unless future work adds
  persistence;
- fingerprints are equivalence aids only.

## Repository Layout

```text
crates/
  autonomy-core/      shared deterministic primitives
  autonomy-sim/       grid-world state, reducer, policies, proposals, scheduler
  autonomy-replay/    event logs, replay, artifacts, capsules, verification
  autonomy-cli/       deterministic CLI boundary
adapters/
  beam/               optional BEAM supervision adapter
docs/                 
  architecture/       public architecture docs
  cli/                cli docs
  demos/              demos docs
  evidence/           evidence docs
  release/            release docs
  runs/               run docs
scenarios/            scenario documentation
```

## Status

This repository currently has five release-prep tracks:

- V1 candidate: the deterministic kernel/evidence spine, tracked in
  `docs/release/v1-tag-checklist.md`;
- `v0.2.0` candidate: the deterministic latency/risk demo layer, tracked in
  `docs/release/v0.2-tag-checklist.md`;
- `v0.3.0` candidate: the mission-aware local control layer, tracked in
  `docs/release/v0.3-tag-checklist.md`;
- `v0.4.0` candidate: the post-v0.3 control-path hardening layer, tracked in
  `docs/release/v0.4-tag-checklist.md`;
- `v0.5.0` candidate: the adapter-prep and local-intelligence-input boundary
  layer, tracked in `docs/release/v0.5-tag-checklist.md`.

No tag is created by the repository contents alone. Tag creation remains a human
operator step.

General planners, live LLM calls, persistence, UI, distributed runtimes,
production integrations, and release automation have not started.
