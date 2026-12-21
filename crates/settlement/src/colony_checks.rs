use crate::colony::{Shift, CLOSE, FLOOR};
use crate::control::Authority::{self, Earth, Local};
use crate::kernel::{replay, run, Run};
use crate::world::{Cargo, Experiment, Input, Robot, CREW, END, ORE};

fn experiment(shift: Shift) -> Experiment {
    Experiment {
        colony: Some(shift),
        ..Experiment::default()
    }
}

fn checked(config: &Experiment, authority: Authority) -> Run {
    let result = run(config, authority).unwrap();
    assert_eq!(result.events.len(), usize::from(CLOSE));
    assert_eq!(result.frames.len(), usize::from(CLOSE) + 1);
    let initial_water = result.frames[usize::from(END)].water;
    let (mut frozen, mut recovered, mut growing) = (0_u16, 0_u16, 0_u16);
    for w in &result.frames {
        let mut material = w.ore + w.feed + w.panels + w.stage.min(3);
        for robot in w.crew {
            material += u16::from(matches!(robot.load, Cargo::Ore | Cargo::Panel));
        }
        if let Some(c) = &w.colony {
            assert!(w.water >= FLOOR, "T{} water {}", w.t, w.water);
            frozen += u16::from(c.frozen);
            recovered += u16::from(c.still.active);
            growing += u16::from(c.garden.active);
            assert_eq!(c.food, growing / 4, "T{}", w.t);
            // The pump normally offsets the habitat's draw. Each harvest costs one water.
            assert_eq!(
                w.water + frozen + c.food,
                initial_water + recovered + c.ration,
                "T{}",
                w.t
            );
            for site in [&c.garden, &c.still] {
                // A partial weld still owns its panel. Commissioning uses no extra one.
                material += site.stock + site.stage.min(2);
                assert!(!site.active || site.stage == 3, "T{}", w.t);
            }
        }
        let surveyed = if w.t > END { 4 } else { 0 };
        assert_eq!(material, ORE + 1 + surveyed, "T{}", w.t);
    }
    result
}

#[test]
fn both_shifts_inherit_the_same_complete_landing() {
    let landing = run(&Experiment::default(), Local).unwrap();
    let end = usize::from(END);
    for lag in [0, 9, 20] {
        let config = Experiment {
            lag,
            ..experiment(Shift::default())
        };
        for branch in [Local, Earth] {
            let mut shift = checked(&config, branch);
            assert_eq!(shift.events[..end], landing.events);
            assert!(shift.frames[end].colony.take().is_some());
            assert_eq!(shift.frames[..=end], landing.frames);
        }
    }
}

#[test]
fn an_instant_open_link_gives_identical_orders_and_results() {
    let config = Experiment {
        lag: 0,
        ..experiment(Shift {
            silence: 0,
            ..Shift::default()
        })
    };
    let [local, earth] = [Local, Earth].map(|branch| checked(&config, branch));
    for (a, b) in local.events.iter().zip(&earth.events) {
        assert_eq!(a, b);
    }
    for (a, b) in local.frames.iter().zip(&earth.frames) {
        assert_eq!(a, b);
    }
}

#[test]
fn without_the_adviser_the_link_cannot_change_work_or_costs() {
    let config = experiment(Shift {
        adviser: false,
        ..Shift::default()
    });
    let [local, earth] = [Local, Earth].map(|branch| checked(&config, branch));
    for (a, b) in local
        .frames
        .iter()
        .zip(&earth.frames)
        .skip(usize::from(END))
    {
        assert_eq!(a.crew, b.crew, "T{}", a.t);
        assert_eq!((a.bank, a.water), (b.bank, b.water), "T{}", a.t);
        let x = a.colony.as_ref().unwrap();
        let y = b.colony.as_ref().unwrap();
        assert_eq!(
            (x.garden, x.still, x.food, x.ration),
            (y.garden, y.still, y.food, y.ration),
            "T{}",
            a.t
        );
    }
}

#[test]
fn replay_rebuilds_the_shift_and_detects_changes_during_the_outage() {
    let config = experiment(Shift::default());
    for branch in [Local, Earth] {
        let first = checked(&config, branch);
        let second = checked(&config, branch);
        assert_eq!(first.events, second.events);
        assert_eq!(first.frames, second.frames);
        let mut events = first.events[..195].to_vec();
        let rebuild = |log: &[_]| replay(&config, branch, log);
        assert_eq!(rebuild(&events).unwrap(), first.frames[..=195]);
        events[194].inputs.clear();
        assert!(rebuild(&events).is_err());
        events[194] = first.events[194].clone();
        events[194].results[0] = events[193].results[0];
        assert!(rebuild(&events).is_err());
        events[194] = first.events[194].clone();
        events[194].notes.clear();
        assert!(rebuild(&events).is_err());
    }
}

