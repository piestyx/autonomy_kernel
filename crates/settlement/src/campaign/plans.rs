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

const TOTALS: &str = "panels\tresidents\tfood\twater\toutage\tcuts\tmissed";

fn append_totals(table: &mut String, end: &World) {
    let c = end.tour();
    let pantry = end.colony.as_ref().unwrap();
    let panels: u16 = c.lots.iter().map(|lot| lot.built).sum();
    writeln!(
        table,
        "\t{panels}\t{}\t{}\t{}\t{}\t{}\t{}",
        c.residents,
        pantry.food + c.larder,
        end.water,
        c.lost,
        pantry.ration,
        c.hungry
    )
    .unwrap();
}

pub(super) fn compare(cfg: &Settings, start: &World) -> Result<String, &'static str> {
    let mut table = format!("plan\tcrew\tdonor\trestored\t{TOTALS}\n");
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
            write!(table, "{plan}\t{crew:?}\t{donor}\t{restored}").unwrap();
            append_totals(&mut table, frames.last().unwrap());
        }
    }
    Ok(table)
}

// The orders still have to reach Mars. Replay the full schedule, including
// later changes of policy, for each crew and each opening order.
pub(super) fn rescues(cfg: &Settings, start: &World) -> Result<String, &'static str> {
    let mut table = format!("policy\tcrew\tsaved\topen\tlost\tspent\t{TOTALS}\n");
    let mut trial = cfg.clone();
    trial
        .inputs
        .retain(|input| !matches!(input, (1, Change::Order(Directive::Rescue(_)))));
    for (name, policy) in [
        ("stand-down", Policy::StandDown),
        ("triage", Policy::Triage),
        ("rapid", Policy::Rapid),
    ] {
        trial
            .inputs
            .push((1, Change::Order(Directive::Rescue(policy))));
        for crew in [Authority::Local, Authority::Earth] {
            let (_, frames) = run(&trial, crew, start)?;
            let end = frames.last().unwrap();
            let r = &end.tour().rescue;
            write!(
                table,
                "{name}\t{crew:?}\t{}\t{}\t{}\t{}",
                r.saved,
                r.calls.len(),
                r.lost,
                r.spent
            )
            .unwrap();
            append_totals(&mut table, end);
        }
        trial.inputs.pop();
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

#[test]
fn rescue_trials_keep_breakdowns_and_later_orders() {
    let start = foundation().unwrap();
    let stand_down = Change::Order(Directive::Rescue(Policy::StandDown));
    let mut cfg = Settings {
        seed: 2,
        sols: 1,
        lag: 9,
        calm: false,
        inputs: vec![
            (1, stand_down),
            (1, Change::Order(Salvage(Rule::Reuse))),
            (1, Change::Service(Unit::Dex, false)),
            (620, Change::Strand(Unit::Kit)),
            (800, Change::Service(Unit::Dex, true)),
        ],
    };
    let table = rescues(&cfg, &start).unwrap();
    assert_eq!(table.lines().count(), 7);
    assert!(table.contains("stand-down\tLocal\t0\t1\t"));
    // Kit had already removed a garden panel when the drive failed.
    assert!(table
        .lines()
        .nth(1)
        .unwrap()
        .ends_with("\t10\t143\t885\t0\t0"));
    assert!(table.contains("triage\tLocal\t1\t0\t"));
    assert!(table.contains("rapid\tEarth\t1\t0\t"));

    cfg.inputs.push((20, stand_down));
    let recalled = rescues(&cfg, &start).unwrap();
    for row in recalled.lines().skip(1) {
        let columns: Vec<_> = row.split('\t').collect();
        assert_eq!(columns[2..4], ["0", "1"]);
        assert_eq!(columns[10..], ["885", "0", "0"]);
    }
}

// Repeat the operator's inputs, including scheduled failures and later orders.
// Physical wear is identical at the start. Trips made by each crew determine
// when their drives actually fail. Never impose another crew's breakdowns.
pub(super) fn dispatch(cfg: &Settings, start: &World) -> Result<String, &'static str> {
    let mut out = format!("policy\tcare\tcrew\tsaved\topen\tlost\tspent\ttransfers\tdelivered\tservices\tfailures\tservice_power\t{TOTALS}\n");
    let wear = cfg.inputs.iter().any(|(_, c)| *c == Change::Wear);
    let mut trial = cfg.clone();
    trial.inputs.retain(|input| match input {
        (1, Change::Order(Directive::Rescue(_))) => false,
        (1, Change::Order(Directive::Drives(_))) => !wear,
        _ => true,
    });
    let saved = trial.inputs.len();
    let modes = if wear {
        &[Care::RunOn, Care::Prevent, Care::Cover][..]
    } else {
        &[Care::RunOn][..]
    };
    for (name, policy) in [
        ("triage", Policy::Triage),
        ("relay", Policy::Relay),
        ("cargo-first", Policy::Cargo),
    ] {
        for &mode in modes {
            trial.inputs.truncate(saved);
            trial
                .inputs
                .push((1, Change::Order(Directive::Rescue(policy))));
            let care = if wear {
                trial
                    .inputs
                    .push((1, Change::Order(Directive::Drives(mode))));
                mode.key()
            } else {
                "off"
            };
            for branch in [Authority::Local, Authority::Earth] {
                let (_, frames) = run(&trial, branch, start)?;
                let end = frames.last().unwrap();
                let c = end.tour();
                let r = &c.rescue;
                append_dispatch(&mut out, name, care, branch, r, &c.wear);
                append_totals(&mut out, end);
            }
        }
    }
    Ok(out)
}

fn append_dispatch(
    out: &mut String,
    name: &str,
    care: &str,
    branch: Authority,
    r: &Rescue,
    wear: &Wear,
) {
    write!(
        out,
        "{name}\t{care}\t{branch:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        r.saved,
        r.calls.len(),
        r.lost,
        r.spent,
        r.transfers,
        r.delivered,
        wear.completed,
        wear.failures,
        wear.spent
    )
    .unwrap();
}
