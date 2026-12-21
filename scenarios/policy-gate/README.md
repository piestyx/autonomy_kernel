# Asking for too much iron

There's 100 iron in the seam. Why did the request for 20 fail?

```sh
cargo run -q -p autonomy-cli -- export-artifact policy-gate lines
```

Look at event 5. The limit is ten per load, so the policy records
`PolicyRejected` with `MineQuantityLimitExceeded`. The request never
reaches the miner. The same policy keeps one unit of battery in reserve
and rules out disabling or repairing the worker.

The scenario tries again with ten. Mining takes one tick and the deposit
takes another. The rejected request cost no battery and no time.

Compare that with [worker failure](../worker-failure/README.md), where
the request actually reaches a disabled miner.