#[test]
fn taking_a_loaded_worker_offline_keeps_the_panel_with_them() {
    let mut config = experiment(Shift::default());
    let baseline = checked(&config, Local);
    let (t, unit) = baseline
        .frames
        .iter()
        .filter(|w| w.t > END)
        .find_map(|w| {
            CREW.into_iter()
                .find(|&u| w.robot(u).load == Cargo::Panel)
                .map(|u| (w.t, u))
        })
        .expect("a panel should leave the foundry");
    config.inputs.push((t + 1, Input::Service(unit, false)));
    config.inputs.push((t + 9, Input::Service(unit, true)));
    let result = checked(&config, Local);
    let start = usize::from(t);
    let stopped = Robot {
        online: false,
        ..baseline.frames[start].robot(unit)
    };
    for w in &result.frames[start + 1..=start + 8] {
        assert_eq!(w.robot(unit), stopped, "T{}", w.t);
    }
    assert!(result.frames[start + 9].robot(unit).online);
    assert!(result.frames[start + 9..]
        .iter()
        .any(|w| w.robot(unit).load == Cargo::Empty));
}

#[test]
fn the_reserve_survives_a_freeze_even_with_every_worker_offline() {
    let mut config = experiment(Shift::default());
    for unit in CREW {
        config.inputs.push((END + 1, Input::Service(unit, false)));
    }
    for branch in [Local, Earth] {
        let result = checked(&config, branch);
        let mut rationed = false;
        for w in &result.frames[usize::from(END + 1)..] {
            let c = w.colony.as_ref().unwrap();
            assert!(w.crew.iter().all(|r| !r.online));
            assert_eq!(c.frozen, (195..355).contains(&w.t), "T{}", w.t);
            assert_eq!(c.blackout, (190..245).contains(&w.t), "T{}", w.t);
            rationed |= w.water == FLOOR && c.ration > 0;
        }
        assert!(rationed);
    }
}

use crate::control::Channel;
use crate::world::{Site, Unit};
use crate::{brief, parse_input};

fn has(run: &Run, t: usize, channel: Channel, text: &str) -> bool {
    run.events[t - 1]
        .notes
        .iter()
        .any(|(c, s)| *c == channel && s.contains(text))
}

#[test]
fn when_the_freeze_message_arrives_the_panel_may_already_be_unloaded() {
    let shift = Shift {
        silence: 0,
        ..Shift::default()
    };
    for lag in 0..=20 {
        let config = Experiment {
            lag,
            ..experiment(shift)
        };
        let branch = checked(&config, Earth);
        let end = branch.frames.last().unwrap().colony.as_ref().unwrap();
        assert_eq!(end.met(), lag <= 6);
        if lag == 6 {
            assert!(has(&branch, 207, Channel::Mars, "Still first"));
            let ada = |n: usize| branch.frames[n].robot(Unit::Ada);
            assert_eq!(ada(207).load, Cargo::Panel);
            assert_eq!(ada(206).pos.road, Site::Garden);
            assert!(ada(206).pos.offset > ada(207).pos.offset);
        }
        if lag == 7 {
            assert!(has(
                &branch,
                208,
                Channel::Crew,
                "delivered a panel to Garden"
            ));
            assert!(has(&branch, 209, Channel::Mechanical, "committed"));
        }
    }
}

#[test]
fn blackout_delays_the_alarm_and_return_order_but_cannot_stop_the_local_crew() {
    let config = experiment(Shift::default());
    let [a, b] = [Local, Earth].map(|branch| checked(&config, branch));
    assert_eq!(a.frames[..195], b.frames[..195]);
    for r in [&a, &b] {
        assert!(has(r, 254, Channel::Earth, "T195 pump frozen"));
        assert_eq!(r.frames[225].colony.as_ref().unwrap().seen, 180);
        assert_eq!(r.frames[254].colony.as_ref().unwrap().seen, 245);
        for w in &r.frames[END as usize..] {
            let c = w.colony.as_ref().unwrap();
            assert!(c.seen <= w.t);
            assert_eq!(
                c.known_revision,
                r.frames[c.seen as usize].colony.as_ref().unwrap().revision
            );
        }
    }
    assert!(has(&a, 195, Channel::Local, "Still first"));
    assert!(has(&a, 263, Channel::Policy, "superseded"));
    assert!(has(&b, 263, Channel::Mechanical, "committed"));
    let local = a.frames.last().unwrap().colony.as_ref().unwrap();
    let earth = b.frames.last().unwrap().colony.as_ref().unwrap();
    assert_eq!(
        (local.food, local.ration, local.still.opened),
        (18, 0, Some(256))
    );
    assert_eq!(
        (earth.food, earth.ration, earth.still.opened),
        (23, 52, Some(320))
    );
}

