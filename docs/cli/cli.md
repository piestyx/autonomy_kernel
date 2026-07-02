# CLI Boundary

WP11 adds a minimal deterministic Rust command-line boundary for known Autonomy Kernel scenarios.

The CLI is an external process interface over existing Rust scenario and artifact APIs. It does not change kernel semantics and does not introduce networking, persistence, UI, or live model calls.

## Purpose

The CLI provides stable commands that external supervisors can invoke. It gives a narrow way to run known deterministic scenarios, export causal artifacts, and export run capsules while keeping replay, policy, scheduler, proposal, reducer, and event authority inside Rust.
WP15 adds deterministic scenario evidence verification over the same known scenario set.
WP16 backs the scenario list with deterministic registry manifests and adds manifest inspection and validation commands.
WP17 adds deterministic operator reports as concise markdown or line-based summaries derived from existing scenario evidence.
WP19 prepares the CLI documentation for a V1 candidate tag without changing command semantics.
WP20 adds bounded deterministic continuous-run commands.
WP21 adds deterministic delayed-command latency-run commands.
WP22 adds deterministic telemetry/risk-run commands.
WP23 adds deterministic comparative-run commands.
WP24 adds deterministic bounded-proposal-run commands.
WP25 adds deterministic demo-report bundle commands.
WP29 adds a unified run catalog for deterministic discovery across scenarios,
continuous runs, latency runs, risk runs, comparative runs, proposal runs, and
demo reports.
WP30 adds deterministic multi-asset-run commands for scripted two-worker,
multi-resource execution.

WP12 connects the optional BEAM adapter to this CLI through a controlled process boundary. The adapter allowlists scenario names and artifact formats before invoking the CLI and uses argument-list process calls rather than shell strings.

## Commands

List supported scenarios:

```bash
cargo run -q -p autonomy-cli -- list-scenarios
```

List all supported runs from one catalog:

```bash
cargo run -q -p autonomy-cli -- list-runs
```

Run a supported scenario:

```bash
cargo run -q -p autonomy-cli -- run-scenario scheduled-mining
```

Export a causal artifact:

```bash
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining text
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining lines
```

Export a run capsule:

```bash
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining text
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining lines
```

Verify known scenario evidence:

```bash
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- verify-scenario proposal-adapter
```

Show scenario manifest metadata:

```bash
cargo run -q -p autonomy-cli -- show-scenario scheduled-mining
```

Show unified run metadata:

```bash
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
```

Validate scenario evidence against the manifest:

```bash
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
```

Generate an operator report:

```bash
cargo run -q -p autonomy-cli -- operator-report scheduled-mining markdown
cargo run -q -p autonomy-cli -- operator-report scheduled-mining lines
```

List and run continuous deterministic runs:

```bash
cargo run -q -p autonomy-cli -- list-continuous-runs
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
```

List and run deterministic latency models:

```bash
cargo run -q -p autonomy-cli -- list-latency-runs
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
```

List and run deterministic telemetry/risk models:

```bash
cargo run -q -p autonomy-cli -- list-risk-runs
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
```

List and run deterministic comparative models:

```bash
cargo run -q -p autonomy-cli -- list-comparative-runs
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
```

List and run deterministic bounded proposal models:

```bash
cargo run -q -p autonomy-cli -- list-proposal-runs
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
```

List and run deterministic multi-asset models:

```bash
cargo run -q -p autonomy-cli -- list-multi-asset-runs
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
```

List and generate deterministic demo reports:

```bash
cargo run -q -p autonomy-cli -- list-demo-reports
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo lines
```

## Supported Scenarios

The scenario list is stable:

```text
mining-bootstrap
worker-failure
policy-gate
scheduled-mining
proposal-adapter
```

## Unified Run Catalog

The unified run catalog provides one deterministic discovery surface for all
currently supported run families:

- fixed scenarios;
- continuous runs;
- latency runs;
- risk runs;
- comparative runs;
- proposal runs;
- multi-asset runs;
- demo reports.

`list-runs` prints deterministic kind/name pairs. `show-run` prints the run
name, kind, purpose, and primary command without executing the run.

## Artifact Formats

The CLI supports:

- `text`: human-readable causal artifact export.
- `lines`: deterministic line-based export.

Artifact and capsule export use existing Rust APIs. They do not write files by default.

Capsule exports include deterministic fingerprints. These fingerprints are derived from canonical line exports and are intended for equivalence checks only.

Verification output is deterministic and reports replay agreement, evidence check counts, failure counts, per-check status, and the capsule fingerprint for the verified run.

Manifest output is deterministic and reports the scenario purpose, category, supported commands,
expected outcomes, expected capsule fingerprint, and acceptance criteria.

Operator report output is deterministic and reports scenario metadata, replay status, manifest
validation, evidence verification, capsule fingerprint, state summary, event summary, causal
summary, notable boundary events, and acceptance criteria.

