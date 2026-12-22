use super::*;
use crate::worker::{Action, Block};
use rescue::{Method, Stage};
use Authority::{Earth, Local};
use Change::{Order, Service, Strand};
use Unit::{Ada, Dex, Kit, Sol};

fn case(seed: u32, inputs: Vec<(u16, Change)>) -> Settings {
    Settings {
        seed,
        inputs,
        lag: 9,
        calm: false,
        sols: 1,
    }
}

fn frames(cfg: &Settings, branch: Authority) -> Vec<World> {
    run(cfg, branch, &foundation().unwrap()).unwrap().1
}

#[test]
fn fastest_rescue_can_cost_the_colony_its_water_supply() {
    let mut cfg = case(33, vec![(511, Strand(Kit))]);
    let f = frames(&cfg, Local);
    let decision = f[511].tour().rescue.assessment.as_ref().unwrap();
    assert_eq!(decision.rows[0].verdict, "Wait");
    assert_eq!(decision.rows[0].outage, 33);
    assert!(decision.rows.iter().skip(1).all(|r| r.cuts > 0));
    assert_eq!(f[674].tour().rescue.saved, 1);
    assert_eq!(f[674].tour().rescue.spent, 22);
    assert_eq!(f[1480].tour().lost, 33);
    assert_eq!(f[1480].colony.as_ref().unwrap().ration, 0);

    cfg.inputs
        .push((1, Order(Directive::Rescue(Policy::Rapid))));
    let rapid = frames(&cfg, Local);
    assert_eq!(
        rapid[511].tour().rescue.flight.unwrap().method,
        Method::Boost
    );
    assert_eq!(rapid[529].tour().rescue.saved, 1);
    assert_eq!(rapid[1480].tour().lost, 166);
    assert_eq!(rapid[1480].colony.as_ref().unwrap().ration, 4);
}

#[test]
fn a_second_breakdown_does_not_teleport_either_robot_or_rewrite_the_forecast() {
    let mut cfg = case(33, vec![(511, Strand(Kit))]);
    let original = frames(&cfg, Local);
    cfg.inputs.push((668, Strand(Ada)));
    cfg.sols = 2;
    let f = frames(&cfg, Local);
    assert_eq!(original[..668], f[..668]);
    let plan = f[643].tour().rescue.assessment.as_ref().unwrap();
    assert!(plan.rows.iter().any(|r| r.verdict == "Send" && r.eta == 32));
    let pair = f[667].tour().rescue.flight.unwrap();
    assert_eq!((pair.helper, pair.phase), (Ada, Stage::Coupled));
    for worker in [Kit, Ada] {
        assert_eq!(f[667].robot(worker).pos, f[668].robot(worker).pos);
        assert!(!f[668].robot(worker).online);
    }
    assert_eq!(f[668].tour().rescue.calls.len(), 2);
    assert_eq!(f[668].tour().rescue.flight.unwrap().helper, Dex);
    assert!(f[680].robot(Kit).online);
    assert!(!f[680].robot(Ada).online);
    assert_eq!(f[693].tour().rescue.saved, 2);
    assert_eq!(f[693].tour().rescue.lost, 196);
    assert_eq!(f[693].tour().rescue.spent, 43);
    for pair in f.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        for u in CREW {
            let (before, after) = (a.robot(u), b.robot(u));
            assert!((after.pos.offset..=CAPACITY).contains(&after.energy));
            if before.pos != after.pos {
                assert_eq!(before.load, after.load);
                assert_eq!(before.pos.offset.abs_diff(after.pos.offset), 1);
            }
        }
        if let Some(flight) = a.tour().rescue.flight.filter(|f| f.phase == Stage::Coupled) {
            if b.robot(flight.helper).online {
                let patient = flight.call.victim;
                assert_eq!(b.robot(patient).pos, b.robot(flight.helper).pos);
                assert_eq!(a.robot(patient).energy, b.robot(patient).energy);
                assert_eq!(
                    a.robot(flight.helper).energy,
                    b.robot(flight.helper).energy + 2
                );
            }
        }
    }
}

#[test]
fn a_field_restart_keeps_the_only_salvaged_panel_and_transfers_real_charge() {
    let cfg = case(
        2,
        vec![
            (1, Order(Directive::Salvage(Rule::Reuse))),
            (1, Service(Dex, false)),
            (800, Service(Dex, true)),
            (620, Strand(Kit)),
        ],
    );
    let f = frames(&cfg, Local);
    for w in &f[620..=628] {
        assert_eq!(w.robot(Kit).load, Cargo::Salvage);
        assert_eq!(w.robot(Kit).pos, f[619].robot(Kit).pos);
        assert_eq!(w.panels, 0);
    }
    for i in 625..=628 {
        assert_eq!(f[i].robot(Kit).energy, f[i - 1].robot(Kit).energy + 3);
        assert_eq!(f[i].robot(Sol).energy + 4, f[i - 1].robot(Sol).energy);
    }
    assert_eq!(f[628].tour().rescue.spent, 20);
    assert_eq!(f[635].panels, 1);
    assert!(!f[663].tour().down(Mine));
    assert_eq!(f[867].tour().recovery.phase, Phase::Restored);
    let earth = frames(&cfg, Earth);
    assert!(!earth[715].tour().rescue.calls[0].permit);
    assert_eq!(earth[716].tour().rescue.flight.unwrap().call.victim, Kit);
}

