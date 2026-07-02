# Demo QA

This note records the QA contract for the `latency-risk-demo` output surface.
The report is for screenshots, README snippets, blog examples, and demos. It is
derived from existing comparative and bounded proposal evidence.

The human-facing script, walkthrough, and command reference are documented in
`docs/demos/demo-script.md`, `docs/demos/demo-walkthrough.md`, and `docs/demos/demo-commands.md`.

## Output contract

The demo-facing outputs must stay:

- deterministic across repeated runs;
- concise enough for terminal capture;
- free of wall-clock timestamps;
- free of machine-specific absolute paths;
- explicit about delayed manual control versus local bounded autonomy;
- explicit that bounded proposals are advisory;
- explicit that execution authority remains with the kernel.

The fixed `scheduled-mining` manifest fingerprint remains:

```text
fp:2561cf6285eb36bc
```

## Commands

Use quiet Cargo output for demo capture:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo lines
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

Related validation commands:

```bash
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

## Expected signals

The comparative output should show:

- `comparison: delayed_manual_control_vs_local_bounded_autonomy`;
- `manual_control_boundary: delayed_operator_commands`;
- `manual_risk_blocks: 1`;
- `autonomy_control_boundary: local_bounded_autonomy`;
- `autonomy_risk_blocks: 0`;
- `execution_authority: kernel`.

The bounded proposal output should show:

- `proposal_boundary: advisory_only`;
- `execution_authority: kernel`;
- `proposals_suggested: 3`;
- `risk_blocks: 0`;
- `stop_reason: proposal_avoided_risk`.

The demo report outputs should include manual, autonomy, and proposal sections,
with fingerprints in `fp:<16 lowercase hex>` format.

## Boundaries

This QA surface does not introduce new simulation behavior, execution paths,
runtime dependencies, persistence, UI, networking, live model calls, Docker, or
deployment automation.
