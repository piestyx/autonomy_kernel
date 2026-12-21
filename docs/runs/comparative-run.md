# When does the order arrive?

```bash
cargo run -q -p autonomy-cli -- list-comparative-runs
cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3
cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3
```

Both examples allow ten steps and set a delay of three ticks. Read
`objective_satisfied` alongside `risk_blocks`. Avoiding a dangerous dig
can still leave the store empty.

## The first order arrives late

In `manual-vs-autonomy-risk`, the operator submits two orders at tick 0.
The ground becomes unsafe at tick 2. At tick 3 the queue hands over the
first command, so `manual_commands_applied` is 1. The risk check prevents
the dig.

The local worker has already mined and deposited one batch by tick 2.
It stops before requesting another dig. Neither crew meets its target.

## The response arrives late

In `latency-critical-mission`, the manual crew requests a change of plan
when it detects the hazard. The run stops at the risk block at tick 2.
Neither of the two queued commands has arrived. The local crew interrupts
work and uses a second assignment already in the plan. It stores ten iron
and reaches the target at tick 8.

Each branch has its own replay result and [capsule](../evidence/run-capsule.md).
These examples end at different ticks. For a comparison where the clock
keeps running after a shutdown, try [Red Relay](red-relay.md).
