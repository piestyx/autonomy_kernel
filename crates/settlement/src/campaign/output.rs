use super::*;
use crate::worker::Action;
use std::fmt::Write;

fn input(value: &str) -> Result<(u16, Change), &'static str> {
    let (t, s) = value.split_once(':').ok_or("expected minute:command")?;
    let cmd = match s {
        "secure" => Change::Order(Directive::Build(Priority::Secure)),
        "grow" => Change::Order(Directive::Build(Priority::Grow)),
        "train" => Change::Order(Directive::Train),
        "standby" => Change::Order(Directive::Salvage(Rule::Standby)),
        "reuse" => Change::Order(Directive::Salvage(Rule::Reuse)),
        "protect" => Change::Order(Directive::Salvage(Rule::Protect)),
        "garden-only" => Change::Order(Directive::Salvage(Rule::GardenOnly)),
        "still-only" => Change::Order(Directive::Salvage(Rule::StillOnly)),
        "strand-ada" => Change::Strand(Unit::Ada),
        "strand-dex" => Change::Strand(Unit::Dex),
        "strand-kit" => Change::Strand(Unit::Kit),
        "strand-sol" => Change::Strand(Unit::Sol),
        "triage" => Change::Order(Directive::Rescue(Policy::Triage)),
        "rapid" => Change::Order(Directive::Rescue(Policy::Rapid)),
        "stand-down" => Change::Order(Directive::Rescue(Policy::StandDown)),
        "relay" => Change::Order(Directive::Rescue(Policy::Relay)),
        "cargo-first" => Change::Order(Directive::Rescue(Policy::Cargo)),
        "wear" => Change::Wear,
        "cover" => Change::Order(Directive::Drives(Care::Cover)),
        "prevent" => Change::Order(Directive::Drives(Care::Prevent)),
        "run-on" => Change::Order(Directive::Drives(Care::RunOn)),
        "guard" => Change::Order(Directive::Guard),
        "normal" => Change::Order(Directive::Normal),
        _ => match crate::parse_input(value)?.1 {
            Input::Echo => Change::Echo,
            Input::Service(u, online) => Change::Service(u, online),
            _ => return Err("invalid long run command"),
        },
    };
    Ok((t.parse().map_err(|_| "invalid minute")?, cmd))
}

#[derive(PartialEq)]
enum Output {
    Journal,
    Plans,
    Rescues,
    Dispatch,
    Frames,
    Trace,
    Brief(u16),
}

fn parse(args: Vec<String>) -> Result<(Settings, Output), &'static str> {
    let mut cfg = Settings {
        sols: 0,
        seed: 1,
        lag: 9,
        calm: false,
        inputs: vec![],
    };
    let mut mode = Output::Journal;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or("missing option value");
        match arg.as_str() {
            "--sols" => cfg.sols = value()?.parse().map_err(|_| "invalid sol count")?,
            "--seed" => cfg.seed = value()?.parse().map_err(|_| "expected unsigned seed")?,
            "--lag" => cfg.lag = value()?.parse().map_err(|_| "invalid link delay")?,
            "--at" => cfg.inputs.push(input(&value()?)?),
            "--calm" => cfg.calm = true,
            "--dispatch" if mode == Output::Journal => mode = Output::Dispatch,
            "--rescues" if mode == Output::Journal => mode = Output::Rescues,
            "--plans" if mode == Output::Journal => mode = Output::Plans,
            "--frames" if mode == Output::Journal => mode = Output::Frames,
            "--trace" if mode == Output::Journal => mode = Output::Trace,
            "--brief" if mode == Output::Journal => {
                mode = Output::Brief(value()?.parse().map_err(|_| "invalid briefing minute")?)
            }
            _ => return Err("unknown or conflicting campaign option"),
        }
    }
    if !(1..=14).contains(&cfg.sols) || cfg.lag > 20 {
        return Err("expected 1..14 sols and 0..20 minutes of lag");
    }
    if matches!(mode, Output::Brief(t) if t > cfg.sols * SOL) {
        return Err("briefing minute outside the run");
    }
    if cfg
        .inputs
        .iter()
        .any(|&(t, cmd)| t == 0 || t > cfg.sols * SOL || (t == 1 && cmd == Change::Echo))
    {
        return Err("timed commands must fall inside the run, echo needs a previous minute");
    }
    Ok((cfg, mode))
}

