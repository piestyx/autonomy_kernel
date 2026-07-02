# Command Latency

WP21 adds a deterministic command latency model for delayed operator commands.

Latency is represented as simulation ticks, not wall-clock time. This keeps the
model replayable, comparable, and independent of runtime speed.

## Purpose

The latency model answers a narrow question:

```text
Can the kernel record operator commands, delay their eligibility by a fixed
number of ticks, and still produce deterministic replayable evidence?
```

This prepares the project for later manual-vs-autonomy comparison work. It does
not implement networking, real-time delay, competing worlds, or
intelligence-driven intervention. WP22 adds deterministic telemetry/risk as a
separate model; latency itself remains a tick-based command eligibility layer.
WP23 combines delayed commands with telemetry/risk in a deterministic
comparative run, without adding live operator transport or real-time delays.

## Tick-Based Delay

Delayed commands use explicit deterministic ticks:

```text
submitted_at_tick = 3
latency_ticks = 4
eligible_at_tick = 7
```

A delayed command must not execute before its eligible tick.

Queue ordering is deterministic:

- command IDs are assigned in insertion order;
- eligible commands are returned in ID order;
- no wall-clock timestamps are recorded;
- replay treats latency events as non-mutating audit facts.

## Delayed Command Lifecycle

The latency queue records:

- command submission;
- command application once eligible.

Actual world-state mutation still happens only through the existing policy and
reducer-recorded action events.

## Latency Manual Mining

The first supported latency run is:

```text
latency-manual-mining
```

It uses the existing deterministic mining world and a scripted operator command
sequence:

- mine;
- deposit;
- mine;
- deposit;
- mine;
- deposit.

All commands are submitted with a fixed latency. While commands are pending but
not yet eligible, the run advances deterministic simulation ticks through
recorded `Wait` actions.

## CLI Usage

List supported latency runs:

```bash
cargo run -p autonomy-cli -- list-latency-runs
```

Run the latency mining case:

```bash
cargo run -p autonomy-cli -- run-latency latency-manual-mining 10 3
```

The positional arguments are:

```text
run-latency <scenario-name> <max-steps> <latency-ticks>
```

Example output:

```text
latency_run: latency-manual-mining
status: passed
max_steps: 10
latency_ticks: 3
commands_submitted: 6
commands_applied: 6
commands_pending: 0
replay_verified: true
objective_satisfied: true
events: 40
final_tick: 9
stop_reason: objective_satisfied
capsule_fingerprint: fp:...
```

## Boundaries

The deterministic latency model does not add:

- wall-clock timers or sleeps;
- async runtime behavior;
- networking;
- live operator transport;
- autonomous replanning;
- competing-world simulation;
- stochastic telemetry or risk scoring;
- live autonomy-vs-manual control;
- persistence or UI.
