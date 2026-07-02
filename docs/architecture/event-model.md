# Event Model

Autonomy Kernel is planned around an append-only event model. Events describe accepted facts about objectives, validation, decisions, worker action, state changes, failures, and recovery.

Events should be deterministic, structured, and sufficient for causal inspection.

WP03 introduced the in-memory event layer with the first causal lineage records
for objectives, decisions, tasks, assignments, and assigned worker actions.
Later work added scheduler, policy, proposal, telemetry/risk, failure/recovery,
capsule, verification, report, and mission-control evidence surfaces. Persistence,
live planning, and production distributed runtime support remain out of scope.

WP04 uses these records in the mining bootstrap scenario to show a complete deterministic event chain from objective acceptance through assigned worker actions and replayed state change. The scenario uses fixed inputs and manual task/assignment construction.

WP05 adds first-class local failure and recovery audit events. `FailureInjected` records deterministic failure injection. `RecoveryEmitted` records explicit recovery before the repair action is applied through the normal action event path.

WP06 adds deterministic policy events for direct worker actions. `PolicyAccepted` records that an action passed the current action policy before reducer execution. `PolicyRejected` records that the kernel refused to attempt an action because policy blocked it.

WP07 adds scheduler decision events. `SchedulerEmitted` records the scheduler outcome for an existing assignment before policy validation or action execution.

WP08 derives causal graph artifacts from the event stream. The artifact layer does not introduce new execution events; it reads existing events and emits deterministic export text.

WP09 adds proposal lifecycle events for a constrained local adapter boundary. Proposal events record whether untrusted proposal text was received, parsed, accepted, or rejected. No live model call or external provider is involved.

## Event Properties

Event properties include:

- Stable event identifier.
- Deterministic ordering key.
- Event category.
- Logical tick.
- Structured payload.
- Causal parent references where applicable.
- Actor or layer responsible for emission where applicable.
- State hash or transition hash if a future milestone adds them.

The implemented envelope contains an `EventId`, a `Tick`, and an event kind. Event IDs start at `EventId(1)` in an `EventLog` and increase deterministically as events are appended.

## Implemented Lifecycle Events

WP09 records proposal facts using:

- `ProposalReceived`, carrying the constrained proposal text.
- `ProposalParsed`, carrying a structured parsed proposal.
- `ProposalAccepted`, carrying a parsed proposal that passed world-state validation.
- `ProposalRejected`, carrying a structured parse or validation rejection.

Proposal lifecycle events are audit facts. They do not mutate world state during replay. A rejected proposal does not create objectives, tasks, assignments, scheduler outputs, actions, or state transitions.

WP03 records causal lifecycle facts using:

- `ObjectiveAccepted`, carrying a minimal objective.
- `DecisionEmitted`, carrying a minimal decision linked to an objective.
- `TaskCreated`, carrying a minimal task linked to an objective and optionally a decision.
- `TaskAssigned`, carrying an assignment that links a task to a worker.

These lifecycle events are audit and causal facts at this stage. They do not mutate world state during replay.

Accepted proposals become kernel work only when separate objective, decision, task, and assignment lifecycle events are recorded. Acceptance does not directly execute actions.

## Implemented Action Events

Worker action execution is recorded using:

- `ActionRequested`, recorded at the pre-action tick.
- `ActionApplied`, recorded at the post-action tick after the reducer succeeds.
- `ActionRejected`, recorded at the unchanged pre-action tick after the reducer rejects the action.

Action events may carry an optional assignment reference. Direct actions without assignment context remain valid for low-level reducer and replay testing.

Rejected actions are still events. They are part of the audit history because a failed attempt can explain why state did not change.

In the mining bootstrap scenario, assigned action events carry `AssignmentId(1)` so the recorded worker actions can be traced back to the task assignment.

In the worker-failure scenario, disabling and repairing a worker are recorded as worker actions. An attempted action while the worker is disabled is recorded as `ActionRequested` followed by `ActionRejected`.

## Implemented Policy Events

Policy validation is recorded using:

- `PolicyAccepted`, recorded at the pre-action tick before `ActionRequested`.
- `PolicyRejected`, recorded at the unchanged pre-action tick when policy blocks the action.

Policy rejection is distinct from reducer rejection:

- `PolicyRejected` means the kernel refused to attempt execution.
- `ActionRejected` means the reducer was invoked and state rules rejected the action.

`PolicyRejected` does not emit `ActionRequested`, does not mutate world state, and does not advance the world tick.

Proposal rejection is distinct from both. `ProposalRejected` means untrusted proposal input did not become kernel work at all.

## Implemented Scheduler Events

Scheduling is recorded using:

- `SchedulerEmitted`, carrying the assignment and scheduler outcome.

Scheduler outcomes may contain an emitted worker action, a complete result, or a blocked reason. Scheduler events are audit facts. They do not mutate world state during replay and do not authorize execution by themselves.

Scheduled actions still pass through policy validation. A scheduler-emitted action can be followed by `PolicyRejected`, in which case no `ActionRequested` event is recorded.

## Planned Event Categories

The broader event model should eventually cover:

- Objective accepted.
- Proposal received, parsed, accepted, or rejected.
- Decision emitted.
- Task created.
- Task assigned.
- Worker action requested.
- Worker action completed.
- State delta applied.
- Constraint violation.
- Failure detected.
- Recovery action emitted.

## Append-Only History

Events should not be edited in place. If a correction, cancellation, recovery, or superseding decision is needed, it should be represented as a new event.

This preserves the audit trail and avoids ambiguity about what the system knew at the time a decision was made.

## Deterministic Interpretation

Given the same initial state and the same accepted event sequence, the kernel should derive the same state. Event interpretation should avoid hidden dependencies on wall-clock timing, nondeterministic ordering, or external mutable state.

Where external systems are involved in later work, their observations should be captured as explicit events before they influence kernel state.

Replay applies only `ActionApplied` events to world state. Lifecycle events and `ActionRequested` records do not mutate state. `ActionRejected` verifies that the action would still be rejected and also does not mutate state.

Proposal events are non-mutating audit facts in WP09. Replay verifies their event tick and ordering but does not re-run proposal parsing or validation yet.

Failure and recovery lifecycle events are audit facts. Worker status changes occur only through applied `DisableWorker` and `RepairWorker` actions.

Policy events are also audit facts in WP06. Replay verifies their event tick and ordering but does not re-run policy validation yet.

Scheduler events are audit facts in WP07. Replay verifies their event tick and ordering but does not re-run scheduling yet.

## Causal Inspection

Events should make it possible to answer why a state transition occurred. A task assignment should be traceable to a task, a decision, a validated proposal, and an accepted objective.

This causal chain is a core part of the audit model and should be preserved across replay and failure analysis.

WP08 provides the first deterministic extraction of this chain into graph nodes and edges. Graph artifacts are derived views over the event stream. They do not mutate state, authorize execution, or replace replay.

WP09 extends causal inspection with proposal accepted and rejected paths. The graph links an accepted proposal to following objective lifecycle records only where the event sequence makes that relationship explicit.
