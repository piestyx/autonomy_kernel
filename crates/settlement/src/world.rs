//! Integer mission quantities. One interval is one simulated minute.
use crate::colony::{Colony, Plan, Shift, CLOSE};
use crate::control::Packet;

pub const LANDING_LAG: u16 = 9;
pub const ARRIVAL: u16 = 128;
pub const END: u16 = 152;
pub const TARGET: u16 = 98;
pub const CAPACITY: u16 = 52;
pub const CELL: u16 = 20;
pub const WELD: u16 = 6;
pub const PURGE: u16 = 12;
pub const ORE: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Foundry,
    Mine,
    Hab,
    Pump,
    Relay,
    Solar,
    Garden,
    Still,
    Accumulator,
    Workshop,
    Cistern,
    Nursery,
    Quarters,
    Beacon,
}

impl Site {
    pub fn distance(self) -> u16 {
        match self {
            Self::Foundry => 0,
            Self::Mine | Self::Solar => 9,
            Self::Hab => 16,
            Self::Pump | Self::Garden => 7,
            Self::Still => 12,
            Self::Relay => 8,
            Self::Accumulator => 8,
            Self::Workshop => 6,
            Self::Cistern => 11,
            Self::Nursery => 10,
            Self::Quarters => 15,
            Self::Beacon => 14,
        }
    }
}

/// Every road runs from the foundry to one site. The hub has one canonical address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub road: Site,
    pub offset: u16,
}

impl Point {
    pub fn at(road: Site) -> Self {
        Self {
            road,
            offset: road.distance(),
        }
    }

    pub fn distance(self, goal: Site) -> u16 {
        if self.road == goal {
            goal.distance() - self.offset
        } else {
            self.offset + goal.distance()
        }
    }

    pub fn towards(self, goal: Site) -> Self {
        if self.road == goal || self.offset == 0 {
            Self {
                road: goal,
                offset: self.offset + 1,
            }
        } else if self.offset == 1 {
            Self::at(Site::Foundry)
        } else {
            Self {
                road: self.road,
                offset: self.offset - 1,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cargo {
    Empty,
    Battery,
    Ore,
    Panel,
    Fuse,
    Food,
    Salvage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Ada,
    Dex,
    Kit,
    Sol,
}

pub const CREW: [Unit; 4] = [Unit::Ada, Unit::Dex, Unit::Kit, Unit::Sol];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Robot {
    pub pos: Point,
    pub load: Cargo,
    pub energy: u16,
    pub online: bool,
}

impl Robot {
    fn new(site: Site, load: Cargo) -> Self {
        Self {
            pos: Point::at(site),
            load,
            energy: CAPACITY,
            online: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Water,
    Shelter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Fault,
    Echo,
    Service(Unit, bool),
    Send(Priority),
    Plan(Plan),
    Freeze(bool),
    Radio(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Experiment {
    pub colony: Option<Shift>,
    pub lag: u16,
    pub reserve: u16,
    pub repair: u16,
    pub inputs: Vec<(u16, Input)>,
}

impl Default for Experiment {
    fn default() -> Self {
        Self {
            colony: None,
            lag: LANDING_LAG,
            reserve: 24,
            repair: 12,
            inputs: vec![(7, Input::Fault)],
        }
    }
}

impl Experiment {
    pub fn end(&self) -> u16 {
        if self.colony.is_some() {
            CLOSE
        } else {
            END
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.lag > 20 || self.reserve > 48 || !(1..=32).contains(&self.repair) {
            return Err("lag 0..20, reserve 0..48, repair 1..32");
        }
        if let Some(shift) = self.colony {
            return shift.validate(self);
        }
        if self
            .inputs
            .iter()
            .any(|(_, i)| matches!(i, Input::Plan(_) | Input::Radio(_) | Input::Freeze(_)))
        {
            return Err("colony inputs need --colony");
        }
        if self.inputs.contains(&(1, Input::Echo)) {
            return Err("echo needs a previous interval");
        }
        if self.inputs.iter().any(|(t, _)| !(1..=END).contains(t))
            || self
                .inputs
                .iter()
                .filter(|(_, i)| *i == Input::Fault)
                .count()
                > 1
        {
            return Err("inputs require minutes 1..152 and at most one fault");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    pub t: u16,
    pub crew: [Robot; 4],
    pub priority: Priority,
    pub divert: bool,
    pub cell_at: Option<Site>, // None while carried
    pub charge: u16,
    pub reserve: u16,
    pub broken: bool,
    pub repair_left: u16,
    pub purge: u16,
    pub dry: u16,
    pub vented: u16,
    pub water: u16,
    pub bank: u16,
    pub ore: u16,
    pub drill: u16,
    pub feed: u16,
    pub kiln: u16,
    pub panels: u16,
    pub stage: u16,
    pub weld: u16,
    pub hab_open: Option<u16>,
    pub trip: Option<u16>,
    pub landed: Option<bool>,
    pub colony: Option<Colony>,
    pub campaign: Option<Box<crate::campaign::Works>>,
    pub mail: Vec<Packet>,
}

impl World {
    pub fn start(config: &Experiment) -> Self {
        Self {
            t: 0,
            crew: [
                Robot::new(Site::Foundry, Cargo::Battery),
                Robot::new(Site::Mine, Cargo::Empty),
                Robot::new(Site::Hab, Cargo::Panel),
                Robot::new(Site::Solar, Cargo::Fuse),
            ],
            priority: Priority::Water,
            divert: false,
            cell_at: None,
            charge: CELL,
            reserve: config.reserve,
            broken: false,
            repair_left: config.repair,
            purge: 0,
            dry: 0,
            vented: 0,
            water: 0,
            bank: 36,
            ore: ORE,
            drill: 0,
            feed: 0,
            kiln: 0,
            panels: 0,
            stage: 0,
            weld: 0,
            hab_open: None,
            trip: None,
            landed: None,
            colony: None,
            campaign: None,
            mail: vec![],
        }
    }

    pub fn robot(&self, unit: Unit) -> Robot {
        self.crew[unit as usize]
    }

    pub fn ready(&self) -> bool {
        self.hab_open.is_some() && self.water >= TARGET && !self.broken && self.purge == 0
    }

    pub fn power(&self) -> &'static str {
        if self.purge > 0 {
            "Isolated"
        } else if !self.broken {
            "Grid"
        } else if self.cell_at == Some(Site::Pump) && self.charge > 0 {
            "Battery"
        } else {
            "Reserve"
        }
    }
}
