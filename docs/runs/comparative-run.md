# Comparative Runs

WP23 adds deterministic comparative runs.

A comparative run executes two bounded control branches from the same initial
world and telemetry schedule. It is intended to show how different control
boundaries behave under the same deterministic conditions.

## Purpose

The first comparative run answers:

```text
What changes when a delayed manual command reaches the kernel after telemetry
has shifted, compared with a local deterministic controller that checks risk
before issuing the action?
```

This is deterministic simulation only. It does not add live intelligence,
networking, real sensors, real-time control, or stochastic behavior.
WP24 adds a separate bounded proposal run that uses scripted local suggestions
under the same kernel authority model.
WP25 derives the `latency-risk-demo` report from this comparative run and the
bounded proposal run.

## Manual vs Autonomy Risk

The first supported comparative run is:

```text
manual-vs-autonomy-risk
```

Both branches use:

- the same initial mining world;
- the same stockpile objective;
- the same deterministic terrain update at tick 2;
- the same risk rules;
- the same replay and capsule machinery.

The branches differ only by control mode:

- `manual_delayed`: operator commands are submitted at tick 0 and become eligible
  only after the configured latency.
- `local_autonomy`: a bounded local controller checks current telemetry/risk in
  the same tick before issuing an action.

With `max_steps = 10` and `latency_ticks = 3`, the manual branch receives a
mining command after terrain has become unsafe. The command is recorded as
applied at the command boundary, assessed for risk, and blocked before reducer
mutation.

The local autonomy branch mines and deposits while terrain is safe, then sees
the same unsafe terrain before issuing the next mining action and stops locally
without emitting a risk-blocked worker action.

## CLI Usage

List supported comparative runs:

```bash
cargo run -q -p autonomy-cli -- list-comparative-runs
```

Run the comparative scenario:

```bash
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
```

The positional arguments are:

```text
run-comparative <scenario-name> <max-steps> <latency-ticks>
```

Example output:

```text
comparative_run: manual-vs-autonomy-risk
status: passed
max_steps: 10
latency_ticks: 3
outcome: autonomy_avoided_risk
comparison: delayed_manual_control_vs_local_bounded_autonomy
execution_authority: kernel

manual_control_mode: manual_delayed
manual_control_boundary: delayed_operator_commands
manual_replay_verified: true
manual_objective_satisfied: false
manual_risk_blocks: 1
manual_commands_submitted: 2
manual_commands_applied: 1
manual_events: 16
manual_final_tick: 3
manual_stop_reason: risk_blocked
manual_capsule_fingerprint: fp:...

autonomy_control_mode: local_autonomy
autonomy_control_boundary: local_bounded_autonomy
autonomy_replay_verified: true
autonomy_objective_satisfied: false
autonomy_risk_blocks: 0
autonomy_commands_submitted: 0
autonomy_commands_applied: 0
autonomy_events: 11
autonomy_final_tick: 2
autonomy_stop_reason: local_autonomy_avoided_risk
autonomy_capsule_fingerprint: fp:...
```

## Evidence

Each branch records its own deterministic event stream and replay verification
result. The manual branch uses delayed command evidence and risk evidence. The
local autonomy branch uses telemetry/risk evidence without delayed command
events.

The comparative result is a summary over those branch results. It does not
replace run capsules, causal artifacts, or verification reports.

## Boundaries

Comparative runs do not add:

- live LLM/provider calls;
- AI planning;
- stochastic telemetry;
- real networking or operator transport;
- wall-clock timers or sleeps;
- real-time scheduling;
- persistence;
- UI/dashboard/TUI.

`local_autonomy` means scripted deterministic bounded control, not an
intelligence layer.

Bounded proposal runs are documented separately in `docs/runs/bounded-proposal.md`.
Demo report bundles are documented separately in `docs/evidence/demo-report.md`.
The demo presentation narrative is documented in `docs/demos/demo-script.md` and
`docs/demos/demo-walkthrough.md`.
