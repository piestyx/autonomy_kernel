use super::*;
use crate::worker::{Action, Block};
use wear::{DUE, LIMIT, SERVICE};
use Authority::{Earth, Local};
use Change::{Order, Service};
use Directive::Drives;
use Unit::{Ada, Dex, Kit, Sol};

fn settings(inputs: Vec<(u16, Change)>) -> Settings {
    Settings {
        sols: 1,
        lag: 9,
        seed: 1,
        calm: false,
        inputs,
    }
}

fn due(units: &[Unit]) -> World {
    let mut w = foundation().unwrap();
    let wear = &mut w.campaign.as_mut().unwrap().wear;
    wear.active = true;
    wear.care = Care::Prevent;
    for &unit in units {
        let r = &mut w.crew[unit as usize];
        r.pos = Point::at(Foundry);
        r.energy = SERVICE;
        wear.used[unit as usize] = DUE;
    }
    w
}

#[test]
fn only_admitted_steps_age_the_drive_and_both_crews_see_the_same_alarm() {
    let mut w = due(&[Ada]);
    w.t = 1;
    w.crew[Ada as usize].load = Cargo::Panel;
    w.crew[Ada as usize].energy = CAPACITY;
    let c = w.campaign.as_mut().unwrap();
    c.wear.used[Ada as usize] = LIMIT - 4;
    c.dust = 2;
    let retry = Receipt::Refused(w.dispatch(Ada));
    let mut notes = vec![];
    w.operate(None, Some(retry), &mut notes);
    assert_eq!(w.tour().wear.used[Ada as usize], LIMIT - 4);
    w.operate(None, None, &mut notes);
    let just_moved = w.robot(Ada);
    assert_eq!(just_moved.pos.offset, 1);
    assert_eq!(w.tour().wear.used[Ada as usize], LIMIT);
    assert!(just_moved.online);
    for branch in [Local, Earth] {
        let mut live = w.clone();
        live.tick(&settings(vec![]), branch, None, None);
        assert_eq!(
            live.robot(Ada),
            Robot {
                online: false,
                ..just_moved
            }
        );
        assert_eq!(live.tour().wear.failures, 1);
        assert_eq!(live.tour().rescue.calls[0].permit, branch == Local);
    }
}

#[test]
fn one_bay_rechecks_authority_load_charge_and_availability() {
    let mut w = due(&[Ada, Dex]);
    w.t = 1;
    let a = w.dispatch(Ada);
    let d = w.dispatch(Dex);
    assert_eq!(a.action, Action::ServiceDrive);
    assert_eq!(d.action, Action::ServiceDrive);
    let blocked = |mut w: World, channel| {
        let before = w.clone();
        let mut notes = vec![];
        let Block(actual, _) = w.work(d, simulate(d), &mut notes).unwrap_err();
        assert_eq!(actual, channel);
        assert_eq!(w, before);
        assert!(notes.is_empty());
    };
    let mut bad = w.clone();
    bad.campaign.as_mut().unwrap().wear.care = Care::RunOn;
    blocked(bad, Channel::Policy);
    let mut bad = w.clone();
    bad.crew[Dex as usize].load = Cargo::Ore;
    blocked(bad, Channel::Mechanical);
    let mut bad = w.clone();
    bad.crew[Dex as usize].energy = SERVICE - 1;
    blocked(bad, Channel::Risk);
    w.work(a, simulate(a), &mut vec![]).unwrap();
    assert_eq!(w.tour().wear.bay, Some(Ada));
    blocked(w, Channel::Mechanical);
}

#[test]
fn urgent_jobs_come_first_and_a_routine_charge_respects_the_night_hold() {
    let mut w = due(&[Ada, Sol]);
    w.t = 1;
    let c = w.campaign.as_mut().unwrap();
    c.lots[project(Quarters).unwrap()].online = true;
    c.faults.push(Fault {
        site: Pump,
        since: 1,
        permit: true,
        work: 16,
    });
    w.panels = 1;
    assert_ne!(w.job(Ada), Action::ServiceDrive);
    assert_eq!(w.job(Sol), Action::Equip);
    let c = w.campaign.as_mut().unwrap();
    c.faults.clear();
    c.larder = 6;
    c.hold = 20;
    assert_eq!(w.job(Ada), Action::ServiceDrive);
    w.crew[Sol as usize].energy = 0;
    w.bank = 20 + SERVICE - 1;
    assert_eq!(w.job(Sol), Action::Wait("Waiting for power"));
    w.bank += 1;
    assert_eq!(w.job(Sol), Action::TopUp(SERVICE));
}

#[test]
fn a_delayed_cancellation_does_not_release_a_partly_dismantled_drive() {
    let mut w = due(&[Sol]);
    w.campaign.as_mut().unwrap().wear.care = Care::RunOn;
    let cfg = settings(vec![
        (1, Order(Drives(Care::Prevent))),
        (2, Order(Drives(Care::RunOn))),
    ]);
    let (_, f) = run(&cfg, Earth, &w).unwrap();
    let first = usize::from(1 + cfg.lag);
    assert_eq!(f[first - 1].tour().wear.progress, 0);
    for i in 0..SERVICE {
        let step = &f[first + usize::from(i)];
        assert_eq!(step.tour().wear.care == Care::Prevent, i == 0);
        assert_eq!(step.robot(Sol).energy, SERVICE - i - 1);
        assert_eq!(step.tour().wear.spent, i + 1);
    }
    let wear = &f[first + usize::from(SERVICE) - 1].tour().wear;
    assert_eq!(wear.completed, 1);
    assert_eq!(wear.bay, None);
    assert_eq!(wear.used[Sol as usize], 0);
}

