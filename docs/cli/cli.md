# The grid experiments

For the Mars simulation, start with [Red Relay](../runs/red-relay.md).
These are the smaller experiments I used to look at individual decisions.
Run the commands from the top of the repository.

## Find a run

```bash
cargo run -q -p autonomy-cli -- list-runs
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
cargo run -q -p autonomy-cli -- list-scenarios
```

`show-run` prints the command for a particular run. `list-scenarios`
gives you the five fixed starting points.

| Scenario | What to watch |
| --- | --- |
| [mining-bootstrap](../../scenarios/mining-bootstrap) | Follow ten iron from the node to storage. |
| [worker-failure](../../scenarios/worker-failure) | Try mining with a disabled worker. |
| [policy-gate](../../scenarios/policy-gate) | Ask for too much at once. |
| [scheduled-mining](../../scenarios/scheduled-mining) | See which action the scheduler chooses next. |
| [proposal-adapter](../../scenarios/proposal-adapter) | Compare an accepted proposal with a rejected one. |

## Look at a single job

```bash
cargo run -q -p autonomy-cli -- run-scenario scheduled-mining
cargo run -q -p autonomy-cli -- show-scenario scheduled-mining
cargo run -q -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -q -p autonomy-cli -- validate-scenario-manifest scheduled-mining
cargo run -q -p autonomy-cli -- operator-report scheduled-mining markdown
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining text
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining lines
```

Scheduled mining takes two ticks and records 14 events. Its reference
capsule fingerprint is `fp:2561cf6285eb36bc`. If that changes, compare the
event streams before changing the expected value.

The [manifest](../runs/scenario-registry.md) describes the expected run.
[Verification](../evidence/verification.md) checks what happened.
The [operator report](../evidence/operator-report.md) is the short version.
An artifact links decisions to actions. A [capsule](../evidence/run-capsule.md)
adds summaries and [fingerprints](../evidence/fingerprinting.md).
Use `text` or `lines` for either export, `markdown` or `lines` for reports.

## Change the conditions

```bash
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10
cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3
cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10
cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

The first number limits the run. The second, where present, sets the
delay in ticks. The delayed crew in `latency-critical-mission` stops at a
risk block. To see what losing production costs after a shutdown, run the
settlement instead.

[Continuous mining](../runs/continuous-run.md) · [Latency](../runs/command-latency.md) · [Risk](../runs/telemetry-risk.md) · [Comparisons](../runs/comparative-run.md) · [Proposals](../runs/bounded-proposal.md) · [Multiple workers](../runs/multi-asset-run.md) · [Demo reports](../evidence/demo-report.md)

## Exit codes for autonomy-cli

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
