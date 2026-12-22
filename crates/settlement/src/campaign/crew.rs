use super::*;
use crate::worker::{Action, Block, Dispatch};
use Action::*;
use Cargo::*;

impl Works {
    pub(super) fn technician(&self, w: &World) -> Unit {
        let sol = w.robot(Unit::Sol);
        let kit = w.robot(Unit::Kit);
        if kit.online
            && self.online(Workshop)
            && !self.wear.in_service(Unit::Kit)
            && (!sol.online
                || self.wear.in_service(Unit::Sol)
                || (kit.load == Fuse && sol.load != Fuse))
        {
            Unit::Kit
        } else {
            Unit::Sol
        }
    }

    // Kit is doing repair work while retrieving the panel. Holding the
    // technician's full allowance here could require more than the bank
    // can store for the return trip to the far side of the basin.
    fn charge_floor(&self, w: &World, u: Unit) -> u16 {
        // A bay claimed earlier in this minute must not turn an ordinary
        // service charge into a technician's emergency allowance.
        if self.service_due(w, u) {
            self.reserve(w.t)
        } else if self.technician(w) == u {
            0
        } else if matches!(self.recovery.job(u), Some(Unbolt(_) | Refit)) {
            self.hold.max(8)
        } else {
            self.reserve(w.t)
        }
    }

    pub(super) fn delivery_due(&self, w: &World) -> bool {
        self.online(Quarters)
            && self.larder <= 6
            && w.colony.as_ref().unwrap().food >= CRATE + 4
            && !w.crew.iter().any(|r| r.online && r.load == Food)
    }

    fn can_train(&self, w: &World) -> bool {
        self.training == Some(0)
            && self.online(Workshop)
            && w.panels >= 2
            && self.faults.is_empty()
            && !self.recovery.outstanding()
    }

    // Keep a spare in the yard. Without it, a failed drill could leave us
    // needing to mine the very material required to repair the drill.
    fn assignment(&self, w: &World, u: Unit) -> Action {
        let r = w.robot(u);
        let hub = r.pos == Point::at(Foundry);
        if self.service_due(w, u) {
            if hub && self.wear.bay.is_some_and(|unit| unit != u) {
                return Wait("Service bay busy");
            }
            return ServiceDrive;
        }
        let recovery = self.recovery.job(u);
        if let Some(job @ (Unbolt(_) | Refit | Wait(_))) = recovery {
            return job;
        }
        if self.technician(w) == u {
            if let Some(f) = self.repair() {
                if r.load == Fuse {
                    return Maintain(f.site);
                }
                if hub && w.panels == 0 {
                    return Wait("Needs a spare");
                }
                return Equip;
            }
        }
        if r.load == Fuse {
            return Restock;
        }
        if let Some(job) = recovery {
            return job;
        }
        match u {
            Unit::Ada | Unit::Dex if r.load == Food => {
                if self.larder <= 6 {
                    Deliver
                } else {
                    Wait("Larder full")
                }
            }
            Unit::Dex if r.load == Ore => Unload,
            Unit::Dex if r.load == Panel => Train,
            Unit::Dex
                if self.training == Some(TRAINING)
                    && !w.robot(Unit::Ada).online
                    && self.delivery_due(w) =>
            {
                Pack
            }
            Unit::Dex if self.can_train(w) => GetRack,
            Unit::Dex if self.down(Mine) => Wait("Drill offline"),
            Unit::Dex if w.ore == 0 => Wait("Seam depleted"),
            Unit::Dex if hub && w.panels + w.feed >= 5 => Wait("Store full"),
            Unit::Dex => Excavate,
            Unit::Ada if r.load == Empty && self.delivery_due(w) => Pack,
            // A restored carrier can start a new job before its courier arrives.
            // Count the panel already travelling to the last open slot.
            Unit::Ada
                if r.load == Empty
                    && self.rescue.freight.is_some_and(|f| f.load == Panel)
                    && (self.recovery.phase == Phase::Replacing
                        || self
                            .lots
                            .iter()
                            .zip(COST)
                            .map(|(l, cost)| cost - l.built - l.stock)
                            .sum::<u16>()
                            == 1) =>
            {
                Wait("Last panel en route")
            }
            Unit::Ada => match self.destination() {
                None => Wait("All supplied"),
                Some(site) if r.load == Panel => Drop(site),
                _ if hub && w.panels == 0 && self.recovery.phase == Phase::Replacing => {
                    Wait("Need new panel")
                }
                _ if hub && w.panels <= 1 && self.recovery.phase != Phase::Replacing => {
                    Wait("Saving a spare")
                }
                _ => Fetch,
            },
            Unit::Kit if self.lots.iter().zip(COST).all(|(l, need)| l.built == need) => {
                Wait("Build complete")
            }
            Unit::Kit => {
                let order = self.priority.order();
                order
                    .into_iter()
                    .find(|&i| self.lots[i].weld > 0)
                    .or_else(|| order.into_iter().find(|&i| self.lots[i].stock > 0))
                    .map_or(Wait("Awaiting panels"), |i| Weld(SITES[i]))
            }
            Unit::Sol => self
                .priority
                .order()
                .into_iter()
                .find(|&i| self.lots[i].built == COST[i] && !self.lots[i].online)
                .map_or(
                    if !self.faults.is_empty() {
                        Wait("Awaiting HQ")
                    } else {
                        Wait("On call")
                    },
                    |i| Start(SITES[i]),
                ),
        }
    }

