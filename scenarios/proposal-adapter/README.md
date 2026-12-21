# Asking for a stockpile

What would a planner need to tell the miner? Here are two attempts
at the same job. Both are [written into the scenario](../../crates/autonomy-replay/src/scenario.rs),
so you can try this without a language model.

```sh
cargo run -q -p autonomy-cli -- export-artifact proposal-adapter lines
```

The first attempt asks for copper. The parser rejects it at event 2
and no work gets assigned. The second asks for iron.

```text
objective=maintain_stockpile
resource=iron
minimum=10
worker_id=1
resource_node_id=1
storage_id=1
mine_quantity=10
```

At event 5 the kernel accepts the proposal. There's still nothing
in the depot. Follow the mining and deposit assignments through
[the scheduler](../scheduled-mining/README.md) and the policy checks.
It's event 19, the deposit, that puts ten iron in storage.

For the input rules, see [the parser and its tests](../../crates/autonomy-sim/src/proposal.rs).
