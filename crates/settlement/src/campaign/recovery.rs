//! Salvage is a standing permission. A drill permit is still required and
//! Kit checks the source again before each cut, including the last one.
use super::*;
use crate::worker::{Action, Block};
use Phase::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Rule {
    #[default]
    Protect,
    Reuse,
    Standby,
    GardenOnly,
    StillOnly,
}

impl Rule {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Protect => "Protect",
            Self::Reuse => "Reuse",
            Self::Standby => "Wait for Dex",
            Self::GardenOnly => "Garden only",
            Self::StillOnly => "Still only",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Blocked,
    Removing,
    Ready,
    Carrying,
    Refitting,
    Spare,
    Repairing,
    Replacing,
    Welding,
    Starting,
    Restored,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Recovery {
    pub rule: Rule,
    pub phase: Phase,
    pub donor: Option<Site>,
    pub progress: u16,
    pub since: u16,
    pub taken: u16,
    pub missing: u16,
    pub removed: u16, // fitted expansion panels removed, for the sol journal
}

impl Recovery {
    pub fn outstanding(&self) -> bool {
        matches!(
            self.phase,
            Carrying | Refitting | Spare | Repairing | Replacing | Welding | Starting
        )
    }

    pub fn need(&self) -> u16 {
        match self.phase {
            Removing | Ready | Welding => WELD,
            Carrying | Refitting => 3,
            _ => 0,
        }
    }

    pub fn advance(&mut self, phase: Phase) {
        self.phase = phase;
        self.progress = 0;
    }

    pub fn finish(&mut self, t: u16, notes: &mut Notes) {
        self.advance(Restored);
        notes.push((
            Channel::Gate,
            format!(
                "{:?} restored after {} min. One new panel fitted.",
                self.donor.unwrap(),
                t - self.since
            ),
        ));
    }

    fn wait_for_miner(&self, w: &World) -> bool {
        self.rule == Rule::Standby
            && matches!(self.donor, Some(Garden | Still))
            && self.progress + 1 == WELD
            && !w.robot(Unit::Dex).online
    }

    pub fn job(&self, unit: Unit) -> Option<Action> {
        let source = self.donor?;
        match (unit, self.phase) {
            (Unit::Kit, Ready) => Some(Action::Wait("Awaiting Dex")),
            (Unit::Kit, Removing) => Some(Action::Unbolt(source)),
            (Unit::Kit, Carrying | Refitting) => Some(Action::Refit),
            (Unit::Kit, Welding) => Some(Action::Weld(source)),
            (Unit::Sol, Starting) => Some(Action::Start(source)),
            _ => None,
        }
    }
}

impl World {
    // Material already moving through the production line takes priority.
    // A loaded robot may be offline, but its load is still accounted for.
    fn stranded(&self) -> bool {
        self.tour().repair().is_some_and(|f| f.site == Mine)
            && self.panels == 0
            && self.feed == 0
            && self.crew.iter().all(|r| {
                !matches!(
                    r.load,
                    Cargo::Panel | Cargo::Fuse | Cargo::Ore | Cargo::Salvage
                )
            })
    }

    fn donor_safe(&self, site: Site) -> bool {
        let c = self.tour();
        let pantry = self.colony.as_ref().unwrap();
        match site {
            Garden => pantry.garden.stage == 3 && pantry.food >= 8,
            Still => {
                pantry.still.stage == 3
                    && !c.down(Still)
                    && !c.down(Pump)
                    && self.water >= FLOOR + 32
            }
            _ => project(site).is_some_and(|i| {
                let l = c.lots[i];
                !l.online && l.built > 0 && l.built < COST[i] && l.stock == 0
            }),
        }
    }

    // Prefer unfinished work. Otherwise compare minutes of stored food and
    // water with no production, ignoring any future repair or harvest.
    fn donor(&self) -> Option<Site> {
        let c = self.tour();
        if !self.stranded() || (!self.robot(Unit::Sol).online && !c.online(Workshop)) {
            return None;
        }
        match c.recovery.rule {
            Rule::Protect => None,
            Rule::GardenOnly => self.donor_safe(Garden).then_some(Garden),
            Rule::StillOnly => self.donor_safe(Still).then_some(Still),
            Rule::Reuse | Rule::Standby => {
                let kit = self.robot(Unit::Kit);
                let food = self.colony.as_ref().unwrap().food * 80;
                let water = (self.water - FLOOR) * 80 / (8 + (c.residents - 4) / 2);
                let sources = if water > food {
                    [Still, Garden]
                } else {
                    [Garden, Still]
                };
                SITES
                    .into_iter()
                    .filter(|&s| self.donor_safe(s))
                    .min_by_key(|&s| kit.pos.distance(s) + s.distance())
                    .or_else(|| sources.into_iter().find(|&s| self.donor_safe(s)))
            }
        }
    }

