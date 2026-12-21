# Three trips to the store

```bash
cargo run -q -p autonomy-cli -- list-continuous-runs
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 5
cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10
```

The target is 30 iron in storage. An empty worker gets a mining assignment.
A loaded worker gets a deposit assignment. The scheduler chooses the next
action, policy checks it and the reducer applies it.

With five steps, the worker is carrying the last ten units when the run
stops. With ten steps available, it finishes after six. Look at
`steps_completed` and `stop_reason`. Both runs replay successfully.

Besides `max_steps_reached` and `objective_satisfied`, the driver can
report `driver_blocked`, `policy_rejected`, `reducer_rejected` or
`verification_failed`. Try [adding a delay](command-latency.md) to see
how much of that budget the worker spends waiting.
