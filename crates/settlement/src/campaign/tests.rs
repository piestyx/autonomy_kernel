use super::*;
use crate::worker::{Action, Receipt};
use Authority::{Earth, Local};

fn settings(sols: u16) -> Settings {
    Settings {
        sols,
        seed: 1,
        lag: 9,
        calm: false,
        inputs: vec![],
    }
}

fn has(events: &[Event], t: usize, ch: Channel, s: &str) -> bool {
    events[t - 1]
        .notes
        .iter()
        .any(|(source, text)| ch == *source && text.contains(s))
}

#[test]
fn seven_sols_balance_every_panel_meal_and_battery() {
    let start = foundation().unwrap();
    for branch in [Local, Earth] {
        let (_, frames) = run(&settings(7), branch, &start).unwrap();
        let mut meals = 0;
        for pair in frames.windows(2) {
            let (prev, w) = (&pair[0], &pair[1]);
            let c = w.tour();
            let cargo = |kind| w.crew.iter().filter(|r| r.load == kind).count() as u16;
            let lots: u16 = c.lots.iter().map(|l| l.built + l.stock).sum();
            assert_eq!(
                lots + w.panels
                    + w.feed
                    + w.ore
                    + c.repairs
                    + cargo(Cargo::Panel)
                    + cargo(Cargo::Ore)
                    + cargo(Cargo::Fuse),
                SEAM,
                "T{}",
                w.t
            );
            for (lot, need) in c.lots.iter().zip(COST) {
                assert!(lot.built + lot.stock <= need);
                assert!(!lot.online || lot.built == need);
                assert!(lot.weld < WELD && (lot.weld == 0 || lot.stock > 0));
            }
            let pairs = (prev.tour().residents - 4) / 2;
            meals += u16::from(w.t % 80 == 0) + pairs * u16::from(w.t % 400 == 0);
            let pantry = w.colony.as_ref().unwrap();
            assert_eq!(
                start.colony.as_ref().unwrap().food + c.harvested + c.hungry,
                meals + pantry.food + c.larder + CRATE * cargo(Cargo::Food),
                "T{}",
                w.t
            );
            assert!(c.larder <= 12);
            assert!((FLOOR..=c.tank_limit()).contains(&w.water));
            assert!(w.bank <= c.bank_limit());
            let mut charged = 0;
            for (a, b) in prev.crew.iter().zip(w.crew) {
                assert!((b.pos.offset..=CAPACITY).contains(&b.energy));
                assert!(a.pos.offset.abs_diff(b.pos.offset) <= 1);
                if a.pos != b.pos {
                    assert_eq!(a.energy, b.energy + 1);
                    assert_eq!(a.load, b.load);
                }
                if b.energy > a.energy {
                    assert_eq!(b.pos, Point::at(Foundry));
                    charged += b.energy - a.energy;
                }
            }
            // Derive plant costs from observed flows, including a pump
            // reaching the tank limit and water reclaimed in the same minute.
            let sunlight = if c.daylight {
                3u16.saturating_sub(c.dust + 2 * u16::from(c.down(Solar)))
            } else {
                0
            };
            let after_solar = (prev.bank - charged + sunlight).min(c.bank_limit());
            let leak = u16::from(c.down(Pump) && prev.water > FLOOR);
            let pumped = u16::from(
                w.t % 8 == 0 && !c.down(Pump) && prev.water < c.tank_limit() && after_solar > 0,
            );
            let recovered =
                u16::from(w.t % 10 == 0 && w.t % 40 != 0 && !c.down(Still) && after_solar > pumped);
            let grown = c.harvested - prev.tour().harvested;
            let demand = u16::from(w.t % 10 == 0) + pairs * u16::from(w.t % 80 == 0);
            let cuts = pantry.ration - prev.colony.as_ref().unwrap().ration;
            assert_eq!(
                prev.water + pumped + recovered + cuts,
                w.water + leak + grown + demand,
                "T{}",
                w.t
            );
            let used =
                pumped + recovered + 4 * u16::from(grown > 0) + 4 * u16::from(w.kiln != prev.kiln);
            assert_eq!(w.bank + used, after_solar, "T{}", w.t);
        }
        let end = frames.last().unwrap();
        assert_eq!((end.tour().residents, end.tour().repairs), (12, 7));
        assert!(end.tour().lots.iter().all(|l| l.online));
        assert_eq!(
            end.colony.as_ref().unwrap().ration,
            if branch == Local { 0 } else { 2 }
        );
    }
}

