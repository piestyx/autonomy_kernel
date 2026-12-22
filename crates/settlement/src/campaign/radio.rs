//! A single clock for both directions of the simulated link. Signal loss
//! stops packets in flight but never stops the Mars clock or an expiry.
use super::*;
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Alarm(u16, Site),
    Permit(u16),
    Distress(Unit, u16),
    Clear(Unit, u16),
    Order(Directive, u16),
    Report(String),
    Reading(u16),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Link {
    clock: u16,
    pub(super) seen: u16,
    queue: VecDeque<(u16, Message)>,
}

impl Link {
    pub(super) fn pending(&self, blackout: bool) -> String {
        for (due, msg) in &self.queue {
            let kind = match msg {
                Message::Alarm(_, site) => format!("{site:?} alarm"),
                Message::Distress(u, _) => format!("{u:?} SOS"),
                Message::Clear(u, _) => format!("{u:?} rescue permit"),
                Message::Permit(_) => "Repair order".to_owned(),
                Message::Order(p, _) => format!("{} order", p.label()),
                _ => continue,
            };
            return if blackout {
                format!("{kind} held in blackout")
            } else {
                format!("{kind} in transit   /   {} min left", due - self.clock)
            };
        }
        String::new()
    }

    fn send(&mut self, lag: u16, msg: Message) {
        self.queue.push_back((self.clock + lag, msg));
    }
}

impl Works {
    fn approve(&mut self, since: u16, source: Channel, notes: &mut Notes) {
        match self.faults.iter_mut().find(|f| f.since == since) {
            Some(f) if !f.permit => {
                f.permit = true;
                self.rescue.review = 0;
                notes.push((
                    source,
                    format!("Authorise {:?} repair. Allow one spare.", f.site),
                ));
            }
            _ => notes.push((
                Channel::Policy,
                "Repair already assigned or finished.".into(),
            )),
        }
    }

    fn receive(&mut self, t: u16, lag: u16, notes: &mut Notes) {
        if self.blackout {
            return;
        }
        while self
            .link
            .queue
            .front()
            .is_some_and(|p| p.0 <= self.link.clock)
        {
            match self.link.queue.pop_front().unwrap().1 {
                Message::Alarm(id, site) => {
                    notes.push((
                        Channel::Earth,
                        format!("T{id} {site:?} alarm received. Repair sent."),
                    ));
                    self.link.send(lag, Message::Permit(id));
                }
                Message::Distress(u, id) => {
                    notes.push((
                        Channel::Earth,
                        format!("T{id} {u:?} SOS received. Clearance sent."),
                    ));
                    self.link.send(lag, Message::Clear(u, id));
                }
                Message::Clear(u, id) => {
                    if let Some(call) = self
                        .rescue
                        .calls
                        .iter_mut()
                        .find(|c| c.victim == u && c.since == id && !c.permit)
                    {
                        call.permit = true;
                        self.rescue.review = 0;
                        notes.push((Channel::Mars, format!("HQ cleared rescue for {u:?}.")));
                    } else {
                        notes.push((
                            Channel::Policy,
                            format!("Ignore late clearance for {u:?} SOS T{id}."),
                        ));
                    }
                }
                Message::Permit(id) => self.approve(id, Channel::Mars, notes),
                Message::Order(goal, expiry) => {
                    if t > expiry {
                        notes.push((
                            Channel::Policy,
                            format!("{} order expired in transit.", goal.label()),
                        ));
                    } else if let Directive::Build(priority) = goal {
                        if self.destination().is_none() {
                            notes.push((
                                Channel::Mechanical,
                                "All building panels already committed.".into(),
                            ));
                            continue;
                        }
                        self.priority = priority;
                        notes.push((
                            Channel::Mars,
                            format!(
                                "{priority:?} order applied. Next delivery to {:?}.",
                                self.destination().unwrap()
                            ),
                        ));
                    } else if goal == Directive::Train {
                        if self.training.is_some() {
                            notes.push((
                                Channel::Policy,
                                "Dex already assigned to training.".into(),
                            ));
                        } else {
                            self.training = Some(0);
                            notes.push((
                                Channel::Mars,
                                "Train Dex for food deliveries at the workshop.".into(),
                            ));
                        }
                    } else if let Directive::Drives(care) = goal {
                        self.wear.care = care;
                        self.rescue.review = 0;
                        notes.push((
                            Channel::Mars,
                            format!("Drive service set to {}.", goal.label()),
                        ));
                    } else if let Directive::Rescue(policy) = goal {
                        self.rescue.policy = policy;
                        self.rescue.review = 0;
                        notes.push((
                            Channel::Mars,
                            format!("Rescue policy set to {}.", policy.label()),
                        ));
                    } else if let Directive::Salvage(rule) = goal {
                        self.recovery.rule = rule;
                        notes.push((
                            Channel::Mars,
                            format!("Drill salvage policy set to {}.", rule.label()),
                        ));
                    } else {
                        self.guard = goal == Directive::Guard;
                        let state = if self.guard { "on" } else { "off" };
                        notes.push((
                            Channel::Mars,
                            format!("Night water protection switched {state}."),
                        ));
                    }
                }
                Message::Reading(minute) => self.link.seen = minute,
                Message::Report(msg) => notes.push((Channel::Earth, msg)),
            }
        }
    }

