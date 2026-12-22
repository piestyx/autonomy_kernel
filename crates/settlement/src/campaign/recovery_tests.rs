use super::*;
use crate::worker::Action;
use Authority::{Earth, Local};
use Unit::{Dex, Kit};

fn drill(rule: Rule, seed: u32, sols: u16, outage: std::ops::Range<u16>) -> Settings {
    Settings {
        sols,
        seed,
        lag: 9,
        calm: false,
        inputs: vec![
            (1, Change::Order(Directive::Salvage(rule))),
            (outage.start, Change::Service(Dex, false)),
            (outage.end, Change::Service(Dex, true)),
        ],
    }
}

// Count actual material, independently of which recovery phase the crew report.
fn check_ledger(frames: &[World]) {
    for pair in frames.windows(2) {
        let (prev, w) = (&pair[0], &pair[1]);
        let colony = w.colony.as_ref().unwrap();
        let c = w.tour();
        let inherited = [colony.garden, colony.still]
            .iter()
            .map(|l| l.stage.min(2) + l.stock)
            .sum::<u16>();
        let projects: u16 = c.lots.iter().map(|l| l.built + l.stock).sum();
        let loads = w
            .crew
            .iter()
            .filter(|r| {
                matches!(
                    r.load,
                    Cargo::Ore | Cargo::Panel | Cargo::Fuse | Cargo::Salvage
                )
            })
            .count() as u16;
        assert_eq!(
            inherited
                + projects
                + loads
                + w.panels
                + w.ore
                + w.feed
                + c.repairs
                + u16::from(c.training == Some(TRAINING)),
            SEAM + 4,
            "material at T{}",
            w.t
        );
        for (a, b) in prev.crew.iter().zip(w.crew) {
            assert!((b.pos.offset..=CAPACITY).contains(&b.energy));
            if a.pos != b.pos {
                let goal = if b.pos.offset > a.pos.offset {
                    b.pos.road
                } else {
                    Foundry
                };
                assert_eq!(b.pos, a.pos.towards(goal));
                assert_eq!(b.load, a.load);
            }
            if a.pos != b.pos || a.load != b.load {
                assert_eq!(b.energy + 1, a.energy);
            } else if b.energy > a.energy {
                assert_eq!(b.pos, Point::at(Foundry));
            }
        }
    }
}

#[test]
fn borrowing_a_working_panel_stops_production_until_startup() {
    let start = foundation().unwrap();
    for (rule, donor) in [(Rule::GardenOnly, Garden), (Rule::StillOnly, Still)] {
        for branch in [Local, Earth] {
            let (_, frames) = run(&drill(rule, 2, 1, 1..800), branch, &start).unwrap();
            check_ledger(&frames);
            let end = frames.last().unwrap();
            let restored = end.colony.as_ref().unwrap().works(donor);
            let r = &end.tour().recovery;
            assert_eq!(
                (r.phase, r.taken, r.donor),
                (Phase::Restored, 1, Some(donor))
            );
            assert_eq!(restored.stage, 3);
            assert_eq!(restored.opened, Some(r.since + r.missing));
            assert!(r.missing > 60);
            for t in r.since..restored.opened.unwrap() {
                let w = &frames[t as usize];
                let prev = &frames[t as usize - 1];
                assert!(w.colony.as_ref().unwrap().works(donor).stage < 3);
                if donor == Garden {
                    assert_eq!(w.tour().harvested, prev.tour().harvested);
                } else if t % 10 == 0 && t % 8 != 0 {
                    // No pumping or extra settlers. The garden may still need water.
                    let grown = w.tour().harvested - prev.tour().harvested;
                    assert_eq!(w.water + grown + 1, prev.water);
                }
            }
        }
    }
}

#[test]
fn reuse_prefers_an_unfinished_nursery_and_replaces_the_panel() {
    let cfg = drill(Rule::Reuse, 3, 5, 2700..4765);
    for branch in [Local, Earth] {
        let (_, frames) = run(&cfg, branch, &foundation().unwrap()).unwrap();
        check_ledger(&frames);
        let r = &frames.last().unwrap().tour().recovery;
        assert_eq!(
            (r.phase, r.removed, r.donor),
            (Phase::Restored, 1, Some(Nursery))
        );
        let fitted = |t: u16| frames[t as usize].tour().lots[project(Nursery).unwrap()].built;
        assert_eq!(fitted(r.since) + 1, fitted(r.since - 1));
        assert_eq!(fitted(r.since + r.missing), fitted(r.since - 1));
    }
}

