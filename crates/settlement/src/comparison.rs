use crate::control::{Authority::*, Channel, Message};
use crate::worker::Action;
use crate::*;

fn pair(config: &Experiment) -> [Run; 2] {
    [Local, Earth].map(|authority| run(config, authority).unwrap())
}

fn has(r: &Run, t: usize, channel: Channel, text: &str) -> bool {
    r.events[t - 1]
        .notes
        .iter()
        .any(|(c, s)| *c == channel && s.contains(text))
}

#[test]
fn equal_inputs_time_and_protection_different_costs() {
    let [local, earth] = pair(&Experiment::default());
    assert_eq!(local.frames[..7], earth.frames[..7]);
    for (a, b) in local.events.iter().zip(&earth.events) {
        assert_eq!((a.t, &a.inputs), (b.t, &b.inputs));
    }
    for r in [&local, &earth] {
        assert!(matches!(r.frames[7].mail[0].message, Message::Alarm(_)));
        assert_eq!(r.frames[7].mail[0].due, 16);
        assert!(has(r, 16, Channel::Earth, "Divert order due T25"));
        assert!(has(r, 25, Channel::Link, "arrived"));
        assert!(has(r, 35, Channel::Grid, "restored"));
        assert!(r.frames[END as usize].ready());
    }
    assert_eq!(local.frames[6].job(Unit::Ada), Action::Travel(Site::Hab));
    assert_eq!(local.frames[7].job(Unit::Ada), Action::Travel(Site::Pump));
    assert_eq!(local.frames[20].cell_at, Some(Site::Pump));
    assert_eq!(local.frames[36].robot(Unit::Ada).load, Cargo::Battery);
    assert_eq!(
        local.frames[42].job(Unit::Kit),
        Action::Wait("Needs battery")
    );
    assert_eq!(local.frames[62].cell_at, Some(Site::Hab));
    assert!(has(&earth, 25, Channel::Mechanical, "already connected"));
    assert_eq!(earth.frames[25].cell_at, Some(Site::Hab));
    assert!(has(&earth, 31, Channel::Risk, "Safe trip"));
    let a = &local.frames[ARRIVAL as usize];
    let b = &earth.frames[ARRIVAL as usize];
    assert_eq!(
        (a.landed, a.water, a.hab_open, a.trip),
        (Some(true), 120, Some(109), None)
    );
    assert_eq!(
        (b.landed, b.water, b.hab_open, b.trip),
        (Some(false), 88, Some(87), Some(31))
    );
    assert_eq!((b.dry, b.vented), (16, 16));
    assert_eq!(earth.frames[END as usize].landed, Some(false));
}

#[test]
fn sweep_crosses_the_deadline_and_short_delay_is_not_penalised() {
    for lag in 0..=20 {
        let [a, b] = pair(&Experiment {
            lag,
            ..Experiment::default()
        });
        assert_eq!(a.frames[ARRIVAL as usize].landed, Some(true));
        assert_eq!(b.frames[ARRIVAL as usize].landed, Some(lag <= 2));
        if lag == 0 {
            assert_eq!(a.events, b.events);
            assert_eq!(a.frames, b.frames);
        }
        if lag == 2 {
            assert_eq!(b.frames[28].cell_at, Some(Site::Pump));
        }
        if lag == 3 {
            assert!(has(
                &b,
                13,
                Channel::Risk,
                "Reserve 18 min, repair +22, cell +19"
            ));
        }
        if lag == 20 {
            assert!(has(&b, 47, Channel::Mechanical, "obsolete"));
        }
    }
}

#[test]
fn exact_time_for_delivery_is_enough_even_after_a_long_outbound_leg() {
    for reserve in [18, 19] {
        for branch in pair(&Experiment {
            lag: 0,
            reserve,
            inputs: vec![(13, Input::Fault)],
            ..Experiment::default()
        }) {
            if reserve == 19 {
                assert_eq!(branch.frames[32].cell_at, Some(Site::Pump));
                assert_eq!(branch.frames[32].trip, None);
            } else {
                assert!(has(&branch, 13, Channel::Risk, "No safe delivery"));
                assert_eq!(branch.frames[32].trip, Some(31));
            }
        }
    }
}

#[test]
fn a_fast_repair_and_a_nominal_run_do_not_need_a_detour() {
    for inputs in [vec![], vec![(7, Input::Fault)]] {
        for branch in pair(&Experiment {
            repair: 8,
            inputs,
            ..Experiment::default()
        }) {
            assert!(branch.frames.iter().all(|w| !w.divert && w.trip.is_none()));
            assert_eq!(branch.frames[17].cell_at, Some(Site::Hab));
            assert_eq!(branch.frames[128].landed, Some(true));
        }
    }
}

