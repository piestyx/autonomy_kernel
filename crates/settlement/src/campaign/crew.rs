use super::*;
use crate::worker::{Action, Block, Dispatch};
use Action::*;
use Cargo::*;

impl Works {
    fn technician(&self, w: &World) -> Unit {
        let sol = w.robot(Unit::Sol);
        let kit = w.robot(Unit::Kit);
        if kit.online
            && self.online(Workshop)
            && (!sol.online || (kit.load == Fuse && sol.load != Fuse))
        {
            Unit::Kit
        } else {
            Unit::Sol
        }
    }

    fn delivery_due(&self, w: &World) -> bool {
        self.online(Quarters) && self.larder <= 6 && w.colony.as_ref().unwrap().food >= CRATE + 4
    }

    // Keep a spare in the yard. Without it, a failed drill could leave us
    // needing to mine the very material required to repair the drill.
    fn assignment(&self, w: &World, u: Unit) -> Action {
        let r = w.robot(u);
        let hub = r.pos == Point::at(Foundry);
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
        match u {
            Unit::Dex if r.load == Ore => Unload,
            Unit::Dex if self.down(Mine) => Wait("Drill offline"),
            Unit::Dex if w.ore == 0 => Wait("Seam depleted"),
            Unit::Dex if hub && w.panels + w.feed >= 5 => Wait("Store full"),
            Unit::Dex => Excavate,
            Unit::Ada if r.load == Food => Deliver,
            Unit::Ada if r.load == Empty && self.delivery_due(w) => Pack,
            Unit::Ada => match self.destination() {
                None => Wait("All supplied"),
                Some(site) if r.load == Panel => Drop(site),
                _ if hub && w.panels <= 1 => Wait("Saving a spare"),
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
        let job = self.assignment(w, u);
        let Some(site) = job.site() else { return job };
        let work = match job {
            Excavate => 4 - w.drill,
            Weld(s) => WELD - self.lots[project(s).unwrap()].weld,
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
            let floor = if self.technician(w) == u {
                0
            } else {
                self.reserve(w.t)
            };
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
            Fetch if w.panels <= 1 => {
                return Err(Block(Channel::Policy, "Keep a spare for maintenance"))
            }
            Equip | Maintain(_) if self.repair().is_none() || self.technician(w) != unit => {
                return Err(Block(Channel::Policy, "Repair not authorised"))
            }
            Excavate if self.down(Mine) => return Err(Block(Channel::Risk, "Drill isolated")),
            TopUp(target)
                if unit != self.technician(w)
                    && w.bank < target.saturating_sub(r.energy) + self.reserve(w.t) =>
            {
                return Err(Block(Channel::Risk, "Grid reserve held"))
            }
            _ => (),
        }
        let valid = match action {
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
        food: &mut u16,
        notes: &mut Notes,
    ) {
        let unit = order.unit;
        match order.action {
            Drop(site) => {
                self.lots[project(site).unwrap()].stock += 1;
                r.load = Empty;
                notes.push((Channel::Crew, format!("Ada delivered a panel to {site:?}.")));
            }
            Weld(site) => {
                let i = project(site).unwrap();
                let lot = &mut self.lots[i];
                lot.weld += 1;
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
                *food -= CRATE;
                r.load = Food;
                notes.push((
                    Channel::Crew,
                    format!("Ada packed {CRATE} food at the garden."),
                ));
            }
            Deliver => {
                r.load = Empty;
                self.larder += CRATE;
                notes.push((
                    Channel::Gate,
                    format!("Ada restocked the quarters. {} food on site.", self.larder),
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
