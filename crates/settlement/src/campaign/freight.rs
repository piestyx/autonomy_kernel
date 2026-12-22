//! The rescue harness can take the load instead of towing its owner.
//! After contact the manifest stays with the load, even on another failure.
use super::*;
use crate::worker::{Action, Block, Dispatch};
use Cargo::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Freight {
    pub source: Unit,
    pub carrier: Unit,
    pub load: Cargo,
    pub since: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leg {
    Travel(Site),
    Charge(u16),
    Receive(Site),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Courier {
    freight: Freight,
    leg: Leg,
}

impl Courier {
    pub fn carrier(self) -> Unit {
        self.freight.carrier
    }

    pub fn label(self) -> String {
        match self.leg {
            Leg::Travel(s) => format!("To {s:?}"),
            Leg::Charge(_) => "Charge".into(),
            Leg::Receive(Foundry) if self.freight.load == Salvage => "Refit".into(),
            Leg::Receive(s) if s != Foundry && self.freight.load == Fuse => "Repair".into(),
            Leg::Receive(_) => "Hand in".into(),
        }
    }
}

impl World {
    pub(super) fn can_collect(&self, helper: Unit, victim: Unit) -> bool {
        let c = self.tour();
        let r = &c.rescue;
        if !matches!(r.policy, Policy::Relay | Policy::Cargo)
            || r.freight.is_some_and(|f| f.carrier != victim)
            || c.wear.in_service(helper)
        {
            return false;
        }
        match self.robot(victim).load {
            Food => {
                c.online(Quarters)
                    && c.larder <= 6
                    && (helper == Unit::Ada
                        || (helper == Unit::Dex && c.training == Some(TRAINING)))
            }
            // A panel Dex packed to build the food rack is already committed.
            Panel => (victim == Unit::Ada || r.freight.is_some()) && c.destination().is_some(),
            Ore => true,
            Salvage => {
                matches!(helper, Unit::Sol | Unit::Kit)
                    && matches!(c.recovery.phase, Phase::Carrying | Phase::Refitting)
            }
            Fuse => self.can_boost(helper) && c.repair().is_some(),
            Empty | Battery => false,
        }
    }

    // Recompute the destination every minute. A delivery can be overtaken
    // by another worker or a change in priorities. Return unused stock.
    pub(super) fn consignment(&self, load: Cargo) -> (Site, u16) {
        let c = self.tour();
        match load {
            Food => (Quarters, 1),
            Panel => (c.destination().unwrap_or(Foundry), 1),
            Fuse => c.repair().map_or((Foundry, 1), |f| (f.site, f.work)),
            Salvage => (
                Foundry,
                c.recovery.need().saturating_sub(c.recovery.progress).max(1),
            ),
            _ => (Foundry, 1),
        }
    }

    pub(super) fn pickup_budget(&self, target: Robot) -> u16 {
        let (site, work) = self.consignment(target.load);
        let after = target.pos.distance(site) + work + site.distance();
        // Allow a second charge at the junction for a long cross-basin trip.
        if target.pos.offset + 1 + after > CAPACITY {
            1 + target.pos.offset
        } else {
            1 + after
        }
    }

    pub(crate) fn freight_job(&self, unit: Unit) -> Option<Action> {
        let c = self.tour();
        let freight = c.rescue.freight?;
        if freight.carrier != unit {
            // A lab restore must not send the old carrier to refit a panel
            // now in someone else's hands.
            return (unit == Unit::Kit
                && freight.load == Salvage
                && !c.rescue.flight.is_some_and(|f| f.helper == unit))
            .then_some(Action::Wait("Panel in transit"));
        }
        let r = self.robot(unit);
        let (site, work) = self.consignment(freight.load);
        let required = r.pos.distance(site) + work + site.distance();
        let leg = if r.energy < required {
            if r.pos.offset > 0 {
                Leg::Travel(Foundry)
            } else if self.bank < required - r.energy + c.hold.max(8) {
                return Some(Action::Wait("Courier charge"));
            } else {
                Leg::Charge(required)
            }
        } else if r.pos != Point::at(site) {
            Leg::Travel(site)
        } else if freight.load == Food && c.larder > 6 {
            return Some(Action::Wait("Larder full"));
        } else {
            Leg::Receive(site)
        };
        Some(Action::Courier(Courier { freight, leg }))
    }

    pub(crate) fn check_freight(
        &self,
        unit: Unit,
        observed: Robot,
        job: Courier,
    ) -> Result<(), Block> {
        let r = self.robot(unit);
        let c = self
            .campaign
            .as_ref()
            .ok_or(Block(Channel::Policy, "No cargo mission"))?;
        if c.rescue.freight != Some(job.freight) {
            return Err(Block(Channel::Policy, "Manifest superseded"));
        }
        if !r.online {
            return Err(Block(Channel::Risk, "Courier offline"));
        }
        if r != observed || r.load != job.freight.load {
            return Err(Block(
                Channel::Mechanical,
                "Courier position or load changed",
            ));
        }
        if let Leg::Charge(charge) = job.leg {
            if charge > CAPACITY
                || charge <= r.energy
                || self.bank < charge - r.energy + c.hold.max(8)
            {
                return Err(Block(Channel::Risk, "Courier needs grid reserve"));
            }
        } else {
            let after = match job.leg {
                Leg::Travel(s) => r.pos.towards(s),
                _ => r.pos,
            };
            if r.energy <= after.offset {
                return Err(Block(Channel::Risk, "Courier needs return charge"));
            }
        }
        if self.freight_job(unit) != Some(Action::Courier(job)) {
            return Err(Block(Channel::Mechanical, "Destination or demand changed"));
        }
        if let Leg::Receive(site) = job.leg {
            match r.load {
                Food => c.check(self, unit, Action::Deliver)?,
                Fuse if site != Foundry => c.check(self, unit, Action::Maintain(site))?,
                Panel if site != Foundry => c.check(self, unit, Action::Drop(site))?,
                Salvage if !matches!(c.recovery.phase, Phase::Carrying | Phase::Refitting) => {
                    return Err(Block(Channel::Policy, "Refit no longer authorised"))
                }
                _ => (),
            }
        }
        Ok(())
    }

    pub(crate) fn apply_freight(&mut self, mut order: Dispatch, job: Courier, notes: &mut Notes) {
        let unit = order.unit;
        let r = &mut self.crew[unit as usize];
        let c = self.campaign.as_mut().unwrap();
        if let Leg::Charge(target) = job.leg {
            self.bank -= target - r.energy;
            r.energy = target;
            return;
        }
        c.rescue.spent += 1;
        r.energy -= 1;
        match job.leg {
            Leg::Travel(s) => r.pos = r.pos.towards(s),
            Leg::Receive(site) => {
                let load = r.load;
                match load {
                    Ore => {
                        self.feed += 1;
                        r.load = Empty;
                    }
                    Panel | Fuse if site == Foundry => {
                        self.panels += 1;
                        r.load = Empty;
                    }
                    _ => {
                        order.action = match load {
                            Food => Action::Deliver,
                            Panel => Action::Drop(site),
                            Fuse => Action::Maintain(site),
                            Salvage => Action::Refit,
                            _ => unreachable!(),
                        };
                        c.apply(
                            order,
                            r,
                            &mut self.panels,
                            self.colony.as_mut().unwrap(),
                            notes,
                        );
                    }
                }
                if r.load == Empty {
                    c.rescue.freight = None;
                    c.rescue.delivered += 1;
                    c.rescue.review = 0;
                    notes.push((
                        Channel::Gate,
                        format!(
                            "{unit:?} delivered {load:?} to {site:?} after handoff at T{}.",
                            job.freight.since
                        ),
                    ));
                }
            }
            Leg::Charge(_) => unreachable!(),
        }
    }
}