#[test]
fn clearances_are_specific_to_a_robot_and_an_incident() {
    let mut cfg = case(
        1,
        vec![
            (5, Strand(Kit)),
            (6, Service(Kit, true)),
            (7, Strand(Kit)),
            (7, Service(Ada, false)),
            (8, Strand(Ada)),
        ],
    );
    cfg.calm = true;
    let f = frames(&cfg, Earth);
    assert_eq!(f[23].tour().rescue.calls.len(), 1);
    assert!(!f[23].tour().rescue.calls[0].permit);
    assert!(f[25].tour().rescue.calls[0].permit);
    assert!(!f[1480].robot(Ada).online);
    assert_eq!(f[1480].tour().rescue.saved, 1);
    cfg.lag = 0;
    assert_eq!(frames(&cfg, Local), frames(&cfg, Earth));
}

#[test]
fn restoring_an_active_helper_does_not_detach_a_tow() {
    let cfg = case(69, vec![(331, Strand(Sol)), (348, Service(Kit, true))]);
    let f = frames(&cfg, Local);
    assert_eq!(f[347].tour().rescue.flight.unwrap().phase, Stage::Coupled);
    assert!(f[357].robot(Sol).online);
}

#[test]
fn one_extra_minute_of_lag_puts_a_recall_after_the_hitch() {
    let mut cfg = case(
        33,
        vec![
            (511, Strand(Kit)),
            (657, Order(Directive::Rescue(Policy::StandDown))),
        ],
    );
    cfg.lag = 8;
    let early = frames(&cfg, Local);
    assert!(early[664].tour().rescue.flight.is_some());
    assert!(early[665].tour().rescue.flight.is_none());
    assert!(!early[1480].robot(Kit).online);
    cfg.lag = 9;
    let late = frames(&cfg, Local);
    assert!(late[674].robot(Kit).online);
    assert_eq!(late[674].tour().rescue.policy, Policy::StandDown);
}

#[test]
fn stale_tow_results_and_new_risks_are_blocked_before_mutation() {
    let cfg = case(33, vec![(511, Strand(Kit))]);
    let start = foundation().unwrap();
    let (mut events, f) = run(&cfg, Local, &start).unwrap();
    let pull = f[665].dispatch(Ada);
    assert!(matches!(pull.action, Action::Aid(_)));
    let blocked = |mut w: World, expected| {
        let before = w.clone();
        let mut notes = vec![];
        let Block(channel, _) = w.work(pull, simulate(pull), &mut notes).unwrap_err();
        assert_eq!(channel, expected);
        assert_eq!(w, before);
        assert!(notes.is_empty());
    };
    blocked(f[666].clone(), Channel::Adapter);
    let mut w = f[665].clone();
    w.crew[Kit as usize].pos.offset -= 1;
    blocked(w, Channel::Mechanical);
    let mut w = f[665].clone();
    w.crew[Kit as usize].online = true;
    blocked(w, Channel::Risk);
    let mut w = f[665].clone();
    w.campaign.as_mut().unwrap().rescue.calls.clear();
    blocked(w, Channel::Policy);
    let mut w = f[657].clone();
    let charge = w.dispatch(Ada);
    assert!(matches!(charge.action, Action::Aid(_)));
    w.bank = 8;
    let before = w.clone();
    assert!(matches!(
        w.work(charge, simulate(charge), &mut vec![]),
        Err(Block(Channel::Risk, _))
    ));
    assert_eq!(w, before);
    events[665].results[0] = events[664].results[0];
    assert!(replay(&cfg, Local, &start, &events).is_err());
}

#[test]
fn no_early_review_from_an_expiring_order_and_no_future_calls_in_the_brief() {
    let mut cfg = case(33, vec![(511, Strand(Kit))]);
    let original = frames(&cfg, Local);
    cfg.inputs
        .push((513, Order(Directive::Rescue(Policy::Rapid))));
    let later = frames(&cfg, Local);
    for i in 511..=700 {
        assert_eq!(later[i].tour().rescue, original[i].tour().rescue);
    }
    let brief = |minute: &str| {
        execute(
            [
                "--sols",
                "1",
                "--seed",
                "33",
                "--at",
                "511:strand-kit",
                "--brief",
                minute,
            ]
            .map(str::to_string)
            .into(),
        )
        .unwrap()
    };
    assert!(!brief("570").contains("SOS"));
    assert!(brief("587").contains("Kit SOS"));
}

#[test]
fn no_one_can_dispatch_an_offline_or_loaded_rescuer() {
    let cfg = case(
        33,
        vec![
            (511, Strand(Kit)),
            (511, Service(Sol, false)),
            (511, Service(Dex, false)),
            (512, Strand(Ada)),
        ],
    );
    let f = frames(&cfg, Local);
    let assessment = f[511].tour().rescue.assessment.as_ref().unwrap();
    assert_eq!(assessment.rows.len(), 1);
    assert_eq!(f[511].robot(Ada).load, Cargo::Panel);
    assert_eq!(f[1480].tour().rescue.calls.len(), 2);
    assert_eq!(f[1480].tour().rescue.spent, 0);
}
