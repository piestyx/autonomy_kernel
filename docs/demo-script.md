# Demo Script

This script is for presenting the `latency-risk-demo` in a short walkthrough,
README snippet, portfolio note, or blog draft. The demo is deterministic and
uses recorded evidence from existing runs.

## One-Minute Version

Autonomy Kernel is a deterministic control-substrate prototype. The demo shows
one narrow problem: delayed manual commands can arrive after simulated
conditions change, while local bounded control can react within the same
tick-based model.

Run:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

Point out:

- the manual delayed branch has delayed operator commands and a risk block;
- the local autonomy branch has no delayed commands and avoids the unsafe
  action;
- the bounded proposal run shows advisory suggestions that recommend avoiding
  risk;
- every path remains under kernel authority and replay-backed evidence.

The key message is not that the system is production autonomy. The key message
is that a deterministic kernel can record and compare control-boundary behavior
under latency and risk.

## Five-Minute Version

1. Explain the setup.

   The world is a small deterministic grid-world. The goal is a stockpile-style
   mining objective. A telemetry update changes terrain stability at a known
   simulation tick. There is no wall-clock time, network delay, real sensor
   stream, or randomness.

2. Show the demo report.

   ```bash
   cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
   ```

   This report combines the comparative run and bounded proposal run. It is a
   derived summary, not a new execution mechanism.

3. Inspect the comparative run.

   ```bash
   cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
   ```

   The manual branch submits delayed commands. The mining command becomes
   eligible after the terrain has shifted to unsafe, so the kernel records a
   risk block before reducer mutation. The local autonomy branch checks current
   risk before issuing the next action and stops locally.

4. Inspect the bounded proposal run.

   ```bash
   cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
   ```

   The scripted proposer observes deterministic risk context and suggests
   stopping before an unsafe action. The suggestion is advisory. Accepted action
   proposals would still pass risk, policy, reducer, replay, and evidence paths.

5. Verify a fixed scenario.

   ```bash
   cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
   ```

   This demonstrates that the evidence stack is not just presentation output:
   replay, event structure, lifecycle references, boundary checks, capsule
   summaries, and fingerprints are verified for known fixed scenarios.

## Key Message

The demo shows deterministic local control responding within a tick-based
simulation where delayed manual commands arrive after conditions change.

The kernel remains the execution authority:

```text
proposal source may suggest
kernel validates
risk and policy gate
reducer mutates only through approved actions
events prove what happened
```

## Commands to Run

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
```

Use `cargo run -q` for screenshots or copied terminal output so Cargo wrapper
lines do not obscure the deterministic CLI output.

## What to Point Out

- `outcome: autonomy_avoided_risk`
- `manual_control_boundary: delayed_operator_commands`
- `manual_risk_blocks: 1`
- `autonomy_control_boundary: local_bounded_autonomy`
- `autonomy_risk_blocks: 0`
- `proposal_boundary: advisory_only`
- `execution_authority: kernel`
- `replay_verified: true`
- `capsule_fingerprint: fp:<16 lowercase hex digits>`

These are evidence summaries. Full capsules, causal artifacts, verification
reports, and operator reports remain separate outputs.

## What Not to Claim

Do not claim that this demo provides:

- production-ready robot control;
- real sensor integration;
- real network latency;
- real-time scheduling;
- live LLM planning;
- autonomous general planning;
- cryptographic or tamper-proof audit guarantees;
- distributed runtime behavior;
- UI/dashboard behavior;
- file-backed persistence.

The demo is deterministic simulation evidence for a narrow control-boundary
question.
