# Can I have your crate?

Ada’s broken down with six meals on board. There’s one left in the
quarters. Two people are due to land and we need at least two meals
there before they can come down.

```bash
./ui/relay.py --dispatch
```

Keep an eye on Dex. He’s only just learnt how to carry food.

![Ada passing the crate to Dex on the road to the quarters. The green arrows show where he’ll take it.](handoff.png)

At T8192 Dex takes the crate. That’s also when Earth first hears
about Ada. By T8200 he’s put it in the larder and the two new
arrivals are through the door. Clearance for the other crew to go
and help Ada reaches Mars a minute later.

I thought Dex would go back for her. Sol does it.

## Would you have left Ada there?

Press **L**. Find the decision at **T8183** and pick **Check outcome**.
The crew tried each trip for 160 minutes. The blue line shows what
actually happened. **Back to T8183** lets you watch again.

| What Dex does | Meals arrive | Ada working again | Rescue and delivery power | Residents |
| --- | ---: | ---: | ---: | ---: |
| Tow Ada home | T8220 | T8203 | 28 | 8 |
| Take her crate | T8200 | T8222 | 50 | 10 |

The second trip costs another 22 power and leaves Ada out there for
19 minutes longer. Try sending the order to train Dex at T8148.
One minute makes the difference. If he’s going to miss the landing
either way, he might as well fetch Ada.

Press **D** in a long run. Click a row at the top to replay the
whole experiment with different starting orders. The controls at
the bottom send orders to the crew you’re watching. **Tab** swaps
crews. The orders go to both of them and still need to get there.

- **Robot first** uses [Triage](lifeline.md). The load stays aboard.
- **Let crew decide** also tries taking the load and sending someone
  back for the robot. The crew compare water cuts, missed meals, people landed,
  time with a site down and panels fitted, in that order. If it’s
  a draw they get the robot working first.
- **Cargo first** asks for a handoff whenever one passes the checks.

All three can leave the robot where it is. They rule out a trip if
it would cost water, meals, a landing or more time without a working
site compared with waiting. They can only see as far as their forecast.
A helper needs an empty rack and enough power to get home.

## Three down

In **D → Three down**, pick **Cargo first** under local control.
Follow the ore, especially at T6261. Kit has just taken it from Dex
when Kit’s drive goes as well.

Sol’s the only one left working. Sol collects the same crate at T6284,
feeds the foundry, takes Ada’s panel to the beacon and gets Kit
working again. Kit goes back for Dex and Ada. Press **J** and pick
sol five to catch up.

That’s three handoffs, two loads delivered and three robots rescued.
I’d still have a look at **Robot first**. The whole crew spend 121
fewer minutes stranded between them and finish just as much building.

Two shorter runs are worth a look too. In **Pump spare**, Kit takes
the only fuse from Sol and finishes the repair at T1799. The water
draw is at T1800. In **First ore**, the material to fix the drill
is on the robot that usually feeds the foundry.

## Could we have avoided the breakdown?

Pick **Worn drives → Let crew decide → Prevent**. Watch Dex pull
into the foundry. Press **D** again to check the drives.

![Dex halfway through a service. The table above compares nine ways of running the same seven sols.](dispatch.png)

I’ve made up the wear figures. A step adds one, plus the dust
reading and another one for carrying a load or pulling a tow.
The warning comes at 1,100. At 1,200 the drive cuts out before
the next job. A passenger on a tow gets a free ride.

**Run on** leaves the drive alone until it fails. **Prevent** books
a service when the warning comes up and the worker can break off.
There’s one bay. A service takes twelve minutes and twelve power.
Send **Run on** halfway through and they’ll finish the job.

I tried this with **Bad timing**. With **Prevent**, Dex gets through
the week without a breakdown. At T1680 Sol has a spare for the pump
and an empty battery. The trip needs 20 power. There’s 11 on the
grid. The pump stays down for 264 minutes. We lose 15 units of water
and the quarters aren’t stocked for the landing at T5240.

**Cover pump** services the drives too. Once the accumulator opens,
the kiln and routine charging leave enough for a pump repair on top
of the usual eight power. The workshop brings that allowance down
from 39 to 29. Now Sol has 29 available at T1680 and gets the pump
going at T1694. All twelve people land.

I tried the three orders with **Let crew decide** for seven sols
each, using seeds 1 to 40 and nine minutes each way. These are totals
over the 40 runs per row. A water cut is one unit the settlers needed
and didn’t get.

| Control | Order | Services | Drive failures | Water cuts | Missed meals | Minutes with sites down |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Local | Run on | 0 | 241 | 14 | 0 | 15,526 |
| Local | Prevent | 265 | 5 | 34 | 1 | 16,076 |
| Local | Cover pump | 271 | 3 | 6 | 0 | 10,474 |
| Earth | Run on | 0 | 243 | 73 | 1 | 30,318 |
| Earth | Prevent | 269 | 4 | 91 | 1 | 31,620 |
| Earth | Cover pump | 269 | 3 | 50 | 0 | 26,785 |

I used these runs to work out the reserve, then left it alone and
tried seeds 41 to 80. The local crew had 40 water cuts with **Run on**,
56 with **Prevent** and none with **Cover pump**. With Earth in
charge the figures were 90, 108 and 43.

There are still times I’d turn it off. Go back to **Worn drives**.
The local crew keep all twelve people fed either way. Holding power
back costs another twelve minutes of downtime.

## From the terminal

```bash
cargo run -q -p settlement -- --sols 6 --at 7201:-ada --at 8144:+ada \
  --at 8147:train --at 8183:strand-ada --dispatch
cargo run -q -p settlement -- --sols 5 --at 1:cargo-first \
  --at 6238:strand-ada --at 6238:strand-dex --at 6261:strand-kit --trace
cargo run -q -p settlement -- --sols 7 --seed 4 --at 1:wear --dispatch
cargo run -q -p settlement -- --sols 7 --seed 4 --at 1:wear --at 1:relay --at 1:cover
```

`--dispatch` varies the rescue order at T1 and, if there’s wear,
the service order at T1. It keeps your later orders. Each crew
starts with the same robots, faults and weather. How far each robot
travels determines when its drive fails.

For a single run use `--at 1:triage`, `--at 1:relay` or
`--at 1:cargo-first`. Add `--at 1:wear` to start the counters
and pick `run-on`, `prevent` or `cover`. Wear is off by default.
Try `--brief 8191` and `--brief 8192` in place of `--dispatch` on
the food run to see what Earth has heard.

**Lost** adds up minutes stranded across robots. **Power** counts
pack charge spent on rescue, courier work and servicing. Normal
travel and plant power still come out of the grid. They’re outside
that column. [How the checks work](../architecture/architecture.md#sending-help)
