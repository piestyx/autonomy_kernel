# Autonomy Kernel

Autonomy Kernel is a deterministic control substrate for AI-operated distributed systems.

It allows high-level intent to be decomposed into bounded, traceable, semi-autonomous execution while preserving replayability, auditability, failure isolation, and constraint enforcement.

Status: initial Rust workspace with deterministic world-state, in-memory action event log, replay skeleton, causal objective/task lineage, fixed mining bootstrap scenario, deterministic local failure/recovery scenario, deterministic action policy gates, a minimal deterministic scheduler, deterministic causal graph artifacts, deterministic run capsules, deterministic equivalence fingerprints, a constrained proposal adapter boundary, an optional BEAM supervision adapter experiment, a deterministic Rust CLI boundary, a controlled BEAM-to-Rust CLI process boundary, deterministic evidence verification, deterministic scenario registry manifests, deterministic operator reports, and a GitHub Actions CI quality gate. Live model calls, general planning, persistence, distributed supervision, UI, and production integrations have not started.

## Project Purpose

Autonomy Kernel is intended to provide a controlled execution substrate between high-level intent and distributed worker action. Its purpose is to make semi-autonomous operation inspectable, replayable, and constrained by explicit state transitions rather than implicit model output.

The project is not an agent framework, robotics stack, or simulation game. It is a planned infrastructure layer for coordinating bounded work under deterministic control.

## Core Principle

LLMs may propose.  
The kernel decides.  
Workers execute.  
Events prove what happened.

Reasoning and execution are separate concerns. Proposals may originate from a planner, model, operator, or deterministic rule, but state changes must flow through the kernel and be represented by durable events.

The current proposal adapter is local and deterministic. It parses a constrained line-based input format into structured proposal data, validates references against the current world state, and records proposal acceptance or rejection. It does not call an LLM or any external provider.

The optional BEAM adapter is a supervision boundary experiment only. Rust remains the deterministic kernel and owns state, replay, scheduler, policy, reducer, proposal, event, and artifact semantics. The BEAM adapter can invoke the Rust CLI for allowlisted scenario and artifact requests through a controlled external process boundary; it does not use NIFs, FFI, HTTP, networking, or shell strings.

The Rust CLI provides deterministic commands for listing known scenarios, running known scenarios, exporting causal artifacts, and exporting run capsules. It is the external execution interface used by the optional BEAM adapter boundary.

## Problem Statement

Distributed autonomous systems need more than high-level goals and tool access. They need mechanisms that make execution bounded, observable, and recoverable when plans fail or constraints are violated.

Autonomy Kernel is designed around the premise that any system with semi-autonomous workers should be able to answer:

- What objective was accepted?
- Which constraints were applied?
- Why was a decision emitted?
- Which worker was authorized to act?
- What changed in system state?
- Can the outcome be replayed from recorded events?

## Architecture Summary

The planned architecture separates intent, validation, coordination, supervision, worker execution, and external state:

```text
Human Intent
-> Intent Planner
-> Constraint Validator
-> Coordination Kernel
-> Supervision Layer
-> Worker Runtime
-> World / External System
```

The coordination kernel is planned as the deterministic center of the system. Events are the source of truth. Workers receive bounded tasks and report structured outcomes. Constraint validation and supervision limit what may be attempted and how failures are handled.

## First Proving Environment

The first proving environment is a deterministic grid-world simulation. It exists to test kernel behavior, event design, replay, task assignment, worker failure handling, and constraint enforcement in a controlled setting.

The initial objective is to maintain a resource stockpile using a small set of worker roles and explicit constraints. The simulation is a proving environment, not the product.

The current scenarios are fixed deterministic flows:

- `mining-bootstrap` records objective, decision, task, assignment, worker action, event, state change, and replay linkage.
- `worker-failure` records local worker failure, rejected disabled-worker action, explicit repair, resumed work, and replay linkage.
- `policy-gate` records policy rejection before reducer execution, corrected bounded action execution, and replay linkage.
- `scheduled-mining` records scheduler output for existing tasks and assignments, policy-gated execution, and replay linkage.
- `proposal-adapter` records rejected and accepted constrained proposal inputs, converts the accepted proposal into kernel lifecycle records, then executes through scheduler and policy gates.

The first causal graph artifact export derives an inspectable decision chain from the scheduled-mining event stream. It is an export/proof structure only; replay remains the state reconstruction mechanism.

