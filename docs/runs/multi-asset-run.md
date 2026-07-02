# Multi-Asset Run

WP30 adds `multi-worker-mining`, a deterministic scripted run for exercising
more than one worker and resource target in the same evidence stream.

## Purpose

The run proves that the current kernel evidence path can represent multiple
workers, multiple resource nodes, shared storage, deterministic assignment
context, replay verification, and capsule fingerprinting without changing the
existing fixed scenarios.

This is a substrate expansion only. It is not a planner, swarm system, dynamic
allocator, UI, networking layer, or real robotics integration.

## Shape

`multi-worker-mining` uses:

- worker 1 assigned to resource node 1;
- worker 2 assigned to resource node 2;
- one shared storage target;
- fixed objective, decision, task, and assignment IDs;
- fixed action ordering;
- policy-aware action recording;
- replay verification from the initial state and event stream.

Both workers mine deterministic quantities and deposit into the shared storage
target. The final stockpile objective is satisfied when enough steps are
allowed.

## CLI Usage

List multi-asset runs:

```bash
cargo run -q -p autonomy-cli -- list-multi-asset-runs
```

Run the deterministic multi-worker case:

```bash
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
```

The output is deterministic and includes worker count, resource-node count,
storage count, event count, final tick, replay result, objective status, and
capsule fingerprint.

## Evidence

The run records normal objective, decision, task, assignment, policy, action,
and state-transition events. Assignment context remains attached to each worker
action so replay and inspection can distinguish worker 1's task from worker 2's
task.

The capsule fingerprint is derived from the deterministic capsule export. It is
an equivalence aid only and is not a cryptographic guarantee.

## Boundaries

The run does not:

- create tasks dynamically;
- optimize worker allocation;
- implement route planning or pathfinding;
- implement swarm intelligence;
- model real assets or real sensors;
- use wall-clock time, randomness, networking, persistence, UI, or live model
  calls.

Existing fixed scenario manifests and fingerprints remain separate from this
run.