#[test]
fn a_worker_interruption_releases_the_bay_without_free_maintenance() {
    let mut w = due(&[Kit]);
    let cfg = settings(vec![(2, Service(Kit, false)), (3, Service(Kit, true))]);
    w.tick(&cfg, Local, None, None);
    assert_eq!(w.tour().wear.progress, 1);
    w.tick(&cfg, Local, None, None);
    assert_eq!(w.tour().wear.bay, None);
    // The first minute of work is gone. Recharge before trying again.
    assert_eq!(w.robot(Kit).energy, SERVICE - 1);
    w.tick(&cfg, Local, None, None);
    assert_eq!(w.robot(Kit).energy, SERVICE);
    assert_eq!(w.tour().wear.progress, 0);
    w.tick(&cfg, Local, None, None);
    assert_eq!(w.tour().wear.progress, 1);
    assert_eq!(w.tour().wear.used[Kit as usize], DUE);
    assert_eq!(w.tour().wear.spent, 2);
}

#[test]
fn towing_charges_wear_to_the_helper_and_resets_the_casualty_on_completion() {
    let w = foundation().unwrap();
    let mut cfg = settings(vec![(1, Change::Wear), (511, Change::Strand(Kit))]);
    cfg.seed = 33;
    let (_, f) = run(&cfg, Local, &w).unwrap();
    let used = |t: usize, u: Unit| f[t].tour().wear.used[u as usize];
    assert_eq!(
        f[665].tour().rescue.flight.unwrap().phase,
        rescue::Stage::Coupled
    );
    assert_eq!(used(666, Ada), used(665, Ada) + 2);
    assert!(used(665, Kit) > 0);
    assert_eq!(used(666, Kit), used(665, Kit));
    assert_eq!(used(674, Kit), 0);
}

#[test]
fn seven_sols_of_travel_with_and_without_prevention() {
    let w = foundation().unwrap();
    let mut cfg = settings(vec![(1, Change::Wear)]);
    cfg.sols = 7;
    for care in [Care::RunOn, Care::Prevent, Care::Cover] {
        cfg.inputs.truncate(1);
        cfg.inputs.push((1, Order(Drives(care))));
        for branch in [Local, Earth] {
            let (_, f) = run(&cfg, branch, &w).unwrap();
            let c = f.last().unwrap().tour();
            assert_eq!(c.wear.spent, c.wear.completed * SERVICE + c.wear.progress);
            assert!(f.iter().all(|w| w
                .crew
                .iter()
                .all(|r| (r.pos.offset..=CAPACITY).contains(&r.energy))));
            if care != Care::RunOn {
                assert!(c.wear.completed > 0);
                assert_eq!(c.wear.failures, 0);
            } else {
                assert!(c.wear.failures > 0);
                assert_eq!(c.wear.completed, 0);
                assert_eq!(
                    c.wear.failures,
                    c.rescue.saved + c.rescue.calls.len() as u16
                );
            }
        }
    }
}

#[test]
fn technician_cannot_spend_the_night_hold_when_the_bay_fills_mid_tick() {
    let mut w = due(&[Ada, Sol]);
    w.t = 1;
    let c = w.campaign.as_mut().unwrap();
    c.daylight = false;
    c.hold = 20;
    w.crew[Sol as usize].energy = 0;
    w.bank = 42;
    assert_eq!(w.job(Dex), Action::TopUp(22));
    assert_eq!(w.job(Sol), Action::TopUp(SERVICE));
    w.operate(None, None, &mut vec![]);
    assert_eq!(w.tour().wear.bay, Some(Ada));
    assert_eq!(w.robot(Sol).energy, 0);
    assert_eq!(w.bank, 20);
}

#[test]
fn pump_cover_fits_the_grid_and_leaves_the_technician_free_to_draw_it() {
    let mut w = due(&[Dex]);
    w.t = 1;
    let c = w.campaign.as_mut().unwrap();
    c.wear.care = Care::Cover;
    assert_eq!(c.reserve(1), 8); // Small store, still building the accumulator.
    c.lots[project(Accumulator).unwrap()].online = true;
    assert_eq!(c.reserve(1), 39);
    c.lots[project(Workshop).unwrap()].online = true;
    assert_eq!(c.reserve(1), 29);
    w.bank = 28 + SERVICE;
    w.crew[Dex as usize].energy = 0;
    assert_eq!(w.job(Dex), Action::Wait("Waiting for power"));
    w.bank += 1;
    assert_eq!(w.job(Dex), Action::TopUp(SERVICE));

    let cfg = settings(vec![
        (1, Change::Wear),
        (1, Order(Directive::Rescue(Policy::Relay))),
    ]);
    for (care, fixed, cuts, residents) in
        [(Care::Prevent, 1937, 15, 10), (Care::Cover, 1694, 0, 12)]
    {
        let mut trial = cfg.clone();
        trial.seed = 4;
        trial.sols = 7;
        trial.inputs.push((1, Order(Drives(care))));
        let (_, frames) = run(&trial, Local, &foundation().unwrap()).unwrap();
        let waiting = &frames[1680];
        assert_eq!(waiting.robot(Sol).load, Cargo::Fuse);
        if care == Care::Cover {
            assert_eq!(waiting.bank, 29);
            assert_eq!(waiting.job(Sol), Action::TopUp(20));
        } else {
            assert_eq!(waiting.bank, 11);
            assert_eq!(waiting.job(Sol), Action::Wait("Waiting for power"));
        }
        assert!(frames[fixed - 1].tour().down(Pump));
        assert!(!frames[fixed].tour().down(Pump));
        let end = frames.last().unwrap();
        assert_eq!(end.tour().wear.failures, 0);
        assert_eq!(end.colony.as_ref().unwrap().ration, cuts);
        assert_eq!(end.tour().residents, residents);
    }
}
