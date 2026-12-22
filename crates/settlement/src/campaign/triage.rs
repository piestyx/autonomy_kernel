//! Try one intervention at a time against leaving everyone on their jobs.
//! No Settings, link deliveries, future failures or further rescue decisions.
use super::*;
use rescue::{Flight, Method, Stage};

const HORIZON: u16 = 160;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Projection {
    pub plan: Option<Flight>,
    pub eta: u16,
    pub energy: u32,
    pub cuts: u16,
    pub missed: u16,
    pub outage: u16,
    pub residents: u16,
    pub verdict: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Assessment {
    pub reason: String,
    pub rows: Vec<Projection>,
}

impl Projection {
    // Any worsening on one of these four measures rules out a Triage
    // dispatch, even when it improves another measure.
    fn risk(&self, wait: &Self) -> Option<String> {
        if self.eta == 0 {
            Some("Over 160 min".into())
        } else if self.cuts > wait.cuts {
            Some(format!("+{} cuts", self.cuts - wait.cuts))
        } else if self.missed > wait.missed {
            Some(format!("+{} missed", self.missed - wait.missed))
        } else if self.residents < wait.residents {
            Some("Landing lost".into())
        } else if self.outage > wait.outage {
            Some(format!("+{}m outage", self.outage - wait.outage))
        } else {
            None
        }
    }

    fn explain(&self, wait: &Self, fastest: &Self) -> String {
        if let Some(cost) = self.risk(wait) {
            format!(" · {cost} vs wait")
        } else if self.cuts < fastest.cuts {
            format!(" · {} fewer cuts than fastest", fastest.cuts - self.cuts)
        } else if self.missed < wait.missed {
            format!(" · {} more meals served", wait.missed - self.missed)
        } else if self.residents > wait.residents {
            " · preserves landing".into()
        } else if self.outage < wait.outage {
            format!(" · {}m less outage", wait.outage - self.outage)
        } else if self.outage < fastest.outage {
            format!(
                " · {}m less outage than fastest",
                fastest.outage - self.outage
            )
        } else {
            String::new()
        }
    }
}

impl World {
    fn project_rescue(&self, plan: Option<Flight>) -> Projection {
        let mut w = self.clone();
        let c = w.campaign.as_mut().unwrap();
        c.rescue.flight = plan;
        c.link = radio::Link::default();
        let mut eta = 0;
        let mut notes = Vec::new();
        for elapsed in 1..=HORIZON {
            if elapsed > 1 {
                w.t += 1;
                let c = w.campaign.as_mut().unwrap();
                c.daylight = (w.t - 1) % SOL < DAY;
                c.plan_night(w.t, w.water, &mut notes);
                w.plan_recovery(&mut notes);
            }
            w.operate(None, None, &mut notes);
            notes.clear();
            if plan.is_some() && eta == 0 && w.tour().rescue.flight.is_none() {
                eta = elapsed;
            }
        }
        let c = w.tour();
        Projection {
            plan,
            eta,
            energy: c.rescue.spent - self.tour().rescue.spent,
            cuts: w.colony.as_ref().unwrap().ration - self.colony.as_ref().unwrap().ration,
            missed: c.hungry - self.tour().hungry,
            outage: c.lost - self.tour().lost,
            residents: c.residents,
            verdict: "-".into(),
        }
    }

    fn assess(&self) -> (Assessment, Option<Flight>) {
        let state = &self.tour().rescue;
        let mut rows = vec![self.project_rescue(None)];

        for &call in state.calls.iter().filter(|call| call.permit) {
            for helper in CREW {
                let r = self.robot(helper);
                if !r.online || r.load != Cargo::Empty {
                    continue;
                }
                for method in [Method::Tow, Method::Boost] {
                    if method == Method::Boost && !self.can_boost(helper) {
                        continue;
                    }
                    let plan = Flight {
                        helper,
                        call,
                        method,
                        phase: Stage::Outbound,
                        work: 0,
                    };
                    let mut row = self.project_rescue(Some(plan));
                    row.verdict = row.risk(&rows[0]).unwrap_or_else(|| "Safe".into());
                    rows.push(row);
                }
            }
        }
        let feasible = rows.iter().enumerate().skip(1).filter(|(_, r)| r.eta > 0);
        let fastest = feasible
            .clone()
            .min_by_key(|(_, r)| (r.eta, r.energy))
            .map(|(i, _)| i);
        // Stable ties prefer the older call, then normal crew order.
        let best = match state.policy {
            Policy::Rapid => fastest,
            Policy::Triage => feasible
                .filter(|(_, r)| r.risk(&rows[0]).is_none())
                .min_by_key(|(_, r)| {
                    (
                        r.cuts,
                        r.missed,
                        12 - r.residents,
                        r.outage,
                        r.eta,
                        r.energy,
                    )
                })
                .map(|(i, _)| i),
            Policy::StandDown => None,
        };
        let index = best.unwrap_or(0);
        let choice = rows[index].plan;
        let reason = if let Some(f) = choice {
            let risk = rows[index].explain(&rows[0], &rows[fastest.unwrap()]);
            rows[index].verdict = "Send".into();
            format!(
                "{:?} to {:?} · {:?} in {} min{risk}",
                f.helper, f.call.victim, f.method, rows[index].eta
            )
        } else {
            rows[0].verdict = "Wait".into();
            match fastest {
                Some(i) => format!(
                    "Wait. Fastest trip with {:?} · {}.",
                    rows[i].plan.unwrap().helper,
                    rows[i].verdict
                ),
                None if rows.len() == 1 => "Wait. No empty worker available.".into(),
                None => "Wait. No rescue finishes within 160 min.".into(),
            }
        };
        (Assessment { reason, rows }, choice)
    }

    pub(super) fn plan_rescue(&mut self, notes: &mut Notes) {
        let state = &mut self.campaign.as_mut().unwrap().rescue;
        state.assessment = None;
        if state.calls.is_empty() {
            return;
        }
        state.lost += state.calls.len() as u32;
        // Once connected, finish the operation. Don't leave a coupled pair
        // on a spur on receipt of a new order.
        if state.flight.is_some_and(|f| f.phase != Stage::Outbound) {
            return;
        }
        if state.policy == Policy::StandDown {
            if state.flight.take().is_some() {
                notes.push((Channel::Policy, "Rescue recalled before contact.".into()));
            }
            return;
        }
        if !state.calls.iter().any(|call| call.permit) || state.review > self.t {
            return;
        }
        let (assessment, choice) = self.assess();
        let state = &mut self.campaign.as_mut().unwrap().rescue;
        if state.last != assessment.reason {
            notes.push((
                Channel::Policy,
                format!("{} · {}", state.policy.label(), assessment.reason),
            ));
            state.last.clone_from(&assessment.reason);
        }
        state.assessment = Some(assessment);
        state.flight = choice;
        state.review = self.t + if choice.is_some() { 40 } else { 10 };
    }
}