#[test]
fn a_brief_cannot_leak_unreported_failures_or_future_inputs() {
    let mut config = experiment(Shift::default());
    let frozen = checked(&config, Earth);
    config.colony.as_mut().unwrap().freeze = None;
    config.inputs.push((201, Input::Service(Unit::Kit, false)));
    let clear = checked(&config, Earth);
    assert_eq!(brief(&frozen, 225, 9), brief(&clear, 225, 9));
    assert_ne!(brief(&frozen, 254, 9), brief(&clear, 254, 9));
    assert!(brief(&frozen, 225, 9).contains("Pump online"));
    assert!(brief(&frozen, 254, 9).contains("Pump frozen"));
}

#[test]
fn expired_unknown_or_duplicate_orders_cannot_mint_authority() {
    for bad in [
        "160:mine/0/190",
        "160:still/0",
        "160:still/x/190",
        "160:still/0/190/1",
    ] {
        assert!(parse_input(bad).is_err());
    }
    let mut config = experiment(Shift {
        freeze: None,
        ..Shift::default()
    });
    for input in ["160:still/1/190", "160:still/0/191", "160:still/0/159"] {
        config.inputs.push(parse_input(input).unwrap());
    }
    let rejected = checked(&config, Earth);
    assert!(has(&rejected, 160, Channel::Earth, "policy rejected"));
    assert!(!has(&rejected, 169, Channel::Earth, "T160"));
    assert!(!has(&rejected, 160, Channel::Link, "HQ sent"));
    let plan = parse_input("160:still/0/169").unwrap();
    config.inputs.extend([plan, plan]);
    let r = checked(&config, Earth);
    assert!(has(&r, 169, Channel::Mars, "Still first"));
    assert!(has(&r, 169, Channel::Policy, "superseded"));
    assert!(has(&r, 178, Channel::Earth, "Still first"));
    assert!(has(&r, 178, Channel::Earth, "superseded"));
    assert_eq!(r.frames[178].colony.as_ref().unwrap().revision, 1);
    config.inputs.push(parse_input("186:garden/1/216").unwrap());
    let late = checked(&config, Earth);
    assert!(has(&late, 250, Channel::Policy, "expired in transit"));
    assert_eq!(late.frames[250].colony.as_ref().unwrap().first, Site::Still);
}

#[test]
fn an_order_safe_to_send_can_be_unsafe_on_arrival() {
    let mut config = experiment(Shift {
        silence: 0,
        adviser: false,
        ..Shift::default()
    });
    config.inputs.push(parse_input("160:still/0/190").unwrap());
    let original = checked(&config, Earth);
    config.inputs.push(parse_input("188:garden/1/218").unwrap());
    let blocked = checked(&config, Earth);
    assert!(has(&blocked, 197, Channel::Risk, "Frozen pump"));
    assert_eq!(blocked.frames[197].crew, original.frames[197].crew);
    assert_eq!(
        blocked.frames[197].colony.as_ref().unwrap().first,
        Site::Still
    );
}

#[test]
fn the_pump_can_thaw_during_a_round_trip() {
    let mut config = experiment(Shift {
        freeze: Some(190),
        silence: 120,
        adviser: true,
    });
    config.lag = 20;
    config.inputs.push((153, Input::Service(Unit::Ada, false)));
    let r = checked(&config, Earth);
    assert!(has(&r, 350, Channel::Policy, "obsolete"));
    assert_eq!(r.frames[350].colony.as_ref().unwrap().revision, 0);
}

#[test]
fn the_grid_and_return_journeys_balance_after_repeated_reversals() {
    let mut config = experiment(Shift {
        freeze: None,
        silence: 0,
        adviser: false,
    });
    config.lag = 0;
    for (i, t) in (177..245).step_by(4).enumerate() {
        let name = if i % 2 == 0 { "still" } else { "garden" };
        config
            .inputs
            .push(parse_input(&format!("{t}:{name}/{i}/{t}")).unwrap());
    }
    let run = checked(&config, Local);
    for pair in run.frames[END as usize..].windows(2) {
        let (old, new) = (&pair[0], &pair[1]);
        let c = new.colony.as_ref().unwrap();
        let mut draw = 0;
        for (a, b) in old.crew.iter().zip(new.crew) {
            assert!(b.energy >= b.pos.offset);
            assert!(a.pos.offset.abs_diff(b.pos.offset) <= 1);
            draw += b.energy.saturating_sub(a.energy);
        }
        let used = 4 * u16::from(new.kiln != old.kiln)
            + u16::from(c.still.active)
            + u16::from(c.garden.active);
        assert_eq!(new.bank + used, (old.bank - draw + 2).min(64));
        assert!(!has(&run, new.t as usize, Channel::Risk, "Return charge"));
    }
    let end = run.frames.last().unwrap().colony.as_ref().unwrap();
    assert!(end.revision > 3);
    assert_eq!((end.garden.stage, end.still.stage), (3, 3));
}
