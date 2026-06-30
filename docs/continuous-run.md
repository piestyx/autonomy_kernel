# Continuous Deterministic Runs

WP20 adds a bounded deterministic run loop for multi-step simulations.

Continuous runs differ from the fixed scenario evidence cases. A fixed scenario
records a known, pre-shaped flow. A continuous run repeatedly asks a deterministic
driver for the next step until a stop condition is reached.

## Purpose

The continuous run loop answers:

```text
Given an initial world, a deterministic driver, and a max step count, can the
kernel produce a repeatable multi-step run with verifiable evidence?
```

The loop is a foundation for later latency and comparative-control
demonstrations. WP21 adds a separate delayed-command latency path on top of the
same evidence spine. WP22 adds a separate telemetry/risk path that can block an
action before reducer mutation when deterministic conditions shift. Continuous
runs themselves still do not add stochastic behavior, real-time scheduling,
networking, persistence, or an intelligence layer. WP23 adds a separate
comparative run over the same deterministic evidence spine. WP24 adds a
separate bounded proposal path for scripted advisory suggestions under kernel
gates.

## Continuous Mining

The first supported continuous run is:

```text
continuous-mining
```

It uses the existing deterministic mining world and repeats scheduler-driven
mine/deposit assignments until the stockpile objective is satisfied or the max
step count is reached.

The objective is:

```text
Maintain iron stockpile >= 30
```

Each step is deterministic:

- if the worker is not carrying resource, the driver creates a mining assignment;
- if the worker is carrying resource, the driver creates a deposit assignment;
- scheduler output is recorded;
- policy validation is recorded;
- successful actions flow through the existing action recording path;
- replay verifies the final state.

## CLI Usage

List supported continuous runs:

```bash
cargo run -p autonomy-cli -- list-continuous-runs
```

The same run is also visible through the unified catalog:

```bash
cargo run -q -p autonomy-cli -- list-runs
```

Run continuous mining for a bounded number of steps:

```bash
cargo run -p autonomy-cli -- run-continuous continuous-mining 10
```

The output is deterministic:

```text
continuous_run: continuous-mining
status: passed
steps_attempted: 10
steps_completed: 6
stop_reason: objective_satisfied
replay_verified: true
objective_satisfied: true
events: 38
final_tick: 6
capsule_fingerprint: fp:...
```

Use `cargo run -q` when capturing stdout for demos.

## Evidence

Continuous runs preserve the existing evidence spine:

- event IDs are deterministic and strictly increasing;
- scheduler, policy, action, and lifecycle events are recorded;
- replay reconstructs the final world state;
- run capsules can be built from the continuous run event stream;
- capsule fingerprints are deterministic equivalence aids.

The fixed scenario registry and its fingerprints are not changed by WP20.

## Stop Reasons

Continuous runs use explicit deterministic stop reasons:

- `objective_satisfied`
- `max_steps_reached`
- `driver_blocked`
- `policy_rejected`
- `reducer_rejected`
- `verification_failed`

## Boundaries

Continuous runs do not add:

- a planner;
- a live LLM/provider integration;
- stochastic environment behavior;
- telemetry/risk assessment;
- bounded proposal execution;
- branch comparison;
- competing worlds;
- real-time scheduling;
- persistence;
- networking;
- UI/dashboard/TUI;
- Docker, deployment, release, or publishing automation.

Drivers are deterministic and intentionally simple. They are not an intelligence
layer.
