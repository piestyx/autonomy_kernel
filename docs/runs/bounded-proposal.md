# Bounded Proposal Layer

WP24 adds a deterministic bounded proposal layer for local, scripted suggestions.

The layer is intentionally advisory. A proposal source may suggest a stop, wait,
or worker action, but it does not execute actions directly. Accepted action
proposals still pass through risk assessment, policy validation, reducer
execution, event recording, replay, and evidence generation.

## Purpose

The bounded proposal layer tests this authority boundary:

```text
proposal source may suggest
kernel validates
risk/policy gate
reducer mutates only through approved actions
events prove what happened
```

This prepares a later path for intelligence integrations without adding live
model calls, networking, autonomous planning, or prompt/provider machinery.

## Model

The current proposal source is `scripted_local`. It receives a deterministic
context containing:

- current tick;
- telemetry summary;
- risk level;
- objective satisfaction status.

The first proposer, `risk_aware_scripted_proposer`, is deliberately small:

- if the objective is already satisfied, it proposes `Stop`;
- if risk is blocked, it proposes `Stop`;
- if risk is nominal and a bounded next action is supplied, it proposes that
  action;
- otherwise it proposes `Wait`.

The proposer is deterministic for identical context and input action.

## Bounded Proposal Risk

The first supported proposal run is:

```text
bounded-proposal-risk
```

It starts from the same small mining world used by the risk and comparative
runs. The run mines and deposits one batch while terrain is safe, applies a
deterministic terrain update at tick 2, then asks the scripted proposer about
the next mining action. Because risk is blocked, the proposer suggests `Stop`
instead of the unsafe action.

The run records proposal suggestion, proposal acceptance, telemetry, risk, and
normal action evidence. The stockpile objective remains unsatisfied, replay
verifies, and no unsafe reducer mutation occurs.

WP25 derives the `latency-risk-demo` report from this run and the
`manual-vs-autonomy-risk` comparative run.

## CLI Usage

List supported proposal runs:

```bash
cargo run -q -p autonomy-cli -- list-proposal-runs
```

Run the bounded proposal risk case:

```bash
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

Example output:

```text
proposal_run: bounded-proposal-risk
status: passed
max_steps: 10
proposal_boundary: advisory_only
execution_authority: kernel
proposals_suggested: 3
proposals_accepted: 3
proposals_rejected: 0
risk_blocks: 0
replay_verified: true
objective_satisfied: false
events: 20
final_tick: 2
stop_reason: proposal_avoided_risk
capsule_fingerprint: fp:...
```

## Evidence

Bounded proposal evidence is recorded as audit events:

- `BoundedProposalSuggested` records the scripted suggestion and reason;
- `BoundedProposalAccepted` records the kernel decision to accept the proposal;
- `BoundedProposalRejected` records a refused proposal without mutation;
- `BoundedProposalApplied` records that a non-mutating stop/wait proposal or
  accepted action proposal completed its advisory flow.

Replay treats these events as non-mutating audit facts. Action proposals that
become worker actions still use the existing policy-aware action recording path.

## Boundaries

WP24 does not add:

- live LLM/provider calls;
- autonomous planning;
- prompt templates or provider routing;
- networking;
- async runtime;
- wall-clock timing;
- UI/dashboard/TUI;
- persistence;
- BEAM runtime changes.

The proposal source is scripted and deterministic. Kernel gates remain the
execution authority.

The latency/risk demo presentation path is documented in `docs/demos/demo-script.md`,
`docs/demos/demo-walkthrough.md`, and `docs/demos/demo-commands.md`.
