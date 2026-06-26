# Architecture

Autonomy Kernel is planned as a layered control substrate. Each layer has a bounded responsibility, and execution authority narrows as work moves from intent toward external action.

```text
Human Intent
-> Intent Planner
-> Constraint Validator
-> Coordination Kernel
-> Supervision Layer
-> Worker Runtime
-> World / External System
```

## Human Intent

Human intent is the operator-level request. It describes the desired outcome but does not directly mutate system state or authorize worker actions.

Intent should be recorded, normalized, and linked to later objectives and decisions.

## Intent Planner

The intent planner decomposes human intent into candidate objectives, tasks, or plans. The planner may eventually use a language model, deterministic rules, or another planning mechanism.

Planner output is advisory. It proposes possible work but does not execute actions and does not directly change the authoritative state.

WP09 adds only the local adapter boundary for LLM-style proposals. It parses a constrained line-based proposal format into structured data and validates it before kernel lifecycle records are created. It does not call a model, provider, network service, or planner.

## Constraint Validator

The constraint validator checks proposed objectives, tasks, and actions against schemas, policies, current state, and authority boundaries.

Invalid proposals should be rejected before they reach execution. Rejections should be represented as events with enough context for later inspection.

WP09 proposal rejection is distinct from policy rejection and reducer rejection. `ProposalRejected` means untrusted proposal input did not become kernel work. `PolicyRejected` means a worker action was refused before reducer execution. `ActionRejected` means the reducer attempted the action and state rules rejected it.

WP06 implements the first narrow action policy gate for the grid-world worker model. It validates direct worker actions before reducer execution and records policy acceptance or rejection as structured events. This is not yet a general constraint engine.

## Coordination Kernel

The coordination kernel is the deterministic center of the system. It accepts validated inputs, emits decisions, creates tasks, applies state deltas, and records events.

State changes flow through the kernel. Events are the source of truth. Runtime state should be derivable from the initial state plus the accepted event sequence.

WP07 adds a minimal deterministic scheduler inside the current grid-world boundary. It selects the next worker action for existing tasks and assignments. It does not create objectives, decisions, tasks, or assignments.

WP08 adds deterministic causal graph artifact extraction from recorded event streams. These artifacts do not mutate state and are not part of execution.

Accepted WP09 proposals create objective, decision, task, and assignment records only through explicit lifecycle events. They do not directly execute actions. Scheduler and policy gates remain downstream authority boundaries.

## Supervision Layer

The supervision layer observes execution, detects failures, coordinates retries or recovery actions, and maintains worker lifecycle state.

Future supervision layers may use fault-tolerant message-passing runtimes, but V1 does not commit to a specific runtime or language ecosystem.

WP10 adds an optional BEAM/Elixir adapter experiment under `adapters/beam`. It demonstrates adapter-level OTP supervision for deterministic scenario-style request messages. It does not move kernel logic into BEAM.

Rust remains authoritative for world state, reducer semantics, policy gates, scheduler output, proposal validation, event interpretation, replay, and causal graph artifacts. The BEAM adapter does not execute Rust through ports, NIFs, FFI, or HTTP.

WP11 adds a deterministic Rust CLI boundary through `autonomy-cli`. The CLI exposes known scenario execution and causal artifact export as stable process output. It does not add networking, persistence, an interactive UI, or BEAM-to-Rust invocation.

WP12 connects the optional BEAM adapter to the Rust CLI through a controlled external process boundary. The adapter allowlists scenario names and artifact formats, invokes `cargo run -p autonomy-cli -- ...` with argument-list process calls, and parses deterministic CLI output. It does not own state, replay, scheduler, policy, proposal, artifact, or event semantics.

WP13 adds deterministic run capsules. A capsule is a derived proof bundle over a known scenario run: state summaries, event summaries, replay verification, causal artifact output, and execution notes. Capsules do not mutate state and are not execution mechanisms.

WP14 adds deterministic fingerprints for state summaries, event summaries, event streams, causal artifacts, and run capsules. Fingerprints are computed from canonical line exports and are equivalence aids only, not cryptographic integrity guarantees.

WP15 adds deterministic evidence verification in the replay/proof layer. Verification reuses the
existing scenario, replay, artifact, capsule, and fingerprint APIs to check evidence consistency.
It does not mutate state, append events, or change scheduler, policy, proposal, reducer, or
replay semantics.

WP16 adds deterministic scenario registry manifests. The registry records known scenario metadata,
expected outcomes, expected capsule fingerprints, supported commands, and acceptance criteria. It
is metadata for validation and reporting, not a new execution layer.

