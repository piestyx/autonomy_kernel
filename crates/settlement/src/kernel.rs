//! Each event is an entire interval, including the exogenous inputs and four
//! worker replies. Replay consumes those replies without running the workers.
use crate::control::{Authority, Channel, Notes};
use crate::worker::{simulate, Receipt};
use crate::world::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub t: u16,
    pub inputs: Vec<Input>,
    pub results: [Receipt; 4],
    pub notes: Notes,
}

pub struct Run {
    pub events: Vec<Event>,
    pub frames: Vec<World>,
}

impl World {
    /// Plant effects happen once per minute even when the whole crew is offline.
    fn plant(&mut self, notes: &mut Notes) {
        self.bank = (self.bank + 2).min(64);
        if self.feed > 0 && self.bank >= 4 {
            self.bank -= 4;
            self.kiln += 1;
            if self.kiln == 3 {
                self.kiln = 0;
                self.feed -= 1;
                self.panels += 1;
                notes.push((
                    Channel::Plant,
                    "Foundry fired one panel for 12 power.".into(),
                ));
            }
        }
        if self.broken && self.purge == 0 {
            if self.cell_at == Some(Site::Pump) && self.charge > 0 {
                self.charge -= 1;
            } else if self.reserve > 0 {
                self.reserve -= 1;
            } else {
                // Fail closed on both branches. Purging requires a live feeder.
                self.trip = Some(self.t);
                self.divert = false;
                self.vented = self.water.min(16);
                self.water -= self.vented;
                self.purge = PURGE;
                notes.push((
                    Channel::Risk,
                    format!("Safe trip. Vented {} water. Purge required.", self.vented),
                ));
            }
        }
        if self.purge > 0 {
            self.dry += 1;
            if !self.broken {
                self.purge -= 1;
                if self.purge == 0 {
                    notes.push((Channel::Grid, "Purge complete. Pump restarting.".into()));
                }
            }
        } else {
            self.water += 1;
        }
        if self.t == ARRIVAL {
            self.landed = Some(self.ready());
            notes.push((
                Channel::Gate,
                if self.ready() {
                    "Landing cleared."
                } else {
                    "Landing missed. Crew stays in orbit."
                }
                .into(),
            ));
        }
    }

    fn reduce(
        &mut self,
        lag: u16,
        authority: Authority,
        inputs: Vec<Input>,
        recorded: Option<[Receipt; 4]>,
        previous: Option<&Event>,
    ) -> Event {
        let mut notes = vec![];
        self.begin(lag, authority, &inputs, &mut notes);
        // Freeze dispatches together, then recheck each against current stock
        // in stable crew order. A refusal takes a slot, never another minute.
        let orders = CREW.map(|u| self.dispatch(u));
        let mut results = recorded.unwrap_or_else(|| orders.map(simulate));
        if inputs.contains(&Input::Echo) {
            results[Unit::Ada as usize] =
                previous.expect("echo after minute one").results[Unit::Ada as usize];
        }
        for (order, result) in orders.into_iter().zip(results) {
            if let Err(block) = self.work(order, result, &mut notes) {
                notes.push((block.0, block.1.into()));
            }
        }
        self.plant(&mut notes);
        self.report(lag, &mut notes);
        Event {
            t: self.t,
            inputs,
            results,
            notes,
        }
    }
}

fn due(config: &Experiment, minute: u16) -> Vec<Input> {
    config
        .inputs
        .iter()
        .filter_map(|&(t, i)| (t == minute).then_some(i))
        .collect()
}

pub fn replay(
    config: &Experiment,
    authority: Authority,
    events: &[Event],
) -> Result<Vec<World>, &'static str> {
    config.validate()?;
    let mut w = World::start(config);
    let mut frames = vec![w.clone()];
    for (index, event) in events.iter().enumerate() {
        if w.t == END || event.t != w.t + 1 || event.inputs != due(config, event.t) {
            return Err("wrong event minute or exogenous inputs");
        }
        let actual = w.reduce(
            config.lag,
            authority,
            event.inputs.clone(),
            Some(event.results),
            index.checked_sub(1).map(|i| &events[i]),
        );
        if actual != *event {
            return Err("replay evidence mismatch");
        }
        frames.push(w.clone());
    }
    Ok(frames)
}

pub fn run(config: &Experiment, authority: Authority) -> Result<Run, &'static str> {
    config.validate()?;
    let mut w = World::start(config);
    let mut events = Vec::with_capacity(END as usize);
    for t in 1..=END {
        events.push(w.reduce(config.lag, authority, due(config, t), None, events.last()));
    }
    let frames = replay(config, authority, &events)?;
    if frames.last() != Some(&w) {
        return Err("final state mismatch");
    }
    Ok(Run { events, frames })
}