    pub(crate) fn job(&self, w: &World, u: Unit) -> Action {
        let r = w.robot(u);
        if let Some(aid) = self.rescue.task(w, u) {
            return if aid.waiting_for_power(w, u) {
                Wait("Rescue charge")
            } else {
                Aid(aid)
            };
        }
        let job = self.assignment(w, u);
        let Some(site) = job.site() else { return job };
        let work = match job {
            ServiceDrive => wear::SERVICE - self.wear.progress,
            Train => TRAINING - self.training.unwrap(),
            Excavate => 4 - w.drill,
            Unbolt(_) | Refit => self.recovery.need() - self.recovery.progress,
            Weld(s) => WELD - project(s).map_or(self.recovery.progress, |i| self.lots[i].weld),
            Maintain(_) => self.repair().unwrap().work,
            _ => 1,
        };
        // Charge for this round trip. A builder can stay for a second panel
        // or return mid-job if the new work will consume the journey home.
        let required = r.pos.distance(site) + work + site.distance();
        if r.pos.offset == 0 && r.energy < required {
            let target = if matches!(job, Weld(_)) {
                (required + 2 * WELD).min(CAPACITY)
            } else {
                required
            };
            let floor = self.charge_floor(w, u);
            if w.bank < target - r.energy + floor {
                return Wait("Waiting for power");
            }
            return TopUp(target);
        }
        if r.pos.road == site && r.energy < required {
            return Travel(Foundry);
        }
        if r.pos != Point::at(site) {
            return Travel(site);
        }
        job
    }

