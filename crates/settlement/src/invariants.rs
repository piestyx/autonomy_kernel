use crate::control::{Authority, Channel};
use crate::kernel::{replay, run};
use crate::worker::{Action, Block, Dispatch, Receipt};
use crate::world::*;

#[test]
fn replay_checks_sequence_inputs_receipts_and_evidence() {
    let config = Experiment {
        inputs: vec![(2, Input::Fault), (2, Input::Service(Unit::Sol, false))],
        ..Experiment::default()
    };
    let run = run(&config, Authority::Local).unwrap();
    let prefix = &run.events[..2];
    let check = |events: &[_]| replay(&config, Authority::Local, events);
    assert_eq!(check(prefix).unwrap(), run.frames[..=2]);

    let mut events = prefix.to_vec();
    assert!(check(&events[1..]).is_err());
    events[1].t += 1;
    assert!(check(&events).is_err());
    events[1] = prefix[1].clone();
    events[1].inputs.reverse();
    assert!(check(&events).is_err());
    events[1] = prefix[1].clone();
    events[1].results[0] = events[0].results[0];
    assert!(check(&events).is_err());
    events[1] = prefix[1].clone();
    events[1].notes.clear();
    assert!(check(&events).is_err());
}

#[test]
fn recorded_refusal_consumes_one_slot_without_stalling_the_plant_or_other_workers() {
    let config = Experiment::default();
    let branch = Authority::Local;
    let run = run(&config, branch).unwrap();
    let mut event = run.events[0].clone();
    let Receipt::Done(order) = event.results[0] else {
        panic!("expected a move")
    };
    let mut world = World::start(&config);
    world.begin(config.lag, branch, &[], &mut vec![]);
    let refusal = Receipt::Refused(order);
    let Block(channel, reason) = world.admit(order, refusal).unwrap_err();
    assert_eq!(channel, Channel::Adapter);
    event.results[0] = refusal;
    event.notes.insert(0, (channel, reason.into()));
    let frames = replay(&config, branch, &[event]).unwrap();
    assert_eq!(frames[1].robot(Unit::Ada), frames[0].robot(Unit::Ada));
    assert_ne!(frames[1].robot(Unit::Ada), run.frames[1].robot(Unit::Ada));
    assert_eq!(frames[1].crew[1..], run.frames[1].crew[1..]);
    assert_eq!(frames[1].water, 1);
}

fn blocked(w: &World, order: Dispatch, result: Receipt, channel: Channel) {
    let mut candidate = w.clone();
    let mut notes = vec![];
    let block = candidate.work(order, result, &mut notes).unwrap_err();
    assert_eq!(block.0, channel);
    assert_eq!(candidate, *w);
    assert!(notes.is_empty());
}

#[test]
fn wrong_destination_worker_capability_and_stale_tick_are_adapter_errors() {
    let mut w = World::start(&Experiment::default());
    let old = w.dispatch(Unit::Ada);
    w.begin(0, Authority::Local, &[], &mut vec![]);
    let order = w.dispatch(Unit::Ada);
    assert_eq!(order.action, old.action);
    let mut redirected = order;
    redirected.action = Action::Travel(Site::Pump);
    for wrong in [old, redirected, w.dispatch(Unit::Dex)] {
        blocked(&w, order, Receipt::Done(wrong), Channel::Adapter);
    }
    blocked(&w, old, Receipt::Done(old), Channel::Adapter);
    let mut unsupported = order;
    unsupported.action = Action::Repair;
    blocked(
        &w,
        unsupported,
        Receipt::Done(unsupported),
        Channel::Adapter,
    );
}

#[test]
fn matching_completion_still_requires_live_telemetry_policy_and_stock() {
    let run = run(&Experiment::default(), Authority::Local).unwrap();
    let mut w = run
        .frames
        .into_iter()
        .find(|w| w.job(Unit::Ada) == Action::Connect(Site::Pump))
        .unwrap();
    let order = w.dispatch(Unit::Ada);
    let receipt = Receipt::Done(order);
    assert!(w.admit(order, receipt).is_ok());
    w.crew[Unit::Ada as usize].online = false;
    blocked(&w, order, receipt, Channel::Risk);
    w.crew[Unit::Ada as usize].online = true;
    w.crew[Unit::Ada as usize].energy -= 1;
    blocked(&w, order, receipt, Channel::Mechanical);
    w.crew[Unit::Ada as usize].energy += 1;
    w.charge = 0;
    blocked(&w, order, receipt, Channel::Mechanical);
    w.priority = Priority::Shelter;
    blocked(&w, order, receipt, Channel::Policy);
    w.purge = PURGE;
    blocked(&w, order, receipt, Channel::Risk);
}