    pub(super) fn begin(
        &mut self,
        t: u16,
        weather: Weather,
        branch: Authority,
        lag: u16,
        inputs: &[Change],
        notes: &mut Notes,
    ) {
        self.daylight = (t - 1) % SOL < DAY;
        if self.dust != weather.dust {
            self.dust = weather.dust;
            self.rescue.review = 0;
            notes.push((
                Channel::Grid,
                if self.dust == 0 {
                    "Dust cleared.".into()
                } else {
                    format!("Dust level {}. Solar output falling.", self.dust)
                },
            ));
        }
        let blackout = weather.jammed && !self.online(Beacon);
        if self.blackout != blackout {
            self.blackout = blackout;
            notes.push((
                Channel::Link,
                if blackout {
                    "Radio lost in dust."
                } else {
                    "Radio contact restored."
                }
                .into(),
            ));
        }
        if !blackout {
            self.link.clock += 1;
        }
        for &input in inputs {
            if let Change::Order(p) = input {
                self.link.send(lag, Message::Order(p, t + 60));
                notes.push((
                    Channel::Link,
                    format!("HQ sent {}. Expires T{}.", p.label(), t + 60),
                ));
            }
        }
        let alarm = weather.breakage.filter(|&s| !self.down(s));
        if let Some(site) = alarm {
            self.rescue.review = 0;
            self.faults.push(Fault {
                site,
                since: t,
                permit: false,
                work: self.repair_minutes(),
            });
            notes.push((
                Channel::Grid,
                format!(
                    "{site:?} failed. {}",
                    match site {
                        Pump => "Water escaping from the intake.",
                        Still => "Habitat drawing directly from stores.",
                        Mine => "No new ore until the drill is fixed.",
                        _ => "Array output cut by two.",
                    }
                ),
            ));
            self.link.send(lag, Message::Alarm(t, site));
        }
        for call in self.rescue.calls.iter_mut().filter(|c| c.since == t) {
            self.link.send(lag, Message::Distress(call.victim, t));
            if branch == Authority::Local && (lag > 0 || blackout) {
                call.permit = true;
                notes.push((
                    Channel::Local,
                    format!("Local clearance for {:?} rescue.", call.victim),
                ));
            }
        }
        self.receive(t, lag, notes);
        if alarm.is_some() && branch == Authority::Local && (lag > 0 || blackout) {
            self.approve(t, Channel::Local, notes);
        }
    }

    pub(super) fn report(&mut self, t: u16, lag: u16, notes: &mut Notes) {
        for (channel, msg) in notes.iter() {
            if matches!(
                channel,
                Channel::Local
                    | Channel::Gate
                    | Channel::Mars
                    | Channel::Grid
                    | Channel::Policy
                    | Channel::Risk
            ) {
                self.link
                    .send(lag, Message::Report(format!("T{t} · {msg}")));
            }
        }
        self.link.send(lag, Message::Reading(t));
        self.receive(t, lag, notes);
    }
}
