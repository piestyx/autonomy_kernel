# Changes

## Since v0.5.0

- [Red Relay](docs/runs/red-relay.md) follows four workers through a feeder
  failure and a landing attempt. Run it in a window or compare the same two
  crews from the terminal.
- [The second shift](docs/runs/second-shift.md) picks up after landing.
  Try building the garden first, cut the radio link and see how long it
  takes Earth to find out the pump has frozen.
- [Long run](docs/runs/long-run.md) follows the same four robots for up
  to 14 sols. Catch up in the journal, go back to a repair or ask the
  crew to save power for the water supply overnight.
- In [Recovery plans](docs/runs/recovery.md), Kit can turn part of a building
  into a drill spare. Try the same breakdown with seven sets of orders,
  or send one yourself while the crew are working.
- [Lifeline](docs/runs/lifeline.md) lets you strand a worker, compare
  a tow with a field restart and check the crew’s decision against
  what happened. Try `./ui/relay.py --lifeline` or press **L** in a long run.
- [Dispatch](docs/runs/dispatch.md) lets robots take over a delivery when
  the carrier breaks down. Run `./ui/relay.py --dispatch` or press **D**
  in a long run. Try servicing worn drives and keeping power for the pump.
- In the earlier grid experiments, a telemetry change due between two
  workers now stops the batch so the second worker gets a fresh decision.
- A completion for one destination could previously authorise a move to
  another. `WorkerAdapterActionResult` now carries `request` and `status`.
  Callers can read `result.request.adapter` and `result.request.action_kind()`.
  Exports containing these results include the full action, so fingerprints
  for those custom streams can change.
- The [grid command guide](docs/cli/cli.md) replaces the separate demo
  scripts. The old release checklists are still in the tagged revisions.

## Earlier versions

| Tag | What to look at |
| --- | --- |
| v0.5.0 | Worker capabilities, simulated replies and mission snapshots |
| v0.4.0 | Risk windows, task dependencies and recovery |
| v0.3.0 | Local decisions against mission goals |
| v0.2.0 | Delayed commands, risk changes and paired runs |
| v0.1.0 | Mining, failure, policy checks and replay |
