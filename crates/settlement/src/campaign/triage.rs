//! Compare a rescue with leaving everyone on their jobs. A cargo forecast
//! also budgets for one subsequent rescue. Both legs share the same clock.
//! No Settings, radio deliveries or access to future lab inputs or weather.
use super::*;
use rescue::{Flight, Method, Stage};
use std::cmp::Reverse;

const HORIZON: u16 = 160;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Projection {
    pub plan: Option<Flight>,
    pub eta: u16,
    pub energy: u32,
    pub delivery: u16,
    pub back: u16,
    pub fitted: u16,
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

    fn outcome(&self) -> (u16, u16, Reverse<u16>, u16, Reverse<u16>) {
        (
            self.cuts,
            self.missed,
            Reverse(self.residents),
            self.outage,
            Reverse(self.fitted),
        )
    }

    // Explain the trade against the best safe alternative for this same SOS.
    fn tradeoff(&self, policy: Policy, rows: &[Self]) -> Option<String> {
        let plan = self.plan?;
        let cargo = plan.method == Method::Relay;
        if policy == Policy::Cargo && cargo {
            return Some(" · cargo priority".into());
        }
        let other = rows
            .iter()
            .filter(|r| {
                r.plan
                    .is_some_and(|p| p.call == plan.call && (p.method == Method::Relay) != cargo)
                    && r.risk(&rows[0]).is_none()
            })
            .min_by_key(|r| r.outcome())?;
        Some(if self.cuts < other.cuts {
            format!(" · water cuts {} vs {}", self.cuts, other.cuts)
        } else if self.missed < other.missed {
            format!(" · meals short {} vs {}", self.missed, other.missed)
        } else if self.residents > other.residents {
            " · preserves landing".into()
        } else if self.outage < other.outage {
            format!(" · {}m less outage", other.outage - self.outage)
        } else if self.fitted > other.fitted {
            format!(" · panels {} vs {}", self.fitted, other.fitted)
        } else {
            " · no gain from handoff".into()
        })
    }

    fn explain(&self, wait: &Self, fastest: &Self) -> String {
        if let Some(cost) = self.risk(wait) {
            format!(" · {cost} vs wait")
        } else if self.cuts < fastest.cuts {
            format!(" · {} fewer water cuts", fastest.cuts - self.cuts)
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
    fn project_rescue(&self, plan: Option<Flight>, horizon: u16) -> Projection {
        let mut w = self.clone();
        let c = w.campaign.as_mut().unwrap();
        c.rescue.flight = plan;
        c.link = radio::Link::default();
        let mut eta = 0;
        let mut delivery = 0;
        let mut back = 0;
        let load = plan.map(|f| self.robot(f.call.victim).load);
        let mut notes = Vec::new();
        for elapsed in 1..=horizon {
            if elapsed > 1 {
                w.t += 1;
                w.check_drives(&mut notes);
                let c = w.campaign.as_mut().unwrap();
                c.daylight = (w.t - 1) % SOL < DAY;
                c.plan_night(w.t, w.water, &mut notes);
                w.plan_recovery(&mut notes);
                // Allow one conventional rescue after unloading. The second
                // search cannot transfer again or extend the forecast.
                if delivery > 0
                    && elapsed == delivery + 1
                    && plan.is_some_and(|f| f.method == Method::Relay)
                {
                    let (_, trip) = w.assess(horizon + 1 - elapsed, false);
                    w.campaign.as_mut().unwrap().rescue.flight = trip;
                }
            }
            w.operate(None, None, &mut notes);
            notes.clear();
            if let Some(f) = plan {
                let rescue = &w.tour().rescue;
                let patient = w.robot(f.call.victim);
                if back == 0 && patient.online {
                    back = elapsed;
                }
                if f.method == Method::Relay {
                    if delivery == 0 && rescue.delivered > self.tour().rescue.delivered {
                        delivery = elapsed;
                        eta = elapsed;
                    }
                } else {
                    eta = back;
                    if delivery == 0 && load != Some(Cargo::Empty) && patient.load == Cargo::Empty {
                        delivery = elapsed;
                    }
                }
            }
        }
        let c = w.tour();
        Projection {
            plan,
            eta,
            delivery,
            back,
            fitted: c.lots.iter().map(|l| l.built).sum(),
            energy: c.rescue.spent - self.tour().rescue.spent,
            cuts: w.colony.as_ref().unwrap().ration - self.colony.as_ref().unwrap().ration,
            missed: c.hungry - self.tour().hungry,
            outage: c.lost - self.tour().lost,
            residents: c.residents,
            verdict: "-".into(),
        }
    }

    fn assess(&self, horizon: u16, transfers: bool) -> (Assessment, Option<Flight>) {
        let state = &self.tour().rescue;
        let mut rows = vec![self.project_rescue(None, horizon)];

        for &call in state.calls.iter().filter(|call| call.permit) {
            for helper in CREW {
                let r = self.robot(helper);
                if !r.online || r.load != Cargo::Empty || self.tour().wear.in_service(helper) {
                    continue;
                }
                for method in [Method::Tow, Method::Boost, Method::Relay] {
                    if method == Method::Relay
                        && (!transfers || !self.can_collect(helper, call.victim))
                    {
                        continue;
                    }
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
                    let mut row = self.project_rescue(Some(plan), horizon);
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
            // Cargo first favours a safe transfer even when it has no benefit.
            // Relay will leave a robot behind only for a better mission outcome.
            Policy::Relay | Policy::Cargo => feasible
                .filter(|(_, r)| r.risk(&rows[0]).is_none())
                .min_by_key(|(_, r)| {
                    let cargo = r.plan.unwrap().method == Method::Relay;
                    (
                        state.policy == Policy::Cargo && !cargo,
                        r.outcome(),
                        cargo,
                        if r.back == 0 { u16::MAX } else { r.back },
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
            let risk = rows[index]
                .tradeoff(state.policy, &rows)
                .unwrap_or_else(|| rows[index].explain(&rows[0], &rows[fastest.unwrap()]));
            rows[index].verdict = "Send".into();
            if f.method == Method::Relay {
                format!(
                    "{:?} takes {:?} first · delivered in {} min{risk}",
                    f.helper,
                    self.robot(f.call.victim).load,
                    rows[index].eta
                )
            } else {
                format!(
                    "{:?} to {:?} · {:?} in {} min{risk}",
                    f.helper, f.call.victim, f.method, rows[index].eta
                )
            }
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
        let reassess = self.tour().rescue.flight.is_some_and(|f| {
            f.method == Method::Relay && !self.can_collect(f.helper, f.call.victim)
        });
        let busy = self.tour().rescue.freight.is_some_and(|f| {
            self.robot(f.carrier).online
                && matches!(
                    self.freight_job(f.carrier),
                    Some(crate::worker::Action::Courier(_))
                )
        });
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
        // Give the load priority while it is moving. A parked courier
        // waiting for power or larder space must not block another rescue.
        if busy && state.flight.is_none() {
            return;
        }
        if !state.calls.iter().any(|call| call.permit) || (!reassess && state.review > self.t) {
            return;
        }
        let (assessment, choice) = self.assess(HORIZON, true);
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