#[test]
fn operator_commands_take_one_leg_and_only_recall_unconnected_batteries() {
    let mut c = Experiment::default();
    c.inputs.push((1, Input::Send(Priority::Shelter)));
    let r = run(&c, Local).unwrap();
    assert!(r.frames[9].divert);
    assert_eq!(r.frames[9].priority, Priority::Water);
    assert!(!r.frames[10].divert);
    assert!(has(&r, 10, Channel::Policy, "recalled"));
    assert_eq!(r.frames[23].cell_at, Some(Site::Hab));
    assert!(has(&r, 25, Channel::Mechanical, "already connected"));
    let early = run(
        &Experiment {
            lag: 1,
            ..c.clone()
        },
        Local,
    )
    .unwrap();
    assert!(has(&early, 7, Channel::Policy, "reserved"));
    assert!(has(&early, 9, Channel::Policy, "reserved"));
    assert_eq!(r.frames[128].landed, Some(false));
    c.inputs[1].0 = 12;
    let late = run(&c, Local).unwrap();
    assert_eq!(late.frames[21].priority, Priority::Shelter);
    assert_eq!(late.frames[21].cell_at, Some(Site::Pump));
    assert_eq!(late.frames[128].landed, Some(true));
}

#[test]
fn stale_completion_costs_the_last_available_interval() {
    let mut c = Experiment {
        reserve: 13,
        ..Experiment::default()
    };
    let baseline = run(&c, Local).unwrap();
    assert_eq!(baseline.frames[20].cell_at, Some(Site::Pump));
    c.inputs.push((7, Input::Echo));
    assert_eq!(run(&c, Local).unwrap().frames[..7], baseline.frames[..7]);
    for branch in pair(&c) {
        assert!(has(&branch, 7, Channel::Adapter, "stale"));
        assert_eq!(
            branch.frames[7].robot(Unit::Ada),
            branch.frames[6].robot(Unit::Ada)
        );
        assert_eq!(branch.frames[20].trip, Some(20));
    }
}

#[test]
fn a_shortage_at_the_mine_stalls_the_build_and_restoring_service_resumes_it() {
    let mut c = Experiment {
        inputs: vec![(1, Input::Service(Unit::Dex, false))],
        ..Experiment::default()
    };
    let stalled = run(&c, Local).unwrap();
    let gate = &stalled.frames[128];
    assert_eq!(
        (gate.stage, gate.ore, gate.job(Unit::Kit)),
        (1, 2, Action::Wait("Needs panel"))
    );
    c.inputs.push((12, Input::Service(Unit::Dex, true)));
    assert_eq!(run(&c, Local).unwrap().frames[128].landed, Some(true));
}

#[test]
fn conserving_the_battery_can_outperform_local_control() {
    let c = Experiment {
        reserve: 40,
        repair: 3,
        inputs: vec![
            (6, Input::Service(Unit::Sol, false)),
            (7, Input::Fault),
            (21, Input::Service(Unit::Sol, true)),
            (70, Input::Service(Unit::Kit, false)),
            (99, Input::Service(Unit::Kit, true)),
        ],
        ..Experiment::default()
    };
    let [a, b] = pair(&c);
    assert_eq!(a.frames[20].cell_at, Some(Site::Pump));
    assert_eq!(a.frames[128].landed, Some(false));
    assert_eq!(b.frames[128].landed, Some(true));
    assert_eq!(a.frames[152].hab_open, Some(143));
    assert_eq!(b.frames[152].hab_open, Some(116));
    assert_eq!(a.frames[152].dry + b.frames[152].dry, 0);
}

#[test]
fn invalid_experiments_never_enter_reducer() {
    for cmd in ["6:sol", "2:", "x:+ada", "5:Stop"] {
        assert!(parse_input(cmd).is_err());
    }
    for inputs in [
        vec![(0, Input::Fault)],
        vec![(1, Input::Echo)],
        vec![(1, Input::Fault), (12, Input::Fault)],
        vec![(END + 1, Input::Send(Priority::Water))],
    ] {
        assert!(run(
            &Experiment {
                inputs,
                ..Experiment::default()
            },
            Local
        )
        .is_err());
    }
}

#[test]
fn a_recovered_specialist_can_cancel_an_unnecessary_detour() {
    for lag in [0, 1, 2] {
        let config = Experiment {
            colony: None,
            lag,
            reserve: 40,
            repair: 3,
            inputs: vec![
                (6, Input::Service(Unit::Sol, false)),
                (7, Input::Fault),
                (11, Input::Service(Unit::Sol, true)),
                (70, Input::Service(Unit::Kit, false)),
                (99, Input::Service(Unit::Kit, true)),
            ],
        };
        let [a, b] = pair(&config);
        assert!(!a.frames[11].divert);
        assert!(!b.frames[13].divert);
        assert_eq!(a.frames[128].landed, Some(true));
        assert_eq!(b.frames[128].landed, Some(true));
        if lag == 0 {
            assert_eq!(a.frames, b.frames);
        }
        if lag == 1 {
            assert!(has(&b, 13, Channel::Mars, "recalled"));
        }
    }
}

#[test]
fn earth_learns_about_a_successful_diversion_one_leg_after_mars_accepts() {
    let r = run(
        &Experiment {
            lag: 2,
            ..Experiment::default()
        },
        Earth,
    )
    .unwrap();
    assert!(has(&r, 11, Channel::Mars, "Ada to pump"));
    assert!(!has(&r, 11, Channel::Earth, "Ada to pump"));
    assert!(has(&r, 13, Channel::Earth, "T11 · Ada to pump"));
}
