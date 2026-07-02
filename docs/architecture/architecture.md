# Architecture

Autonomy Kernel is a deterministic control-substrate prototype. Each layer has a
bounded responsibility, and execution authority narrows as work moves from
proposal toward state change.

```text
Proposal Text
    |
    v
Proposal Adapter
    |
    v
Objective / Decision / Task / Assignment
    |
    v
Scheduler
    |
    v
Policy Gate
    |
    v
Telemetry / Risk Gate
    |
    v
Reducer / World State
    |
    v
Event Log
    |
    +--> Replay Verification
    +--> Causal Artifact
    +--> Run Capsule
    +--> Fingerprints
    +--> Verification Report
    +--> Operator Report
    +--> Demo Report

Optional:
BEAM Adapter -> Rust CLI -> Kernel Scenarios / Evidence Artifacts

Continuous:
Continuous Driver -> Scheduler -> Policy Gate -> Reducer / Event Log

Latency:
Delayed Command Queue -> Policy Gate -> Reducer / Event Log

Risk:
Telemetry Updates -> Risk Gate -> Reducer / Event Log

Comparative:
Manual Delayed Branch + Local Autonomy Branch -> Replay / Capsule Summary

Bounded Proposal:
Scripted Local Proposer -> Risk / Policy Gate -> Reducer / Event Log

Multi-Asset:
Scripted Assignments -> Policy Gate -> Reducer / Event Log

Mission Control:
Mission Goal / Phase / Outcome
    -> Capability + Dependency Eligibility
    -> Static Template Candidates
    -> Allocation / Recovery / Replanning
    -> Controller Decision
    -> Harness
    -> Risk Gate
    -> Policy Gate
    -> Reducer / Event Log
```

## Authority Model

Rust owns deterministic kernel semantics:

- proposal parsing and validation;
- objective, decision, task, and assignment lifecycle records;
- scheduler output for existing assignments;
- policy validation;
- deterministic telemetry/risk assessment;
- deterministic comparative branch orchestration;
- deterministic bounded proposal suggestions;
- deterministic scripted multi-worker/multi-asset run orchestration;
- deterministic mission goals, task execution state, capability/dependency
  eligibility, plan template candidate generation, allocation, recovery,
  phase/outcome evaluation, bounded controller decisions, risk replanning, and
  controller harness execution;
- reducer and world-state transition rules;
- event recording;
- replay;
- causal artifacts, run capsules, fingerprints, verification reports, scenario
  manifests, operator reports, and demo reports.

The BEAM adapter supervises adapter-level processes only. It invokes the Rust CLI
for allowlisted requests and does not own state, policy, scheduler, proposal,
replay, artifact, capsule, verification, or report semantics.

The CLI is the current external process boundary. It produces deterministic
stdout for known scenarios and evidence exports. It is not a network service,
interactive UI, persistence system, or release mechanism.

## Proposal Boundary

The proposal adapter accepts a constrained line-based format. It parses proposal
text deterministically, validates references against the current world state, and
records proposal acceptance or rejection.

Rejected proposals do not mutate state, advance ticks, create lifecycle records,
emit scheduler output, or request worker actions.

Accepted proposals become kernel lifecycle records only through explicit
objective, decision, task, and assignment events. They do not execute actions
directly.

The bounded proposal layer is a separate scripted/local suggestion path. It can
suggest stop, wait, or bounded action proposals based on deterministic context
such as telemetry and risk. These suggestions are audit facts and do not execute
actions directly. Accepted action proposals still pass through risk, policy, and
reducer paths.

## Scheduler and Policy Boundary

The scheduler is minimal and grid-world-specific. It selects next worker actions
for existing mining and deposit assignments. It does not create objectives,
decisions, tasks, or assignments.

Scheduler output is an audit fact, not execution authority. Scheduled actions
must still pass through policy gates before reducer execution.

Policy rejection is distinct from reducer rejection:

- `PolicyRejected`: the kernel refused to attempt reducer execution.
- `ActionRejected`: reducer execution was attempted and state rules rejected it.

Telemetry/risk assessment is also distinct. `RiskBlockedAction` means the action
was blocked because current deterministic telemetry made it unsafe to attempt.
Risk blocking happens before reducer mutation and does not replace policy or
reducer validation.

