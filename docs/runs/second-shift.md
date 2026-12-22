# The second shift

I thought I’d be watching Ada again. I ended up watching the two clocks.

![Kit welding the first panel at the still. The intake has frozen, but the last reading on Earth says the pump is running.](second-shift.png)

It’s T221 on Mars. The pump’s been out for 26 minutes. The last reading
I’ve got on Earth is from T180. As far as I know, everything’s fine.

If you’d like to leave the crew working for a few days, try
[Long run](long-run.md) after this.

## Try it

Pick **Second shift** in [Red Relay](red-relay.md) or run
`./ui/relay.py --colony`. Either way you start at T152, just after the
same successful landing. Both crews inherit the four robots, right down
to the charge in their packs, and 144 water. If you’d like to change
the landing itself, **Landing trial** takes you back to that experiment.
Switching experiments starts a fresh run.

- Click **HQ** above the water gauge. Leave the clock running through
  T190. Click **Mars** to see what’s happened since that last reading.
  The map and log always show the whole experiment.
- At T195 the pump freezes. Watch Kit leave the half-built garden.
  Follow Ada’s next delivery with **Compare Ada** on. Press **Tab**
  to swap crews without moving the clock.
- Try **Trials → One more minute**. There’s no blackout this time.
  At six minutes each way, Earth gets word back to Ada at T207.
  At seven, the reply gets there at T209. She put the panel down at T208.
  You can turn a carrier round. You can’t move a delivered panel.
- Take Sol offline. Kit can still finish both buildings. Neither of
  them will do you much good until you let Sol back in to start them up.

## Which would you build first?

The garden grows food. The still recovers water from the habitat.
You need both working and 15 food in store by T392. I’d also like
everyone to have had their full water allowance throughout.

Here’s what I got with a nine-minute delay each way and 55 minutes
off the air from T190. The intake freezes at T195 and thaws at T355.

| Who decides | Garden on | Still on | Food | Minutes on rations |
| --- | --- | --- | --- | --- |
| Local | T299 | T256 | 18 | 0 |
| Earth | T215 | T320 | 23 | 52 |
| Earth asks for the still at T153, either crew | T295 | T227 | 24 | 0 |

**Plan ahead** tries the same schedule with and without that early order.
Click any result to play it through. It keeps your service changes, radio
settings and orders, replaces the freeze time and adds the early order
if you picked the right-hand pair. These are five separate experiments.
The robots don’t get the results.

Look at the last row first. With a freeze at T210, even the local crew
are too late. Then look at the first row. If the intake never freezes,
building the still first costs 20 food. I’d quite like to know how often
the pump packs up before I decide what to do with those panels.

## What I’d give a language model

Try reading the brief before looking at the trace.

```bash
cargo run -q -p settlement -- --colony --brief 225
cargo run -q -p settlement -- --colony --trace
cargo run -q -p settlement -- --colony --rehearse
cargo run -q -p settlement -- --colony --silence 0 --sweep
```

The brief uses the last sample received by HQ in the Earth run. It gives
you the job, stocks, workers, progress, plan revision and a couple of
orders you could send. You can also leave well alone. The trace gives
you the view from both ends of the link, including what happened next.

There’s no language model in this. The stand-in gets an alarm with the
time, pump state and plan revision. It asks for the still when the intake
freezes and the garden when it thaws. Local can act on that reading
straight away. Earth has to wait for it, then get the answer back.
Both crews have the same protections. Turn **Freeze adviser** off and
try making the decisions yourself.

```bash
cargo run -q -p settlement -- --colony --no-adviser --at 153:still/0/183
cargo run -q -p settlement -- --colony --no-adviser --at 186:still/0/216 --trace
cargo run -q -p settlement -- --colony --freeze off --at 153:still/0/183
cargo run -q -p settlement -- --colony --at 210:-kit --at 223:+kit
```

Read `153:still/0/183` as “At T153, ask for the still first if we’re
still on plan 0. Forget it after T183.” The second example spends too
long in the radio queue. Check the log at T250.

An order can ask for `garden` or `still`. It gets at most 30 minutes
from dispatch. The window uses the revision HQ has heard about on
the selected run and sends the same request to both crews next minute.
HQ rejects unknown future revisions and invalid expiry times. Mars
checks the revision, expiry, pump and panels on arrival. The adviser
can’t unfreeze the pump, spend the drinking reserve or tell a robot
it’s completed a job.

## Where it all goes

- A survey opens up four more crates of ore at T153. Dex mines them
  and takes them back to the foundry. Firing each panel costs 12 power.
  Ada takes them out one at a time. Kit spends six minutes welding each
  of the two panels per building. Sol can set off while Kit finishes up.
- The solar array still supplies two power a minute. The workers now
  charge for the trip and the work they expect to do. I tried filling
  every pack. Kit spent much of the shift waiting for power while
  perfectly good panels sat on the ground.
- The habitat needs one water a minute. The pump supplies one while it
  works. The still recovers the habitat’s draw three minutes out of four,
  using one power each time. The crew leave the last 48 water sealed.
  Every missed draw counts as a minute on rations.
- Four minutes of irrigation cost four power and one water and produce
  one food. While the intake is frozen, irrigation stops at 54 water
  to leave a little more for the habitat.

These are convenient numbers for a short run. I haven’t tried growing
anything in four minutes.
