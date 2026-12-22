use super::*;
use crate::worker::{Action, Block};
use rescue::Method;
use Authority::{Earth, Local};
use Change::{Order, Service, Strand};
use Directive::Rescue as Route;
use Unit::{Ada, Dex, Kit, Sol};

fn meals(policy: Policy, training: u16) -> Settings {
    Settings {
        sols: 6,
        lag: 9,
        seed: 1,
        calm: false,
        inputs: vec![
            (1, Order(Route(policy))),
            (7201, Service(Ada, false)),
            (8144, Service(Ada, true)),
            (training, Order(Directive::Train)),
            (8183, Strand(Ada)),
        ],
    }
}

fn frames(cfg: &Settings, branch: Authority) -> Vec<World> {
    run(cfg, branch, &foundation().unwrap()).unwrap().1
}

#[test]
fn the_last_crate_makes_the_landing_only_if_dex_can_take_it_in_time() {
    let cfg = meals(Policy::Relay, 8147);
    let local = frames(&cfg, Local);
    let assessment = local[8183].tour().rescue.assessment.as_ref().unwrap();
    let send = assessment
        .rows
        .iter()
        .find(|r| r.verdict == "Send")
        .unwrap();
    assert_eq!(send.plan.unwrap().method, Method::Relay);
    assert_eq!(
        (send.delivery, send.back, send.energy, send.residents),
        (18, 40, 50, 10)
    );
    let tow = assessment
        .rows
        .iter()
        .find(|r| {
            r.plan
                .is_some_and(|f| f.method == Method::Tow && f.helper == Dex)
        })
        .unwrap();
    assert_eq!(
        (tow.delivery, tow.back, tow.energy, tow.residents),
        (38, 21, 28, 8)
    );
    let a = &local[8191];
    let b = &local[8192];
    assert_eq!(a.robot(Ada).pos, a.robot(Dex).pos);
    assert_eq!(a.robot(Ada).load, Cargo::Food);
    assert_eq!(b.robot(Ada).load, Cargo::Empty);
    assert_eq!(a.robot(Dex).energy, b.robot(Dex).energy + 1);
    assert_eq!(a.robot(Ada).energy, b.robot(Ada).energy);
    assert_eq!(b.robot(Dex).load, Cargo::Food);
    assert_eq!(local[8199].tour().larder, 1);
    assert_eq!(local[8200].tour().residents, 10);
    assert!(!local[8200].robot(Ada).online);
    assert_eq!(local[8222].tour().rescue.saved, 1);
    assert_eq!(local[8222].tour().rescue.spent, send.energy);
    for (cfg, branch) in [
        (cfg, Earth),
        (meals(Policy::Relay, 8148), Local),
        (meals(Policy::Triage, 8147), Local),
    ] {
        let f = frames(&cfg, branch);
        assert_eq!(f[8200].tour().residents, 8);
        assert_eq!(f[8200].tour().rescue.transfers, 0);
    }
}

#[test]
fn refusal_bad_location_and_changed_training_cannot_move_the_crate() {
    let cfg = meals(Policy::Relay, 8147);
    let start = foundation().unwrap();
    let (mut events, f) = run(&cfg, Local, &start).unwrap();
    let mut w = f[8191].clone();
    let pick = w.dispatch(Dex);
    assert_eq!(crate::job(pick.action), "Handoff");
    let blocked = |mut w: World, order, receipt, expected| {
        let before = w.clone();
        let mut notes = vec![];
        let Block(ch, _) = w.work(order, receipt, &mut notes).unwrap_err();
        assert_eq!(ch, expected);
        assert!(notes.is_empty());
        assert_eq!(before, w);
    };
    blocked(w.clone(), pick, Receipt::Refused(pick), Channel::Adapter);
    w.crew[Ada as usize].pos.offset -= 1;
    blocked(w, pick, simulate(pick), Channel::Mechanical);
    let mut w = f[8191].clone();
    w.campaign.as_mut().unwrap().training = None;
    blocked(w, pick, simulate(pick), Channel::Policy);
    let mut w = f[8199].clone();
    let drop = w.dispatch(Dex);
    assert!(matches!(drop.action, Action::Courier(_)));
    w.campaign.as_mut().unwrap().larder = 10;
    blocked(w, drop, simulate(drop), Channel::Mechanical);
    events[8191].results[Dex as usize] = events[8190].results[Dex as usize];
    assert!(replay(&cfg, Local, &start, &events).is_err());
}

#[test]
fn recall_stops_a_pickup_but_does_not_discard_a_sealed_load() {
    for (sent, delivered) in [(8183, 0), (8184, 1)] {
        let mut cfg = meals(Policy::Relay, 8147);
        cfg.inputs.push((sent, Order(Route(Policy::StandDown))));
        let f = frames(&cfg, Local);
        let r = &f[8200].tour().rescue;
        assert_eq!(
            (r.transfers, r.delivered, r.saved),
            (delivered, delivered, 0)
        );
        assert_eq!(f[8200].robot(Ada).load == Cargo::Food, delivered == 0);
        assert!(!f[8200].robot(Ada).online);
    }
}

