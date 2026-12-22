//! Rehearse standing orders at handover. The crews never see this table.
use super::*;
use std::fmt::Write;
use Directive::{Salvage, Train};

const PLANS: [(&str, &[Directive]); 7] = [
    ("protect", &[]),
    ("reuse", &[Salvage(Rule::Reuse)]),
    ("standby", &[Salvage(Rule::Standby)]),
    ("garden-only", &[Salvage(Rule::GardenOnly)]),
    ("still-only", &[Salvage(Rule::StillOnly)]),
    ("train", &[Train]),
    ("reuse+train", &[Salvage(Rule::Reuse), Train]),
];

pub(super) fn compare(cfg: &Settings, start: &World) -> Result<String, &'static str> {
    let mut table = String::from(
        "plan\tcrew\tdonor\trestored\tpanels\tresidents\tfood\twater\toutage\tcuts\tmissed\n",
    );
    let mut trial = cfg.clone();
    trial
        .inputs
        .retain(|input| !matches!(input, (1, Change::Order(Salvage(_) | Train))));
    let retained = trial.inputs.len();
    for (plan, orders) in PLANS {
        trial.inputs.truncate(retained);
        trial
            .inputs
            .extend(orders.iter().map(|&order| (1, Change::Order(order))));
        for crew in [Authority::Local, Authority::Earth] {
            let (_, frames) = run(&trial, crew, start)?;
            // Kit can change destination before the first panel actually comes off.
            let donor = frames
                .iter()
                .map(|w| &w.tour().recovery)
                .find(|r| r.taken > 0)
                .and_then(|r| r.donor)
                .map_or_else(|| "-".to_owned(), |site| format!("{site:?}"));
            let restored = frames
                .iter()
                .find(|w| w.tour().recovery.phase == Phase::Restored)
                .map_or_else(|| "-".to_owned(), |w| w.t.to_string());
            let end = frames.last().unwrap();
            let c = end.tour();
            let pantry = end.colony.as_ref().unwrap();
            let panels: u16 = c.lots.iter().map(|lot| lot.built).sum();
            writeln!(
                table,
                "{plan}\t{crew:?}\t{donor}\t{restored}\t{panels}\t{}\t{}\t{}\t{}\t{}\t{}",
                c.residents,
                pantry.food + c.larder,
                end.water,
                c.lost,
                pantry.ration,
                c.hungry
            )
            .unwrap();
        }
    }
    Ok(table)
}

#[test]
fn rehearsal_only_replaces_first_minute_recovery_orders() {
    let start = foundation().unwrap();
    let mut cfg = Settings {
        seed: 2,
        sols: 1,
        lag: 9,
        calm: false,
        inputs: vec![
            (1, Change::Service(Unit::Dex, false)),
            (1, Change::Order(Salvage(Rule::StillOnly))),
            (800, Change::Service(Unit::Dex, true)),
        ],
    };
    let table = compare(&cfg, &start).unwrap();
    assert_eq!(table.lines().count(), 15);
    assert!(table.contains("protect\tLocal\t-\t-\t0\t"));
    assert!(table.contains("reuse\tEarth\tGarden\t867\t"));
    assert!(table.contains("still-only\tLocal\tStill\t882\t"));

    cfg.inputs.push((2, Change::Order(Salvage(Rule::Protect))));
    let cancelled = compare(&cfg, &start).unwrap();
    assert!(cancelled
        .lines()
        .skip(1)
        .all(|row| row.contains("\t-\t-\t0\t")));
}