    pub(crate) fn check(&self, w: &World, unit: Unit, action: Action) -> Result<(), Block> {
        let r = w.robot(unit);
        match action {
            Travel(site)
                if unit == Unit::Ada
                    && site != Foundry
                    && self.assignment(w, unit).site() != Some(site) =>
            {
                return Err(Block(Channel::Policy, "Delivery superseded"))
            }
            Drop(s) if self.destination() != Some(s) => {
                return Err(Block(Channel::Policy, "Delivery superseded"))
            }
            ServiceDrive => return self.check_service(w, unit),
            Unbolt(site) => w.check_cut(site)?,
            Pack | Deliver if unit == Unit::Dex && self.training != Some(TRAINING) => {
                return Err(Block(Channel::Policy, "Dex needs a fitted rack"))
            }
            Pack if unit == Unit::Dex && w.robot(Unit::Ada).online => {
                return Err(Block(Channel::Policy, "Ada back on duty"))
            }
            GetRack if !self.can_train(w) => {
                return Err(Block(Channel::Policy, "Training must leave a spare"))
            }
            Fetch if w.panels <= 1 && self.recovery.phase != Phase::Replacing => {
                return Err(Block(Channel::Policy, "Keep a spare for maintenance"))
            }
            Equip | Maintain(_) if self.repair().is_none() || self.technician(w) != unit => {
                return Err(Block(Channel::Policy, "Repair not authorised"))
            }
            Excavate if self.down(Mine) => return Err(Block(Channel::Risk, "Drill isolated")),
            TopUp(target)
                if self.charge_floor(w, unit) > 0
                    && w.bank < target.saturating_sub(r.energy) + self.charge_floor(w, unit) =>
            {
                return Err(Block(Channel::Risk, "Grid reserve held"))
            }
            _ => (),
        }
        let inherited = |s| matches!(s, Garden | Still) && self.recovery.donor == Some(s);
        let valid = match action {
            GetRack => r.load == Empty,
            Train => {
                r.load == Panel
                    && self.training.is_some_and(|n| n < TRAINING)
                    && self.online(Workshop)
            }
            Unbolt(_) => r.load == Empty,
            Refit => r.load == Salvage && self.recovery.job(unit) == Some(Refit),
            Drop(s) if inherited(s) => {
                self.recovery.phase == Phase::Replacing
                    && r.load == Panel
                    && w.colony.as_ref().unwrap().works(s).needs_panel()
            }
            Weld(s) if inherited(s) => {
                self.recovery.phase == Phase::Welding
                    && r.load == Empty
                    && w.colony.as_ref().unwrap().works(s).stock == 1
            }
            Start(s) if inherited(s) => {
                self.recovery.phase == Phase::Starting
                    && r.load == Empty
                    && w.colony.as_ref().unwrap().works(s).stage == 2
            }
            Drop(s) => project(s).is_some_and(|i| {
                r.load == Panel && self.lots[i].built + self.lots[i].stock < COST[i]
            }),
            Weld(s) => project(s).is_some_and(|i| {
                r.load == Empty && self.lots[i].stock > 0 && self.lots[i].built < COST[i]
            }),
            Start(s) => project(s).is_some_and(|i| {
                r.load == Empty && self.lots[i].built == COST[i] && !self.lots[i].online
            }),
            Pack => r.load == Empty && self.delivery_due(w),
            Deliver => r.load == Food && self.online(Quarters) && self.larder <= 6,
            Restock => r.load == Fuse,
            Equip => w.panels > 0 && r.load == Empty,
            Maintain(s) => {
                r.load == Fuse && self.repair().is_some_and(|f| f.site == s && f.work > 0)
            }
            Travel(_) | Fetch | TopUp(_) | Excavate | Unload => true,
            _ => false,
        };
        if !valid {
            return Err(Block(Channel::Mechanical, "Site, parts or load changed"));
        }
        Ok(())
    }