#[test]
fn same_start_and_exposure_different_permission_time() {
    let start = foundation().unwrap();
    let [(a, local), (b, earth)] =
        [Local, Earth].map(|who| run(&settings(1), who, &start).unwrap());
    assert_eq!(local[..531], earth[..531]);
    for (l, r) in a.iter().zip(&b) {
        assert_eq!((l.t, l.weather, &l.inputs), (r.t, r.weather, &r.inputs));
    }
    assert!(has(&a, 531, Channel::Local, "repair"));
    assert!(has(&b, 639, Channel::Mars, "repair"));
    assert!(has(&a, 639, Channel::Policy, "already"));
    assert_eq!(earth[600].tour().link.seen, 509);
    assert_eq!(local[1480].tour().lost, 33);
    assert_eq!(earth[1480].tour().lost, 141);
    let cfg = Settings {
        lag: 0,
        seed: 2,
        calm: true,
        ..settings(2)
    };
    // With the same instant, open link, only the first sol's blackout
    // could distinguish the controllers. A calm run excludes that too.
    let [(x, l), (y, r)] = [Local, Earth].map(|who| run(&cfg, who, &start).unwrap());
    assert!(x == y && l == r);
}

#[test]
fn workshop_allows_kit_to_cover_for_sol_and_resume_building() {
    let cfg = Settings {
        inputs: vec![
            (1800, Change::Service(Unit::Sol, false)),
            (2100, Change::Service(Unit::Sol, true)),
        ],
        ..settings(2)
    };
    let (ev, frames) = run(&cfg, Local, &foundation().unwrap()).unwrap();
    assert!(has(&ev, 1926, Channel::Grid, "Kit restored Mine"));
    assert!(frames[1926].tour().online(Workshop));
    assert!(frames.last().unwrap().tour().online(Cistern));
    for f in &frames[1800..2100] {
        assert_eq!(f.robot(Unit::Sol), frames[1800].robot(Unit::Sol));
    }
}

#[test]
fn concurrent_failures_survive_until_each_is_repaired() {
    let cfg = Settings {
        inputs: vec![
            (509, Change::Service(Unit::Sol, false)),
            (1900, Change::Service(Unit::Sol, true)),
        ],
        ..settings(2)
    };
    for who in [Local, Earth] {
        let (_, frames) = run(&cfg, who, &foundation().unwrap()).unwrap();
        let c = frames[1898].tour();
        assert!(c.down(Pump) && c.down(Mine));
        let end = frames.last().unwrap().tour();
        assert!(end.faults.is_empty());
        assert_eq!(end.repairs, 2);
    }
}

#[test]
fn carried_food_is_unavailable_until_the_carrier_returns() {
    let start = foundation().unwrap();
    let (_, normal) = run(&settings(7), Local, &start).unwrap();
    let t = normal
        .iter()
        .find(|w| w.t > 7000 && w.robot(Unit::Ada).load == Cargo::Food)
        .unwrap()
        .t;
    let cfg = Settings {
        inputs: vec![(t + 1, Change::Service(Unit::Ada, false))],
        ..settings(7)
    };
    let (_, stalled) = run(&cfg, Local, &start).unwrap();
    let end = stalled.last().unwrap();
    assert_eq!(end.robot(Unit::Ada).load, Cargo::Food);
    assert_eq!(
        end.robot(Unit::Ada).pos,
        normal[t as usize].robot(Unit::Ada).pos
    );
    assert!(end.colony.as_ref().unwrap().food > 0 && end.tour().hungry > 0);
    assert!(end.tour().residents < normal.last().unwrap().tour().residents);
}

