//! One dispatch per worker per interval. Results are advisory until admitted.
use crate::control::{Channel, Notes};
use crate::world::*;
use Cargo::*;
use Site::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Wait(&'static str),
    Travel(Site),
    Recharge,
    Refill,
    Connect(Site),
    Recover,
    Excavate,
    Unload,
    Collect,
    Build,
    Commission,
    Repair,
}

use Action::*;

impl Action {
    fn supported(self, unit: Unit) -> bool {
        match self {
            Wait(_) | Travel(_) | Recharge => true,
            Refill | Connect(Pump | Hab) | Recover => unit == Unit::Ada,
            Connect(_) => false,
            Excavate | Unload => unit == Unit::Dex,
            Collect | Build | Commission => unit == Unit::Kit,
            Repair => unit == Unit::Sol,
        }
    }

    fn site(self) -> Option<Site> {
        match self {
            Travel(_) | Wait(_) => None,
            Recharge | Refill | Unload | Collect => Some(Foundry),
            Recover => Some(Pump),
            Connect(site) => Some(site),
            Excavate => Some(Mine),
            Build | Commission => Some(Hab),
            Repair => Some(Relay),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dispatch {
    minute: u16,
    unit: Unit,
    observation: Robot,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receipt {
    Done(Dispatch),
    Refused(Dispatch),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block(pub Channel, pub &'static str);

impl World {
    /// Small, independent skills. Waiting never burns the energy needed to return.
    pub fn job(&self, unit: Unit) -> Action {
        let r = self.robot(unit);
        if !r.online {
            return Wait("Offline");
        }
        let job = match unit {
            Unit::Ada => match self.cell_at {
                Some(Hab) => Wait("Habitat powered"),
                Some(_) if self.broken => Wait("Guarding pump"),
                Some(_) => Recover,
                None if self.divert => Connect(Pump),
                None if self.charge < CELL => Refill,
                None => Connect(Hab),
            },
            Unit::Sol if self.broken => Repair,
            Unit::Sol => Wait("On call"),
            Unit::Dex if r.load == Ore => Unload,
            Unit::Dex if self.ore > 0 => Excavate,
            Unit::Dex => Wait("Seam depleted"),
            Unit::Kit if self.stage == 4 => Wait("Habitat ready"),
            Unit::Kit
                if self.stage > 0
                    && r.load == Panel
                    && self.cell_at != Some(Hab)
                    && r.pos == Point::at(Hab) =>
            {
                Wait("Needs battery")
            }
            Unit::Kit if r.load == Panel => Build,
            Unit::Kit if self.stage == 3 && self.water < 8 => Wait("Needs 8 water"),
            Unit::Kit if self.stage == 3 => Commission,
            Unit::Kit if self.panels == 0 && r.pos == Point::at(Foundry) => Wait("Needs panel"),
            Unit::Kit => Collect,
        };
        // For an emergency delivery budget the actual pump round trip,
        // including connecting and retrieving the battery. An unnecessary
        // recharge at the junction can otherwise invalidate the deadline.
        let minimum = if job == Connect(Pump) {
            2 * Pump.distance() + 2
        } else {
            40
        };
        if r.pos == Point::at(Foundry) && !matches!(job, Wait(_)) && r.energy < minimum {
            if self.bank < CAPACITY - r.energy {
                return Wait("Low grid power");
            }
            return Recharge;
        }
        if let Some(site) = job.site() {
            if r.pos != Point::at(site) {
                return Travel(site);
            }
        }
        if job == Refill && self.bank < CELL - self.charge {
            return Wait("Low grid power");
        }
        job
    }

    pub fn dispatch(&self, unit: Unit) -> Dispatch {
        Dispatch {
            minute: self.t,
            unit,
            observation: self.robot(unit),
            action: self.job(unit),
        }
    }

    /// Check the echoed request before looking at any proposed world effect.
    /// The caller consumes exactly one slot per unit, including failed results.
    pub fn admit(&self, expected: Dispatch, result: Receipt) -> Result<Action, Block> {
        let unit = expected.unit;
        let a = expected.action;
        if result != Receipt::Done(expected) || !a.supported(unit) || expected.minute != self.t {
            return Err(Block(
                Channel::Adapter,
                "Wrong, stale or refused completion",
            ));
        }
        let r = self.robot(unit);
        if matches!(a, Wait(_)) {
            return Ok(a);
        }
        if !r.online
            || (a != Recharge && r.energy == 0)
            || (a == Connect(Pump) && (!self.broken || self.purge > 0))
            || (a == Build && self.stage > 0 && (self.cell_at != Some(Hab) || self.charge == 0))
        {
            return Err(Block(Channel::Risk, "Unsafe with current telemetry"));
        }
        if (matches!(a, Connect(Pump) | Travel(Pump))
            && (!self.divert || self.priority != Priority::Water))
            || (a == Connect(Hab) && self.divert)
        {
            return Err(Block(Channel::Policy, "Route outside mission priority"));
        }
        let valid = match a {
            Travel(goal) => r.pos != Point::at(goal),
            Recharge => r.energy < CAPACITY && self.bank >= CAPACITY - r.energy,
            Refill => r.load == Battery && self.charge < CELL && self.bank >= CELL - self.charge,
            Connect(_) => r.load == Battery && self.cell_at.is_none() && self.charge == CELL,
            Recover => r.load == Empty && self.cell_at == Some(Pump) && !self.broken,
            Excavate => r.load == Empty && self.ore > 0,
            Unload => r.load == Ore,
            Collect => r.load == Empty && self.panels > 0,
            Build => r.load == Panel && self.stage < 3,
            Commission => self.stage == 3 && self.water >= 8 && self.cell_at == Some(Hab),
            Repair => r.load == Fuse && self.broken && self.repair_left > 0,
            Wait(_) => true,
        };
        if !valid || r != expected.observation || a.site().is_some_and(|s| r.pos != Point::at(s)) {
            return Err(Block(
                Channel::Mechanical,
                "Position, load or stock changed",
            ));
        }
        Ok(a)
    }
}

/// Bounded worker simulation, with no authority over time or world state.
pub fn simulate(order: Dispatch) -> Receipt {
    if order.action.supported(order.unit) {
        Receipt::Done(order)
    } else {
        Receipt::Refused(order)
    }
}

impl World {
    pub fn work(
        &mut self,
        request: Dispatch,
        receipt: Receipt,
        notes: &mut Notes,
    ) -> Result<(), Block> {
        let action = self.admit(request, receipt)?;
        let r = &mut self.crew[request.unit as usize];
        if !matches!(action, Recharge | Wait(_)) {
            r.energy -= 1;
        }
        match action {
            Wait(_) => (),
            Travel(goal) => r.pos = r.pos.towards(goal),
            Recharge => {
                self.bank -= CAPACITY - r.energy;
                r.energy = CAPACITY;
                notes.push((
                    Channel::Crew,
                    format!("{:?} recharged at the foundry.", request.unit),
                ));
            }
            Refill => {
                self.bank -= CELL - self.charge;
                self.charge = CELL;
                notes.push((Channel::Crew, "Ada topped up the habitat battery.".into()));
            }
            Connect(to) => {
                self.cell_at = Some(to);
                self.divert = false;
                r.load = Empty;
                notes.push((
                    Channel::Grid,
                    format!("Ada connected the battery at {to:?}."),
                ));
            }
            Recover => {
                self.cell_at = None;
                r.load = Battery;
                notes.push((
                    Channel::Crew,
                    "Ada recovered the cell for the habitat.".into(),
                ));
            }
            Excavate => {
                self.drill += 1;
                if self.drill == 3 {
                    self.ore -= 1;
                    self.drill = 0;
                    r.load = Ore;
                    notes.push((Channel::Crew, "Dex loaded one ore crate.".into()));
                }
            }
            Unload => {
                self.feed += 1;
                r.load = Empty;
                notes.push((Channel::Crew, "Dex fed one crate to the kiln.".into()));
            }
            Collect => {
                self.panels -= 1;
                r.load = Panel;
                notes.push((Channel::Crew, "Kit collected a wall panel.".into()));
            }
            Build => {
                if self.stage > 0 {
                    self.charge -= 1;
                }
                self.weld += 1;
                if self.weld == WELD {
                    self.weld = 0;
                    self.stage += 1;
                    r.load = Empty;
                    let phase = ["pad", "walls", "pressure shell"][self.stage as usize - 1];
                    notes.push((Channel::Crew, format!("Kit finished the {phase}.")));
                }
            }
            Commission => {
                self.water -= 8;
                self.stage = 4;
                self.hab_open = Some(self.t);
                notes.push((Channel::Gate, "Habitat commissioned. Used 8 water.".into()));
            }
            Repair => {
                self.repair_left -= 1;
                if self.repair_left == 0 {
                    r.load = Empty;
                    self.broken = false;
                    self.divert = false;
                    notes.push((Channel::Grid, "Sol restored the feeder. Fuse spent.".into()));
                }
            }
        }
        Ok(())
    }
}
