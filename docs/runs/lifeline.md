# Who rescues the rescuer?

Ada’s gone to fetch Kit. Watch the two of them coming down the
workshop road.

```bash
./ui/relay.py --lifeline
```

At T668 Ada packs up as well.

![Dex towing Kit past Ada, who has broken down on the same stretch of road.](lifeline.png)

There’s only one tow bar. Dex gets Kit working at T680, goes back
for Ada and gets her going at T693. Neither of them had to leave
anything behind.

Press **L** and go back to the decision at **T643**. Pick **Check
outcome**. The crew allowed 32 minutes and 22 power to get Kit back.
It took 38 minutes. Between them Ada and Dex used 43 power getting
both robots home. You can go back to the original call and watch
it again.

## Why was Kit out there for so long?

Pick **Compare policies → Leaking pump → Triage, Local**. This is the
same run without Ada’s breakdown. Pause at T511 and press **L**.
Sol could get Kit working again in 19 minutes. I’d let Kit wait.

![The crew compare keeping Sol on the pump with two tows and a field restart. All three trips risk cutting the water supply.](triage.png)

The grid has 40 power left. There’s enough to fix the pump. Sending
Dex instead of Sol would still mean charging from the same grid.

I tried all three orders with a nine-minute delay each way. These
are the results at the end of the sol. A cut is one unit of water
the settlers went without.

| Control | Order | Kit out | Pump out | Water cuts | Panels fitted |
| --- | --- | ---: | ---: | ---: | ---: |
| Local | Stand down | Still out | 33 min | 0 | 18 |
| Local | Triage | 164 min | 33 min | 0 | 27 |
| Local | Rapid | 19 min | 166 min | 4 | 28 |
| Earth | Stand down | Still out | 166 min | 5 | 18 |
| Earth | Triage | 170 min | 166 min | 5 | 28 |
| Earth | Rapid | 157 min | 188 min | 6 | 28 |

The forecast for the fastest trip said seven cuts. In the run the dust
cleared at T643. The crew couldn’t have known that at T511. The local
crew had already fixed the pump by T544 under Triage. The other crew
got permission to start at T588.

```bash
cargo run -q -p settlement -- --sols 1 --seed 33 --at 511:strand-kit --rescues
cargo run -q -p settlement -- --sols 1 --seed 33 --at 511:strand-kit --at 668:strand-ada --trace
cargo run -q -p settlement -- --sols 1 --seed 33 --at 511:strand-kit --at 668:strand-ada --brief 675
```

The last one is what I’d give an adviser on Earth. The latest reading
is from T666. Ada’s still on her way to Kit as far as Earth knows.

## Try your own

In any [long run](long-run.md), press **L** and pick a robot under
**Simulate a breakdown**. It stops next minute, wherever it is,
with its current load and charge. **Tab** swaps crews. Close Lifeline
to play or step through the trip. **Next handover** skips to a change
of job on the rescue or [recovery](recovery.md).

- **Triage** is the default. Try leaving everyone on their jobs,
  then try each available helper and method for 160 minutes.
  Reject trips that mean more water cuts, missed meals or time
  with a site down, or fewer people landed. Of the trips left,
  prefer fewer cuts, fewer missed meals, more residents, less
  downtime, then speed and lower power use, in that order.
- **Rapid** takes the quickest trip the crew can finish in that
  time. A tie goes to the one using less power.
- **Stand down** leaves the robots on their usual jobs. It can recall
  someone on the way out. Once the tow bar or jump leads are on,
  they finish the job.

Orders travel from Earth and expire after 60 minutes. A blackout stops
the radio clock. The local crew can start on their own authority.
The other crew need the SOS to get to Earth and clearance to come
back. Both check the job again on Mars.

**Compare policies** sends each order at T1. Every row keeps your
later orders, worker changes, weather and delay for that case.
Click a row to play the whole run. The robots don’t get this table.

At the terminal use `--at 1:rapid`, `--at 1:stand-down` or
`--at 1:triage`. Try `strand-ada`, `strand-dex`, `strand-kit`
or `strand-sol`. Taking someone off duty with `-kit` is still a
maintenance decision. The crew leave Kit alone until `+kit`.
Restoring a stranded robot yourself clears the call without counting
it as a rescue.

Press **D** to [try taking the load first](dispatch.md). Pick **Six
meals** and compare how long Ada waits with how long the people at
the quarters wait. You can switch on drive wear there too.

## A minute either way

Send the same cancellation at T657. Give it eight minutes to get
there, then nine. Watch Ada on the local crew at T665.

```bash
cargo run -q -p settlement -- --sols 1 --seed 33 --lag 8 --at 511:strand-kit --at 657:stand-down
cargo run -q -p settlement -- --sols 1 --seed 33 --lag 9 --at 511:strand-kit --at 657:stand-down
```

With eight minutes the order reaches Ada just as she’s about to
hitch Kit up. She stops. With nine, she’s already attached and
finishes the tow. Kit’s working again at T674.

## Three more to try

**Last spare** stops Kit on the way back with the only panel that
could get the drill working. Sol restarts Kit in the field.
The drill is back after 67 minutes. Leave Kit there and it’s still
broken 885 minutes later.

**Food run** stops Ada with six meals. Leave her there and nine
meals go missing over seven sols. Try training Dex before it happens.
With a second carrier all twelve people get fed even if Ada stays put.

**Seven sols** gives them eight breakdowns. Leave the window open.
Press **J** to check the journal. With local control and Triage I got
all eight back, 112 panels fitted, ten residents and no cuts or missed
meals. Rapid got through the same building work and used less
rescue power, but cost four water cuts.

```bash
cargo run -q -p settlement -- --sols 1 --seed 2 --at 1:reuse --at 1:-dex --at 800:+dex --at 620:strand-kit --rescues
cargo run -q -p settlement -- --sols 7 --at 7224:strand-ada --rescues
cargo run -q -p settlement -- --sols 7 --at 1:train --at 7224:strand-ada --rescues
cargo run -q -p settlement -- --sols 7 --seed 33 --at 511:strand-kit --at 668:strand-ada \
  --at 1898:strand-sol --at 3940:strand-dex --at 5900:strand-kit --at 7224:strand-ada \
  --at 8145:strand-sol --at 9472:strand-ada --rescues
```

## Where the estimate falls short

I tried breaking down each worker when the pump failed on sol one,
using seeds 1, 5, 9 and so on up to 81. In those 84 local runs,
Triage brought everyone back. It cost 79 water cuts against 123
for Rapid. The extra wait came to 1,324 robot minutes.

There’s one I’d come back to. At T331 Dex stops at the foundry with
ore aboard. Ada gets Dex working again in five minutes. The crew fit
26 panels instead of 11. But at T500 there’s a water cut they’d
have avoided by leaving Dex alone. Their estimate only went up to
T490.

```bash
cargo run -q -p settlement -- --sols 1 --seed 69 --at 331:strand-dex --rescues
```

I’d like to see what happens if the crew put a little power aside
for the next night before they decide who to send.
