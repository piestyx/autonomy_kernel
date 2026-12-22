# How it works

If you pause just as the feeder fails, where is the battery? Who has it?
How long would the walk take? Who’s qualified to fix the feeder? You can
answer all four from the state on Mars. The crew don’t get to look ahead
to see when a worker is going to come back on duty.

## One minute in Kestrel Basin

Start with [the reducer](../../crates/settlement/src/kernel.rs). It advances
time once a minute, even if nobody can work. Here’s the order in which it
does things.

1. Apply the experiment changes, send any new orders and take a reading
   for Earth. Deliver the messages due this minute in the order they were
   sent. An alarm and the answer each take one trip. A zero-delay answer
   can take effect immediately.
2. [Decide what to do](../../crates/settlement/src/control.rs). Compare
   the time left on reserve with the repair estimate and the walk to the
   pump. Check the battery, the carrier and the current instructions.
   The local crew can act on a new alarm themselves. Both crews can turn
   down an order that’s no longer safe.
3. [Ask each worker](../../crates/settlement/src/worker.rs) for one action.
   All four start with the same view. The reducer handles their replies
   in the order Ada, Dex, Kit, Sol. It checks the reply against the minute,
   worker, observation and exact request. It then checks current risk,
   permission and mechanics. If two robots want the last bit of power,
   only one can spend it.
4. Run the foundry and pump. A repair completed this minute counts before
   the pump draws power. Check the landing after production at T128.
   Send reports back to Earth.

The event for that minute contains the timed inputs, four replies and notes
about what happened. Replay starts with the same [world](../../crates/settlement/src/world.rs),
runs the decisions again and uses the recorded replies. It checks the event
order, inputs, notes and final state. A refusal can be a perfectly valid
event. It costs that worker a minute.

## After the landing

[The second shift](../runs/second-shift.md) runs that first landing
through the same reducer with local control and a nine-minute link.
Both crews start from this point. A [plan](../../crates/settlement/src/colony.rs)
changes the order of the building work. The workers still choose their
next actions. Ada can change direction with a panel. Kit finishes a weld
already under way. Sol can meet Kit on site but can’t start a building
until both panels are in place.

The radio carries alarms, orders, reports and the minute and revision of
each sample. T152 is the shared starting reading. The blackout pauses
transit in both directions. When a sample arrives, HQ can read that
minute’s immutable replay frame. The brief only looks at the last
frame HQ received, so a failure you’ve scheduled for later can’t
give the answer away.

## The next morning

[Long run](../runs/long-run.md) starts with the same local T392 handover
for both crews. The [reducer](../../crates/settlement/src/campaign/mod.rs)
resets the clock, opens a seam of ore and takes one minute at a time.
The weather depends on the seed and the minute. Only the current weather
reaches the crew. Repairs need permission, a worker on site, a spare and
power. A new failure can interrupt work on an older one.

The [radio](../../crates/settlement/src/campaign/radio.rs) stops in a
blackout. The repair permit names the incident by the minute it began.
Late permission for an old leak can’t release a spare for a new one.
The night order works differently. Once it arrives, the
[crew](../../crates/settlement/src/campaign/crew.rs) can hold back
power every evening until Earth cancels. The estimate uses the water
in the tank, the number of residents and the draws still due overnight.

The [journal](../../ui/tour.py) indexes both replays in memory. Adding
a sol runs Rust again with the same inputs and a later end time.
The [CLI tests](../../crates/settlement/tests/sols.rs) check that even
an order in flight survives that change. The [balance tests](../../crates/settlement/src/campaign/tests.rs)
account for water, food, materials and energy each minute.

## Borrowing a panel

[Recovery](../../crates/settlement/src/campaign/recovery.rs) needs two
permissions. Earth decides whether to allow salvage. The repair permit
covers a particular drill failure. The crew still check the stock,
source, worker and return charge. The last bolt is the point at which
the panel moves from the building to Kit. A cancellation that gets
there a minute later leaves a real part to carry and a hole to fill.

The foundry converts that part into one spare. The next panel from the
mine goes back to the donor. The [tests](../../crates/settlement/src/campaign/recovery_tests.rs)
count the four inherited panels, the new seam, stock on site, cargo,
completed work, spent spares and Dex’s food rack. They also stop Kit
mid-delivery and change the donor in a recorded reply.

[Plans](../../crates/settlement/src/campaign/plans.rs) runs the same
reducer twice per row. The player sees the whole comparison. An
adviser on Earth gets the last delivered sample, recent messages and
its own orders. The robots only see the orders that have arrived.

## Sending help

A [drive fault](../../crates/settlement/src/campaign/rescue.rs) opens
a call identified by worker and minute. A late reply can’t clear
a later fault on the same robot. A service hold cancels the call.
There’s one harness. If the helper breaks down as well, both robots
stay where they stopped and the crew can reconsider both calls.

