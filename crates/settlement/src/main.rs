mod campaign;
mod colony;
#[cfg(test)]
mod colony_checks;
#[cfg(test)]
mod comparison;
mod control;
#[cfg(test)]
mod invariants;
mod kernel;
mod rehearsal;
mod worker;
mod world;

use autonomy_core::fingerprint_lines;
use colony::{Plan, Shift, CLOSE, FLOOR, HARVEST, SEAM};
use control::{Authority, Message};
use kernel::{run, Run};
use std::fmt::Write;
use worker::Action;
use world::*;

const HELP: &str = "settlement --sols 1..14 [--seed N] [--calm] [--lag 0..20] [--trace | --frames | --brief MINUTE | --plans | --rescues | --dispatch]
           [--at MINUTE:grow|secure|guard|normal|reuse|standby|garden-only|still-only|protect|train|echo|+worker|-worker]...
           [--at MINUTE:strand-ada|strand-dex|strand-kit|strand-sol|triage|rapid|stand-down|relay|cargo-first]...
           [--at MINUTE:wear|prevent|cover|run-on]...
settlement [--trace | --frames | --sweep] [--lag 0..20] [--fault 1..152|off]
           [--reserve 0..48] [--repair 1..32] [--at MINUTE:COMMAND]...
           [--colony [--rehearse | --brief 152..392] [--freeze 153..392|off] [--silence 0..120] [--no-adviser]]
Colony: --at 160:still/0/190 sends a Still-first plan for revision 0, valid through T190.
Use garden or still, +/-worker or echo. Landing settings are fixed in this mode.
Commands: water, shelter (delayed HQ), or +/-ada, +/-dex, +/-kit, +/-sol, echo (experiment)
Example: cargo run -q -p settlement -- --trace --lag 3 --at 4:-sol --at 14:+sol";

fn parse_input(value: &str) -> Result<(u16, Input), &'static str> {
    let (time, cmd) = value.split_once(':').ok_or("expected minute:command")?;
    let input = match cmd {
        "echo" => Input::Echo,
        _ if cmd.contains('/') => {
            let mut fields = cmd.split('/');
            let first = match fields.next() {
                Some("garden") => Site::Garden,
                Some("still") => Site::Still,
                _ => return Err("expected garden or still"),
            };
            let mut number = || {
                fields
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("expected project/revision/expiry")
            };
            let plan = Plan {
                first,
                revision: number()?,
                until: number()?,
            };
            if fields.next().is_some() {
                return Err("extra plan fields");
            }
            Input::Plan(plan)
        }
        "water" => Input::Send(Priority::Water),
        "shelter" => Input::Send(Priority::Shelter),
        _ => {
            let online = cmd.starts_with('+');
            let unit = match cmd.strip_prefix(['-', '+']) {
                Some("ada") => Unit::Ada,
                Some("dex") => Unit::Dex,
                Some("kit") => Unit::Kit,
                Some("sol") => Unit::Sol,
                _ => return Err("unknown input"),
            };
            Input::Service(unit, online)
        }
    };
    Ok((time.parse().map_err(|_| "invalid minute")?, input))
}

fn minute(t: Option<u16>) -> String {
    t.map_or("-".into(), |n| n.to_string())
}

fn job(action: Action) -> String {
    match action {
        Action::Courier(job) => job.label(),
        Action::ServiceDrive => "Service".into(),
        Action::Aid(aid) => aid.label().into(),
        Action::Wait(s) => s.into(),
        Action::Travel(s) => format!("To {s:?}"),
        Action::TopUp(target) => format!("Charge to {target}"),
        Action::Drop(s) => format!("Drop {s:?}"),
        Action::Weld(s) => format!("Weld {s:?}"),
        Action::Start(s) => format!("Start {s:?}"),
        Action::Connect(s) => format!("Power {s:?}"),
        _ => format!("{action:?}"),
    }
}

