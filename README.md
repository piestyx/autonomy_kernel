# Autonomy Kernel

Ada’s halfway to the building site with a battery. The water pump has just
lost power. If she turns round now, she can get there in time.

By the time I hear about it on Earth, she’s nearly finished the delivery.

![Ada heading back through the foundry towards the pump. The blue marker shows where the battery would be if she waited for Earth.](docs/runs/red-relay.png)

I’d like to see how much of a settlement a group of robots could build on
Mars before we got there. At some point I’d like to be able to give a
language model the job of organising the work. I’m rather more interested
in what the robots do when the model gets something wrong, or nobody
answers them at all.

I’ve started with four robots, a foundry and a very small building site.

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

Try a **two-minute** delay each way. Then give the signal one more minute.
Watch how far Ada walks while the message is travelling.

Once you’ve seen what happens, pick **Trials → The cost of caution**.
This time I’d keep an eye on Kit, the builder. How much is it worth
keeping the pump running if you haven’t got a roof?

## Without the window

Rust runs the whole experiment. The first command gives you the sequence
of events. The second tries every one-way delay from zero to twenty minutes.

```bash
cargo run -q -p settlement -- --trace
cargo run -q -p settlement -- --sweep
```

The crew use simple rules. There’s no model running here and the robots
and radio link are simulated. I’ve made up the quantities and timings so
you can follow a delivery from one end of the site to the other.

[Red Relay](docs/runs/red-relay.md) · [How it works](docs/architecture/architecture.md) · [Earlier grid experiments](docs/cli/cli.md) · [Changes](CHANGELOG.md)