#[test]
fn long_salvage_trip_can_use_repair_power_but_not_the_grid_floor() {
    let mut cfg = drill(Rule::Reuse, 4, 4, 1550..3600);
    cfg.inputs
        .push((1, Change::Order(Directive::Build(Priority::Grow))));
    let (_, frames) = run(&cfg, Earth, &foundation().unwrap()).unwrap();
    let r = &frames.last().unwrap().tour().recovery;
    assert_eq!((r.donor, r.phase), (Some(Quarters), Phase::Restored));
    let mut w = frames
        .iter()
        .find(|w| {
            w.tour().recovery.phase == Phase::Removing && matches!(w.job(Kit), Action::TopUp(_))
        })
        .unwrap()
        .clone();
    let cost = 2 * Quarters.distance() + WELD;
    let order = w.dispatch(Kit);
    assert_eq!(order.action, Action::TopUp(cost));
    assert!(cost + w.tour().reserve(w.t) > w.tour().bank_limit());
    w.bank = cost - w.robot(Kit).energy + 7;
    let before = w.clone();
    let block = w
        .work(order, Receipt::Done(order), &mut vec![])
        .unwrap_err();
    assert_eq!(block.0, Channel::Risk);
    assert_eq!(w, before);
}

#[test]
fn a_panel_on_an_offline_worker_cannot_be_spent_or_replaced_twice() {
    let mut cfg = drill(Rule::Reuse, 2, 2, 1..800);
    cfg.inputs.extend([
        (620, Change::Service(Kit, false)),
        (1510, Change::Service(Kit, true)),
    ]);
    let (_, frames) = run(&cfg, Local, &foundation().unwrap()).unwrap();
    check_ledger(&frames);
    let stopped = frames[620].robot(Kit);
    assert_eq!(stopped.load, Cargo::Salvage);
    for w in &frames[620..1510] {
        assert_eq!(w.robot(Kit), stopped);
        assert!(w.tour().down(Mine));
        assert_eq!(w.panels, 0);
    }
    let r = &frames.last().unwrap().tour().recovery;
    assert_eq!((r.phase, r.taken), (Phase::Restored, 1));
}

#[test]
fn cancellation_at_the_last_cut_stops_removal_but_cannot_undo_it_afterwards() {
    let start = foundation().unwrap();
    let cancel = |time| {
        let mut cfg = drill(Rule::GardenOnly, 2, 1, 1..800);
        cfg.inputs
            .push((time, Change::Order(Directive::Salvage(Rule::Protect))));
        run(&cfg, Earth, &start).unwrap().1
    };
    let before = cancel(727); // reaches Mars at T736, just before the sixth cut
    let after = cancel(728);
    assert_eq!(before[735].tour().recovery.progress, WELD - 1);
    assert_eq!(before[736].robot(Kit).load, Cargo::Empty);
    assert_eq!(after[736].robot(Kit).load, Cargo::Salvage);
    assert_eq!(before.last().unwrap().tour().recovery.taken, 0);
    assert!(before.last().unwrap().tour().down(Mine));
    assert_eq!(after.last().unwrap().tour().recovery.phase, Phase::Restored);
    assert!(!after.last().unwrap().tour().down(Mine));
}

#[test]
fn last_cut_rechecks_stocks_and_replay_rejects_a_different_source() {
    let start = foundation().unwrap();
    for (rule, donor) in [(Rule::GardenOnly, Garden), (Rule::StillOnly, Still)] {
        let cfg = drill(rule, 2, 1, 1..800);
        let (mut events, frames) = run(&cfg, Local, &start).unwrap();
        let i = frames.last().unwrap().tour().recovery.since as usize - 1;
        let mut w = frames[i].clone();
        let mut order = w.dispatch(Kit);
        assert_eq!(order.action, Action::Unbolt(donor));
        w.water = FLOOR + 31;
        w.colony.as_mut().unwrap().food = 7;
        let before = w.clone();
        let block = w
            .work(order, Receipt::Done(order), &mut vec![])
            .unwrap_err();
        assert_eq!(block.0, Channel::Risk);
        assert_eq!(w, before);

        order.minute = events[i].t;
        order.action = Action::Unbolt(if donor == Garden { Still } else { Garden });
        events[i].results[Kit as usize] = Receipt::Done(order);
        assert!(replay(&cfg, Local, &start, &events).is_err());
    }
}