// A transient tab-separated stream for the viewer. All fields originate in
// typed kernel values or fixed labels. Headers carry limits and route lengths.
fn frames(run: &Run, branch: Authority) -> String {
    let mut text = String::new();
    writeln!(text, "branch\t{branch:?}").unwrap();
    for w in &run.frames {
        let cell = w.cell_at.map_or("Ada".into(), |s| format!("{s:?}"));
        let mail = w
            .mail
            .iter()
            .filter_map(|p| {
                let name = match p.message {
                    Message::Divert => "Divert",
                    Message::Recall => "Recall",
                    Message::Alarm(_) => "Alarm",
                    Message::Set(Priority::Water) => "Water",
                    Message::Set(Priority::Shelter) => "Shelter",
                    Message::Report(_) => return None,
                };
                Some(format!("{name} T{}", p.due))
            })
            .collect::<Vec<_>>()
            .join("  ");
        let values = [
            w.t,
            w.water,
            w.reserve,
            w.charge,
            w.bank,
            w.ore,
            w.drill,
            w.feed,
            w.kiln,
            w.panels,
            w.stage,
            w.weld,
            w.repair_left,
            w.purge,
            w.dry,
            w.vented,
            u16::from(w.broken),
            u16::from(w.divert),
        ];
        write!(text, "frame").unwrap();
        for n in values {
            write!(text, "\t{n}").unwrap();
        }
        writeln!(
            text,
            "\t{cell}\t{}\t{:?}\t{}\t{}\t{}\t{mail}",
            w.power(),
            w.priority,
            minute(w.trip),
            minute(w.hab_open),
            match w.landed {
                None => "Pending",
                Some(true) => "Cleared",
                Some(false) => "Missed",
            }
        )
        .unwrap();
        if let Some(c) = &w.colony {
            write!(
                text,
                "shift\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}",
                c.food,
                c.ration,
                u8::from(c.frozen),
                u8::from(c.blackout),
                c.revision,
                c.known_revision,
                c.seen,
                c.first,
                c.transit()
            )
            .unwrap();
            for site in [c.garden, c.still] {
                write!(
                    text,
                    "\t{}\t{}\t{}\t{}",
                    site.stage,
                    site.stock,
                    site.weld,
                    u8::from(site.active)
                )
                .unwrap();
            }
            writeln!(text).unwrap();
        }
        for u in CREW {
            let r = w.robot(u);
            writeln!(
                text,
                "unit\t{u:?}\t{:?}\t{}\t{:?}\t{}\t{}\t{}",
                r.pos.road,
                r.pos.offset,
                r.load,
                r.energy,
                u8::from(r.online),
                job(w.job(u))
            )
            .unwrap();
        }
        if w.t > 0 {
            for (channel, msg) in &run.events[w.t as usize - 1].notes {
                writeln!(text, "note\t{channel:?}\t{msg}").unwrap();
            }
        }
    }
    text
}

/// A copyable observation for an offline adviser. Only the radio cursor is
/// read from the current frame. Do not include the lab schedule or forecast.
fn brief(run: &Run, time: u16, lag: u16) -> String {
    let seen = run.frames[time as usize].colony.as_ref().unwrap().seen;
    let w = &run.frames[seen as usize];
    let c = w.colony.as_ref().unwrap();
    let mut text=format!("Earth T{time} · last Mars sample T{seen} · age {} min · one-way delay {lag} min when connected.\n", time-seen);
    writeln!(text,"By T{CLOSE}: commission both sites, store {HARVEST} food and avoid rationing. Protect {FLOOR} water.").unwrap();
    writeln!(
        text,
        "Pump {} · water {} · food {} · rationed {} min · power {}.",
        if c.frozen { "frozen" } else { "online" },
        w.water,
        c.food,
        c.ration,
        w.bank
    )
    .unwrap();
    writeln!(text,"Plan v{} · {:?} first. Garden grows food. Still recovers water. Delivered panels stay put.",c.revision,c.first).unwrap();
    for site in [Site::Garden, Site::Still] {
        let works = c.works(site);
        writeln!(
            text,
            "{site:?} · {} panels waiting, {} of 2 installed, commissioned {}.",
            works.stock,
            works.stage.min(2),
            works.opened.is_some()
        )
        .unwrap();
    }
    for u in CREW {
        let r = w.robot(u);
        writeln!(
            text,
            "{u:?} · {:?} +{} · {} · carrying {:?} · charge {}.",
            r.pos.road,
            r.pos.offset,
            job(w.job(u)),
            r.load,
            r.energy
        )
        .unwrap();
    }
    if time < CLOSE {
        let send = time + 1;
        writeln!(text,"Hold or propose one order for arrival checks: --at {send}:garden/{}/{} or --at {send}:still/{}/{}",c.revision,send+30,c.revision,send+30).unwrap();
    }
    text
}

