# Reading a fixed scenario

```bash
cargo run -q -p autonomy-cli -- operator-report policy-gate
cargo run -q -p autonomy-cli -- operator-report scheduled-mining lines
```

Why does `policy-gate` show one policy rejection and zero rejected actions?
Event 5 catches an oversized mining request before it reaches the reducer.
Events 8 and 11 record the corrected dig and deposit. Ten units of iron
reach storage in two ticks.

The report runs a [registered scenario](../runs/scenario-registry.md).
It gives the starting and finishing stocks, worker counts, important events
in ID order, acceptance criteria and the results of replay, verification
and manifest validation. Markdown is the default. Use `lines` for a diff.

For the individual links between a decision, assignment and action, try
`export-artifact`. The [run capsule](run-capsule.md) includes the graph and
the fingerprints. For comparisons between crews, use a [demo report](demo-report.md).
