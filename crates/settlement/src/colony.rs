//! Second shift. A proposal can reorder deliveries. It cannot assign a motor,
//! claim a panel, bypass the drinking reserve or make an offline worker move.
use crate::control::{Authority, Channel, Notes};
use crate::world::*;
use Site::{Garden, Still};

pub const SEAM: u16 = 4;
pub const CLOSE: u16 = END + 240;
pub const FLOOR: u16 = 48;
pub const HARVEST: u16 = 15;
pub const LOSS: u16 = 190;
pub const WINTER: u16 = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    pub freeze: Option<u16>,
    pub silence: u16,
    pub adviser: bool,
}

impl Default for Shift {
    fn default() -> Self {
        Self {
            freeze: Some(195),
            silence: 55,
            adviser: true,
        }
    }
}

impl Shift {
    pub fn validate(self, config: &Experiment) -> Result<(), &'static str> {
        let baseline = Experiment::default();
        if self.silence > 120 || self.freeze.is_some_and(|t| !(END + 1..=CLOSE).contains(&t)) {
            return Err("freeze 153..392 or off, silence 0..120");
        }
        if config.reserve != baseline.reserve
            || config.repair != baseline.repair
            || !config.inputs.starts_with(&baseline.inputs)
            || config.inputs[baseline.inputs.len()..].iter().any(|(t, i)| {
                !(END + 1..=CLOSE).contains(t)
                    || !matches!(i, Input::Service(..) | Input::Echo | Input::Plan(_))
            })
        {
            return Err("fixed landing. Use service, echo or plan inputs at T153..392");
        }
        Ok(())
    }

    pub fn incidents(self, t: u16, inputs: &mut Vec<Input>) {
        if self.silence > 0 {
            if t == LOSS {
                inputs.push(Input::Radio(false))
            }
            if t == LOSS + self.silence {
                inputs.push(Input::Radio(true))
            }
        }
        if let Some(start) = self.freeze {
            if t == start {
                inputs.push(Input::Freeze(true))
            }
            if t == start + WINTER {
                inputs.push(Input::Freeze(false))
            }
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Works {
    pub stock: u16,
    pub stage: u16,
    pub weld: u16,
    pub active: bool,
    pub opened: Option<u16>,
}

impl Works {
    pub fn needs_panel(self) -> bool {
        self.stage + self.stock < 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub first: Site,
    pub revision: u16,
    pub until: u16,
}

// The adviser sees only this message. Neither the incident schedule nor a
// reference to the world crosses the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Alert {
    sampled: u16,
    frozen: bool,
    revision: u16,
}

impl Alert {
    fn propose(self, now: u16) -> Plan {
        Plan {
            first: if self.frozen { Still } else { Garden },
            revision: self.revision,
            until: now + 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Alert(Alert),
    Order(Plan, Option<Alert>),
    Report(String),
    Sample(u16, u16), // immutable end-of-minute frame and its plan revision
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Packet {
    due: u16,
    message: Message,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colony {
    pub garden: Works,
    pub still: Works,
    pub food: u16,
    pub ration: u16,
    pub frozen: bool,
    pub blackout: bool,
    pub first: Site,
    pub revision: u16,
    pub known_revision: u16,
    pub seen: u16,
    adviser: bool,
    growth: u16,
    mail: Vec<Packet>,
}

impl Colony {
    pub fn new(adviser: bool) -> Self {
        Self {
            garden: Works::default(),
            still: Works::default(),
            food: 0,
            ration: 0,
            frozen: false,
            blackout: false,
            first: Garden,
            revision: 0,
            known_revision: 0,
            seen: END,
            adviser,
            growth: 0,
            mail: vec![],
        }
    }

    pub fn met(&self) -> bool {
        self.ration == 0
            && self.food >= HARVEST
            && self.still.opened.is_some()
            && self.garden.opened.is_some()
    }

    pub fn works(&self, site: Site) -> &Works {
        match site {
            Garden => &self.garden,
            Still => &self.still,
            _ => unreachable!("validated project"),
        }
    }

    pub fn works_mut(&mut self, site: Site) -> &mut Works {
        match site {
            Garden => &mut self.garden,
            Still => &mut self.still,
            _ => unreachable!("validated project"),
        }
    }

    pub fn sequence(&self) -> [Site; 2] {
        if self.first == Garden {
            [Garden, Still]
        } else {
            [Still, Garden]
        }
    }

    pub fn destination(&self) -> Option<Site> {
        self.sequence()
            .into_iter()
            .find(|&s| self.works(s).needs_panel())
    }

    fn post(&mut self, due: u16, message: Message) {
        self.mail.push(Packet { due, message });
    }

    pub fn transit(&self) -> String {
        let mut labels = Vec::new();
        for p in &self.mail {
            let label = match &p.message {
                Message::Alert(_) => "Alarm".to_owned(),
                Message::Order(plan, _) => format!("{:?}", plan.first),
                Message::Report(_) | Message::Sample(..) => continue,
            };
            labels.push(if self.blackout {
                format!("{label} held")
            } else {
                format!("{label} T{}", p.due)
            });
        }
        labels.join("  ")
    }

    fn apply(&mut self, now: u16, source: Channel, plan: Plan, notes: &mut Notes) {
        let (channel, reason) = if !matches!(plan.first, Garden | Still) {
            (Channel::Adapter, "Unknown project.")
        } else if now > plan.until {
            (Channel::Policy, "Plan expired in transit.")
        } else if plan.revision != self.revision {
            (Channel::Policy, "Plan superseded.")
        } else if plan.first == Garden && self.frozen && self.still.opened.is_none() {
            (Channel::Risk, "Frozen pump. Garden order blocked.")
        } else if !self.still.needs_panel() || !self.garden.needs_panel() {
            (
                Channel::Mechanical,
                "Panels committed. Too late to reroute.",
            )
        } else if self.first == plan.first {
            (Channel::Policy, "Priority unchanged.")
        } else {
            self.first = plan.first;
            self.revision += 1;
            let [next, wait] = self.sequence();
            notes.push((
                source,
                format!(
                    "{next:?} first. {wait:?} must wait. Plan v{}.",
                    self.revision
                ),
            ));
            return;
        };
        notes.push((
            channel,
            format!("{:?} v{} · {reason}", plan.first, plan.revision),
        ));
    }

    fn receive(&mut self, now: u16, lag: u16, notes: &mut Notes) {
        if self.blackout {
            return;
        }
        // An instantaneous reply can arrive in the same interval as its alert.
        while let Some(index) = self.mail.iter().position(|p| p.due <= now) {
            match self.mail.remove(index).message {
                Message::Alert(alert) => {
                    let status = if alert.frozen { "frozen" } else { "running" };
                    let mut detail = format!("T{} pump {status}.", alert.sampled);
                    if self.adviser {
                        let plan = alert.propose(now);
                        self.post(now + lag, Message::Order(plan, Some(alert)));
                        detail.push_str(&format!(
                            " {:?} v{} due T{}.",
                            plan.first,
                            plan.revision,
                            now + lag
                        ));
                    }
                    notes.push((Channel::Earth, detail));
                }
                Message::Order(_, Some(basis)) if basis.frozen != self.frozen => {
                    notes.push((
                        Channel::Policy,
                        "Intake state changed. Alarm response obsolete.".into(),
                    ));
                }
                Message::Order(plan, _) => self.apply(now, Channel::Mars, plan, notes),
                Message::Report(text) => notes.push((Channel::Earth, text)),
                Message::Sample(minute, revision) => {
                    self.seen = minute;
                    self.known_revision = revision;
                }
            }
        }
    }

    pub fn begin(
        &mut self,
        now: u16,
        lag: u16,
        authority: Authority,
        inputs: &[Input],
        notes: &mut Notes,
    ) {
        let mut alert = None;
        for &input in inputs {
            match input {
                Input::Radio(live) => {
                    self.blackout = !live;
                    notes.push((
                        Channel::Link,
                        if live {
                            "Link restored. Traffic resumes."
                        } else {
                            "Radio blackout. Traffic held."
                        }
                        .into(),
                    ));
                }
                Input::Freeze(frozen) => {
                    self.frozen = frozen;
                    notes.push((
                        Channel::Grid,
                        if frozen {
                            "Intake frozen. Pump stopped."
                        } else {
                            "Intake thawed. Pump restarted."
                        }
                        .into(),
                    ));
                    let sample = Alert {
                        sampled: now,
                        frozen,
                        revision: self.revision,
                    };
                    self.post(now + lag, Message::Alert(sample));
                    alert = Some(sample);
                }
                Input::Plan(plan)
                    if !(now..=now + 30).contains(&plan.until)
                        || plan.revision > self.known_revision =>
                {
                    notes.push((
                        Channel::Earth,
                        "HQ policy rejected the revision or 30 min limit.".into(),
                    ));
                }
                Input::Plan(plan) => {
                    self.post(now + lag, Message::Order(plan, None));
                    notes.push((
                        Channel::Link,
                        format!(
                            "HQ sent {:?} v{}. Valid through T{}.",
                            plan.first, plan.revision, plan.until
                        ),
                    ));
                }
                _ => (),
            }
        }
        self.receive(now, lag, notes);
        if self.adviser && authority == Authority::Local && (lag > 0 || self.blackout) {
            if let Some(alert) = alert {
                self.apply(now, Channel::Local, alert.propose(now), notes);
            }
        }
    }

    pub fn operate(&mut self, now: u16, bank: &mut u16, water: &mut u16, notes: &mut Notes) {
        if !self.frozen {
            *water += 1;
        }
        // Habitat needs one unit per minute. Recover three of every four
        // units it consumes, at one grid unit per run.
        let recover = self.still.stage == 3 && now % 4 != 0 && *bank > 0;
        self.still.active = recover;
        if *water > FLOOR || recover {
            if recover {
                *bank -= 1;
            } else {
                *water -= 1;
            }
        } else {
            self.ration += 1;
            if self.ration == 1 {
                notes.push((
                    Channel::Risk,
                    "Drinking reserve sealed. Rationing begins.".into(),
                ));
            }
        }
        // Leave a little runway for the habitat if the intake stays frozen.
        let irrigation = FLOOR + if self.frozen { 6 } else { 0 };
        let growing = self.garden.stage == 3 && *water > irrigation && *bank > 0;
        if self.garden.active && !growing && *water <= irrigation {
            notes.push((
                Channel::Grid,
                "Irrigation paused to protect drinking water.".into(),
            ));
        }
        self.garden.active = growing;
        if self.garden.active {
            self.growth += 1;
            *bank -= 1;
            if self.growth == 4 {
                self.growth = 0;
                *water -= 1;
                self.food += 1;
                if self.food == 1 || self.food % 5 == 0 {
                    notes.push((
                        Channel::Plant,
                        format!("Garden harvested. {} food stored.", self.food),
                    ));
                }
            }
        }
        if now == CLOSE {
            notes.push((
                Channel::Gate,
                format!(
                    "{} · {} food, {} min rationed.",
                    if self.met() {
                        "Shift complete"
                    } else {
                        "Target missed"
                    },
                    self.food,
                    self.ration
                ),
            ));
        }
    }

    pub fn report(&mut self, now: u16, lag: u16, water: u16, notes: &mut Notes) {
        for (_, reason) in notes.iter().filter(|(ch, _)| {
            matches!(
                ch,
                Channel::Risk
                    | Channel::Policy
                    | Channel::Local
                    | Channel::Mars
                    | Channel::Gate
                    | Channel::Mechanical
                    | Channel::Adapter
                    | Channel::Grid
            )
        }) {
            self.post(
                now + lag,
                Message::Report(format!(
                    "T{now} · {reason} {water} water, {} food.",
                    self.food
                )),
            );
        }
        self.post(now + lag, Message::Sample(now, self.revision));
        if self.blackout {
            for p in &mut self.mail {
                p.due += 1;
            }
        } else {
            self.receive(now, lag, notes);
        }
    }
}
