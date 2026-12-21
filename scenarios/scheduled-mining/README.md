# Scheduled mining

The miner can reach both the iron and the depot from the starting
square. In [the first run](../mining-bootstrap/README.md) we sent it
for a walk anyway.

```sh
cargo run -q -p autonomy-cli -- run-scenario scheduled-mining
cargo run -q -p autonomy-cli -- export-artifact scheduled-mining lines
```

This time the scenario gives the miner a job, then asks the scheduler
what to do next. It picks `Mine`. Once the miner is carrying the ten
iron, the scenario assigns the deposit job and the scheduler picks
`Deposit`. Neither job needs a move.

There are 14 events but only two ticks. For each job, look for
`SchedulerEmitted`, `PolicyAccepted`, `ActionRequested` and
`ActionApplied`. Only the last of those changes the world.

[The scheduler tests](../../crates/autonomy-sim/src/scheduler.rs) cover
longer journeys. The miner takes one step at a time, along x first,
then y.
