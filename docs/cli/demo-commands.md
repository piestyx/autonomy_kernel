# Demo Commands

This page collects clean commands for the latency/risk demo. Commands use
`cargo run -q` so stdout is suitable for screenshots, README snippets, and blog
examples.

Run commands from the repository root:

```bash
cd ~/Projects/piestyx/autonomy-kernel
```

## Clean Stdout Commands

Generate the human-facing demo report:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

Generate deterministic line output for comparison or automated capture:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo lines
```

Run the comparative branch summary:

```bash
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
```

Run the bounded proposal summary:

```bash
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

## Evidence Commands

Verify a fixed scenario:

```bash
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
```

Validate the scheduled-mining manifest:

```bash
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

Inspect related deterministic run surfaces:

```bash
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
```

## QA Commands

Local validation for demo documentation:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
git diff --check
```

BEAM adapter validation:

```bash
cd adapters/beam
mix format --check-formatted
mix test
```

Banned private project-name check:

Run the project hygiene grep from the active work-package brief. This command
intentionally is not expanded here so the documentation itself cannot trip the
same banned-name check.

## Expected Inspection Points

Demo report:

- `status: passed`
- `outcome: autonomy_avoided_risk`
- `manual_delayed`
- `local_autonomy`
- `Bounded Proposal`
- fingerprints formatted as `fp:<16 lowercase hex digits>`

Comparative run:

- `comparison: delayed_manual_control_vs_local_bounded_autonomy`
- `execution_authority: kernel`
- `manual_control_boundary: delayed_operator_commands`
- `manual_risk_blocks: 1`
- `autonomy_control_boundary: local_bounded_autonomy`
- `autonomy_risk_blocks: 0`

Bounded proposal run:

- `proposal_boundary: advisory_only`
- `execution_authority: kernel`
- `proposals_suggested: 3`
- `risk_blocks: 0`
- `stop_reason: proposal_avoided_risk`

Verification:

- `verification: passed`
- `replay_verified: true`
- `failures: 0`

## Presentation Notes

Use the demo report first for the human story, then use the comparative and
proposal commands to show the underlying summarized evidence. Avoid claiming
real sensors, real networks, live AI planning, production autonomy, or
cryptographic security.
