# Run Catalog

WP29 adds a unified run catalog for deterministic discovery across the current
Autonomy Kernel run families.

## Purpose

The project now exposes more than fixed scenarios. Operators can also run
continuous loops, latency models, telemetry/risk runs, comparative runs,
bounded proposal runs, multi-asset runs, mission-control demos, and demo
reports. The unified run catalog provides one deterministic metadata surface for
discovering those names without changing how any run executes.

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
- `latency-critical-mission`
- `multi-risk-mission`
- `capability-reassignment-mission`
- `sequential-recovery-mission`
- `phase-transition-mission`
- `bounded-proposal-risk`
- `multi-worker-mining`
- `latency-risk-demo`
- `latency-critical-mission-evidence`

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

Mission-control comparative runs are available through the existing comparative
command shape:

```bash
cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3
cargo run -q -p autonomy-cli -- run-comparative multi-risk-mission 14 3
cargo run -q -p autonomy-cli -- run-comparative capability-reassignment-mission 10 3
cargo run -q -p autonomy-cli -- run-comparative sequential-recovery-mission 10 3
cargo run -q -p autonomy-cli -- run-comparative phase-transition-mission 10 3
```

The latency-critical evidence bundle is exposed through the existing demo-report
command family:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-critical-mission-evidence markdown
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
