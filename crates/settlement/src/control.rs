//! The incident report, recommendation and return order are separate facts.
//! Earth only reasons over a frozen observation. Execution always uses live data.
use crate::world::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Lab,
    Link,
    Earth,
    Mars,
    Local,
    Risk,
    Policy,
    Adapter,
    Mechanical,
    Crew,
    Plant,
    Grid,
    Gate,
}

pub type Notes = Vec<(Channel, String)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    Local,
    Earth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observation {
    reserve: u16,
    install_in: u16,
    repair_in: Option<u16>,
    diverting: bool,
}

impl Observation {
    fn read(w: &World) -> Self {
        let tech = w.robot(Unit::Sol);
        Self {
            reserve: w.reserve,
            diverting: w.divert,
            // Travel starts this minute. Connection takes one more interval,
            // before that interval's pump draw.
            install_in: w.robot(Unit::Ada).pos.distance(Site::Pump),
            repair_in: tech
                .online
                .then(|| (tech.pos.distance(Site::Relay) + w.repair_left).saturating_sub(1)),
        }
    }

    fn needs_bridge(self) -> bool {
        !self.repair_in.is_some_and(|eta| eta <= self.reserve)
    }

    fn summary(self) -> String {
        let eta = self.repair_in.map_or("offline".into(), |v| format!("+{v}"));
        format!(
            "Reserve {} min, repair {eta}, cell +{}.",
            self.reserve, self.install_in
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Alarm(Observation),
    Divert,
    Recall,
    Set(Priority),
    Report(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub due: u16,
    pub message: Message,
}

impl World {
    fn post(&mut self, lag: u16, message: Message) {
        self.mail.push(Packet {
            due: self.t + lag,
            message,
        });
    }

    fn decide(&mut self, source: Channel, notes: &mut Notes) {
        let now = Observation::read(self);
        let ada = self.robot(Unit::Ada);
        let (channel, reason) = if !self.broken {
            (Channel::Mechanical, "Line restored. Order obsolete.")
        } else if self.purge > 0 {
            (Channel::Risk, "Pump isolated. Hot connection blocked.")
        } else if self.cell_at.is_some() {
            (Channel::Mechanical, "Battery already connected.")
        } else if !now.needs_bridge() {
            self.divert = false;
            (source, "Repair fits reserve. Keep the habitat route.")
        } else if !ada.online {
            (Channel::Risk, "Ada offline. Cannot divert.")
        } else if now.install_in > self.reserve
            || ada.energy < now.install_in + Site::Pump.distance() + 2
        {
            (Channel::Risk, "No safe delivery before cut-off.")
        } else if self.priority == Priority::Shelter {
            (Channel::Policy, "HQ reserved the battery for the habitat.")
        } else if self.divert {
            (source, "Ada already inbound to pump.")
        } else {
            self.divert = true;
            (source, "Ada to pump. Habitat power deferred.")
        };
        notes.push((channel, format!("{reason} {}", now.summary())));
    }

    /// Deliver in send order, including the zero-lag case. A packet is consumed
    /// even if the current world refuses its instruction.
    fn receive(&mut self, lag: u16, notes: &mut Notes) {
        while let Some(index) = self.mail.iter().position(|p| p.due == self.t) {
            match self.mail.remove(index).message {
                Message::Alarm(seen) => {
                    if seen.needs_bridge() {
                        self.post(lag, Message::Divert);
                        notes.push((
                            Channel::Earth,
                            format!("Alarm received. Divert order due T{}.", self.t + lag),
                        ));
                    } else if seen.diverting {
                        self.post(lag, Message::Recall);
                        notes.push((
                            Channel::Earth,
                            format!("Repair fits reserve. Recall due T{}.", self.t + lag),
                        ));
                    } else {
                        notes.push((
                            Channel::Earth,
                            "Alarm received. Repair within reserve.".into(),
                        ));
                    }
                }
                Message::Divert => {
                    notes.push((Channel::Link, "Earth diversion arrived at Mars.".into()));
                    self.decide(Channel::Mars, notes);
                }
                Message::Recall => {
                    if !self.divert {
                        notes.push((
                            Channel::Mechanical,
                            "Recall obsolete. No active diversion.".into(),
                        ));
                    } else if Observation::read(self).needs_bridge() {
                        notes.push((
                            Channel::Risk,
                            "Recall blocked. Repair still exceeds reserve.".into(),
                        ));
                    } else {
                        self.divert = false;
                        notes.push((
                            Channel::Mars,
                            "Repair now fits reserve. Cell recalled.".into(),
                        ));
                    }
                }
                Message::Set(p) => {
                    self.priority = p;
                    notes.push((
                        Channel::Mars,
                        format!("HQ priority applied on Mars · {p:?}"),
                    ));
                    if p == Priority::Shelter && self.divert && self.cell_at.is_none() {
                        self.divert = false;
                        notes.push((
                            Channel::Policy,
                            "Unconnected cell recalled to habitat.".into(),
                        ));
                    }
                    if p == Priority::Water && self.broken {
                        self.decide(Channel::Mars, notes);
                    }
                }
                Message::Report(text) => notes.push((Channel::Earth, text)),
            }
        }
    }

    pub fn begin(&mut self, lag: u16, authority: Authority, inputs: &[Input], notes: &mut Notes) {
        self.t += 1;
        if self.colony.is_some() && self.t == END + 1 {
            self.ore += crate::colony::SEAM;
            notes.push((
                Channel::Lab,
                "Survey cleared four more crates for excavation.".into(),
            ));
        }
        let mut fault = false;
        let mut availability = false;
        for &input in inputs {
            match input {
                Input::Service(unit, online) => {
                    self.crew[unit as usize].online = online;
                    availability |= matches!(unit, Unit::Ada | Unit::Sol);
                    notes.push((
                        Channel::Lab,
                        format!(
                            "{unit:?} {}",
                            if online {
                                "returned to service"
                            } else {
                                "taken offline"
                            }
                        ),
                    ));
                }
                Input::Echo => notes.push((
                    Channel::Lab,
                    "Replayed Ada's previous worker response.".into(),
                )),
                Input::Plan(_) | Input::Freeze(_) | Input::Radio(_) => (),
                Input::Fault => {
                    fault = true;
                    self.broken = true;
                    notes.push((
                        Channel::Lab,
                        format!("Feeder failed. Alarm due at Earth T{}.", self.t + lag),
                    ));
                }
                Input::Send(p) => {
                    self.post(lag, Message::Set(p));
                    notes.push((
                        Channel::Link,
                        format!("HQ sent {p:?} priority. Mars ETA T{}.", self.t + lag),
                    ));
                }
            }
        }
        if let Some(shift) = &mut self.colony {
            shift.begin(self.t, lag, authority, inputs, notes);
            return;
        }
        // Freeze telemetry before intervention, with identical instrumentation.
        let alert = fault || (availability && self.broken && self.cell_at.is_none());
        if alert {
            self.post(lag, Message::Alarm(Observation::read(self)));
        }
        self.receive(lag, notes);
        // The zero-delay reply has already been processed in this interval.
        if authority == Authority::Local && alert && lag > 0 {
            self.decide(Channel::Local, notes);
        }
        // A service interruption can invalidate a previously admitted route.
        // Both crews retain this guard even when HQ cannot respond in time.
        if self.divert && self.robot(Unit::Ada).pos.distance(Site::Pump) > self.reserve {
            self.divert = false;
            notes.push((
                Channel::Risk,
                "Delivery window closed. Returning to habitat.".into(),
            ));
        }
    }

    pub fn report(&mut self, lag: u16, notes: &mut Notes) {
        if let Some((_, cause)) = notes.iter().rev().find(|(c, _)| {
            matches!(
                c,
                Channel::Local
                    | Channel::Mars
                    | Channel::Risk
                    | Channel::Policy
                    | Channel::Gate
                    | Channel::Grid
                    | Channel::Mechanical
                    | Channel::Adapter
            )
        }) {
            let cell = match self.cell_at {
                Some(Site::Hab) => "cell at hab",
                Some(_) => "cell at pump",
                None if self.divert => "diverting cell",
                None => "cell for hab",
            };
            self.post(
                lag,
                Message::Report(format!(
                    "T{} · {} {} · {} · water {}/{} · hab {}/4",
                    self.t,
                    cause,
                    self.power(),
                    cell,
                    self.water,
                    TARGET,
                    self.stage
                )),
            );
            self.receive(lag, notes);
        }
    }
}
