# Leave the last bolt in

I’d been looking at the ore counter. There were 136 crates left.
Every one of them was underground and the drill was broken.

```bash
./ui/relay.py --rescue
```

This starts [Long run](long-run.md) just before the drill goes.
Leave Kit selected. The radio is down, Dex is off duty and Sol
has nothing to repair the drill with.

![Kit taking a striped panel from the garden back to the foundry during the blackout.](salvage.png)

## Follow the panel

Click **Next handover** to skip the walks. **Tab** swaps crews at
the same minute. **J** lets you look back through the journal.

| Minute | Local control |
| --- | --- |
| 596 | The drill fails. Kit goes to fetch a panel from the garden. |
| 616 | The panel comes off. The garden stops growing food. |
| 627 | Kit finishes converting the panel into a spare at the foundry. |
| 655 | Sol gets the drill working. The radio is still down. |
| 800 | Dex is back. At last there’s someone to use the drill. |
| 835 | Ada delivers a new panel to the garden. |
| 849 | Kit finishes welding it in. |
| 867 | Sol restarts the garden. |

That’s a long time to go without a harvest. Press **P**, pick
**No spares**, then **Wait for Dex**. Kit goes as far as the last bolt
and waits for Dex to come back on duty. Nobody’s told Kit when that
will be.

I tried four ways of getting through the first sol with local control.

| Order | Drill working | Garden or still out | Food left | Water left |
| --- | ---: | ---: | ---: | ---: |
| Leave intact | Still broken | 0 min | 15 | 143 |
| Crew chooses | T655 | 251 min | 11 | 98 |
| Wait for Dex | T839 | 107 min | 13 | 96 |
| Still only | T665 | 261 min | 15 | 74 |

The crew who wait for Earth get the drill working at T775 with
**Crew chooses**. That’s two hours after the local crew and still
25 minutes before Dex gets back. Try restoring Dex at T650 instead.

## What would you be willing to lose?

**Crew chooses** looks for a panel on an unfinished building first.
If there’s more than one, Kit takes the shortest round trip via the
foundry. Try **Unfinished nursery**. The pump used the last spare.
Kit can undo a little building work and keep both services running.

Otherwise the crew compare how long the stored food and water would
last without production. The garden needs at least eight food left
in store before Kit can take a panel. The still needs a working pump
and 32 water above the drinking reserve. **Garden only** and **Still
only** restrict the choice. They can leave the crew stuck.

**Wait for Dex** adds the wait when a working service would have to
stop. Once the panel is off, the crew owe that site a replacement.
Try taking Kit offline at T620. The panel stays with Kit.
Or try [stranding Kit on that road](lifeline.md) and see who can help.

## A minute too late

Switch to **Earth control**. Compare these two instructions.

```bash
./ui/relay.py --sols 1 --seed 2 --at 1:-dex --at 800:+dex --at 1:reuse --at 727:protect
./ui/relay.py --sols 1 --seed 2 --at 1:-dex --at 800:+dex --at 1:reuse --at 728:protect
```

The first cancellation arrives at T736, just as Kit is about to take
the panel out. The garden keeps going. The drill stays broken.
The second arrives at T737. Kit’s already carrying the panel.

## Who feeds the new arrivals?

![The same two failures with seven sets of orders. Only the last row gets everyone fed in this run.](recovery-plans.png)

Pick **Both outages**. Once the drill’s sorted, there’s another
problem on sol five. Ada stops working. Now try **Crew chooses +
train**. Dex takes a spare panel to the workshop, fits a food rack
and spends twelve minutes there getting ready for the extra job.
He can cover the food run while Ada’s away. Building deliveries still
have to wait.

The table runs seven alternatives for both crews. **Current run**
keeps your settings and replaces only salvage and training orders at
T1. The other tabs use fresh seven-sol schedules. Pick a row to watch
it. **Restored** is when the first donor got its panel back and was
ready to use again. **Offline** counts minutes with at least one
equipment fault. The journal records the time a donor went without
its panel separately.

The buttons below the table send orders to the run you were watching.
The order leaves next minute and has 60 minutes to get there.
**Leave intact** stops new removals. It can’t put a panel back.

## From the terminal

```bash
cargo run -q -p settlement -- --sols 1 --seed 2 --at 1:-dex --at 800:+dex --plans
cargo run -q -p settlement -- --sols 1 --seed 2 --at 1:-dex --at 800:+dex --at 1:standby
cargo run -q -p settlement -- --sols 1 --seed 2 --at 1:-dex --at 800:+dex --at 1:reuse --brief 745
cargo run -q -p settlement -- --sols 7 --seed 3 --at 2700:-dex --at 4765:+dex --plans
cargo run -q -p settlement -- --sols 7 --seed 2 --at 1:-dex --at 800:+dex --at 7200:-ada --at 1:reuse --at 1:train
```

Salvage starts off disabled. Send `reuse`, `standby`, `garden-only`,
`still-only` or `protect` to change it. Send `train` separately for
Dex. The workshop has to be open and there must be another spare
left in the yard. These are simulated jobs. The comparison is for
you. Neither crew gets to see how the other trials turn out.