[The controller](../../crates/settlement/src/campaign/triage.rs) tries
each trip on a copy of the current world. The copy runs the same
worker checks, charging, repairs, production, rationing and arrivals
as the live run. It knows when the sun goes down. It keeps the current
dust level and permissions, discards the radio queue and never sees
the weather seed, future inputs or the end time. Drive wear continues
if enabled. After a handoff and delivery the forecast can try one
more tow or restart within the original 160 minutes. The live crew
choose again when the load arrives.

The crew reconsider a wait every ten minutes. They review an outbound
trip after 40 minutes. A new call, site failure, change in dust,
clearance or rescue order can bring the review forward. The reducer
still checks the helper and casualty before each step.

- An empty worker can tow. Travel costs one power per step, hitching
  costs one and pulling costs two per step. A reset takes three minutes
  and three power at the foundry. The casualty keeps its charge.
- Sol can restart a drive on the road. Kit can too once the workshop
  opens. Each of four pulses costs four power and passes up to three
  into the stopped robot’s pack.
- A helper can come home to charge first. Rescue charging leaves at
  least eight on the grid and honours any higher night hold. The
  helper has to keep enough charge to get home.

[The decision table](../runs/lifeline.md) shows the forecasts.
Checking an outcome advances the viewer and pins the original estimate
beside the replay, including any later surprises. The separate
`--rescues` comparison runs all three opening orders for both crews.

### Passing a load

[A handoff](../../crates/settlement/src/campaign/freight.rs) needs
clearance for the current call, a suitable empty helper and an exact
match on road and offset. One minute and one power move the load
between racks in a single reducer step. The original owner stays
on the manifest if the new carrier breaks down too.

Dex needs a fitted rack to carry food. A repair spare needs a technician.
Kit or Sol can finish a borrowed panel at the foundry. Any empty helper
can carry ore or an uncommitted building panel. The reducer checks
the destination and work still needed when each reply arrives. A load
in transit survives a recall. A courier waiting for charge or larder
space lets another rescue go ahead.

[Drive wear](../../crates/settlement/src/campaign/wear.rs) follows
accepted movement. Exhausting a drive opens the same call as a simulated
breakdown. A rescue or a completed service resets it. Only one robot
can use the bay. Losing the worker frees the bay and forfeits the
work already paid for. The optional pump reserve limits routine
recharging and kiln work. Repairs and life support can still spend it.

[Dispatch](../runs/dispatch.md) compares complete runs for the operator.
Neither the workers nor the adviser’s delayed report see the results.

## What the window knows

[The viewer](../../ui/mission.py) runs the Rust binary locally and reads
the replay frames from stdout. Rewinding, changing speed or switching crews
only changes the view. Editing an input runs the experiment again for both
crews. It’s small enough to do all 42 runs for the delay chart while you
wait. The second shift adds [twenty runs](../../crates/settlement/src/rehearsal.rs)
for the planning table. A much larger colony would need a different approach.

You can see both crews and the forecast. The simulated Earth controller
only learns about an incident when its report arrives. That distinction
matters when you send an order yourself.

## The older experiments

The [grid world](../cli/cli.md) is useful when I want to try one thing
in isolation. Can a disabled miner spend power? What if a reply says the
robot moved, but the destination has since changed?

- [autonomy-core](../../crates/autonomy-core/src) holds the shared types
  and fingerprint function.
- [autonomy-sim](../../crates/autonomy-sim/src) handles grid actions,
  policies, assignments, worker capabilities and proposals.
- [autonomy-replay](../../crates/autonomy-replay/src) records events and
  replays them. The [control tests](../../crates/autonomy-replay/tests/control_regression.rs)
  show what happens when an action fails at each check.
- [autonomy-cli](../../crates/autonomy-cli/src) runs the grid scenarios.
  The optional [BEAM adapter](../../adapters/beam) can ask it to run a
  small selection of them.

A successful grid action advances the clock. Four workers could use up four
ticks in a batch, while four idle workers could leave the clock where it
was. The settlement has its own reducer so the pump loses a minute of
reserve either way. It shares the fingerprint function with the grid.
A fingerprint helps compare exports. It can’t tell you who produced them.

## Where the ideas came from

The [URML manifesto](https://github.com/URML-MARS/URML/blob/main/MANIFESTO.md)
got me thinking about how a robot declares what it can do.
[ToddlerBot](https://proceedings.mlr.press/v305/shi25a.html) is a useful
example of keeping observations and actions separate.
[JPL’s MEXEC](https://superintelligence.jpl.nasa.gov/public/projects/mexec/)
asks a question that comes up here too. What other work can carry on
when one job goes wrong?

## Checking a change

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo run -q -p settlement -- --sweep
cargo run -q -p settlement -- --colony --rehearse
cargo run -q -p settlement -- --sols 1 --seed 33 --at 511:strand-kit --rescues
cargo run -q -p settlement -- --sols 7 --seed 4 --at 1:wear --dispatch
cargo run -q -p settlement -- --sols 7 --seed 7 --at 1:grow --at 3500:guard
/usr/bin/python3 -m unittest discover -s ui -v
(cd adapters/beam && mix format --check-formatted && mix test)
git diff --check
```

The desktop test opens a window and skips if there’s no display. The
last adapter checks need Elixir and Erlang. Neither is needed for Mars.