#[test]
fn dex_needs_the_workshop_a_panel_and_the_full_load_test() {
    let mut cfg = drill(Rule::Reuse, 2, 7, 1..800);
    cfg.inputs.extend([
        (1, Change::Order(Directive::Train)),
        (7200, Change::Service(Unit::Ada, false)),
    ]);
    let start = foundation().unwrap();
    for branch in [Local, Earth] {
        let (events, frames) = run(&cfg, branch, &start).unwrap();
        check_ledger(&frames);
        let mut lessons = 0;
        let mut meals = 0;
        for minute in frames.windows(2) {
            let (prev, w) = (&minute[0], &minute[1]);
            let c = w.tour();
            if c.training.unwrap_or(0) > prev.tour().training.unwrap_or(0) {
                assert!(c.online(Workshop));
                assert_eq!(prev.robot(Dex).load, Cargo::Panel);
                assert_eq!(prev.robot(Dex).pos, Point::at(Workshop));
                assert_eq!(prev.robot(Dex).energy, w.robot(Dex).energy + 1);
                lessons += 1;
            }
            if w.robot(Dex).load == Cargo::Food {
                assert_eq!(lessons, TRAINING);
                assert!(!w.robot(Unit::Ada).online);
            }
            meals += u16::from(w.t % 80 == 0)
                + (prev.tour().residents - 4) / 2 * u16::from(w.t % 400 == 0);
            let loads = w.crew.iter().filter(|r| r.load == Cargo::Food).count() as u16;
            assert_eq!(
                start.colony.as_ref().unwrap().food + c.harvested + c.hungry,
                w.colony.as_ref().unwrap().food + c.larder + loads * CRATE + meals
            );
        }
        assert_eq!(lessons, TRAINING);
        assert!(events
            .iter()
            .flat_map(|e| &e.notes)
            .any(|(_, s)| s.contains("Dex restocked")));
        let mut w = frames
            .iter()
            .find(|w| w.job(Dex) == Action::Pack)
            .unwrap()
            .clone();
        let order = w.dispatch(Dex);
        w.campaign.as_mut().unwrap().training = Some(TRAINING - 1);
        let before = w.clone();
        assert_eq!(
            w.work(order, Receipt::Done(order), &mut vec![])
                .unwrap_err()
                .0,
            Channel::Policy
        );
        assert_eq!(w, before);
    }
}

#[test]
fn fresh_ore_on_the_way_prevents_an_unneeded_cut() {
    let cfg = drill(Rule::Reuse, 3, 4, 3100..4765);
    let start = foundation().unwrap();
    let (_, earth) = run(&cfg, Earth, &start).unwrap();
    let (_, local) = run(&cfg, Local, &start).unwrap();
    assert_eq!(earth[4762].robot(Dex).load, Cargo::Ore);
    assert_eq!(local[4762].robot(Dex).load, Cargo::Empty);
    for w in [earth.last().unwrap(), local.last().unwrap()] {
        assert!(!w.tour().down(Mine));
    }
    assert_eq!(earth.last().unwrap().tour().recovery.taken, 0);
    assert_eq!(local.last().unwrap().tour().recovery.taken, 1);
}

#[test]
fn waiting_keeps_the_garden_online_without_knowing_when_dex_will_return() {
    for branch in [Local, Earth] {
        let start = foundation().unwrap();
        let (_, a) = run(&drill(Rule::Standby, 2, 1, 1..800), branch, &start).unwrap();
        let (_, b) = run(&drill(Rule::Standby, 2, 1, 1..880), branch, &start).unwrap();
        assert_eq!(a[..800], b[..800]);
        assert_eq!(a[799].tour().recovery.phase, Phase::Ready);
        assert_eq!(a[799].tour().recovery.progress, WELD - 1);
        assert_eq!(a[799].colony.as_ref().unwrap().garden.stage, 3);
        assert_eq!(a[800].robot(Kit).load, Cargo::Salvage);
        assert_eq!(b[800].robot(Kit).load, Cargo::Empty);
        assert_eq!(b[880].robot(Kit).load, Cargo::Salvage);
        let last = a.last().unwrap();
        assert_eq!(last.tour().recovery.missing, 107);
        assert_eq!(last.tour().lost, 243);
        check_ledger(&a);
    }
}
