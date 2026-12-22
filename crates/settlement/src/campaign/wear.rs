//! The odometer belongs to the robot. The same trip in a dust storm, with
//! a loaded rack or pulling a trailer, wears the drive faster.
use super::*;
use crate::worker::Block;

pub(super) const LIMIT: u16 = 1200;
pub(super) const DUE: u16 = LIMIT - 100;
pub(super) const SERVICE: u16 = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Care {
    #[default]
    RunOn,
    Prevent,
    Cover,
}

impl Care {
    pub fn key(self) -> &'static str {
        match self {
            Self::RunOn => "run-on",
            Self::Prevent => "prevent",
            Self::Cover => "cover",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Wear {
    pub active: bool,
    pub care: Care,
    pub used: [u16; 4],
    pub bay: Option<Unit>,
    pub progress: u16,
    pub completed: u16,
    pub spent: u16,
    pub failures: u16,
}

impl Wear {
    pub fn in_service(&self, unit: Unit) -> bool {
        self.bay == Some(unit)
    }

    // A service hold and release alone do not renew a healthy drive.
    pub fn restore(&mut self, unit: Unit) {
        let wear = &mut self.used[unit as usize];
        if *wear >= LIMIT {
            *wear = 0;
        }
    }

    pub(super) fn service(&mut self, unit: Unit, notes: &mut Notes) {
        if self.bay.is_none() {
            self.bay = Some(unit);
            notes.push((
                Channel::Grid,
                format!("{unit:?} started a {SERVICE} min drive service at the foundry."),
            ));
        }
        self.progress += 1;
        self.spent += 1;
        if self.progress == SERVICE {
            self.bay = None;
            self.progress = 0;
            self.used[unit as usize] = 0;
            self.completed += 1;
            notes.push((
                Channel::Gate,
                format!("{unit:?} serviced the drive. Spent {SERVICE} power."),
            ));
        }
    }
}

impl World {
    // Only actual travel counts. A refused trip, a turn on the charger
    // and a tow passenger all leave the drive idle.
    pub(super) fn record_motion(&mut self, before: [Robot; 4], notes: &mut Notes) {
        let c = self.campaign.as_mut().unwrap();
        if !c.wear.active {
            return;
        }
        for unit in CREW {
            let i = unit as usize;
            let (a, b) = (before[i], self.crew[i]);
            let used = &mut c.wear.used[i];
            if !a.online && b.online {
                // A completed rescue includes resetting the isolated drive.
                *used = 0;
            } else if a.online && a.pos != b.pos {
                // A tow consumes two charge per step. No other drive step
                // moves an empty worker and spends more than one.
                let laden = a.load != Cargo::Empty || a.energy > b.energy + 1;
                let old = *used;
                *used = (old + 1 + c.dust + u16::from(laden)).min(LIMIT);
                if old < DUE && *used >= DUE {
                    let margin = LIMIT - *used;
                    let load = if a.load == Cargo::Empty {
                        String::new()
                    } else {
                        format!(" {:?} aboard.", a.load)
                    };
                    notes.push((
                        Channel::Risk,
                        format!("{unit:?} drive service due. {margin} to wear limit.{load}"),
                    ));
                }
            }
        }
    }

    // End the last legal movement before isolating the drive. Detect the
    // breakdown here so it uses the same distress channel as a lab fault.
    pub(super) fn check_drives(&mut self, notes: &mut Notes) {
        if !self.tour().wear.active {
            return;
        }
        if let Some(unit) = self.tour().wear.bay.filter(|&u| !self.robot(u).online) {
            let wear = &mut self.campaign.as_mut().unwrap().wear;
            notes.push((
                Channel::Risk,
                format!(
                    "{unit:?} service stopped after {} min. Bay released.",
                    wear.progress
                ),
            ));
            wear.bay = None;
            wear.progress = 0;
        }
        for unit in CREW {
            if self.robot(unit).online && self.tour().wear.used[unit as usize] >= LIMIT {
                self.campaign.as_mut().unwrap().wear.failures += 1;
                notes.push((
                    Channel::Risk,
                    format!("{unit:?} drive reached its wear limit."),
                ));
                self.strand(unit, notes);
            }
        }
    }
}

impl Works {
    pub(super) fn service_due(&self, w: &World, unit: Unit) -> bool {
        let wear = &self.wear;
        if !wear.active
            || w.robot(unit).load != Cargo::Empty
            || self.rescue.flight.is_some_and(|f| f.helper == unit)
        {
            return false;
        }
        // Don't leave the bay with a partly stripped drive, even if HQ
        // changes the policy mid-service.
        if wear.in_service(unit) {
            return true;
        }
        if wear.care == Care::RunOn
            || wear.used[unit as usize] < DUE
            || self.recovery.job(unit).is_some()
        {
            return false;
        }
        if self.technician(w) == unit && self.repair().is_some() {
            return false;
        }
        // A food carrier can wait until the next meal and the landing
        // minimum are covered. Finish the trip before taking the drive apart.
        let carrier = unit == Unit::Ada
            || (unit == Unit::Dex && self.training == Some(TRAINING) && !w.robot(Unit::Ada).online);
        !(carrier && self.delivery_due(w) && self.larder < ((self.residents - 4) / 2).max(2))
    }

    pub(super) fn check_service(&self, w: &World, unit: Unit) -> Result<(), Block> {
        let r = w.robot(unit);
        if self.wear.bay.is_some_and(|u| u != unit) || r.load != Cargo::Empty {
            return Err(Block(
                Channel::Mechanical,
                "Service bay or cargo rack occupied",
            ));
        }
        if !self.service_due(w, unit) {
            return Err(Block(Channel::Policy, "Drive service deferred"));
        }
        if r.energy < SERVICE - self.wear.progress {
            return Err(Block(
                Channel::Risk,
                "Drive service needs a full work allowance",
            ));
        }
        Ok(())
    }
}
