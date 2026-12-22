use std::process::{Command, Output};

fn launch(args: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_settlement"))
        .args(args.split_ascii_whitespace())
        .output()
        .unwrap()
}

fn success(args: &str) -> String {
    let output = launch(args);
    assert!(
        output.status.success(),
        "{args}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn default_journal_matches_an_explicit_repeat_for_both_crews() {
    let journal = success("--sols 1");
    assert_eq!(journal.matches("replay=ok").count(), 2);
    assert_eq!(journal.matches("Sol 1 ·").count(), 2);
    assert_eq!(journal, success("--sols 1 --seed 1 --lag 9"));
}

#[test]
fn a_permit_cannot_repair_the_drill_without_a_spare() {
    let journal = success("--sols 1 --seed 2 --at 1:-dex --at 800:+dex");
    assert_eq!(journal.matches("Drill stranded").count(), 2);
    assert_eq!(journal.matches("repairs=0").count(), 2);
    assert_eq!(journal.matches("fault Mine").count(), 2);
}

#[test]
fn accepts_the_last_minute_and_the_full_seed_range() {
    let trace = success(
        "--sols 14 --seed 4294967295 --lag 0 --calm --trace \
         --at 1:grow --at 2:-ada --at 3:+ada --at 4:echo --at 20720:secure",
    );
    assert_eq!(trace.matches("replay=ok").count(), 2);
    assert_eq!(trace.matches("Ada offline").count(), 2);
    assert_eq!(trace.matches("T00004 Adapter").count(), 2);
    assert_eq!(trace.matches("HQ sent Secure").count(), 2);
}

fn frames<'a>(stream: &'a str, crew: &str, sols: u32) -> &'a str {
    let header = format!("branch\t{crew}\n");
    let (_, branch) = stream.split_once(&header).unwrap();
    let (records, footer) = branch.split_once("verified\t").unwrap();
    assert!(!footer.lines().next().unwrap().is_empty());
    let minutes = records
        .lines()
        .filter_map(|line| line.strip_prefix("frame\t"))
        .map(|row| row.split('\t').next().unwrap().parse::<u32>().unwrap());
    assert!(minutes.eq(0..=sols * 1480), "{crew} frame sequence");
    records
}

#[test]
fn extending_a_run_preserves_every_record_even_with_an_order_in_flight() {
    let schedule = "--frames --seed 27 --lag 20 --at 1480:grow";
    let short = success(&format!("--sols 1 {schedule}"));
    let long = success(&format!("--sols 2 {schedule}"));
    for crew in ["Local", "Earth"] {
        let first_sol = frames(&short, crew, 1);
        let both_sols = frames(&long, crew, 2);
        assert!(both_sols.starts_with(first_sol), "{crew} history changed");
        assert!(first_sol.contains("HQ sent Grow"));
        assert!(!first_sol.contains("Grow order applied"));
        assert!(both_sols.contains("Grow order applied"));
    }
}

#[test]
fn rejects_bad_bounds_and_mixed_scenarios_before_writing_output() {
    for args in [
        "--sols 0",
        "--sols 15",
        "--sols 1 --lag 21",
        "--sols 1 --brief 1481",
        "--sols 1 --trace --brief 0",
        "--sols 1 --seed 4294967296",
        "--sols 1 --at 0:grow",
        "--sols 1 --at 1:echo",
        "--sols 1 --at 1481:secure",
        "--sols 1 --at 1:-unknown",
        "--colony --sols 1",
        "--sols 1 --fault 7",
    ] {
        let output = launch(args);
        assert_eq!(output.status.code(), Some(2), "{args}");
        assert!(output.stdout.is_empty(), "{args}");
        assert!(!output.stderr.is_empty(), "{args}");
    }
}

#[test]
fn blackout_brief_uses_only_received_information_and_our_sent_orders() {
    let baseline = success("--sols 1 --brief 600");
    assert!(baseline.contains("last sample T509 (91 min old)"));
    assert!(!baseline.contains("Pump failed"));
    assert!(!baseline.contains("replay="));
    assert_eq!(
        baseline,
        success("--sols 2 --brief 600 --at 520:-ada --at 1000:grow")
    );
    let sent = success("--sols 1 --brief 600 --at 550:guard");
    assert!(sent.contains("Sent since sample · T550 Guard"));
    assert!(sent.contains("guard off"));
    let later = success("--sols 1 --brief 630 --at 520:-ada");
    assert!(later.contains("Pump failed"));
    assert!(later.contains("Ada · Offline"));
    assert_eq!(
        success("--sols 1 --brief 0"),
        success("--sols 7 --seed 7 --brief 0")
    );
}

#[test]
fn adviser_does_not_see_the_hidden_cut_or_future_replacement() {
    let request = "--sols 1 --seed 2 --at 1:reuse --at 1:-dex --at 800:+dex";
    let brief = |t| success(&format!("{request} --brief {t}"));
    assert!(brief(744).contains("Garden Removing"));
    assert!(!brief(744).contains("Harvests paused"));
    assert!(brief(745).contains("Garden Carrying"));
    assert!(brief(745).contains("Harvests paused"));
    assert_eq!(
        brief(745),
        success(&format!("{request} --brief 745 --at 737:-kit"))
    );
    assert!(brief(876).contains("Garden Restored"));
    assert!(brief(876).contains("131 min missing"));
}

#[test]
fn recovery_inputs_respect_the_radio_and_cli_modes() {
    let report = success("--sols 1 --seed 2 --at 1:-dex --at 800:+dex --at 596:reuse");
    assert_eq!(report.matches("Reuse order expired").count(), 2);
    assert_eq!(report.matches("repairs=0").count(), 2);
    for args in [
        "--sols 1 --plans --brief 1",
        "--sols 1 --at 1:strip-hab",
        "--at 1:train",
        "--colony --at 155:reuse",
    ] {
        assert_eq!(launch(args).status.code(), Some(2), "{args}");
    }
}

#[test]
fn rescue_cli_separates_forecasts_complete_runs_and_delivered_readings() {
    let base = "--sols 1 --seed 33 --at 511:strand-kit";
    let report = success(&format!("{base} --brief 675"));
    assert!(report.contains("Forecast T663"));
    assert_eq!(
        report,
        success(&format!("{base} --at 668:strand-ada --brief 675"))
    );
    assert!(
        success(&format!("{base} --at 668:strand-ada --brief 677")).contains("Ada SOS since T668")
    );
    let trace = success(&format!("{base} --trace"));
    assert!(trace.contains("Sol to Kit by Boost (19 min) · power 30 · cuts 7"));
    assert!(trace.contains("rescued Kit by Tow after 164 min"));
    let table = success(&format!("{base} --rescues"));
    assert!(table.contains("rapid\tLocal\t1\t0\t19\t30\t28\t4\t12\t111\t166\t4\t0"));
    assert!(!launch("--sols 1 --at 120:strand-noone").status.success());
    assert!(!launch("--sols 1 --rescues --plans").status.success());
    assert!(!launch("--at 120:strand-kit").status.success());
}
