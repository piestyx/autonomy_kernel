# Two ways to read a mining run

```bash
cargo run -q -p autonomy-cli -- list-demo-reports
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo lines
cargo run -q -p autonomy-cli -- demo-report latency-critical-mission-evidence markdown
```

The first report puts [two crews](../runs/comparative-run.md) and a
[scripted adviser](../runs/bounded-proposal.md) side by side. The delayed
command reaches unsafe ground. The local crew stops before requesting
another dig. Neither reaches the stockpile target. The adviser suggests
three things, including a stop. The kernel still checks the work.

The second report shows what happens when there is another job to do.
Look for `complete_degraded`. The local crew loses the original dig but
finishes the job elsewhere.

Use Markdown to read the reports and `lines` to compare runs. For example,
these three lines from the first report explain why counting rejected actions
alone can be misleading.

```text
manual|risk_blocks|1
autonomy|risk_blocks|0
autonomy|objective_satisfied|false
```
