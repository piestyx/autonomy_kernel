# Demo Walkthrough

This walkthrough explains the `latency-risk-demo` step by step. It is intended
for a short technical demo or written explanation.

## Setup

Start from the repository root:

```bash
cd ~/Projects/piestyx/autonomy-kernel
```

The demo uses deterministic CLI commands. No service needs to be started. No
network, wall-clock timer, live model, database, UI, or BEAM runtime path is
involved.

The relevant runs are:

- `manual-vs-autonomy-risk`: compares delayed manual control with local bounded
  autonomy under the same telemetry/risk schedule;
- `bounded-proposal-risk`: shows a scripted advisory proposal source responding
  to deterministic risk context;
- `latency-risk-demo`: summarizes both outputs for human inspection.

## Step 1: Generate Demo Report

Run:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

Inspect:

- `status: passed`
- `outcome: autonomy_avoided_risk`
- the manual branch row;
- the local autonomy branch row;
- the bounded proposal section;
- capsule fingerprints for each evidence path.

The report is derived from existing run outputs. It does not execute through a
new control path and does not write files.

## Step 2: Inspect Manual Delayed Branch

Run:

```bash
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
```

The arguments mean:

```text
run-comparative <scenario-name> <max-steps> <latency-ticks>
```

In the manual branch, operator commands are submitted into a deterministic
tick-based latency queue. A command is not eligible until its configured
eligible tick. The terrain telemetry changes before the delayed mining command
can execute safely.

Inspect:

- `manual_control_boundary: delayed_operator_commands`
- `manual_commands_submitted: 2`
- `manual_commands_applied: 1`
- `manual_risk_blocks: 1`
- `manual_stop_reason: risk_blocked`

The risk block happens before reducer mutation. It is distinct from policy
rejection and reducer rejection.

## Step 3: Inspect Local Autonomy Branch

The same comparative command also reports the local autonomy branch:

```bash
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
```

In this branch, local bounded control checks deterministic telemetry/risk before
issuing the next action. When terrain is unsafe, it stops locally instead of
emitting the unsafe worker action.

Inspect:

- `autonomy_control_boundary: local_bounded_autonomy`
- `autonomy_commands_submitted: 0`
- `autonomy_commands_applied: 0`
- `autonomy_risk_blocks: 0`
- `autonomy_stop_reason: local_autonomy_avoided_risk`

This is scripted bounded control, not AI planning.

## Step 4: Inspect Bounded Proposal Run

Run:

```bash
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

The proposal source observes deterministic context and suggests stop/wait/action
decisions. In the risk case, it suggests avoiding the unsafe action.

Inspect:

- `proposal_boundary: advisory_only`
- `execution_authority: kernel`
- `proposals_suggested: 3`
- `proposals_accepted: 3`
- `risk_blocks: 0`
- `stop_reason: proposal_avoided_risk`

The proposal layer does not execute actions directly. Kernel gates remain the
execution authority.

## Step 5: Verify Evidence

Run:

```bash
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
```

This checks a fixed scenario through the verifier layer. It is a compact way to
show that the project has evidence validation beyond the demo report surface.

For demo QA, also useful:

```bash
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

## Interpretation

The demonstration compares control boundaries under the same deterministic
conditions:

- delayed manual commands can become eligible after telemetry has changed;
- local bounded autonomy can check current risk before issuing the next action;
- bounded proposals can advise a stop/wait decision, but remain subordinate to
  kernel validation;
- replay and fingerprints make the outputs repeatable and comparable.

The result is evidence for the control-substrate design, not evidence of a
production autonomy system.

## Limitations

The walkthrough does not demonstrate:

- real robots;
- real terrain sensing;
- real network latency;
- stochastic telemetry;
- live LLM/provider calls;
- general planning;
- production distributed supervision;
- cryptographic tamper resistance;
- persistence or dashboards.

Latency, telemetry, risk, and proposals are deterministic simulation data.