fn name(site: Option<Site>) -> String {
    site.map_or_else(|| "-".into(), |s| format!("{s:?}"))
}

fn faults(c: &Works) -> String {
    if c.faults.is_empty() {
        return "-".into();
    }
    c.faults
        .iter()
        .map(|f| format!("{:?}", f.site))
        .collect::<Vec<_>>()
        .join(",")
}

fn frame(out: &mut String, w: &World, previous: Option<&World>, event: Option<&Event>) {
    let c = w.tour();
    let pantry = w.colony.as_ref().unwrap();
    write!(out, "frame").unwrap();
    for n in [
        w.t,
        w.water,
        pantry.food + c.larder,
        w.bank,
        c.bank_limit(),
        w.ore,
        w.panels,
        w.feed,
        w.kiln,
        c.daylight as u16,
        c.dust,
        c.blackout as u16,
        c.link.seen,
        c.lost,
        c.repairs,
        pantry.ration,
        c.hungry,
        c.harvested,
        c.tank_limit(),
        c.repair().map_or(0, |f| f.work),
        c.residents,
        c.larder,
        c.guard as u16,
        c.hold,
    ] {
        write!(out, "\t{n}").unwrap();
    }
    write!(
        out,
        "\t{:?}\t{}\t{}\t{}",
        c.priority,
        faults(c),
        name(c.destination()),
        c.link.pending(c.blackout)
    )
    .unwrap();
    for u in CREW {
        let r = w.robot(u);
        let job = match w.job(u) {
            Action::Weld(_) => "Weld".into(),
            Action::Unbolt(_) => "Unbolt".into(),
            Action::Maintain(_) => "Repair".into(),
            Action::Start(_) => "Start".into(),
            a => crate::job(a),
        };
        write!(
            out,
            "\t{:?}:{}:{:?}:{}:{}:{job}",
            r.pos.road, r.pos.offset, r.load, r.energy, r.online as u8
        )
        .unwrap();
    }
    out.push('\n');
    for (i, lot) in c.lots.iter().enumerate() {
        if previous.is_some_and(|p| p.tour().lots[i] == *lot) {
            continue;
        }
        let stage = if lot.online {
            3
        } else if lot.built == COST[i] {
            2
        } else {
            u8::from(lot.built > 0)
        };
        writeln!(
            out,
            "site\t{:?}\t{stage}\t{}\t{}\t{}\t{}",
            SITES[i], lot.built, COST[i], lot.stock, lot.weld
        )
        .unwrap();
    }
    if let Some(done) = c.training {
        writeln!(out, "training\t{done}\t{TRAINING}").unwrap();
    }
    let r = &c.recovery;
    if r != &Recovery::default() {
        writeln!(
            out,
            "recovery\t{:?}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.rule,
            name(r.donor),
            r.phase,
            r.progress,
            r.need(),
            r.since,
            r.taken,
            r.missing,
            r.removed
        )
        .unwrap();
    }
    let rescue = &c.rescue;
    if rescue.saved > 0 || rescue.lost > 0 || rescue.policy != Policy::Triage {
        write!(
            out,
            "sos\t{:?}\t{}\t{}\t{}",
            rescue.policy, rescue.saved, rescue.spent, rescue.lost
        )
        .unwrap();
        for call in &rescue.calls {
            write!(
                out,
                "\t{:?}:{}:{}",
                call.victim, call.since, call.permit as u8
            )
            .unwrap();
        }
        out.push('\n');
    }
    let wear = &c.wear;
    if wear.active || wear.care != Care::RunOn {
        writeln!(
            out,
            "wear\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            wear.active as u8,
            wear.care.key(),
            wear::DUE,
            wear::LIMIT,
            wear::SERVICE,
            wear.completed,
            wear.failures,
            wear.spent,
            wear.bay
                .map_or_else(|| "-".to_string(), |u| format!("{u:?}")),
            wear.progress,
            wear.used[0],
            wear.used[1],
            wear.used[2],
            wear.used[3],
            c.reserve(w.t)
        )
        .unwrap();
    }
    if rescue.transfers > 0 {
        writeln!(out, "loads\t{}\t{}", rescue.transfers, rescue.delivered).unwrap();
    }
    if let Some(load) = rescue.freight {
        writeln!(
            out,
            "freight\t{:?}\t{:?}\t{:?}\t{:?}\t{}",
            load.source,
            load.carrier,
            load.load,
            w.consignment(load.load).0,
            load.since
        )
        .unwrap();
    }
    if let Some(f) = rescue.flight {
        writeln!(
            out,
            "sortie\t{:?}\t{:?}\t{:?}\t{:?}\t{}",
            f.helper, f.call.victim, f.method, f.phase, f.work
        )
        .unwrap();
    }
    if let Some(a) = &rescue.assessment {
        writeln!(out, "assessment\t{}", a.reason).unwrap();
        for r in &a.rows {
            let label = r.plan.map_or_else(
                || "-\t-\tWait".into(),
                |f| format!("{:?}\t{:?}\t{:?}", f.helper, f.call.victim, f.method),
            );
            writeln!(
                out,
                "proposal\t{label}\t{}\t{}\t{}\t{}\t{}\t{}\t{}{}",
                r.eta,
                r.energy,
                r.cuts,
                r.missed,
                r.outage,
                r.residents,
                r.verdict,
                if matches!(rescue.policy, Policy::Relay | Policy::Cargo) {
                    format!("\t{}\t{}\t{}", r.delivery, r.fitted, r.back)
                } else {
                    String::new()
                }
            )
            .unwrap();
        }
    }
    if let Some(e) = event {
        for (channel, text) in &e.notes {
            writeln!(out, "note\t{channel:?}\t{text}").unwrap();
        }
    }
}

