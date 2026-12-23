<p align="center">
  <a href="https://piestyx.dev/projects/autonomy-kernel/"><img src="docs/large/autonomy-kernel-dark.png" width="96" height="96" alt="Autonomy Kernel on piestyx.dev"></a>
</p>

<h1 align="center">Autonomy Kernel</h1>

Ada’s halfway to the building site with a battery. The water pump has just
lost power. If she turns round now, she can get there in time.

By the time I hear about it on Earth, she’s nearly finished the delivery.

![Ada heading back through the foundry towards the pump. The blue marker shows where the battery would be if she waited for Earth.](docs/runs/red-relay.png)

I’d like to see how much of a settlement a group of robots could build on
Mars before we got there. At some point I’d like to be able to give a
language model the job of organising the work. I’m rather more interested
in what the robots do when the model gets something wrong, or nobody
answers them at all.

There are four robots. Dex mines the ore and feeds the foundry, Ada
carries supplies, Kit does the welding and Sol gets things working.
Take Dex out of service for a bit. It’s quite a while before Kit
runs out of things to do. Then you notice the walls have stopped
going up.

## Have a go

From this directory on a Linux desktop, run

```bash
./ui/relay.py
```

You’ll need Rust with Cargo and system Python 3.10 or later with GTK 3,
PyGObject and Pycairo. [Setup and controls](docs/runs/red-relay.md)

I’d leave **Ada** selected for the first run. Pause with **Space** when
the feeder goes at minute seven. **Tab** lets you look at the same moment
with the crew that waits for instructions. You can drag the clock back if
you miss it.

Both crews start with the same supplies and the same fault. Both
can shut the pump down to protect it. Only one can decide to borrow
the habitat’s battery before Earth gets back to them.

Try a **two-minute** delay each way. Then give the signal one more minute.
Watch how far Ada walks while the message is travelling.

Once you’ve seen what happens, pick **Trials → The cost of caution**.
This time I’d keep an eye on Kit, the builder. How much is it worth
keeping the pump running if you haven’t got a roof?

## Once they’ve landed

Pick **Second shift** or run `./ui/relay.py --colony`. The crew have
enough material for a garden and a water recovery plant. Which would
you build first?

Switch the water gauge from **Mars** to **HQ** when the radio goes
quiet. At minute 225, the last reading on Earth is 45 minutes old.
It says the pump’s working. It’s been frozen for half an hour.

With the default settings, the crew who waited for Earth grew more food. They
also spent 52 minutes on water rations. Click **Plan ahead** to try
asking for the water recovery plant straight away. Have a look at
what that costs if the pump never freezes.

[The second shift](docs/runs/second-shift.md) includes the report I’d
give a language model and a couple of orders to try.

## Leave them to it

Pick **Long run** or start `./ui/relay.py --sols 7`. At 4× you’ve got
about 43 minutes. Leave the window open. The journal opens at the
end, or press **J** for a look partway through. Pick a sol and click
a repair to go back and see who did it.

I’d try [taking Sol off duty on the second morning](docs/runs/long-run.md).
Keep an eye on Kit when the drill breaks.

## Where do you get a spare if the drill’s broken?

Run `./ui/relay.py --rescue`. Kit’s about to take a panel out of
the garden. Follow it back to the foundry. Press **P** to try
[leaving the last bolt in](docs/runs/recovery.md) until Dex gets back.

## Who rescues the rescuer?

Run `./ui/relay.py --lifeline`. Ada’s on her way to tow Kit home.
Keep an eye on Ada. Press **L** to see who else could go and
what they’d have to leave for later.

Try [the leaking pump](docs/runs/lifeline.md). I thought I’d send
the nearest robot. Then I saw what it would cost to charge it.

## Would you leave Ada there?

Run `./ui/relay.py --dispatch`. Ada’s broken down with six meals.
Two more people are about to land. Dex can tow her home or take
the food on to the quarters. Watch who goes back for her.

Press **D** and try [Bad timing](docs/runs/dispatch.md). I managed
to prevent every breakdown and still left the settlers short of water.

## Without the window

Rust runs the whole experiment. The first command gives you the sequence
of events. The second tries every one-way delay from zero to twenty minutes.
The last one shows what Earth knows partway through the second shift.

```bash
cargo run -q -p settlement -- --trace
cargo run -q -p settlement -- --sweep
cargo run -q -p settlement -- --colony --brief 225
```

You can rewind, change an order and play the same few minutes again.
Rust checks each worker’s reply against the job it was given and replays
the run before the window shows it. Speeding up the clock won’t change
which crew makes it.

The crew use simple rules. There’s no model running here and the robots
and radio link are simulated. I’ve made up the quantities and timings so
you can follow a delivery from one end of the site to the other.

[Red Relay](docs/runs/red-relay.md) · [How it works](docs/architecture/architecture.md) · [Earlier grid experiments](docs/cli/cli.md) · [Changes](CHANGELOG.md)
