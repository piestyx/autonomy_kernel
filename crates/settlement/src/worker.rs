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
    TopUp(u16),
    Refill,
    Connect(Site),
    Recover,
    Excavate,
    Unload,
    Collect,
    Build,
    Commission,
    Repair,
    Fetch,
    Drop(Site),
    Weld(Site),
    Start(Site),
    Pack,
    Deliver,
    Restock,
    Equip,
    Maintain(Site),
    Unbolt(Site),
    Refit,
    GetRack,
    Train,
    Aid(crate::campaign::Aid),
    Courier(crate::campaign::Courier),
    ServiceDrive,
}

use Action::*;

impl Action {
    fn supported(self, unit: Unit) -> bool {
        match self {
            Aid(a) => a.victim != unit,
            Courier(job) => job.carrier() == unit,
            ServiceDrive => true,
            Wait(_) | Travel(_) | Recharge | TopUp(_) => true,
            Refill | Connect(Pump | Hab) | Recover => unit == Unit::Ada,
            Connect(_) => false,
            Excavate | Unload => unit == Unit::Dex,
            Collect | Build | Commission => unit == Unit::Kit,
            Fetch | Drop(Garden | Still) => unit == Unit::Ada,
            Weld(Garden | Still) => unit == Unit::Kit,
            Start(Garden | Still) => unit == Unit::Sol,
            Drop(s) | Weld(s) | Start(s) => {
                crate::campaign::project(s).is_some()
                    && matches!(
                        (self, unit),
                        (Drop(_), Unit::Ada) | (Weld(_), Unit::Kit) | (Start(_), Unit::Sol)
                    )
            }
            Unbolt(_) | Refit => unit == Unit::Kit,
            GetRack | Train => unit == Unit::Dex,
            Pack | Deliver => matches!(unit, Unit::Ada | Unit::Dex),
            Equip | Restock | Maintain(Mine | Pump | Solar | Still) => {
                matches!(unit, Unit::Sol | Unit::Kit)
            }
            Maintain(_) => false,
            Repair => unit == Unit::Sol,
        }
    }

