//! A single rescue harness. A stopped worker stays on its road with its load.
//! Even with permission, the helper has to get there and pay for the trip home.
use super::*;
use crate::worker::Block;
use Step::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Policy {
    #[default]
    Triage,
    Rapid,
    Relay,
    Cargo,
    StandDown,
}

impl Policy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Triage => "Triage",
            Self::Relay => "Relay",
            Self::Cargo => "Cargo first",
            Self::Rapid => "Rapid",
            Self::StandDown => "Stand down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Call {
    pub victim: Unit,
    pub since: u16,
    pub permit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Tow,
    Boost,
    Relay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Outbound,
    Coupled,
    Bench,
    Jump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flight {
    pub helper: Unit,
    pub call: Call,
    pub method: Method,
    pub phase: Stage,
    pub work: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Rescue {
    pub policy: Policy,
    pub calls: Vec<Call>,
    pub flight: Option<Flight>,
    pub freight: Option<freight::Freight>,
    pub transfers: u16,
    pub delivered: u16,
    pub saved: u16,
    pub lost: u32,
    pub spent: u32,
    pub review: u16,
    pub last: String,
    pub assessment: Option<triage::Assessment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Home,
    Charge(u16),
    Approach,
    Hitch,
    Handoff,
    Pull,
    Bench,
    Jump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Aid {
    pub victim: Unit,
    since: u16,
    target: Robot,
    step: Step,
}

impl Aid {
    pub fn label(self) -> &'static str {
        match self.step {
            Home => "Home",
            Charge(_) => "Charge",
            Approach => "Approach",
            Hitch => "Hitch",
            Handoff => "Handoff",
            Pull => "Pull",
            Bench => "Bench",
            Jump => "Jump",
        }
    }

    pub(super) fn waiting_for_power(self, w: &World, helper: Unit) -> bool {
        matches!(self.step, Charge(target) if w.bank < target - w.robot(helper).energy + w.tour().hold.max(8))
    }

    fn cost(self) -> u16 {
        match self.step {
            Charge(_) => 0,
            Pull => 2,
            Jump => 4,
            _ => 1,
        }
    }

    fn destination(self, pos: Point) -> Point {
        match self.step {
            Home | Pull => pos.towards(Foundry),
            Approach if pos.road == self.target.pos.road && pos.offset > self.target.pos.offset => {
                pos.towards(Foundry)
            }
            Approach => pos.towards(self.target.pos.road),
            _ => pos,
        }
    }
}

impl Rescue {
    pub fn cancel(&mut self, unit: Unit, notes: &mut Notes) {
        self.calls.retain(|c| c.victim != unit);
        if self
            .flight
            .is_some_and(|f| f.helper == unit || f.call.victim == unit)
        {
            self.flight = None;
            notes.push((
                Channel::Risk,
                format!("Rescue interrupted. {unit:?} changed status."),
            ));
        }
        self.review = 0;
        self.last.clear();
    }

    pub fn task(&self, w: &World, helper: Unit) -> Option<Aid> {
        let f = self.flight.filter(|f| f.helper == helper)?;
        let victim = f.call.victim;
        let target = w.robot(victim);
        let r = w.robot(helper);
        let distance = target.pos.offset;
        let step = match f.phase {
            Stage::Coupled => Pull,
            Stage::Bench => Bench,
            Stage::Jump => Jump,
            Stage::Outbound => {
                let approach = if r.pos.road == target.pos.road {
                    r.pos.offset.abs_diff(distance)
                } else {
                    r.pos.offset + distance
                };
                // Tow pays for a hitch, a double load and three bench minutes.
                // A field restart transfers up to 12 units in four pulses.
                let required = approach
                    + match f.method {
                        Method::Tow => 1 + distance * 2 + 3,
                        Method::Boost => 16 + distance,
                        Method::Relay => w.pickup_budget(target),
                    };
                if r.energy < required {
                    if r.pos.offset > 0 {
                        Home
                    } else {
                        Charge(required)
                    }
                } else if approach > 0 {
                    Approach
                } else {
                    match f.method {
                        Method::Tow => Hitch,
                        Method::Boost => Jump,
                        Method::Relay => Handoff,
                    }
                }
            }
        };
        Some(Aid {
            victim,
            since: f.call.since,
            target,
            step,
        })
    }
}

impl World {
    pub(super) fn strand(&mut self, unit: Unit, notes: &mut Notes) {
        let robot = &mut self.crew[unit as usize];
        if !robot.online {
            notes.push((Channel::Mechanical, format!("{unit:?} already offline.")));
            return;
        }
        robot.online = false;
        let state = &mut self.campaign.as_mut().unwrap().rescue;
        state.cancel(unit, notes);
        state.calls.push(Call {
            victim: unit,
            since: self.t,
            permit: false,
        });
        notes.push((
            Channel::Risk,
            format!(
                "SOS · {unit:?} drive isolated on {:?} +{} with {:?}.",
                robot.pos.road, robot.pos.offset, robot.load
            ),
        ));
    }

    pub(super) fn can_boost(&self, helper: Unit) -> bool {
        helper == Unit::Sol || (helper == Unit::Kit && self.tour().online(Workshop))
    }

    pub(crate) fn check_aid(&self, helper: Unit, observed: Robot, aid: Aid) -> Result<(), Block> {
        let r = self.robot(helper);
        let policy = Block(Channel::Policy, "Rescue not authorised");
        let c = self.campaign.as_ref().ok_or(policy)?;
        let state = &c.rescue;
        let f = state.flight.ok_or(policy)?;
        if !f.call.permit
            || !state.calls.contains(&f.call)
            || (f.method == Method::Relay && !self.can_collect(helper, aid.victim))
            || (f.method == Method::Boost && !self.can_boost(helper))
            || (f.phase == Stage::Outbound && state.policy == Policy::StandDown)
        {
            return Err(policy);
        }
        if !r.online || self.robot(aid.victim).online {
            return Err(Block(Channel::Risk, "Crew status changed"));
        }
        if r != observed
            || r.load != Cargo::Empty
            || state.task(self, helper) != Some(aid)
            || (matches!(aid.step, Hitch | Handoff | Pull | Bench | Jump)
                && r.pos != aid.target.pos)
            || (aid.step == Bench && r.pos.offset != 0)
            || (aid.step == Pull && r.pos.offset == 0)
        {
            return Err(Block(
                Channel::Mechanical,
                "Rescue position, load or incident changed",
            ));
        }
        if let Charge(target) = aid.step {
            if target > CAPACITY || aid.waiting_for_power(self, helper) {
                return Err(Block(
                    Channel::Risk,
                    "Rescue would draw on the grid reserve",
                ));
            }
        } else if r.energy < aid.cost() + aid.destination(r.pos).offset {
            return Err(Block(Channel::Risk, "Rescuer needs return charge"));
        }
        Ok(())
    }

    pub(crate) fn apply_aid(&mut self, helper: Unit, aid: Aid, notes: &mut Notes) {
        let state = &mut self.campaign.as_mut().unwrap().rescue;
        let f = state.flight.as_mut().unwrap();
        let r = &mut self.crew[helper as usize];
        r.energy -= aid.cost();
        state.spent += u32::from(aid.cost());
        r.pos = aid.destination(r.pos);
        let pos = r.pos;
        let victim = aid.victim;
        match aid.step {
            Charge(target) => {
                self.bank -= target - r.energy;
                r.energy = target;
            }
            Home | Approach => (),
            Handoff => {
                r.load = aid.target.load;
                self.crew[victim as usize].load = Cargo::Empty;
                state.freight = Some(freight::Freight {
                    source: state.freight.map_or(victim, |load| load.source),
                    carrier: helper,
                    load: aid.target.load,
                    since: self.t,
                });
                state.transfers += 1;
                state.flight = None;
                state.review = 0;
                state.last.clear();
                notes.push((
                    Channel::Grid,
                    format!(
                        "{victim:?} passed {:?} to {helper:?} on {:?} +{}.",
                        aid.target.load, pos.road, pos.offset
                    ),
                ));
            }
            Hitch => {
                f.phase = if pos.offset == 0 {
                    Stage::Bench
                } else {
                    Stage::Coupled
                };
                notes.push((
                    Channel::Grid,
                    format!("{helper:?} hitched {victim:?}. Cargo stays aboard."),
                ));
            }
            Pull => {
                self.crew[victim as usize].pos = pos;
                if pos.offset == 0 {
                    f.phase = Stage::Bench;
                    notes.push((
                        Channel::Grid,
                        format!("{victim:?} at the foundry for a drive reset."),
                    ));
                }
            }
            Jump | Bench => {
                let patient = &mut self.crew[victim as usize];
                let required = if aid.step == Jump {
                    f.phase = Stage::Jump;
                    patient.energy = (patient.energy + 3).min(CAPACITY);
                    4
                } else {
                    3
                };
                f.work += 1;
                if f.work == required {
                    patient.online = true;
                    notes.push((
                        Channel::Gate,
                        format!(
                            "{helper:?} rescued {victim:?} by {:?} after {} min. Load {:?}.",
                            f.method,
                            self.t + 1 - aid.since,
                            patient.load
                        ),
                    ));
                    state.calls.retain(|c| c.victim != victim);
                    state.saved += 1;
                    state.flight = None;
                    state.review = 0;
                    state.last.clear();
                }
            }
        }
    }
}