WP17 adds deterministic operator reports. Reports summarize existing scenario manifests, run
capsules, verification reports, state and event summaries, capsule fingerprints, and notable
boundary events into concise markdown or line-based output. They are reporting artifacts only and
do not mutate state, append events, persist files by default, or change execution semantics.

WP18 adds a GitHub Actions CI quality gate. The workflow checks Rust formatting, Rust tests,
clippy with warnings denied, deterministic CLI smoke commands, BEAM adapter formatting and tests,
diff whitespace, and banned private project-name references. It is project hygiene only and does
not add release automation, deployment, persistence, networking, or execution semantics.

## Worker Runtime

The worker runtime executes bounded tasks issued by the kernel. Workers have limited authority and must report structured outcomes.

Workers do not redefine objectives, bypass policy, or directly mutate authoritative state. They request or complete actions, and the kernel decides whether resulting state changes are accepted.

## World / External System

The world or external system is the environment affected by worker action. In V1, this is a deterministic grid-world simulation. Later environments may represent real services, infrastructure, devices, or other distributed systems.

## Initial Crate Split

The initial Rust workspace separates shared deterministic primitives from the V1 proving environment:

- `autonomy-core` contains typed identifiers, event identifiers, objective/decision/task/assignment identifiers, ticks, positions, quantities, and deterministic reducer errors.
- `autonomy-sim` contains grid-world entities, worker status, direct worker and failure actions, action policy validation, proposal parsing and validation, minimal scheduler logic, objective/task/assignment data contracts, world state, the pure action reducer, and deterministic scenario construction helpers.
- `autonomy-replay` contains the in-memory append-only event log, proposal and causal lifecycle recording helpers, scheduler decision recording, policy-aware action recording, failure/recovery recording helpers, assigned action recording flow, deterministic replay, replay verification, causal graph artifact export, and scenario runners.
- `autonomy-cli` contains the deterministic command-line boundary for listing scenarios, running scenarios, and exporting causal artifacts.

Future audit workflows remain scaffolded but unimplemented.

## Separation of Reasoning and Execution

Reasoning is separated from execution by design. LLMs or other planners may propose, but they do not directly execute actions. Workers execute only bounded tasks. The kernel records decisions and state transitions as events.

This separation supports replay, auditability, and failure isolation.

WP03 provides data contracts for objective, decision, task, and assignment lineage. It does not implement scheduling or planning. Direct action execution remains available for low-level reducer and replay tests.

WP04 adds a fixed mining bootstrap scenario that proves end-to-end traceability through the current kernel. It uses explicit IDs, fixed positions, fixed quantities, and a fixed action sequence rather than a scheduler or planner.

WP05 adds deterministic local worker failure and repair semantics. This is not distributed supervision and does not introduce BEAM/Erlang/Elixir integration.

WP06 adds deterministic action policy gates. Policy rejection happens before reducer execution and is distinct from reducer rejection. Scheduling, planning, and automatic replanning remain unimplemented.

WP07 adds scheduler output for existing assignments only. Policy gates remain authoritative over scheduled actions. This is not a general planner or autonomous reasoning layer.

WP08 adds causal graph artifacts for inspection. It does not add a UI, graph viewer, persistence system, planner, or execution pathway.

WP09 adds a deterministic proposal adapter boundary. It does not add live LLM calls, prompt templates, provider routing, automatic natural-language planning, or automatic task decomposition beyond explicit conversion of accepted structured proposals.

WP10 adds adapter-level supervision only. It does not add distributed BEAM clustering, production orchestration, networking, persistence, or cross-runtime execution.

WP11 adds CLI process output only. WP12 allows the optional BEAM adapter to call that CLI through an allowlisted process boundary, but it does not add distributed BEAM clustering, NIFs, FFI, networking, persistence, or production orchestration.

WP13 adds stdout capsule exports only. It does not add database persistence, file-backed capsule writing by default, timestamps, state hashing, or cryptographic proofs.

WP14 adds dependency-free FNV-1a fingerprints over canonical text. It does not add cryptographic signing, tamper resistance, persistence, networking, or replay semantic changes.

WP17 adds operator report exports for human review. It does not add a UI, dashboard, persistence
system, networking, live model calls, or new execution behavior.

WP18 adds CI checks for existing Rust, CLI, BEAM, and repository hygiene paths. It does not add
deployment, publishing, Docker, coverage services, runtime networking, or new kernel behavior.