    pub(crate) fn apply(
        &mut self,
        order: Dispatch,
        r: &mut Robot,
        panels: &mut u16,
        pantry: &mut crate::colony::Colony,
        notes: &mut Notes,
    ) {
        let unit = order.unit;
        match order.action {
            ServiceDrive => self.wear.service(unit, notes),
            GetRack => {
                *panels -= 1;
                r.load = Panel;
                notes.push((Channel::Grid, "Dex took one panel for a food rack.".into()));
            }
            Train => {
                let done = self.training.as_mut().unwrap();
                *done += 1;
                if *done == TRAINING {
                    r.load = Empty;
                    notes.push((
                        Channel::Gate,
                        "Dex fitted the rack and passed the load test.".into(),
                    ));
                }
            }
            Unbolt(s) => self.unbolt(s, order.minute, r, pantry, notes),
            Refit => self.refit(unit, r, panels, notes),
            Drop(site) => {
                if let Some(i) = project(site) {
                    self.lots[i].stock += 1;
                } else {
                    pantry.works_mut(site).stock += 1;
                }
                r.load = Empty;
                if self.recovery.phase == Phase::Replacing {
                    self.recovery.advance(Phase::Welding);
                    notes.push((
                        Channel::Grid,
                        format!("{unit:?} delivered a replacement to {site:?}."),
                    ));
                } else {
                    notes.push((
                        Channel::Crew,
                        format!("{unit:?} delivered a panel to {site:?}."),
                    ));
                }
            }
            Weld(site @ (Garden | Still)) => {
                let donor = pantry.works_mut(site);
                donor.weld += 1;
                self.recovery.progress = donor.weld;
                if donor.weld == WELD {
                    donor.stock -= 1;
                    donor.stage = 2;
                    donor.weld = 0;
                    self.recovery.advance(Phase::Starting);
                    notes.push((
                        Channel::Grid,
                        format!("Kit rebuilt {site:?}. Waiting for Sol."),
                    ));
                }
            }
            Start(site @ (Garden | Still)) => {
                let donor = pantry.works_mut(site);
                donor.stage = 3;
                donor.opened = Some(order.minute);
                donor.active = true;
                self.recovery.finish(order.minute, notes);
            }
            Weld(site) => {
                let i = project(site).unwrap();
                let lot = &mut self.lots[i];
                lot.weld += 1;
                if self.recovery.phase == Phase::Welding && self.recovery.donor == Some(site) {
                    self.recovery.progress = lot.weld;
                    if lot.weld == WELD {
                        self.recovery.finish(order.minute, notes);
                    }
                }
                if lot.weld == WELD {
                    lot.weld = 0;
                    lot.built += 1;
                    lot.stock -= 1;
                    notes.push((
                        Channel::Crew,
                        format!("Kit fitted {site:?} panel {} of {}.", lot.built, COST[i]),
                    ));
                }
            }
            Start(site) => {
                let i = project(site).unwrap();
                self.lots[i].online = true;
                let effect = [
                    "Grid storage rose to 256.",
                    "Repairs now need six minutes on site.",
                    "Tank capacity rose to 300.",
                    "Harvests doubled.",
                    "Eight more beds ready.",
                    "Backup radio online.",
                ][i];
                notes.push((Channel::Gate, format!("Sol opened {site:?}. {effect}")));
            }
            Pack => {
                pantry.food -= CRATE;
                r.load = Food;
                notes.push((
                    if unit == Unit::Dex {
                        Channel::Grid
                    } else {
                        Channel::Crew
                    },
                    format!("{unit:?} packed {CRATE} food at the garden."),
                ));
            }
            Deliver => {
                r.load = Empty;
                self.larder += CRATE;
                notes.push((
                    Channel::Gate,
                    format!(
                        "{unit:?} restocked the quarters. {} food on site.",
                        self.larder
                    ),
                ));
            }
            Restock => {
                r.load = Empty;
                *panels += 1;
                notes.push((
                    Channel::Crew,
                    format!("{unit:?} returned a spare to the yard."),
                ));
            }
            Equip => {
                *panels -= 1;
                r.load = Fuse;
                if self.recovery.phase == Phase::Spare {
                    self.recovery.advance(Phase::Repairing);
                    notes.push((
                        Channel::Grid,
                        format!("{unit:?} collected the salvaged spare."),
                    ));
                }
                if unit == Unit::Kit {
                    notes.push((
                        Channel::Grid,
                        "Kit paused construction to cover for Sol.".into(),
                    ));
                } else {
                    notes.push((
                        Channel::Crew,
                        format!("Sol packed a {:?} spare.", self.repair().unwrap().site),
                    ));
                }
            }
            Maintain(site) => {
                let f = self.faults.iter_mut().find(|f| f.site == site).unwrap();
                f.work -= 1;
                if f.work == 0 {
                    let duration = order.minute - f.since;
                    self.faults.retain(|f| f.site != site);
                    self.repairs += 1;
                    if site == Mine && self.recovery.phase == Phase::Repairing {
                        self.recovery.advance(Phase::Replacing);
                    }
                    r.load = Empty;
                    notes.push((
                        Channel::Grid,
                        format!(
                            "{unit:?} restored {site:?} after {duration} min. One panel spent."
                        ),
                    ));
                }
            }
            _ => unreachable!("common action handled by worker reducer"),
        }
    }
}