    pub(crate) fn site(self) -> Option<Site> {
        match self {
            Travel(_) | Wait(_) | Aid(_) | Courier(_) => None,
            Recharge | TopUp(_) | Refill | Unload | Collect | Fetch | Equip | Restock | Refit
            | GetRack | ServiceDrive => Some(Foundry),
            Train => Some(Workshop),
            Pack => Some(Garden),
            Deliver => Some(Quarters),
            Recover => Some(Pump),
            Connect(site) | Drop(site) | Weld(site) | Start(site) | Maintain(site)
            | Unbolt(site) => Some(site),
            Excavate => Some(Mine),
            Build | Commission => Some(Hab),
            Repair => Some(Relay),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dispatch {
    pub(crate) minute: u16,
    pub(crate) unit: Unit,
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
    fn mining_job(&self, r: Robot) -> Action {
        if r.load == Ore {
            Unload
        } else if self.ore > 0 {
            Excavate
        } else {
            Wait("Seam depleted")
        }
    }

    fn landing_job(&self, unit: Unit, r: Robot) -> Action {
        match unit {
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
            Unit::Dex => self.mining_job(r),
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
        }
    }

    fn shift_job(&self, c: &crate::colony::Colony, unit: Unit, r: Robot) -> Action {
        let ada = self.robot(Unit::Ada);
        let kit = self.robot(Unit::Kit);
        let delivery = (ada.online && ada.load == Panel)
            .then(|| c.destination())
            .flatten();
        match unit {
            Unit::Ada => match c.destination() {
                None => Wait("Delivered"),
                Some(to) if r.load == Panel => Drop(to),
                _ if self.panels == 0 && r.pos == Point::at(Foundry) => Wait("Needs panel"),
                _ => Fetch,
            },
            Unit::Dex => self.mining_job(r),
            Unit::Kit if c.garden.stage >= 2 && c.still.stage >= 2 => Wait("Build complete"),
            Unit::Kit => {
                // Finish a weld already on the jig before changing sites.
                let sites = c.sequence();
                sites
                    .into_iter()
                    .find(|&s| c.works(s).weld > 0)
                    // Meet the carrier at the priority site. Use stranded
                    // stock elsewhere if deliveries stop.
                    .or_else(|| {
                        (c.works(c.first).stage < 2
                            && (c.works(c.first).stock > 0
                                || (ada.online
                                    && (ada.load == Panel || self.robot(Unit::Dex).online))))
                            .then_some(c.first)
                    })
                    .or_else(|| sites.into_iter().find(|&s| c.works(s).stock > 0))
                    .map_or(Wait("Awaiting delivery"), Weld)
            }
            Unit::Sol => c
                .sequence()
                .into_iter()
                .find(|&s| {
                    let site = c.works(s);
                    site.stage == 2
                        || (site.stage == 1
                            && kit.online
                            && (site.stock > 0 || delivery == Some(s)))
                })
                .map_or(Wait("On call"), Start),
        }
    }

    /// Small, independent skills. Waiting never burns the energy needed to return.
    pub fn job(&self, unit: Unit) -> Action {
        let r = self.robot(unit);
        if !r.online {
            return Wait("Offline");
        }
        if let Some(campaign) = &self.campaign {
            if let Some(job) = self.freight_job(unit) {
                return job;
            }
            return campaign.job(self, unit);
        }
        let job = match &self.colony {
            Some(c) => self.shift_job(c, unit, r),
            None => self.landing_job(unit, r),
        };
        if let Some(c) = self.colony.as_ref().filter(|_| r.pos == Point::at(Foundry)) {
            // Sharing a small grid makes filling every pack to capacity costly.
            // Ask for just enough to do the job and get back, even if a second
            // panel arrives while Kit is on site.
            let target = match job {
                Excavate => 2 * Mine.distance() + 4,
                Unload | Fetch => 1,
                Drop(s) | Start(s) => 2 * s.distance() + 1,
                Weld(s) => 2 * s.distance() + (2 - c.works(s).stage) * WELD,
                _ => 0,
            };
            if target > r.energy {
                return if self.bank >= target - r.energy {
                    TopUp(target)
                } else {
                    Wait("Low grid power")
                };
            }
        }
        // For an emergency delivery budget the actual pump round trip,
        // including connecting and retrieving the battery. An unnecessary
        // recharge at the junction can otherwise invalidate the deadline.
        let minimum = if job == Connect(Pump) {
            2 * Pump.distance() + 2
        } else {
            40
        };
        if self.colony.is_none()
            && r.pos == Point::at(Foundry)
            && !matches!(job, Wait(_))
            && r.energy < minimum
        {
            if self.bank < CAPACITY - r.energy {
                return Wait("Low grid power");
            }
            return Recharge;
        }
        if let Some(site) = job.site() {
            // An order or service change can reverse the route mid-spur.
            // Return to the charger if the new round trip no longer fits.
            if let Some(c) = self
                .colony
                .as_ref()
                .filter(|_| r.pos.road == site && site != Foundry)
            {
                let work = match job {
                    Weld(_) => WELD - c.works(site).weld,
                    Excavate => 3 - self.drill,
                    _ => 1,
                };
                if r.energy < r.pos.distance(site) + site.distance() + work {
                    return Travel(Foundry);
                }
            }
            if r.pos != Point::at(site) {
                return Travel(site);
            }
        }
        if let Some(c) = &self.colony {
            match job {
                Weld(s) if c.works(s).stock == 0 => return Wait("Awaiting panel"),
                Start(s) if c.works(s).stage < 2 => return Wait("Awaiting weld"),
                _ => (),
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
        if let Courier(job) = a {
            self.check_freight(unit, expected.observation, job)?;
            return Ok(a);
        }
        if let Aid(aid) = a {
            self.check_aid(unit, expected.observation, aid)?;
            return Ok(a);
        }
        if !r.online
            || (!matches!(a, Recharge | TopUp(_)) && r.energy == 0)
            || (a == Connect(Pump) && (!self.broken || self.purge > 0))
            || (a == Build && self.stage > 0 && (self.cell_at != Some(Hab) || self.charge == 0))
        {
            return Err(Block(Channel::Risk, "Unsafe with current telemetry"));
        }
        if self.campaign.is_none()
            && (matches!(a, Connect(Pump) | Travel(Pump))
                && (!self.divert || self.priority != Priority::Water))
            || (a == Connect(Hab) && self.divert)
        {
            return Err(Block(Channel::Policy, "Route outside mission priority"));
        }
        if let Drop(s) | Travel(s @ (Garden | Still)) = a {
            if self.campaign.is_none()
                && unit == Unit::Ada
                && self.colony.as_ref().and_then(|c| c.destination()) != Some(s)
            {
                return Err(Block(Channel::Policy, "Delivery outside current plan"));
            }
        }
        // Never strand a unit on a spur. Waiting at the hub costs nothing.
        if self.colony.is_some() && !matches!(a, Recharge | TopUp(_)) {
            let after = match a {
                Travel(goal) if r.pos != Point::at(goal) => r.pos.towards(goal),
                _ => r.pos,
            };
            if r.energy <= after.offset {
                return Err(Block(Channel::Risk, "Return charge reserved"));
            }
        }
        if let Some(c) = &self.campaign {
            c.check(self, unit, a)?;
        }
        let valid = match a {
            Drop(_) | Weld(_) | Start(_) | Pack | Deliver | Restock | Equip | Maintain(_)
            | Unbolt(_) | Refit | GetRack | Train | ServiceDrive
                if self.campaign.is_some() =>
            {
                true
            }
            Pack | Deliver | Restock | Equip | Maintain(_) | Unbolt(_) | Refit | GetRack
            | Train | ServiceDrive => false,
            Travel(goal) => r.pos != Point::at(goal),
            TopUp(target) => {
                self.colony.is_some()
                    && target <= CAPACITY
                    && target > r.energy
                    && self.bank >= target - r.energy
            }
            Recharge => r.energy < CAPACITY && self.bank >= CAPACITY - r.energy,
            Refill => r.load == Battery && self.charge < CELL && self.bank >= CELL - self.charge,
            Connect(_) => r.load == Battery && self.cell_at.is_none() && self.charge == CELL,
            Recover => r.load == Empty && self.cell_at == Some(Pump) && !self.broken,
            Excavate => r.load == Empty && self.ore > 0,
            Unload => r.load == Ore,
            Fetch => self.colony.is_some() && r.load == Empty && self.panels > 0,
            Drop(s) => {
                matches!(s, Garden | Still)
                    && r.load == Panel
                    && self
                        .colony
                        .as_ref()
                        .is_some_and(|c| c.works(s).needs_panel())
            }
            Weld(s) => {
                matches!(s, Garden | Still)
                    && r.load == Empty
                    && self
                        .colony
                        .as_ref()
                        .is_some_and(|c| c.works(s).stock > 0 && c.works(s).stage < 2)
            }
            Start(s) => {
                matches!(s, Garden | Still)
                    && r.load == Empty
                    && self.colony.as_ref().is_some_and(|c| c.works(s).stage == 2)
            }
            Collect => r.load == Empty && self.panels > 0,
            Build => r.load == Panel && self.stage < 3,
            Commission => self.stage == 3 && self.water >= 8 && self.cell_at == Some(Hab),
            Repair => r.load == Fuse && self.broken && self.repair_left > 0,
            Wait(_) => true,
            Aid(_) | Courier(_) => unreachable!(),
        };
        if matches!(a,TopUp(target) if target.saturating_sub(r.energy)>self.bank) {
            return Err(Block(
                Channel::Mechanical,
                "Grid power spent by an earlier worker. Retry next minute.",
            ));
        }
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
        if let Courier(job) = action {
            self.apply_freight(request, job, notes);
            return Ok(());
        }
        if let Aid(aid) = action {
            self.apply_aid(request.unit, aid, notes);
            return Ok(());
        }
        let r = &mut self.crew[request.unit as usize];
        if !matches!(action, Recharge | TopUp(_) | Wait(_)) {
            r.energy -= 1;
        }
        match action {
            Wait(_) => (),
            Aid(_) | Courier(_) => unreachable!(),
            Travel(goal) => r.pos = r.pos.towards(goal),
            TopUp(target) => {
                self.bank -= target - r.energy;
                r.energy = target;
                notes.push((
                    Channel::Crew,
                    format!("{:?} charged to {target} for the trip.", request.unit),
                ));
            }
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
            Fetch => {
                self.panels -= 1;
                r.load = Panel;
                notes.push((Channel::Crew, "Ada collected a panel.".into()));
            }
            Drop(_) | Weld(_) | Start(_) | Pack | Deliver | Restock | Equip | Maintain(_)
            | Unbolt(_) | Refit | GetRack | Train | ServiceDrive
                if self.campaign.is_some() =>
            {
                self.campaign.as_mut().unwrap().apply(
                    request,
                    r,
                    &mut self.panels,
                    self.colony.as_mut().unwrap(),
                    notes,
                );
            }
            Pack | Deliver | Restock | Equip | Maintain(_) | Unbolt(_) | Refit | GetRack
            | Train | ServiceDrive => {
                unreachable!("admitted only in a campaign")
            }
            Drop(s) => {
                self.colony.as_mut().unwrap().works_mut(s).stock += 1;
                r.load = Empty;
                notes.push((Channel::Crew, format!("Ada delivered a panel to {s:?}.")));
            }
            Weld(s) => {
                let site = self.colony.as_mut().unwrap().works_mut(s);
                site.weld += 1;
                if site.weld == WELD {
                    site.weld = 0;
                    site.stock -= 1;
                    site.stage += 1;
                    notes.push((
                        Channel::Crew,
                        format!("Kit welded {s:?} panel {} of 2.", site.stage),
                    ));
                }
            }
            Start(s) => {
                let site = self.colony.as_mut().unwrap().works_mut(s);
                site.stage = 3;
                site.opened = Some(self.t);
                notes.push((Channel::Gate, format!("Sol commissioned the {s:?}.")));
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