#[test]
fn the_borrowed_panel_can_change_hands_twice_without_duplicating_refit_work() {
    let cfg = Settings {
        sols: 1,
        seed: 2,
        lag: 9,
        calm: false,
        inputs: vec![
            (1, Order(Route(Policy::Cargo))),
            (1, Order(Directive::Salvage(Rule::Reuse))),
            (1, Service(Dex, false)),
            (800, Service(Dex, true)),
            (620, Strand(Kit)),
            (632, Strand(Sol)),
            (632, Service(Kit, true)),
            (632, Strand(Ada)),
        ],
    };
    let f = frames(&cfg, Local);
    for w in &f[620..638] {
        assert_eq!(
            w.crew.iter().filter(|r| r.load == Cargo::Salvage).count(),
            1
        );
        assert_eq!(w.panels, 0);
    }
    assert_eq!(f[625].robot(Sol).load, Cargo::Salvage);
    assert_eq!(f[637].robot(Kit).load, Cargo::Salvage);
    assert_eq!(f[637].tour().recovery.progress, 2);
    assert_eq!(f[638].panels, 1);
    let end = f[1480].tour();
    assert_eq!(
        (
            end.rescue.transfers,
            end.rescue.delivered,
            end.recovery.taken,
            end.repairs
        ),
        (2, 1, 1, 1)
    );
}

#[test]
fn lab_restore_leaves_the_final_panel_committed_to_the_courier() {
    let mut cfg = meals(Policy::Cargo, 8147);
    cfg.sols = 7;
    cfg.inputs.truncate(1);
    cfg.inputs
        .extend([(6223, Strand(Ada)), (6225, Service(Ada, true))]);
    let f = frames(&cfg, Local);
    assert_eq!(f[6225].robot(Dex).load, Cargo::Panel);
    assert_eq!(f[6226].robot(Ada).load, Cargo::Empty);
    assert_eq!(f[6239].tour().rescue.delivered, 1);
    let end = f.last().unwrap().tour();
    assert_eq!((end.hungry, end.residents), (0, 12));
}

#[test]
fn a_parked_courier_cannot_block_an_unrelated_repair_crew() {
    let mut cfg = meals(Policy::Cargo, 1);
    cfg.inputs = vec![
        (1, Order(Route(Policy::Cargo))),
        (1, Order(Directive::Train)),
        (7224, Strand(Ada)),
        (7234, Service(Dex, false)),
        (7234, Service(Ada, true)),
        (7550, Service(Dex, true)),
        (7551, Strand(Sol)),
        (7551, Service(Kit, false)),
    ];
    let f = frames(&cfg, Local);
    assert!(f[7604].robot(Sol).online);
    assert_eq!(f[7604].robot(Dex).load, Cargo::Food);
    assert_eq!(f[8401].tour().rescue.delivered, 1);
}

#[test]
fn workshop_qualification_lets_kit_use_the_only_fuse_before_the_water_draw() {
    let mut cfg = Settings {
        sols: 2,
        seed: 4,
        lag: 9,
        calm: false,
        inputs: vec![
            (1, Order(Route(Policy::Relay))),
            (1450, Service(Dex, false)),
            (1685, Service(Sol, false)),
            (1785, Service(Sol, true)),
            (1785, Strand(Sol)),
        ],
    };
    let f = frames(&cfg, Local);
    assert_eq!(f[1789].robot(Kit).load, Cargo::Fuse);
    assert_eq!(f[1789].robot(Sol).load, Cargo::Empty);
    assert!(!f[1799].tour().down(Pump));
    assert!(!f[1799].robot(Sol).online);
    assert_eq!(f[1800].colony.as_ref().unwrap().ration, 0);
    cfg.inputs[0].1 = Order(Route(Policy::Triage));
    let tow = frames(&cfg, Local);
    assert_eq!(tow[1800].colony.as_ref().unwrap().ration, 1);
}

#[test]
fn an_instant_open_link_gives_both_crews_the_same_handoff_and_service_history() {
    let cfg = Settings {
        sols: 3,
        seed: 1,
        lag: 0,
        calm: true,
        inputs: vec![
            (1, Change::Wear),
            (1, Order(Directive::Drives(Care::Cover))),
            (1, Order(Route(Policy::Cargo))),
            (17, Strand(Dex)),
        ],
    };
    let start = foundation().unwrap();
    let [(events, local), (received, earth)] =
        [Local, Earth].map(|crew| run(&cfg, crew, &start).unwrap());
    let end = local.last().unwrap().tour();
    assert_eq!(end.rescue.delivered, 1);
    assert!(end.wear.completed > 0);
    assert!(events == received && local == earth);
}