fn forecast(out: &mut String, w: &World) {
    let Some(a) = &w.tour().rescue.assessment else {
        return;
    };
    let assumption = if w.tour().wear.active {
        "drive wear continues, no outside changes"
    } else {
        "no new incidents or orders"
    };
    writeln!(
        out,
        "  Forecast T{} · next 160 min, steady dust, {assumption} · {}",
        w.t, a.reason
    )
    .unwrap();
    for row in &a.rows {
        let plan = row.plan.map_or_else(
            || "No dispatch".to_owned(),
            |f| {
                let eta = if row.eta > 0 {
                    format!("{} min", row.eta)
                } else {
                    "beyond forecast".into()
                };
                if f.method == rescue::Method::Relay {
                    let back = if row.back > 0 {
                        format!("{} min", row.back)
                    } else {
                        "beyond forecast".into()
                    };
                    format!(
                        "{:?} takes cargo from {:?} (delivery {eta}, robot back {back})",
                        f.helper, f.call.victim
                    )
                } else if matches!(w.tour().rescue.policy, Policy::Relay | Policy::Cargo)
                    && row.delivery > 0
                {
                    format!(
                        "{:?} to {:?} by {:?} ({eta}, delivery {} min)",
                        f.helper, f.call.victim, f.method, row.delivery
                    )
                } else {
                    format!(
                        "{:?} to {:?} by {:?} ({eta})",
                        f.helper, f.call.victim, f.method
                    )
                }
            },
        );
        writeln!(
            out,
            "    {plan} · power {} · cuts {} · missed {} · outage {} · residents {} · {}",
            row.energy, row.cuts, row.missed, row.outage, row.residents, row.verdict
        )
        .unwrap();
    }
}

