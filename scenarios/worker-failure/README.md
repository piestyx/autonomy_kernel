# A breakdown at the seam

The miner has just reached the iron when it breaks down. What happens
to the job if we ask it to carry on?

```sh
cargo run -q -p autonomy-cli -- export-artifact worker-failure lines
```

Events 10 and 11 are worth a look. The request to mine ten iron gets
as far as the reducer, which records `ActionRejected` because worker 1
is disabled. The clock stays at tick 2 and all 100 iron is still there.

The scenario calls for a repair. `RepairWorker` puts the miner back
in service at the same spot with its battery and load unchanged.
The second request succeeds and the miner brings ten iron back to
the depot.

The run ends at tick 6. The two extra ticks compared with
[the original trip](../mining-bootstrap/README.md) went on disabling
and repairing the miner.
