# Red Relay

I’d keep the clock running after the landing decision. If you’re watching
the crew that waited for Earth, you’ll see the water level go past the
98 units they needed. By then the people who needed it are still in orbit.

They get one chance to land, at T128. As well as the water, they need
a commissioned habitat, a working feeder and a primed pump. Each tick
is a minute. The landing trial ends at T152. [The second shift](second-shift.md)
picks up there with a garden to build and people to keep supplied.

## Launch

From the workspace root, run `./ui/relay.py` or `/usr/bin/python3 ui/relay.py`.
The launcher uses Cargo and system Python 3.10+ with GTK 3, PyGObject and
Pycairo. The relevant Ubuntu packages are `gir1.2-gtk-3.0`, `python3-gi`,
`python3-gi-cairo` and `python3-cairo`. A display is only needed for the window.
Run `/usr/bin/python3 -m unittest discover -s ui -v` to test the viewer.
The window test skips when there is no display.

The Rust binary has no graphics dependency. These commands run both crews.

```bash
cargo run -q -p settlement
cargo run -q -p settlement -- --trace --lag 3
cargo run -q -p settlement -- --sweep
cargo run -q -p settlement -- --fault off
cargo run -q -p settlement -- --trace --fault 13 --reserve 19 --lag 0
cargo run -q -p settlement -- --trace --at 1:shelter --at 2:water
cargo run -q -p settlement -- --trace --reserve 13 --at 7:echo
cargo run -q -p settlement -- --trace --reserve 40 --repair 3 \
  --at 6:-sol --at 21:+sol --at 70:-kit --at 99:+kit
```

Use `--help` for bounds. Each `--at` appends a timed input. A minus takes a
worker offline with its load intact. A plus restores it. `echo` substitutes
Ada's previous result for this minute's completion. `water` and `shelter` are
operator orders subject to the one-way link delay. The other changes belong
to the experiment and happen at the specified minute. Same-minute inputs
retain their argument order. There is at most one feeder failure.

## Try it

- **Space** pauses or plays. Step with the arrows, drag the timeline, click a
  log entry to revisit its minute, or scroll for older events. **R** runs
  the same schedule again. **Home** and **End** jump to the endpoints.
- **Tab** swaps crews without changing time. Click a robot to inspect its
  route, power and load. **Compare B1** marks the other crew's battery when
  the routes diverge. The map shows Mars. The log distinguishes a decision
  applied on Mars from a report received at Earth.
- **Send from Earth** submits a priority at the next minute and pauses there.
  Protect water requests a fresh diversion assessment on arrival. Reserve for
  hab recalls a battery still in transit. Neither can unplug a connected cell.
  The operator sees the whole experiment. Only the automatic Earth controller
  is restricted to delayed alarms.
- **Experiment** changes both runs. Parameter edits rerun the schedule from
  T0 and return to the selected minute. A service change applies next minute.
  Rewinding preserves scheduled future inputs. Undo removes the most recently
  added timed input. **Trials** lists the schedule and offers six starting
  conditions, including the default reset.
- The lower table forecasts the landing, even during early playback. Each
  coloured column comes from two complete runs at that delay, green for a
  clearance and red for a miss. Hover to preview, click to apply. The table
  uses the same inputs including any HQ orders, whose arrival times therefore
  move with the link. No robot sees the forecast.

## What happened

With a nine-minute link, the feeder fails at T7. Ada is six steps along
the habitat road. Returning via the foundry and reaching the pump takes
13 steps. Sol needs 17 steps and 12 repair actions. That puts the repair
at T35, four minutes beyond the pump's first unsupported draw at T31.

| Control | Battery at pump | Battery at habitat | Habitat live | Water at T128 | Landing |
| --- | --- | --- | --- | --- | --- |
| Local | T20 | T62 | T109 | 120 | Cleared |
| Earth | Never | T17 | T87 | 88 | Missed |

The two crews start with identical equipment and instructions. Only one
can divert B1 on its own. Both repair the line and protect the pump.

Earth hears the alarm at T16. Its reply reaches Mars at T25. The cell
is already connected in both runs. In the Earth run the automatic trip
vents 16 water and costs 16 production minutes. The pump resumes at T47.
The local crew avoids the trip but Kit waits for power before welding the
walls. Ada recovers B1, tops it up at the foundry and finishes the delivery.

With two minutes each way Earth replies at T11 and B1 connects at T28.
At three minutes the reply reaches Ada at T13. The detour now takes 19
steps and there are only 18 minutes of reserve. Each minute of waiting
outbound costs a minute of reserve and adds a step to the return.

**The cost of caution** reverses the result. Sol is unavailable until T21.
With 40 minutes in reserve and only three repair actions, the feeder comes
back at T40 without a trip in either run. The local controller had already
committed B1 to the pump at T20. Kit's T70–98 outage compounds the delay.
The Earth crew commissions at T116, the local crew at T143. Neither
controller knew when Sol would return.

## Where the materials go

I’d try taking Dex offline before the first crate leaves the mine. Kit
can still lay the pad. There’s a panel on site already. For the walls and
roof, Kit has to come back to the foundry and collect the other two. Leave
Dex there and you’ll find out how much use a fully charged battery
is without anything to weld.

| Job | Cost or output |
| --- | --- |
| Mining | Two ore crates in the seam. Three actions to extract each one. |
| Firing a panel | One crate and four power per minute for three minutes. |
| Building | Six actions per stage. The walls and shell each use six power from B1. |
| Commissioning | Eight water. |
| Working or walking | One unit per action from a worker’s 52-unit pack. |
| Solar | Two power a minute up to 64. Workers and B1 recharge here via the foundry. |
| Pumping | One water a minute. With the feeder down, the pump draws one power from B1 if connected, then from its own reserve. |
| Restarting | A trip vents up to 16 water. Purging takes 12 minutes with the feeder working. |

For the order of events within a minute, see [how it works](../architecture/architecture.md).
