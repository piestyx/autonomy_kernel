# Telemetry and Risk

WP22 adds deterministic tick-based telemetry and risk assessment.

Telemetry represents simulated conditions that can change across ticks. Risk
assessment answers whether a proposed action is currently safe to attempt before
the reducer is allowed to mutate world state.

## Purpose

The telemetry/risk layer answers a narrow question:

```text
Can changing deterministic conditions block an action that was otherwise
policy-allowed and mechanically valid?
```

This prepares the project for later manual-vs-autonomy comparison work. It does
not implement real sensors, networking, stochastic telemetry, real-time delay, or
an intelligence layer. WP23 uses this risk model in a deterministic comparison
between delayed manual commands and bounded local autonomy. WP24 also uses this
risk model to drive a scripted bounded proposal source.

## Model

The current telemetry state is intentionally small:

- `terrain_stability`: `stable`, `degraded`, or `unsafe`;
- `power_margin`: `nominal`, `low`, or `critical`.

Telemetry updates are keyed by simulation tick and applied only when their tick
is reached. Same-tick updates are applied in deterministic input order.

Deterministic risk windows make risk timing explicit for current runs that need
bounded start/end tick semantics and affected action scope. A future window does
not block early, an expired window no longer blocks, and active matching windows
are evaluated before reducer mutation.

Risk assessment is separate from policy and reducer validation:

- policy asks whether a configured rule allows the action;
- risk asks whether current telemetry makes the action safe to attempt;
- the reducer asks whether the action is mechanically valid against world state.

Risk blocking happens before reducer mutation.

## Current Rules

The first rules are deliberately small:

- unsafe terrain blocks mining;
- critical power blocks movement and mining;
- degraded terrain and low power produce caution-level assessments but do not
  block by themselves.

Risk-blocked actions are recorded as evidence and do not emit reducer action
requests.

## Risk Shift Mining

The first supported risk run is:

```text
risk-shift-mining
```

It starts with stable terrain and nominal power. The run mines and deposits one
batch of iron, then an explicit deterministic risk window is active for the next
mining action. That action is risk-blocked before reducer execution, replay still
verifies, and the stockpile objective remains unsatisfied.

## CLI Usage

List supported risk runs:

```bash
cargo run -p autonomy-cli -- list-risk-runs
```

Run the risk-shift case:

```bash
cargo run -p autonomy-cli -- run-risk risk-shift-mining 10
```

Example output:

```text
risk_run: risk-shift-mining
status: passed
max_steps: 10
telemetry_updates: 0
risk_assessments: 3
risk_blocks: 1
replay_verified: true
objective_satisfied: false
events: 11
final_tick: 2
stop_reason: risk_blocked
capsule_fingerprint: fp:d809b6e5dba69195
```

## Evidence

Telemetry and risk are represented as audit evidence:

- `TelemetryUpdated` records deterministic condition changes;
- `RiskAssessed` records the assessment for a proposed action;
- `RiskBlockedAction` records that risk prevented reducer execution.

Replay treats these events as non-mutating audit facts. Run capsule event-stream
exports and causal artifact exports include telemetry/risk event labels where
those events are present.

## Boundaries

WP22 does not add:

- real sensors or telemetry ingestion;
- stochastic conditions;
- wall-clock timers, sleeps, or real-time scheduling;
- networking or operator transport;
- automatic intervention comparison;
- live intelligence or autonomous planning;
- proposal sources that bypass risk, policy, or reducer authority;
- live LLM/provider calls;
- persistence;
- UI/dashboard/TUI.

Telemetry/risk is deterministic simulation data only.
