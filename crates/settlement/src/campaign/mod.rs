//! A continuous tour after the second shift. Keep the original worker
//! protocol and physical state. The clock here is minutes since handover.
mod crew;
mod freight;
#[cfg(test)]
mod freight_tests;
mod output;
mod plans;
mod radio;
mod recovery;
#[cfg(test)]
mod recovery_tests;
mod rescue;
#[cfg(test)]
mod rescue_tests;
#[cfg(test)]
mod tests;
mod triage;
mod wear;
#[cfg(test)]
mod wear_tests;

use crate::colony::{Shift, FLOOR};
use crate::control::{Authority, Channel, Notes};
use crate::worker::{simulate, Receipt};
use crate::world::*;
pub(crate) use freight::Courier;
pub use output::execute;
use recovery::{Phase, Recovery, Rule};
pub(crate) use rescue::Aid;
use rescue::{Policy, Rescue};
use wear::{Care, Wear};
use Site::*;

const SOL: u16 = 1480;
const CRATE: u16 = 6;
const TRAINING: u16 = 12;
const DAY: u16 = 900;
const SEAM: u16 = 136;
const SITES: [Site; 6] = [Accumulator, Workshop, Cistern, Nursery, Quarters, Beacon];
const COST: [u16; 6] = [12, 16, 20, 18, 24, 22];

