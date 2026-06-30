# Run Catalog

WP29 adds a unified run catalog for deterministic discovery across the current
Autonomy Kernel run families.

## Purpose

The project now exposes more than fixed scenarios. Operators can also run
continuous loops, latency models, telemetry/risk runs, comparative runs,
bounded proposal runs, multi-asset runs, and demo reports. The unified run
catalog provides one deterministic metadata surface for discovering those names
without changing how any run executes.

The catalog records:

- run name;
- run kind;
- run purpose;
- primary CLI command.

It is metadata only. It does not execute runs, mutate state, replace scenario
manifests, or rewrite replay/evidence semantics.

## Run Kinds

The catalog currently distinguishes:

- `fixed-scenario`
- `continuous`
- `latency`
- `risk`
- `comparative`
- `proposal`
- `multi-asset`
- `demo-report`

## Catalog Contents

The current deterministic catalog covers:

- `mining-bootstrap`
- `worker-failure`
- `policy-gate`
- `scheduled-mining`
- `proposal-adapter`
- `continuous-mining`
- `latency-manual-mining`
- `risk-shift-mining`
- `manual-vs-autonomy-risk`
- `bounded-proposal-risk`
- `multi-worker-mining`
- `latency-risk-demo`

The order is deterministic and is used by the unified list output.

## CLI Usage

List all runs:

```bash
cargo run -q -p autonomy-cli -- list-runs
```

Show one run:

```bash
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
```

Example output:

```text
run: latency-risk-demo
kind: demo-report
purpose: Side-by-side latency/risk demonstration report.
primary_command: cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

Multi-asset runs remain available through their family-specific list and run
commands:

```bash
cargo run -q -p autonomy-cli -- list-multi-asset-runs
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
```

## Relationship To Scenario Manifests

Scenario manifests remain the fixed-scenario metadata source for expected event
counts, final ticks, replay results, objective satisfaction, and capsule
fingerprints.

The unified run catalog serves a different purpose: broad discovery across all
supported run families. It does not replace scenario manifests or add manifest
validation for non-scenario runs.

## Boundaries

The unified run catalog does not:

- change execution semantics;
- change fingerprints;
- change BEAM runtime behavior;
- add persistence, networking, UI, async runtime, or live model calls;
- remove or replace the existing family-specific list commands.

It is a deterministic discovery layer only.