fn main() {
    use std::io::{self, Write};
    match execute() {
        Ok(output) => {
            if let Err(e) = io::stdout().lock().write_all(output.as_bytes()) {
                if e.kind() != io::ErrorKind::BrokenPipe {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Err(err) => {
            eprintln!("{err}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn execute() -> Result<String, &'static str> {
    let mut config = Experiment::default();
    let mut mode = String::new();
    let mut briefing = None;
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|s| s == "--sols") {
        return campaign::execute(args);
    }
    let colony = args.iter().any(|s| s == "--colony");
    if colony {
        config.colony = Some(Shift::default());
    }
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                return Ok(format!("{HELP}\n"));
            }
            "--colony" => (),
            "--brief" if colony && mode.is_empty() => {
                mode = arg;
                briefing = Some(
                    args.next()
                        .and_then(|s| s.parse().ok())
                        .filter(|t| (END..=CLOSE).contains(t))
                        .ok_or("brief minute 152..392")?,
                );
            }
            "--no-adviser" if colony => config.colony.as_mut().unwrap().adviser = false,
            "--freeze" | "--silence" if colony => {
                let shift = config.colony.as_mut().unwrap();
                let value = args.next().ok_or("missing value")?;
                let number = || value.parse().map_err(|_| "invalid number");
                if arg == "--freeze" {
                    shift.freeze = if value == "off" {
                        None
                    } else {
                        Some(number()?)
                    };
                } else {
                    shift.silence = number()?;
                }
            }
            "--reserve" | "--fault" | "--repair" if colony => {
                return Err("fixed landing in --colony")
            }
            "--trace" | "--frames" | "--sweep" | "--rehearse" if mode.is_empty() => mode = arg,
            "--at" => config
                .inputs
                .push(parse_input(&args.next().ok_or("missing timed input")?)?),
            "--lag" | "--reserve" | "--repair" | "--fault" => {
                let value = args.next().ok_or("missing value")?;
                let number = || value.parse::<u16>().map_err(|_| "invalid number");
                match arg.as_str() {
                    "--lag" => config.lag = number()?,
                    "--reserve" => config.reserve = number()?,
                    "--repair" => config.repair = number()?,
                    _ => {
                        config.inputs.retain(|(_, i)| *i != Input::Fault);
                        if value != "off" {
                            config.inputs.push((number()?, Input::Fault));
                        }
                    }
                }
            }
            _ => return Err("unknown or conflicting option"),
        }
    }
    config.validate()?;
    if let Some(time) = briefing {
        let r = run(&config, Authority::Earth)?;
        return Ok(brief(&r, time, config.lag));
    }
    if mode == "--rehearse" {
        return rehearsal::compare(&config, false);
    }
    let selected = config.lag;
    let mut output = String::new();
    if mode == "--frames" {
        if colony {
            writeln!(
                output,
                "limits\t{CLOSE}\t{CLOSE}\t{HARVEST}\t{CAPACITY}\t{SEAM}"
            )
            .unwrap();
            writeln!(output, "colony\t{END}\t{FLOOR}").unwrap();
            output.push_str(&rehearsal::compare(&config, true)?);
            for site in [Site::Garden, Site::Still] {
                writeln!(output, "road\t{site:?}\t{}", site.distance()).unwrap();
            }
        } else {
            writeln!(
                output,
                "limits\t{ARRIVAL}\t{END}\t{TARGET}\t{CAPACITY}\t{ORE}"
            )
            .unwrap();
        }
        for site in [Site::Mine, Site::Solar, Site::Pump, Site::Relay, Site::Hab] {
            writeln!(output, "road\t{site:?}\t{}", site.distance()).unwrap();
        }
    } else if let Some(shift) = config.colony {
        writeln!(output,"T{END}–{CLOSE} · commission both sites, grow {HARVEST} food, no rationing. Protect {FLOOR} water.").unwrap();
        writeln!(
            output,
            "Freeze {} · radio loss {} min from T{} · adviser {}",
            minute(shift.freeze),
            shift.silence,
            colony::LOSS,
            if shift.adviser { "on" } else { "off" }
        )
        .unwrap();
    } else {
        writeln!(output,"Landing T{ARRIVAL} · need {TARGET} water, live feeder, primed pump and commissioned habitat. End T{END}.").unwrap();
    }
    // All forecast cells are independent runs. No worker observes the sweep.
    let lags = if matches!(mode.as_str(), "--sweep" | "--frames") {
        0..=20
    } else {
        selected..=selected
    };
    for lag in lags {
        config.lag = lag;
        for branch in [Authority::Local, Authority::Earth] {
            let r = run(&config, branch)?;
            let w = &r.frames[if colony { CLOSE } else { ARRIVAL } as usize];
            if mode == "--frames" {
                if let Some(c) = &w.colony {
                    writeln!(
                        output,
                        "trial\t{lag}\t{branch:?}\t{}\t{}\t{}",
                        u8::from(c.met()),
                        c.food,
                        c.ration
                    )
                    .unwrap();
                } else {
                    writeln!(
                        output,
                        "trial\t{lag}\t{branch:?}\t{}\t{}\t{}",
                        u8::from(w.landed == Some(true)),
                        w.water,
                        minute(w.hab_open)
                    )
                    .unwrap();
                }
                if lag != selected {
                    continue;
                }
            }
            let stream = frames(&r, branch);
            let fp = fingerprint_lines(&stream);
            if mode == "--frames" {
                writeln!(output, "{stream}verified\t{fp}").unwrap();
                continue;
            }
            if let Some(c) = &w.colony {
                writeln!(output,"lag={lag:2} {branch:?} still={} garden={} water={} food={} ration={} shift={} replay=ok {fp}",minute(c.still.opened),minute(c.garden.opened),w.water,c.food,c.ration,if c.met(){"met"}else{"missed"}).unwrap();
            } else {
                writeln!(output,"lag={lag:2} {branch:?} trip={} hab={} water={} dry={} vented={} landing={} replay=ok {fp}",
                minute(w.trip),minute(w.hab_open),w.water,w.dry,w.vented,
                if w.landed==Some(true) {"cleared"}else{"missed"}).unwrap();
            }
            if mode == "--trace" {
                for e in &r.events {
                    if colony && e.t <= END {
                        continue;
                    }
                    for (c, msg) in &e.notes {
                        writeln!(output, "  T{:03} {c:?}   {msg}", e.t).unwrap();
                    }
                }
                if colony {
                    continue;
                }
                let end = &r.frames[END as usize];
                writeln!(
                    output,
                    "  T{END} water={} hab={} pending={}",
                    end.water,
                    minute(end.hab_open),
                    end.mail.len()
                )
                .unwrap();
            }
        }
    }
    Ok(output)
}
