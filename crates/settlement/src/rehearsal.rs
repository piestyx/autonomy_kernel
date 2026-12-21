//! An operator can try a proposal against several possible intake failures.
//! Keep the scheduled inputs, lag and radio outage. No worker or adviser
//! receives the forecasts. Every cell is a full run with a verified replay.
use crate::colony::{Plan, CLOSE};
use crate::control::Authority;
use crate::kernel::run;
use crate::world::{Experiment, Input, Site, END};
use std::fmt::Write;

const SEND: u16 = END + 1;
const UNTIL: u16 = SEND + 30;
const CASES: [Option<u16>; 5] = [None, Some(160), Some(175), Some(195), Some(210)];

pub fn compare(config: &Experiment, frames: bool) -> Result<String, &'static str> {
    let mut output = String::new();
    let mut scenario = config.clone();
    let mut shift = config.colony.ok_or("rehearsal needs --colony")?;
    if frames {
        writeln!(output, "proposal\t{SEND}\tstill/0/{UNTIL}").unwrap();
    } else {
        writeln!(output,"Keep the input schedule or add --at {SEND}:still/0/{UNTIL}. Each pair is food / rationed minutes.").unwrap();
        writeln!(output, "Freeze   Crew       As scheduled    Still order").unwrap();
    }
    for freeze in CASES {
        shift.freeze = freeze;
        scenario.colony = Some(shift);
        for branch in [Authority::Local, Authority::Earth] {
            if !frames {
                let when = freeze.map_or("Never".to_owned(), |t| format!("T{t}"));
                write!(output, "{when:<9}{:<10}", format!("{branch:?}")).unwrap();
            }
            for early in [false, true] {
                scenario.inputs.clone_from(&config.inputs);
                if early {
                    scenario.inputs.push((
                        SEND,
                        Input::Plan(Plan {
                            first: Site::Still,
                            revision: 0,
                            until: UNTIL,
                        }),
                    ));
                }
                let r = run(&scenario, branch)?;
                let c = r.frames[CLOSE as usize].colony.as_ref().unwrap();
                if frames {
                    writeln!(
                        output,
                        "case\t{}\t{branch:?}\t{}\t{}\t{}\t{}",
                        freeze.unwrap_or_default(),
                        u8::from(early),
                        u8::from(c.met()),
                        c.food,
                        c.ration
                    )
                    .unwrap();
                } else {
                    let mark = if c.met() { "met" } else { "missed" };
                    write!(output, " {:2} / {:2} {mark:<7}", c.food, c.ration).unwrap();
                }
            }
            if !frames {
                output.push('\n');
            }
        }
    }
    Ok(output)
}
