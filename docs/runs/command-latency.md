# Waiting for instructions

```bash
cargo run -q -p autonomy-cli -- list-latency-runs
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 3 3
cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3
```

The last two numbers are the step limit and the delay in ticks. At tick 0
the operator queues three pairs of mine and deposit commands. All six
become eligible at tick 3. The worker spends the first three steps waiting,
so the shorter run ends with all six commands pending.

With ten steps available, the worker takes one command at a time in
submission order and finishes at tick 9. The delay applies once to the
whole batch. A command submitted later, say at tick 3 with four ticks of
delay, would first be eligible at tick 7.

The log records submission and application separately. Replay changes
the world through worker actions, including the waits. A command can reach
the worker and still be [blocked by current conditions](comparative-run.md).
