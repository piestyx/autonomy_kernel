#[cfg(test)]
mod comparison;
mod control;
#[cfg(test)]
mod invariants;
mod kernel;
mod worker;
mod world;

use autonomy_core::fingerprint_lines;
use control::{Authority, Message};
use kernel::{run, Run};
use std::fmt::Write;
use worker::Action;
use world::*;

const HELP: &str = "settlement [--trace | --frames | --sweep] [--lag 0..20] [--fault 1..152|off]
           [--reserve 0..48] [--repair 1..32] [--at MINUTE:COMMAND]...
Commands: water, shelter (delayed HQ), or +/-ada, +/-dex, +/-kit, +/-sol, echo (experiment)
Example: cargo run -q -p settlement -- --trace --lag 3 --at 4:-sol --at 14:+sol";

fn parse_input(value: &str) -> Result<(u16, Input), &'static str> {
    let (time, cmd) = value.split_once(':').ok_or("expected minute:command")?;
    let input = match cmd {
        "echo" => Input::Echo,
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
        Action::Wait(s) => s.into(),
        Action::Travel(s) => format!("To {s:?}"),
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
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                return Ok(format!("{HELP}\n"));
            }
            "--trace" | "--frames" | "--sweep" if mode.is_empty() => mode = arg,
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
    let selected = config.lag;
    let mut output = String::new();
    if mode == "--frames" {
        writeln!(
            output,
            "limits\t{ARRIVAL}\t{END}\t{TARGET}\t{CAPACITY}\t{ORE}"
        )
        .unwrap();
        for site in [Site::Mine, Site::Solar, Site::Pump, Site::Relay, Site::Hab] {
            writeln!(output, "road\t{site:?}\t{}", site.distance()).unwrap();
        }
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
            let w = &r.frames[ARRIVAL as usize];
            if mode == "--frames" {
                writeln!(
                    output,
                    "trial\t{lag}\t{branch:?}\t{}\t{}\t{}",
                    u8::from(w.landed == Some(true)),
                    w.water,
                    minute(w.hab_open)
                )
                .unwrap();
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
            writeln!(output,"lag={lag:2} {branch:?} trip={} hab={} water={} dry={} vented={} landing={} replay=ok {fp}",
                minute(w.trip),minute(w.hab_open),w.water,w.dry,w.vented,
                if w.landed==Some(true) {"cleared"}else{"missed"}).unwrap();
            if mode == "--trace" {
                for e in &r.events {
                    for (c, msg) in &e.notes {
                        writeln!(output, "  T{:03} {c:?}   {msg}", e.t).unwrap();
                    }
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