fn journal(out: &mut String, frames: &[World], events: &[Event], trace: bool) {
    for (day, sol) in events.chunks_exact(SOL as usize).enumerate() {
        let start = &frames[day * SOL as usize];
        let end = &frames[(day + 1) * SOL as usize];
        let a = start.tour();
        let b = end.tour();
        let fitted = |c: &Works| c.lots.iter().map(|l| l.built).sum::<u16>() + c.recovery.removed;
        let installed = fitted(b) - fitted(a);
        let ration = |w: &World| w.colony.as_ref().unwrap().ration;
        writeln!(out,
            "Sol {} · panels fitted {} · food grown {} · {} min offline · repairs {} · water cuts {} · missed meals {}",
            day + 1, installed, b.harvested - a.harvested, b.lost - a.lost,
            b.repairs - a.repairs, ration(end) - ration(start), b.hungry - a.hungry
        ).unwrap();
        if b.recovery.taken != a.recovery.taken || b.recovery.missing != a.recovery.missing {
            let r = &b.recovery;
            writeln!(
                out,
                "  Salvage · panels removed {} · {} min missing this sol · {} {:?}",
                r.taken - a.recovery.taken,
                r.missing - a.recovery.missing,
                name(r.donor),
                r.phase
            )
            .unwrap();
        }
        if b.rescue.lost > a.rescue.lost {
            writeln!(
                out,
                "  Rescue · {} saved · {} unresolved · {} robot min lost · {} pack charge spent",
                b.rescue.saved - a.rescue.saved,
                b.rescue.calls.len(),
                b.rescue.lost - a.rescue.lost,
                b.rescue.spent - a.rescue.spent
            )
            .unwrap();
        }
        if b.rescue.transfers > a.rescue.transfers || b.rescue.delivered > a.rescue.delivered {
            writeln!(
                out,
                "  Cargo · {} transfers · {} loads delivered",
                b.rescue.transfers - a.rescue.transfers,
                b.rescue.delivered - a.rescue.delivered
            )
            .unwrap();
        }
        if b.wear.active {
            writeln!(
                out,
                "  Drives · {} serviced · {} failures · {} service power",
                b.wear.completed - a.wear.completed,
                b.wear.failures - a.wear.failures,
                b.wear.spent - a.wear.spent
            )
            .unwrap();
        }
        for e in sol {
            if trace {
                forecast(out, &frames[usize::from(e.t)]);
            }
            for (ch, msg) in &e.notes {
                if trace
                    || matches!(
                        ch,
                        Channel::Gate
                            | Channel::Local
                            | Channel::Mars
                            | Channel::Risk
                            | Channel::Grid
                            | Channel::Policy
                            | Channel::Lab
                            | Channel::Link
                    )
                {
                    writeln!(out, "  T{:05} {ch:?}   {msg}", e.t).unwrap();
                }
            }
        }
        writeln!(
            out,
            "  Water {} · food {} · ore {} · next {} · fault {}",
            end.water,
            end.colony.as_ref().unwrap().food + b.larder,
            end.ore,
            name(b.destination()),
            faults(b)
        )
        .unwrap();
    }
}

