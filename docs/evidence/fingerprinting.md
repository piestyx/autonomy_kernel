# Comparing runs

```bash
cargo run -q -p autonomy-cli -- export-capsule scheduled-mining lines
cargo run -q -p autonomy-cli -- export-capsule proposal-adapter text
```

Two workers can leave the same amount of iron in storage after taking
different routes. If the final summaries agree, compare the event streams
as well. The [capsule](run-capsule.md) gives each part its own fingerprint.

| Field | Input |
| --- | --- |
| `initial_state`, `final_state` | Compact state summaries |
| `event_stream` | Ordered events with their payloads |
| `event_summary` | Counts and first and last event IDs |
| `causal_artifact` | Graph export |
| `capsule` | Whole line export except the capsule fingerprint line itself |

The [Rust helper](../../crates/autonomy-core/src/fingerprint.rs) uses 64-bit
FNV-1a on the canonical UTF-8 bytes, with offset basis 14695981039346656037
and prime 1099511628211. It prints `fp:` followed by 16 lower-case hex digits.

A change in formatting can change a fingerprint. Matching values are a quick
comparison, subject to collisions. Use [verification](verification.md) to
check the run itself. Fingerprints cannot establish who produced it.