## Mission Control Boundary

The mission-control layer is bounded and deterministic. Mission goals, phases,
outcomes, capability checks, dependency checks, static plan templates,
allocation, recovery, controller decisions, and replanning are pure decision or
classification surfaces until the controller execution harness converts an
actionable decision into an existing worker action.

The harness is not an execution authority. It routes any actionable controller
decision through the same risk, policy, reducer, event, and replay paths used by
other executable work. Risk blocking, policy rejection, and reducer rejection
remain distinct outcomes.

Static plan templates produce ordered candidate work only. They do not execute
actions, optimize plans, or bypass capability, dependency, risk, policy, or
reducer gates.

## Reducer and Event Log

World-state changes happen through reducer semantics. Successful actions advance
state deterministically and produce applied-action events. Failed reducer actions
leave state unchanged and are recorded as rejections.

Events are the authoritative evidence stream for reconstructing scenario
execution. Replay remains the state reconstruction mechanism.

## Evidence Layer

The evidence layer derives inspection artifacts from scenario runs and event
streams:

- replay verification checks final state reconstruction;
- causal artifacts expose a compact causal graph;
- run capsules package state summaries, event summaries, replay verification,
  causal artifact output, notes, and fingerprints;
- fingerprints compare canonical deterministic exports and are not
  cryptographic guarantees;
- verification reports check internal consistency of known scenario evidence;
- scenario manifests record expected outcomes and supported commands;
- operator reports summarize scenario evidence for human review.
- demo reports combine selected evidence summaries into concise side-by-side
  demonstration reports.

These outputs are derived evidence. They do not mutate state, append events, or
authorize execution.

## Optional BEAM Adapter

The optional BEAM adapter lives under `adapters/beam`. It demonstrates OTP
supervision at the adapter boundary and can invoke the Rust CLI through
allowlisted `System.cmd/3` argument-list calls.

The adapter does not use shell strings, NIFs, Rustler, FFI, HTTP, networking, or
distributed BEAM clustering. It does not duplicate Rust reducer, scheduler,
policy, proposal, replay, or artifact logic.

## Crate Layout

- `autonomy-core`: typed identifiers, ticks, positions, quantities, errors, and
  deterministic fingerprints.
- `autonomy-sim`: grid-world entities, worker status, reducer, policies,
  proposals, objectives, tasks, assignments, scheduler, mission goals, mission
  phases/outcomes, task recovery, capability/dependency eligibility, plan
  templates, allocation, bounded controller decisions, replanning, and scenario
  construction helpers.
- `autonomy-replay`: event logs, recording helpers, replay, artifacts, run
  capsules, verification, manifests, operator reports, continuous runs,
  delayed-command latency runs, telemetry/risk runs, comparative runs, bounded
  proposal runs, multi-asset runs, demo reports, risk windows, controller
  execution harness, mission execution loop, and scenario runners.
- `autonomy-cli`: deterministic process boundary for known scenario execution and
  evidence export.

## CI Quality Gate

The GitHub Actions workflow checks Rust formatting, Rust tests, clippy with
warnings denied, representative CLI smoke commands, BEAM formatting and tests,
diff whitespace, and banned private project-name references.

CI is project hygiene only. It does not deploy, publish, upload coverage, create
tags, or change runtime behavior.

## Current Limits

The current repository is intentionally narrow:

- toy deterministic grid-world only;
- no real robot control;
- no networking or HTTP;
- no persistence system;
- no live LLM/provider calls;
- no live intelligence layer, live LLM planning, or general planner;
- no production distributed runtime;
- no graph viewer or dashboard;
- no cryptographic signing or tamper-proof audit;
- no broad natural-language planning;
- no general scheduler, planner, optimizer, or learned constraint engine;
- no real-time latency model, stochastic environment, or competing-world
  simulation;
- no real sensor telemetry or stochastic risk model;
- no live intelligence layer; local autonomy in comparative runs is scripted
  bounded deterministic control.
- no dynamic multi-worker planner, swarm intelligence, or real asset
  coordination layer.
- no production mission execution, safety certification, persistence, UI, or
  networking.