Continuous run output is deterministic and reports run name, status, attempted and completed steps,
stop reason, replay verification, objective satisfaction, event count, final tick, and capsule
fingerprint.

Latency run output is deterministic and reports run name, max steps, latency ticks, submitted and
applied command counts, pending command count, replay verification, objective satisfaction, event
count, final tick, stop reason, and capsule fingerprint.

Risk run output is deterministic and reports run name, max steps, telemetry update count, risk
assessment count, risk block count, replay verification, objective satisfaction, event count, final
tick, stop reason, and capsule fingerprint.

Comparative run output is deterministic and reports the paired manual-delayed and local-autonomy
branch summaries: control boundary labels, replay status, objective status, risk blocks, delayed
command counts, event counts, final ticks, stop reasons, capsule fingerprints, the comparative
outcome, and kernel execution authority.

Proposal run output is deterministic and reports the advisory proposal boundary, kernel execution
authority, proposal suggestion, acceptance, rejection, risk block, replay, objective, event, final
tick, stop reason, and capsule fingerprint fields.

Multi-asset run output is deterministic and reports run name, max steps, worker count, resource
node count, storage count, event count, final tick, replay verification, objective satisfaction,
and capsule fingerprint fields.

Demo report output is deterministic and summarizes the manual delayed branch, local autonomy
branch, bounded proposal run, advisory proposal boundary, kernel execution authority, replay
status, stop reasons, and capsule fingerprints without dumping full capsules or artifacts.

## Output Determinism

CLI output is designed to be deterministic:

- No wall-clock timestamps.
- No random IDs.
- No machine-specific absolute paths.
- Stable scenario ordering.
- Stable summary keys and error messages.
- Stable fingerprint formatting.

`run-scenario` output uses this shape:

```text
scenario: scheduled-mining
status: ok
replay_verified: true
events: 14
final_tick: 2
objective_satisfied: true
```

`verify-scenario` output uses this shape:

```text
scenario: scheduled-mining
verification: passed
checks: 11
failures: 0
replay_verified: true
capsule_fingerprint: fp:...
```

`show-scenario` output uses this shape:

```text
scenario: scheduled-mining
title: Scheduled Mining
category: scheduler
purpose: Demonstrates deterministic scheduler-driven mining and deposit execution.
expected_replay_verified: true
expected_objective_satisfied: true
expected_events: 14
expected_final_tick: 2
expected_capsule_fingerprint: fp:2561cf6285eb36bc
commands:
- run-scenario
```

`validate-scenario-manifest` output uses this shape:

```text
scenario: scheduled-mining
manifest_validation: passed
checks: 7
failures: 0
```

`operator-report` markdown output starts with this shape:

```text
# Operator Report: Scheduled Mining

scenario: scheduled-mining
category: scheduler
status: passed
replay_verified: true
objective_satisfied: true
manifest_validation: passed
evidence_verification: passed
capsule_fingerprint: fp:2561cf6285eb36bc
```

## Exit Codes

The current exit code mapping is:

```text
0 = success
1 = invalid usage
2 = unsupported scenario
3 = scenario execution failed
4 = artifact export failed
5 = capsule export failed
6 = verification failed
7 = manifest validation failed
8 = operator report failed
9 = continuous run failed
10 = latency run failed
11 = risk run failed
12 = comparative run failed
13 = proposal run failed
14 = demo report failed
15 = run catalog lookup failed
16 = multi-asset run failed
```

Normal invalid input returns a stable error message and a non-zero exit code. The CLI should not panic for expected user errors.

## Boundaries

The CLI does not:

- Start a server.
- Open network connections.
- Run asynchronously.
- Execute arbitrary scripts.
- Persist event logs or artifacts.
- Verify arbitrary imported evidence files.
- Load arbitrary scenario manifests.
- Persist operator reports to files by default.
- Persist demo reports to files by default.
- Add real-time latency, networking-backed command delivery, or continuous-run persistence.
- Sign capsules or provide tamper-resistance guarantees.
- Provide an interactive UI.
- Call live LLM providers.
- Transfer kernel authority to the BEAM adapter.
- Implement planning or new scenario semantics.

The CLI is intentionally small. It is a process boundary over existing deterministic Rust APIs, not a general operator console.

## Milestone Candidate Notes

The CLI examples in this document are current for the known deterministic
scenario and run catalog. The CLI does not create tags, publish releases,
persist artifacts, or claim that remote CI has passed. Use `cargo run -q` when
capturing deterministic stdout for demos.

Mission-aware local control is exposed through existing comparative and
demo-report command shapes, for example `latency-critical-mission`,
`multi-risk-mission`, the bounded mission pack runs, and
`latency-critical-mission-evidence`. These commands remain deterministic
prototype evidence surfaces, not production control commands.