#[test]
fn replay_detects_altered_evidence_and_admits_no_stale_movement() {
    let cfg = Settings {
        inputs: vec![
            (8, Change::Echo),
            (530, Change::Order(Directive::Build(Priority::Grow))),
        ],
        ..settings(1)
    };
    let start = foundation().unwrap();
    let (events, frames) = run(&cfg, Local, &start).unwrap();
    assert!(has(&events, 8, Channel::Adapter, "stale"));
    assert_eq!(frames[7].robot(Unit::Ada), frames[8].robot(Unit::Ada));
    assert!(events.iter().any(|e| e
        .notes
        .iter()
        .any(|(ch, s)| *ch == Channel::Policy && s.contains("expired"))));
    let check = |events: &[Event]| replay(&cfg, Local, &start, events);
    assert_eq!(check(&events[..650]).unwrap(), frames[..=650]);
    let mut corrupt = events[..650].to_vec();
    corrupt[530].notes.clear();
    assert!(check(&corrupt).is_err());
    corrupt[530] = events[530].clone();
    corrupt[530].weather.breakage = None;
    assert!(check(&corrupt).is_err());
    corrupt[530] = events[530].clone();
    corrupt[530].results[3] = events[529].results[3];
    assert!(check(&corrupt).is_err());
    let mut w = frames
        .iter()
        .find(|w| matches!(w.job(Unit::Ada), Action::Drop(_)))
        .unwrap()
        .clone();
    let order = w.dispatch(Unit::Ada);
    w.campaign.as_mut().unwrap().priority = Priority::Grow;
    let before = w.clone();
    let block = w
        .work(order, Receipt::Done(order), &mut vec![])
        .unwrap_err();
    assert_eq!(block.0, Channel::Policy);
    assert_eq!(w, before);
}

#[test]
fn night_order_buys_water_with_real_construction_time() {
    let start = foundation().unwrap();
    let mut cfg = Settings {
        seed: 7,
        inputs: vec![(1, Change::Order(Directive::Build(Priority::Grow)))],
        ..settings(3)
    };
    let (_, baseline) = run(&cfg, Local, &start).unwrap();
    cfg.inputs.push((3500, Change::Order(Directive::Guard)));
    let (events, guarded) = run(&cfg, Local, &start).unwrap();
    assert_eq!(baseline[..3500], guarded[..3500]);
    assert!(!guarded[3508].tour().guard);
    assert!(guarded[3509].tour().guard);
    assert!(has(&events, 3741, Channel::Grid, "Hold 33 power"));
    let final_sol = |frames: &[World]| {
        let fitted = |w: &World| w.tour().lots.iter().map(|l| l.built).sum::<u16>();
        let end = frames.last().unwrap();
        (
            end.colony.as_ref().unwrap().ration,
            fitted(end) - fitted(&frames[2960]),
        )
    };
    assert_eq!(final_sol(&baseline), (7, 21));
    assert_eq!(final_sol(&guarded), (0, 18));
    cfg.inputs.push((3710, Change::Order(Directive::Normal)));
    let (_, cancelled) = run(&cfg, Local, &start).unwrap();
    assert_eq!(cancelled[3728..], baseline[3728..]);
}

#[test]
fn guarding_the_night_can_also_delay_a_landing() {
    let start = foundation().unwrap();
    let mut cfg = Settings {
        inputs: vec![(1, Change::Order(Directive::Build(Priority::Grow)))],
        ..settings(7)
    };
    let (_, normal) = run(&cfg, Local, &start).unwrap();
    cfg.inputs.push((1, Change::Order(Directive::Guard)));
    let (events, guarded) = run(&cfg, Local, &start).unwrap();
    assert!(has(&events, 5240, Channel::Gate, "need 100 water"));
    assert_eq!(normal.last().unwrap().tour().residents, 12);
    assert_eq!(guarded.last().unwrap().tour().residents, 10);
}
