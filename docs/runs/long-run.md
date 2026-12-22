# Leave them to it

I took Ada off duty for a couple of days and the people in the new
quarters missed nine meals. There were 51 units of food left.
All of it was over at the garden.

![Kestrel Basin at night on sol seven. Ada is at the quarters, where she’s left nine units of food.](long-run.png)

## Come back in a bit

From the [same setup as Red Relay](red-relay.md), run

```bash
./ui/relay.py --sols 7
```

It starts playing straight away. A sol here lasts 1,480 simulated
minutes, with daylight for the first 900. At 4×, seven sols take about
43 minutes. Click the speed to work your way up to 128× if you’d
rather have a look in a minute or two.

Keep the window open. The journal opens when the run finishes.
You can press **J** earlier. Pick a sol, then click a line on the
right to go back to that minute. **Tab** shows you what the other
crew did. **End** followed by **J** brings the full journal back.
**Add another sol** keeps the same history, up to 14 sols in all.
Closing the window or changing experiments clears it.

![The journal at the end of sol seven, looking back at the first pump repair.](journal.png)

## Who’s going to fix the drill?

```bash
./ui/relay.py --sols 3 --at 1800:-sol --at 2100:+sol
```

Sol is off duty from T1800. When the drill packs up at T1898, Kit
leaves the cistern, picks up a spare at T1910 and gets the drill
working again at T1926. Try **Grow first** near
the start of the run. Who can cover for Sol without a workshop?

I start both crews at the end of the same successful [second shift](second-shift.md)
and set the clock back to zero. Four people are living here. There’s a
new seam of 136 crates of ore. Each crate makes a panel. It costs a
panel to repair a fault, so Ada leaves a spare in the yard when she can.

| Stores first | Panels | What changes when Sol opens it |
| --- | ---: | --- |
| Accumulator | 12 | The grid can store 256 power instead of 64 |
| Workshop | 16 | Kit can cover for Sol. New repairs take six minutes on site instead of sixteen |
| Cistern | 20 | The tank holds 300 water instead of 144 |
| Nursery | 18 | The garden grows twice as much per harvest |
| Quarters | 24 | Eight more beds. Ada carries food over, six at a time |
| Beacon | 22 | The radio stays up through dust storms. Messages still take time |

**Grow first** moves the last three to the front. Orders from Earth
expire after 60 minutes in transit. A change of plan can turn Ada
round with a panel. Anything already delivered stays put.

Two people can land at minute 800 each sol, up to twelve in all.
They need clear weather, working equipment, finished quarters, 100
water and 18 food with at least two already at the quarters. To see
what happens when the deliveries stop, try
`./ui/relay.py --sols 7 --at 7200:-ada`.

## Why did fixing the pump sooner leave us short of water?

```bash
./ui/relay.py --sols 3 --seed 7 --at 1:grow
./ui/relay.py --sols 3 --seed 7 --at 1:grow --at 3500:guard
```

On sol three, the local crew fix the pump 68 minutes before the other
crew. Just after dark, at T3866, Ada and Dex both charge up. That leaves
nine units on the grid. By T3910 there’s nothing left to run the pump
or recover water. The other crew have to put off Dex’s trip. Their
grid lasts another 66 minutes.

**Guard nights** lets the crew put power aside if the water above the
48-unit reserve looks unlikely to last till dawn. In the second run
the local crew fit 18 panels that sol instead of 21. Everyone gets
their water. Click the button again to send a cancellation.

I tried seeds 1 to 12 for seven sols each, with a nine-minute delay
each way. These are totals of water people went without. A cut is one
unit of water. Offline time counts minutes with at least one fault.

| Orders sent at T1 | Local water cuts | Earth water cuts |
| --- | ---: | ---: |
| Stores first (default) | 21 | 38 |
| Grow first | 94 | 229 |
| Grow first and guard nights | 14 | 85 |

I’d still hesitate to leave that order in place. With seed 1 and
growth first, the local crew got twelve people down. With the guard
on they got ten. Have a look at the landing checks at T5240 and T6720.

## Back on Earth

```bash
cargo run -q -p settlement -- --sols 7 --brief 600
cargo run -q -p settlement -- --sols 7 --brief 630
cargo run -q -p settlement -- --sols 7
cargo run -q -p settlement -- --sols 7 --seed 1 --at 1:grow --at 1:guard
cargo run -q -p settlement -- --sols 1 --seed 2 --at 1:-dex --at 800:+dex
```

The first two are what I’d give an adviser on Earth. At T600 the
latest reading is from T509. The pump failed at T531. By the time
the news reaches Earth, the local crew have already fixed it.
The third command prints both journals. Both crews can isolate the
drinking reserve. Only the local crew can use a spare without waiting
for a reply. Add `--trace` for the individual deliveries and radio traffic.

Replace `1` after `--seed` to try a different storm schedule.
Use `--calm` to remove storms and site faults, or `--lag 0` to remove
the travel time. A blackout can still hold up a zero-delay order.
`grow`, `secure`, `guard` and `normal` are radio orders. Taking a
worker out of service or restoring one changes both runs immediately.

To break a drive instead, press **L** or use `--at 620:strand-kit`.
The crew can [send someone to fetch Kit](lifeline.md). Pick **Compare
policies → Seven sols** for a longer run with eight breakdowns.

Press **D** to [try a cargo handoff](dispatch.md) or switch on drive
wear. The journal records who took the load and when the drive was
serviced. **Next handover** steps through those changes.

In the last example the drill fails before Dex mines the first crate.
Sol needs a spare to fix it. Guess where the ore for the spare is.

I’d missed something. Kit’s already put four panels into the garden
and the still. [What if we take one out?](recovery.md)