    pub(super) fn plan_recovery(&mut self, notes: &mut Notes) {
        let state = &self.tour().recovery;
        if state.outstanding() || (state.rule == Rule::Protect && state.phase == Idle) {
            return;
        }
        let hold = state.wait_for_miner(self);
        let blocked = self.stranded() && state.rule != Rule::Protect;
        let source = self.donor();
        let food = self.colony.as_ref().unwrap().food;
        let recovery = &mut self.campaign.as_mut().unwrap().recovery;
        if matches!(recovery.phase, Removing | Ready) {
            if recovery.donor == source {
                if hold && recovery.phase == Removing {
                    recovery.phase = Ready;
                    notes.push((
                        Channel::Grid,
                        "Kit left the last bolt in until Dex returns.".into(),
                    ));
                } else if !hold && recovery.phase == Ready {
                    recovery.phase = Removing;
                    notes.push((
                        Channel::Grid,
                        "Hold lifted. Kit can remove the last bolt.".into(),
                    ));
                }
                return;
            }
            notes.push((
                Channel::Policy,
                "Kit stopped before removing the panel.".into(),
            ));
        } else if source.is_none() && !blocked && recovery.phase != Blocked {
            return;
        }
        recovery.donor = source;
        if let Some(s) = source {
            recovery.advance(Removing);
            let why = match s {
                Garden => format!("{food} food in store"),
                Still => format!("{} water above reserve", self.water - FLOOR),
                _ => "unfinished, no service lost".into(),
            };
            notes.push((
                Channel::Grid,
                format!("Kit to {s:?} for a drill panel. {why}."),
            ));
        } else if blocked {
            if recovery.phase != Blocked {
                notes.push((
                    Channel::Risk,
                    "Salvage held. Check stocks, donor and technician.".into(),
                ));
            }
            recovery.advance(Blocked);
        } else {
            recovery.advance(Idle);
        }
    }

    pub(super) fn check_cut(&self, site: Site) -> Result<(), Block> {
        let state = &self.tour().recovery;
        if !self.donor_safe(site) {
            return Err(Block(Channel::Risk, "Donor no longer safe"));
        }
        if state.wait_for_miner(self)
            || state.phase != Removing
            || state.donor != Some(site)
            || self.donor() != Some(site)
        {
            return Err(Block(Channel::Policy, "Salvage no longer authorised"));
        }
        Ok(())
    }
}

impl Works {
    pub(super) fn unbolt(
        &mut self,
        site: Site,
        t: u16,
        kit: &mut Robot,
        pantry: &mut crate::colony::Colony,
        notes: &mut Notes,
    ) {
        let r = &mut self.recovery;
        r.progress += 1;
        if r.progress < r.need() {
            return;
        }
        let cost = if let Some(i) = project(site) {
            self.lots[i].built -= 1;
            r.removed += 1;
            "Construction set back one panel."
        } else {
            let donor = pantry.works_mut(site);
            donor.stage = 1;
            donor.active = false;
            donor.opened = None;
            if site == Garden {
                "Harvests paused."
            } else {
                "Water recovery paused."
            }
        };
        r.since = t;
        r.taken += 1;
        kit.load = Cargo::Salvage;
        r.advance(Carrying);
        notes.push((
            Channel::Grid,
            format!("Kit removed a {site:?} panel. {cost}"),
        ));
    }

    pub(super) fn refit(
        &mut self,
        unit: Unit,
        carrier: &mut Robot,
        panels: &mut u16,
        notes: &mut Notes,
    ) {
        let r = &mut self.recovery;
        if r.phase == Carrying {
            r.advance(Refitting);
        }
        r.progress += 1;
        if r.progress == r.need() {
            *panels += 1;
            carrier.load = Cargo::Empty;
            r.advance(Spare);
            notes.push((
                Channel::Grid,
                format!("{unit:?} refitted the panel as a drill spare."),
            ));
        }
    }
}