pub fn project(site: Site) -> Option<usize> {
    SITES.iter().position(|&s| s == site)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Lot {
    stock: u16,
    built: u16,
    weld: u16,
    online: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Priority {
    Secure,
    Grow,
}

impl Priority {
    fn order(self) -> [usize; 6] {
        match self {
            Self::Secure => [0, 1, 2, 3, 4, 5],
            Self::Grow => [3, 4, 5, 0, 1, 2],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Directive {
    Build(Priority),
    Salvage(Rule),
    Rescue(Policy),
    Drives(Care),
    Train,
    Guard,
    Normal,
}

impl Directive {
    fn label(self) -> &'static str {
        match self {
            Self::Build(Priority::Secure) => "Secure",
            Self::Build(Priority::Grow) => "Grow",
            Self::Rescue(policy) => policy.label(),
            Self::Salvage(rule) => rule.label(),
            Self::Train => "Train Dex",
            Self::Drives(Care::Prevent) => "Prevent",
            Self::Drives(Care::Cover) => "Cover pump",
            Self::Drives(Care::RunOn) => "Run on",
            Self::Guard => "Guard",
            Self::Normal => "Normal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Service(Unit, bool),
    Strand(Unit),
    Wear,
    Order(Directive),
    Echo,
}

#[derive(Debug, Clone)]
struct Settings {
    sols: u16,
    lag: u16,
    seed: u32,
    calm: bool,
    inputs: Vec<(u16, Change)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Weather {
    dust: u16,
    jammed: bool,
    breakage: Option<Site>,
}

impl Settings {
    // Each sol has its own deterministic weather. Neither controller sees
    // the future calendar. Changing the link or run length cannot move it.
    fn weather(&self, t: u16) -> Weather {
        let sol = (t - 1) / SOL;
        let minute = (t - 1) % SOL;
        let x = self
            .seed
            .wrapping_add(u32::from(sol).wrapping_mul(7919))
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        let front = 170 + (x % 420) as u16;
        let strength = 1 + ((x >> 11) % 3) as u16;
        let length = 110 + ((x >> 16) % 175) as u16;
        let incident = [Pump, Mine, Solar, Still]
            [(usize::from(sol) + (self.seed.wrapping_sub(1) % 4) as usize) % 4];
        let storm = !self.calm && (front..front + length).contains(&minute);
        Weather {
            dust: if storm { strength } else { 0 },
            jammed: storm && minute < front + length / 2 && sol % 2 == 0,
            breakage: (!self.calm && minute == front + 12).then_some(incident),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fault {
    site: Site,
    since: u16,
    permit: bool,
    work: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Works {
    lots: [Lot; 6],
    priority: Priority,
    recovery: Recovery,
    rescue: Rescue,
    wear: Wear,
    training: Option<u16>,
    faults: Vec<Fault>,
    residents: u16,
    larder: u16,
    daylight: bool,
    dust: u16,
    blackout: bool,
    link: radio::Link,
    lost: u16,
    repairs: u16,
    hungry: u16,
    harvested: u16,
    rationing: bool,
    guard: bool,
    hold: u16,
}

impl Works {
    fn new() -> Self {
        Self {
            lots: [Lot::default(); 6],
            priority: Priority::Secure,
            recovery: Recovery::default(),
            rescue: Rescue::default(),
            wear: Wear::default(),
            training: None,
            faults: vec![],
            residents: 4,
            larder: 0,
            daylight: true,
            dust: 0,
            blackout: false,
            link: radio::Link::default(),
            lost: 0,
            repairs: 0,
            hungry: 0,
            harvested: 0,
            rationing: false,
            guard: false,
            hold: 0,
        }
    }

    fn online(&self, s: Site) -> bool {
        self.lots[project(s).unwrap()].online
    }
    fn down(&self, s: Site) -> bool {
        self.faults.iter().any(|f| f.site == s)
    }
    // Keep the drill available for making more spares. A new incident can
    // pre-empt the journey but never erases repair work already completed.
    fn repair(&self) -> Option<&Fault> {
        self.faults
            .iter()
            .filter(|f| f.permit)
            .min_by_key(|f| match f.site {
                Mine => 0,
                Pump => 1,
                Solar => 2,
                _ => 3,
            })
    }
    fn reserve(&self, t: u16) -> u16 {
        let floor = self.base_reserve(t).max(self.hold);
        // Until the accumulator opens the small battery cannot cover both
        // a repair and the builder's round trip. Afterwards leave the
        // usual eight plus one spare pickup and a pump repair round trip.
        if self.wear.active && self.wear.care == Care::Cover && self.online(Accumulator) {
            floor.max(8 + 1 + 2 * Pump.distance() + self.repair_minutes())
        } else {
            floor
        }
    }

    fn repair_minutes(&self) -> u16 {
        if self.online(Workshop) {
            6
        } else {
            16
        }
    }

    fn base_reserve(&self, t: u16) -> u16 {
        if self.online(Accumulator) && (t - 1) % SOL > DAY - 120 {
            100
        } else if self.repair().is_some() {
            34
        } else {
            8
        }
    }

    // Estimate the water bill from dusk (or now) to dawn, assuming no
    // recovery. A unit of power can pump or reclaim one unit of water.
    // The pumps still have to work, and a repair can draw on this reserve.
    fn plan_night(&mut self, t: u16, water: u16, notes: &mut Notes) {
        let dusk = (t - 1) / SOL * SOL + DAY;
        let dawn = dusk + SOL - DAY;
        let from = dusk.max(t - 1);
        let draws = |period| dawn / period - from / period;
        let demand = draws(10) + draws(80) * ((self.residents - 4) / 2);
        let short = (FLOOR + demand).saturating_sub(water);
        let previous = self.hold;
        let target = (8 + short).min(self.bank_limit());
        self.hold = if self.guard && t + 120 > dusk && target > self.base_reserve(t) {
            target
        } else {
            0
        };
        if previous == 0 && self.hold > 0 {
            notes.push((
                Channel::Grid,
                format!(
                    "Night demand {demand}, usable water {}. Hold {} power.",
                    water - FLOOR,
                    self.hold
                ),
            ));
        } else if previous > 0 && self.hold == 0 {
            notes.push((Channel::Grid, "Night power hold released.".into()));
        }
    }
    fn bank_limit(&self) -> u16 {
        if self.online(Accumulator) {
            256
        } else {
            64
        }
    }
    fn tank_limit(&self) -> u16 {
        if self.online(Cistern) {
            300
        } else {
            144
        }
    }
    fn destination(&self) -> Option<Site> {
        if self.recovery.phase == Phase::Replacing {
            return self.recovery.donor;
        }
        self.priority
            .order()
            .into_iter()
            .find(|&i| self.lots[i].built + self.lots[i].stock < COST[i])
            .map(|i| SITES[i])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Event {
    t: u16,
    weather: Weather,
    inputs: Vec<Change>,
    results: [Receipt; 4],
    notes: Notes,
}

fn foundation() -> Result<World, &'static str> {
    let settings = Experiment {
        colony: Some(Shift::default()),
        ..Experiment::default()
    };
    let mut w = crate::kernel::run(&settings, Authority::Local)?
        .frames
        .pop()
        .unwrap();
    // One new survey, no free panels, charges, water or repairs.
    w.ore += SEAM;
    w.t = 0;
    w.campaign = Some(Box::new(Works::new()));
    Ok(w)
}

impl World {
    fn tour(&self) -> &Works {
        self.campaign.as_deref().unwrap()
    }

    fn supply(&mut self, had_power: bool, notes: &mut Notes) {
        let c = self.campaign.as_mut().unwrap();
        let pantry = self.colony.as_mut().unwrap();
        let t = self.t;
        let sun = if c.daylight {
            (3_u16.saturating_sub(c.dust)).saturating_sub(2 * u16::from(c.down(Solar)))
        } else {
            0
        };
        self.bank = (self.bank + sun).min(c.bank_limit());
        if !c.faults.is_empty() {
            c.lost += 1;
        }
        if c.recovery.outstanding() {
            c.recovery.missing += 1;
        }
        // An intake breach drains the exposed piping. Both controllers
        // isolate the drinking reserve independently of any radio orders.
        if c.down(Pump) && self.water > FLOOR {
            self.water -= 1;
            if self.water == FLOOR {
                notes.push((
                    Channel::Risk,
                    "Intake isolated at the drinking reserve.".into(),
                ));
            }
        }
        if t % 8 == 0 && !c.down(Pump) && self.bank > 0 && self.water < c.tank_limit() {
            self.water += 1;
            self.bank -= 1;
        }
        let pairs = (c.residents - 4) / 2;
        if t % 10 == 0 {
            let recover = t % 40 != 0 && pantry.still.stage == 3 && !c.down(Still) && self.bank > 0;
            self.bank -= u16::from(recover);
            let demand = u16::from(!recover) + if t % 80 == 0 { pairs } else { 0 };
            let taken = demand.min(self.water - FLOOR);
            self.water -= taken;
            pantry.ration += demand - taken;
            if taken < demand && !c.rationing {
                notes.push((
                    Channel::Risk,
                    "Water allowance cut. Tank at reserve.".into(),
                ));
                c.rationing = true;
            } else if self.water > FLOOR && c.rationing {
                notes.push((Channel::Grid, "Full water allowance restored.".into()));
                c.rationing = false;
            }
        }
        if t % 60 == 0
            && pantry.garden.stage == 3
            && self.water > FLOOR + 6
            && self.bank >= 4
            && c.daylight
        {
            let yield_count = if c.online(Nursery) { 2 } else { 1 };
            pantry.food += yield_count;
            c.harvested += yield_count;
            self.water -= yield_count;
            self.bank -= 4;
        }
        if t % 80 == 0 {
            if pantry.food > 0 {
                pantry.food -= 1;
            } else {
                c.hungry += 1;
                notes.push((Channel::Risk, "Habitat out of food at mealtime.".into()));
            }
            if t % 400 == 0 {
                let served = c.larder.min(pairs);
                c.larder -= served;
                if served < pairs {
                    c.hungry += pairs - served;
                    notes.push((
                        Channel::Risk,
                        "Quarters missed a delivery. Meals short.".into(),
                    ));
                }
            }
        }
        // Supply checks use only what is physically on hand at the window.
        if t % SOL == 800 && c.residents < 12 {
            let reason = if !c.online(Quarters) {
                Some("quarters unfinished")
            } else if c.recovery.outstanding() && matches!(c.recovery.donor, Some(Garden | Still)) {
                Some("restore life support")
            } else if !c.faults.is_empty() || c.dust > 0 {
                Some("site unsafe")
            } else if self.water < 100 {
                Some("need 100 water")
            } else if c.larder < 2 {
                Some("restock quarters")
            } else if pantry.food + c.larder < 18 {
                Some("need 18 food")
            } else {
                None
            };
            if let Some(reason) = reason {
                notes.push((Channel::Gate, format!("Arrival deferred ({reason}).")));
            } else {
                c.residents += 2;
                notes.push((
                    Channel::Gate,
                    format!("Two settlers landed. {} residents.", c.residents),
                ));
            }
        }
        if self.feed > 0 && self.bank >= c.reserve(t) + 4 {
            self.bank -= 4;
            self.kiln += 1;
            if self.kiln == 3 {
                self.kiln = 0;
                self.feed -= 1;
                self.panels += 1;
                notes.push((Channel::Plant, "Kiln fired a panel.".into()));
            }
        }
        if !c.daylight && had_power && self.bank == 0 {
            notes.push((
                Channel::Grid,
                format!(
                    "Grid empty. {} usable water, {} min to dawn.",
                    self.water - FLOOR,
                    SOL - (t - 1) % SOL
                ),
            ));
        }
    }

    // Both the live colony and rescue forecasts use the same physical step.
    fn operate(
        &mut self,
        recorded: Option<&Event>,
        echo: Option<Receipt>,
        notes: &mut Notes,
    ) -> [Receipt; 4] {
        let before = self.crew;
        let had_power = self.bank > 0;
        let orders = CREW.map(|u| self.dispatch(u));
        let mut results = recorded.map_or_else(|| orders.map(simulate), |e| e.results);
        if let Some(receipt) = echo {
            results[0] = receipt;
        }
        for (order, receipt) in orders.into_iter().zip(results) {
            if let Err(block) = self.work(order, receipt, notes) {
                notes.push((block.0, format!("{:?} · {}", order.unit, block.1)));
            }
        }
        self.record_motion(before, notes);
        self.supply(had_power, notes);
        results
    }

    fn tick(
        &mut self,
        cfg: &Settings,
        branch: Authority,
        recorded: Option<&Event>,
        previous: Option<&Event>,
    ) -> Event {
        self.t += 1;
        let t = self.t;
        let inputs: Vec<_> = cfg
            .inputs
            .iter()
            .filter_map(|&(n, i)| (t == n).then_some(i))
            .collect();
        let weather = cfg.weather(t);
        let mut notes = vec![];
        if t == 1 {
            notes.push((
                Channel::Lab,
                format!("Survey opened a seam of {SEAM} crates."),
            ));
        }
        for &change in &inputs {
            if let Change::Service(unit, online) = change {
                if !online || !self.robot(unit).online {
                    self.campaign
                        .as_mut()
                        .unwrap()
                        .rescue
                        .cancel(unit, &mut notes);
                }
                if online && !self.robot(unit).online {
                    self.campaign.as_mut().unwrap().wear.restore(unit);
                }
                self.crew[unit as usize].online = online;
                notes.push((
                    Channel::Lab,
                    format!(
                        "{unit:?} {}",
                        if online { "back on duty" } else { "offline" }
                    ),
                ));
            } else if let Change::Strand(unit) = change {
                self.strand(unit, &mut notes);
            } else if change == Change::Wear && !self.tour().wear.active {
                self.campaign.as_mut().unwrap().wear.active = true;
                notes.push((Channel::Lab, "Drive wear enabled.".into()));
            }
        }
        self.check_drives(&mut notes);
        self.campaign
            .as_mut()
            .unwrap()
            .begin(t, weather, branch, cfg.lag, &inputs, &mut notes);
        if weather.breakage == Some(Mine)
            && self.panels == 0
            && self.feed == 0
            && !self
                .crew
                .iter()
                .any(|r| matches!(r.load, Cargo::Fuse | Cargo::Ore))
        {
            notes.push((
                Channel::Risk,
                "Drill stranded. No spare or mined ore to make one.".into(),
            ));
        }
        self.campaign
            .as_mut()
            .unwrap()
            .plan_night(t, self.water, &mut notes);
        self.plan_recovery(&mut notes);
        self.plan_rescue(&mut notes);
        let echo = inputs
            .contains(&Change::Echo)
            .then(|| previous.unwrap().results[0]);
        let results = self.operate(recorded, echo, &mut notes);
        self.campaign
            .as_mut()
            .unwrap()
            .report(t, cfg.lag, &mut notes);
        Event {
            t,
            weather,
            inputs,
            results,
            notes,
        }
    }
}

fn replay(
    cfg: &Settings,
    branch: Authority,
    start: &World,
    events: &[Event],
) -> Result<Vec<World>, &'static str> {
    let mut w = start.clone();
    let mut frames = vec![w.clone()];
    for (i, event) in events.iter().enumerate() {
        if w.t >= cfg.sols * SOL || event.t != w.t + 1 {
            return Err("campaign clock mismatch");
        }
        let actual = w.tick(
            cfg,
            branch,
            Some(event),
            i.checked_sub(1).map(|n| &events[n]),
        );
        if actual != *event {
            return Err("campaign replay mismatch");
        }
        frames.push(w.clone());
    }
    Ok(frames)
}

fn run(
    cfg: &Settings,
    branch: Authority,
    start: &World,
) -> Result<(Vec<Event>, Vec<World>), &'static str> {
    let mut w = start.clone();
    let mut events = Vec::with_capacity((cfg.sols * SOL) as usize);
    for _ in 0..cfg.sols * SOL {
        events.push(w.tick(cfg, branch, None, events.last()));
    }
    let frames = replay(cfg, branch, start, &events)?;
    if frames.last() != Some(&w) {
        return Err("campaign state mismatch");
    }
    Ok((events, frames))
}