#[test]
fn simultaneous_recharges_cannot_spend_the_same_power_twice() {
    let mut w = World::start(&Experiment::default());
    w.bank = 20;
    for u in [Unit::Ada, Unit::Dex] {
        let robot = &mut w.crew[u as usize];
        robot.pos = Point::at(Site::Foundry);
        robot.energy = CAPACITY - 20;
    }
    let [first, second] = [Unit::Ada, Unit::Dex].map(|u| w.dispatch(u));
    assert_eq!(first.action, Action::Recharge);
    assert_eq!(second.action, Action::Recharge);
    w.work(first, Receipt::Done(first), &mut vec![]).unwrap();
    assert_eq!(w.bank, 0);
    blocked(&w, second, Receipt::Done(second), Channel::Mechanical);
}

fn check_interval(before: &World, w: &World) {
    assert_eq!(w.t, before.t + 1);
    assert!(w.mail.iter().all(|packet| packet.due > w.t));
    let carried = |cargo| w.crew.iter().filter(|r| r.load == cargo).count() as u16;
    // One starter panel. An unfinished weld or firing still owns its input.
    assert_eq!(
        w.ore + carried(Cargo::Ore) + w.feed + w.panels + carried(Cargo::Panel) + w.stage.min(3),
        ORE + 1
    );
    assert_eq!(carried(Cargo::Battery) + u16::from(w.cell_at.is_some()), 1);
    assert_eq!(carried(Cargo::Fuse), u16::from(w.repair_left > 0));
    assert_eq!(
        w.water + w.dry + w.vented + 8 * u16::from(w.hab_open.is_some()),
        w.t
    );
    assert!(w.charge <= CELL && w.reserve <= before.reserve);
    let drawn = before.charge.saturating_sub(w.charge) + (before.reserve - w.reserve);
    let welding = before.stage > 0 && before.weld != w.weld;
    assert_eq!(
        drawn,
        u16::from(w.broken && w.purge == 0) + u16::from(welding)
    );

    let mut recharged = w.charge.saturating_sub(before.charge);
    for (old, new) in before.crew.iter().zip(w.crew) {
        assert!(new.pos.offset <= new.pos.road.distance());
        assert_eq!(new.pos.offset == 0, new.pos.road == Site::Foundry);
        assert!(new.energy <= CAPACITY);
        if !new.online {
            assert_eq!(
                new,
                Robot {
                    online: false,
                    ..*old
                }
            );
        }
        if old.pos != new.pos {
            assert_eq!(old.pos.offset.abs_diff(new.pos.offset), 1);
            assert!(old.pos.road == new.pos.road || old.pos.offset == 0 || new.pos.offset == 0);
            assert_eq!(old.energy, new.energy + 1);
            assert_eq!(old.load, new.load);
        }
        recharged += new.energy.saturating_sub(old.energy);
    }
    let fired = 4 * u16::from(before.kiln != w.kiln);
    assert_eq!(w.bank + fired, (before.bank - recharged + 2).min(64));
}

#[test]
fn clock_positions_and_stocks_balance_even_when_the_crew_stops() {
    let mut cases = vec![
        Experiment::default(),
        Experiment {
            colony: None,
            lag: 0,
            reserve: 0,
            repair: 1,
            inputs: vec![(1, Input::Fault), (5, Input::Send(Priority::Shelter))],
        },
        Experiment {
            colony: None,
            lag: 20,
            reserve: 48,
            repair: 32,
            inputs: vec![(END, Input::Fault)],
        },
        Experiment {
            colony: None,
            lag: 2,
            reserve: 26,
            repair: 32,
            inputs: vec![
                (7, Input::Fault),
                (8, Input::Send(Priority::Shelter)),
                (10, Input::Service(Unit::Sol, false)),
                (11, Input::Send(Priority::Water)),
                (14, Input::Service(Unit::Dex, false)),
                (21, Input::Service(Unit::Sol, true)),
            ],
        },
        Experiment {
            inputs: vec![],
            ..Experiment::default()
        },
    ];
    for start in [1, 11, 24, 37] {
        let mut config = Experiment::default();
        for unit in CREW {
            config.inputs.push((start, Input::Service(unit, false)));
            config.inputs.push((start + 26, Input::Service(unit, true)));
        }
        cases.push(config);
    }
    for config in cases {
        for branch in [Authority::Local, Authority::Earth] {
            let result = run(&config, branch).unwrap();
            assert_eq!(result.events.len(), END as usize);
            assert_eq!(result.frames.len(), END as usize + 1);
            for pair in result.frames.windows(2) {
                check_interval(&pair[0], &pair[1]);
            }
        }
    }
}