// Give the adviser just the samples delivered so far, our outbound orders
// and messages actually received on Earth. No seed or final fingerprint.
fn brief(lag: u16, samples: &[World], history: &[Event]) -> String {
    let sample = samples.last().unwrap();
    let t = history.len();
    let c = sample.tour();
    let pantry = sample.colony.as_ref().unwrap();
    let mut out = format!(
        "HQ T{t} · Earth control · {} min one way · last sample T{} ({} min old)\n",
        lag,
        sample.t,
        t - usize::from(sample.t)
    );
    writeln!(
        out,
        "Support {} residents and open six sites. Two can land at minute 800 each sol, up to 12.",
        c.residents
    )
    .unwrap();
    writeln!(
        out,
        "Sol {} · minute {} of {SOL} · dusk after {DAY} · dust {}",
        sample.t.saturating_sub(1) / SOL + 1,
        sample.t - sample.t.saturating_sub(1) / SOL * SOL,
        c.dust
    )
    .unwrap();
    writeln!(
        out,
        "Water {} ({} protected) · food {} at garden, {} at quarters · power {}/{} · panels {}",
        sample.water,
        FLOOR,
        pantry.food,
        c.larder,
        sample.bank,
        c.bank_limit(),
        sample.panels
    )
    .unwrap();
    writeln!(out, "Plan {:?} · guard {} · next {} · sites open {}/6 · faults {} · water cuts {} · missed meals {}",
        c.priority, if c.guard {"on"} else {"off"}, name(c.destination()),
        c.lots.iter().filter(|l| l.online).count(), faults(c), pantry.ration, c.hungry).unwrap();
    if let Some(done) = c.training {
        writeln!(out, "Dex · food delivery training {done}/{TRAINING}").unwrap();
    } else if !sample.robot(Unit::Ada).online {
        out.push_str("train · equip Dex to cover food deliveries at the workshop for one panel\n");
    }
    if c.recovery != Recovery::default() || c.down(Mine) {
        let r = &c.recovery;
        writeln!(
            out,
            "Drill salvage · {} · {} {:?} · {} min missing",
            r.rule.label(),
            name(r.donor),
            r.phase,
            r.missing
        )
        .unwrap();
        out.push_str("  reuse · prefer unfinished work    standby · wait for Dex before pausing production\n  garden-only / still-only · restrict donor    protect · stop new cuts\n");
    }
    if c.wear.active {
        writeln!(
            out,
            "Drive wear · service at {} · failure at {} · {} serviced · {} failed · {}",
            wear::DUE,
            wear::LIMIT,
            c.wear.completed,
            c.wear.failures,
            c.wear.care.key()
        )
        .unwrap();
        for u in CREW {
            writeln!(out, "  {u:?} · {} wear", c.wear.used[u as usize]).unwrap();
        }
        if let Some(unit) = c.wear.bay {
            writeln!(
                out,
                "  Bay · {unit:?} · {}/{} min",
                c.wear.progress,
                wear::SERVICE
            )
            .unwrap();
        }
        writeln!(
            out,
            "  Routine charging and kiln leave {} power",
            c.reserve(sample.t)
        )
        .unwrap();
        out.push_str("  prevent · service worn drives    cover · also reserve pump power    run-on · finish current service only\n");
    }
    if let Some(load) = c.rescue.freight {
        writeln!(
            out,
            "  {:?} carrying {:?} from {:?} to {:?} since T{}",
            load.carrier,
            load.load,
            load.source,
            sample.consignment(load.load).0,
            load.since
        )
        .unwrap();
    }
    if c.rescue.lost > 0 || c.rescue.policy != Policy::Triage {
        writeln!(
            out,
            "Rescue · {} · {} saved · {} pack charge spent",
            c.rescue.policy.label(),
            c.rescue.saved,
            c.rescue.spent
        )
        .unwrap();
        for call in &c.rescue.calls {
            writeln!(
                out,
                "  {:?} SOS since T{} · clearance {}",
                call.victim, call.since, call.permit
            )
            .unwrap();
        }
        if let Some(f) = c.rescue.flight {
            writeln!(
                out,
                "  {:?} assisting {:?} · {:?} · {:?}",
                f.helper, f.call.victim, f.method, f.phase
            )
            .unwrap();
        }
        if let Some(w) = samples
            .iter()
            .rev()
            .find(|w| w.tour().rescue.assessment.is_some())
        {
            forecast(&mut out, w);
        }
        if matches!(c.rescue.policy, Policy::Relay | Policy::Cargo) || c.rescue.transfers > 0 {
            writeln!(
                out,
                "  {} transfers · {} loads delivered",
                c.rescue.transfers, c.rescue.delivered
            )
            .unwrap();
            out.push_str(
                "  relay · compare transfer with rescue    cargo-first · take a safe load first\n",
            );
        }
        out.push_str("  triage · protect supplies and repairs    rapid · fastest rescue    stand-down · no new trips\n");
    }
    for u in CREW {
        let r = sample.robot(u);
        writeln!(
            out,
            "  {u:?} · {} · {:?} · {} power",
            crate::job(sample.job(u)),
            r.load,
            r.energy
        )
        .unwrap();
    }
    let recent: Vec<_> = history
        .iter()
        .rev()
        .flat_map(|e| {
            e.notes
                .iter()
                .rev()
                .filter_map(move |(ch, msg)| (*ch == Channel::Earth).then_some((e.t, msg)))
        })
        .take(3)
        .collect();
    for (minute, msg) in recent.into_iter().rev() {
        writeln!(out, "Received T{minute} · {msg}").unwrap();
    }
    for e in history.iter().skip(usize::from(sample.t)) {
        for input in &e.inputs {
            if let Change::Order(p) = input {
                writeln!(out, "Sent since sample · T{} {}", e.t, p.label()).unwrap();
            }
        }
    }
    out.push_str("Wait or send an order. Orders expire after 60 min.\n  secure · stores first    grow · nursery first    guard · protect night water    normal · cancel guard\n");
    out
}