Run capsules package scenario metadata, state summaries, event summaries, replay verification, causal artifact output, and deterministic fingerprints into proof bundles. Fingerprints are equivalence aids derived from canonical line exports; they are not cryptographic signatures. Capsules are exported to stdout and are not persisted to files by default.

The current verifier is a non-mutating audit layer over known scenario evidence. It checks replay agreement, event structure, lineage references, scheduler/policy/proposal boundaries, causal artifact metadata, run capsule summaries, and run capsule fingerprints.

The scenario registry is a deterministic metadata layer for known scenarios. It records supported scenario names, purpose, category, CLI commands, expected outcomes, expected capsule fingerprints, and acceptance criteria.

Operator reports are concise markdown or line-based summaries derived from existing scenario manifests, run capsules, verification reports, state summaries, event summaries, and notable boundary events. They are reporting artifacts only and do not change execution semantics.

The repository includes a GitHub Actions CI workflow intended to check Rust formatting, Rust tests, clippy, CLI smoke commands, BEAM formatting, BEAM tests, diff whitespace, and banned private project-name references on push and pull request.

The `autonomy-cli` crate exposes deterministic scenario execution, artifact export, and run capsule export through a small command-line interface.
It also exposes deterministic scenario evidence verification and scenario manifest inspection for known scenarios.

## Design Goals

- Deterministic execution for comparable runs.
- Append-only event history suitable for causal inspection.
- Replay from event log and initial state.
- Deterministic proof artifacts derived from event streams.
- Deterministic run capsules for compact execution evidence.
- Deterministic fingerprints for comparing canonical state, event, artifact, and capsule exports.
- Deterministic verification reports for checking scenario evidence consistency.
- Deterministic scenario manifests for CI, operator reports, and release review.
- Deterministic operator reports for human inspection and demos.
- CI quality gates for Rust, BEAM, CLI smoke checks, and repository hygiene.
- Explicit constraints before worker action.
- Deterministic proposal validation before kernel lifecycle records are created.
- Bounded worker authority.
- Failure isolation and recoverable task state.
- Clear separation between proposal, decision, execution, and evidence.

## Non-Goals

- No live LLM or provider integration in the current implementation.
- No runtime clustering or distributed BEAM runtime in the current implementation.
- No realistic robotics physics in V1.
- No graphics-heavy user interface in V1.
- No graph viewer in the current implementation.
- No BEAM ownership of kernel state, replay, policy, scheduler, proposal, artifact, or event semantics.
- No networking, persistence, or interactive operator console in the CLI.
- No cryptographic signing or tamper-resistance claim for fingerprints.
- No claim that verification is cryptographic tamper-proofing or signing.
- No claim that scenario manifests are execution logic or external scenario loading.
- No claim that operator reports are a UI, dashboard, or execution mechanism.
- No claim that local validation proves remote GitHub Actions has passed.
- No uncontrolled worker tool execution.
- No claim that the system is production-ready or generally safe.

## Repository Status

This repository currently contains the initial public documentation, Rust workspace, deterministic core primitives, minimal grid-world state/reducer types, the first in-memory event sourcing and replay layer, causal event records for proposals, objectives, decisions, tasks, assignments, assigned worker actions, deterministic mining bootstrap scenario, deterministic worker failure/recovery scenario, deterministic policy-aware action recording, a minimal scheduler for existing mining/deposit tasks, deterministic causal graph artifact export, deterministic run capsule export with equivalence fingerprints, deterministic evidence verification, deterministic scenario registry manifests, deterministic operator reports, a constrained proposal-adapter scenario, an optional Elixir OTP adapter scaffold, a deterministic Rust CLI for scenario execution and artifact export, a controlled BEAM-to-Rust CLI boundary, and a GitHub Actions CI quality gate. General planners, live LLM calls, persistence, UI, distributed runtimes, and production integrations have not started.

## Roadmap Summary

1. Extend proposal and constraint validation from the current grid-world shape toward richer objective and task schemas.
2. Add deterministic task assignment rules for miner and hauler workers.
3. Expand scheduler coverage for battery constraints and recovery edge cases.
4. Add persisted event logs and replay inputs when the in-memory model stabilizes.
5. Add audit views for causal inspection and failure diagnosis.
6. Add live model or cross-runtime execution only after kernel-side authority boundaries are explicit.