pub fn execute(args: Vec<String>) -> Result<String, &'static str> {
    let (cfg, mode) = parse(args)?;
    let start = foundation()?;
    let mut out = String::new();
    if mode == Output::Dispatch {
        return plans::dispatch(&cfg, &start);
    }
    if mode == Output::Rescues {
        return plans::rescues(&cfg, &start);
    }
    if mode == Output::Plans {
        return plans::compare(&cfg, &start);
    }
    if let Output::Brief(t) = mode {
        let (events, frames) = run(&cfg, Authority::Earth, &start)?;
        let seen = frames[usize::from(t)].tour().link.seen;
        return Ok(brief(
            cfg.lag,
            &frames[..=usize::from(seen)],
            &events[..usize::from(t)],
        ));
    }
    let view = mode == Output::Frames;
    if view {
        writeln!(out, "tour\t{SOL}\t{}\t{CAPACITY}\t{FLOOR}", cfg.sols).unwrap();
        for site in [Mine, Pump, Relay, Garden, Still, Solar, Hab]
            .into_iter()
            .chain(SITES)
        {
            writeln!(out, "road\t{site:?}\t{}", site.distance()).unwrap();
        }
    } else {
        writeln!(
            out,
            "Kestrel Basin · {} {} of {SOL} min · seed {} · {} min one way",
            cfg.sols,
            if cfg.sols == 1 { "sol" } else { "sols" },
            cfg.seed,
            cfg.lag
        )
        .unwrap();
    }
    for branch in [Authority::Local, Authority::Earth] {
        let (events, frames) = run(&cfg, branch, &start)?;
        let mut stream = format!("branch\t{branch:?}\n");
        for (i, w) in frames.iter().enumerate() {
            let prev = i.checked_sub(1);
            frame(
                &mut stream,
                w,
                prev.map(|n| &frames[n]),
                prev.map(|n| &events[n]),
            );
        }
        let fp = autonomy_core::fingerprint_lines(&stream);
        if view {
            out.push_str(&stream);
            writeln!(out, "verified\t{fp}").unwrap();
        } else {
            let w = frames.last().unwrap();
            let c = w.tour();
            let pantry = w.colony.as_ref().unwrap();
            writeln!(out,
                "\n{branch:?} · sites={}/6 residents={} food={} water={} repairs={} outage={} cuts={} missed={} replay=ok {fp}",
                c.lots.iter().filter(|l| l.online).count(), c.residents, pantry.food + c.larder,
                w.water, c.repairs, c.lost, pantry.ration, c.hungry
            ).unwrap();
            journal(&mut out, &frames, &events, mode == Output::Trace);
        }
    }
    Ok(out)
}
