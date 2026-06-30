use std::error::Error;
use std::fmt;

use crate::{
    run_bounded_proposal_risk, run_manual_vs_autonomy_risk, ComparativeOutcome,
    ComparativeRunStatus, ControlMode, ProposalRunStatus,
};

const LATENCY_RISK_DEMO_NAME: &str = "latency-risk-demo";
const LATENCY_RISK_DEMO_TITLE: &str = "Latency Risk Demo";
const LATENCY_RISK_DEMO_MAX_STEPS: u32 = 10;
const LATENCY_RISK_DEMO_LATENCY_TICKS: u64 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoReport {
    pub name: String,
    pub title: String,
    pub status: DemoReportStatus,
    pub summary: String,
    pub comparative: DemoBranchComparison,
    pub proposal: DemoProposalSummary,
    pub conclusion: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoReportStatus {
    Passed,
    Failed,
}

impl DemoReportStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoBranchComparison {
    pub outcome: ComparativeOutcome,
    pub manual: DemoBranchSummary,
    pub autonomy: DemoBranchSummary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoBranchSummary {
    pub control_mode: ControlMode,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub risk_blocks: usize,
    pub delayed_commands: usize,
    pub commands_applied: usize,
    pub event_count: usize,
    pub final_tick: u64,
    pub stop_reason: String,
    pub capsule_fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoProposalSummary {
    pub proposals_suggested: usize,
    pub proposals_accepted: usize,
    pub proposals_rejected: usize,
    pub risk_blocks: usize,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub stop_reason: String,
    pub capsule_fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DemoReportError {
    UnsupportedDemoReport(String),
}

impl fmt::Display for DemoReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedDemoReport(name) => write!(f, "unsupported demo report '{name}'"),
        }
    }
}

impl Error for DemoReportError {}

pub fn supported_demo_report_names() -> &'static [&'static str] {
    &[LATENCY_RISK_DEMO_NAME]
}

pub fn build_demo_report(name: &str) -> Result<DemoReport, DemoReportError> {
    match name {
        LATENCY_RISK_DEMO_NAME => Ok(build_latency_risk_demo()),
        other => Err(DemoReportError::UnsupportedDemoReport(other.to_string())),
    }
}

pub fn export_demo_report_markdown(report: &DemoReport) -> String {
    let mut output = String::new();
    output.push_str("# Demo Report: ");
    output.push_str(&report.title);
    output.push_str("\n\n");
    output.push_str("status: ");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("outcome: ");
    output.push_str(report.comparative.outcome.label());
    output.push('\n');
    output.push_str("execution_authority: kernel");
    output.push('\n');
    output.push_str("proposal_boundary: advisory_only");
    output.push_str("\n\n");
    output.push_str("## Summary\n\n");
    output.push_str(&report.summary);
    output.push_str("\n\n");
    output.push_str("## Comparison\n\n");
    output.push_str(
        "| branch | control_boundary | replay | risk_blocks | delayed_commands | stop_reason | capsule |\n",
    );
    output.push_str("|---|---|---|---:|---:|---|---|\n");
    push_branch_markdown(&mut output, &report.comparative.manual);
    push_branch_markdown(&mut output, &report.comparative.autonomy);
    output.push_str("\n## Bounded Proposal\n\n");
    output.push_str("proposals_suggested: ");
    output.push_str(&report.proposal.proposals_suggested.to_string());
    output.push('\n');
    output.push_str("proposals_accepted: ");
    output.push_str(&report.proposal.proposals_accepted.to_string());
    output.push('\n');
    output.push_str("proposals_rejected: ");
    output.push_str(&report.proposal.proposals_rejected.to_string());
    output.push('\n');
    output.push_str("risk_blocks: ");
    output.push_str(&report.proposal.risk_blocks.to_string());
    output.push('\n');
    output.push_str("proposal_boundary: advisory_only\n");
    output.push_str("execution_authority: kernel\n");
    output.push_str("replay_verified: ");
    output.push_str(bool_label(report.proposal.replay_verified));
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(&report.proposal.stop_reason);
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&report.proposal.capsule_fingerprint);
    output.push_str("\n\n");
    output.push_str("## Conclusion\n\n");
    output.push_str(&report.conclusion);
    output.push('\n');
    output
}

pub fn export_demo_report_lines(report: &DemoReport) -> String {
    let mut output = String::new();
    output.push_str("demo|name|");
    output.push_str(&report.name);
    output.push('\n');
    output.push_str("demo|title|");
    output.push_str(&report.title);
    output.push('\n');
    output.push_str("demo|status|");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("demo|outcome|");
    output.push_str(report.comparative.outcome.label());
    output.push('\n');
    output.push_str("demo|execution_authority|kernel\n");
    output.push_str("demo|proposal_boundary|advisory_only\n");
    push_branch_lines(&mut output, "manual", &report.comparative.manual);
    push_branch_lines(&mut output, "autonomy", &report.comparative.autonomy);
    output.push_str("proposal|proposals_suggested|");
    output.push_str(&report.proposal.proposals_suggested.to_string());
    output.push('\n');
    output.push_str("proposal|proposals_accepted|");
    output.push_str(&report.proposal.proposals_accepted.to_string());
    output.push('\n');
    output.push_str("proposal|proposals_rejected|");
    output.push_str(&report.proposal.proposals_rejected.to_string());
    output.push('\n');
    output.push_str("proposal|risk_blocks|");
    output.push_str(&report.proposal.risk_blocks.to_string());
    output.push('\n');
    output.push_str("proposal|boundary|advisory_only\n");
    output.push_str("proposal|execution_authority|kernel\n");
    output.push_str("proposal|replay_verified|");
    output.push_str(bool_label(report.proposal.replay_verified));
    output.push('\n');
    output.push_str("proposal|objective_satisfied|");
    output.push_str(bool_label(report.proposal.objective_satisfied));
    output.push('\n');
    output.push_str("proposal|events|");
    output.push_str(&report.proposal.event_count.to_string());
    output.push('\n');
    output.push_str("proposal|final_tick|");
    output.push_str(&report.proposal.final_tick.to_string());
    output.push('\n');
    output.push_str("proposal|stop_reason|");
    output.push_str(&report.proposal.stop_reason);
    output.push('\n');
    output.push_str("proposal|capsule_fingerprint|");
    output.push_str(&report.proposal.capsule_fingerprint);
    output.push('\n');
    output.push_str("demo|conclusion|");
    output.push_str(&report.conclusion);
    output.push('\n');
    output
}

fn build_latency_risk_demo() -> DemoReport {
    let comparative =
        run_manual_vs_autonomy_risk(LATENCY_RISK_DEMO_MAX_STEPS, LATENCY_RISK_DEMO_LATENCY_TICKS);
    let proposal = run_bounded_proposal_risk(LATENCY_RISK_DEMO_MAX_STEPS);
    let status = if comparative.status == ComparativeRunStatus::Passed
        && proposal.status == ProposalRunStatus::Passed
        && comparative.manual.replay_verified
        && comparative.autonomy.replay_verified
        && proposal.replay_verified
    {
        DemoReportStatus::Passed
    } else {
        DemoReportStatus::Failed
    };

    DemoReport {
        name: LATENCY_RISK_DEMO_NAME.to_string(),
        title: LATENCY_RISK_DEMO_TITLE.to_string(),
        status,
        summary: "Compares delayed manual control, local bounded autonomy, and scripted advisory proposals under the same deterministic latency/risk theme.".to_string(),
        comparative: DemoBranchComparison {
            outcome: comparative.outcome,
            manual: DemoBranchSummary {
                control_mode: comparative.manual.control_mode,
                replay_verified: comparative.manual.replay_verified,
                objective_satisfied: comparative.manual.objective_satisfied,
                risk_blocks: comparative.manual.risk_blocks,
                delayed_commands: comparative.manual.commands_submitted,
                commands_applied: comparative.manual.commands_applied,
                event_count: comparative.manual.event_count,
                final_tick: comparative.manual.final_tick,
                stop_reason: comparative.manual.stop_reason.label().to_string(),
                capsule_fingerprint: comparative.manual.capsule_fingerprint,
            },
            autonomy: DemoBranchSummary {
                control_mode: comparative.autonomy.control_mode,
                replay_verified: comparative.autonomy.replay_verified,
                objective_satisfied: comparative.autonomy.objective_satisfied,
                risk_blocks: comparative.autonomy.risk_blocks,
                delayed_commands: comparative.autonomy.commands_submitted,
                commands_applied: comparative.autonomy.commands_applied,
                event_count: comparative.autonomy.event_count,
                final_tick: comparative.autonomy.final_tick,
                stop_reason: comparative.autonomy.stop_reason.label().to_string(),
                capsule_fingerprint: comparative.autonomy.capsule_fingerprint,
            },
        },
        proposal: DemoProposalSummary {
            proposals_suggested: proposal.proposals_suggested,
            proposals_accepted: proposal.proposals_accepted,
            proposals_rejected: proposal.proposals_rejected,
            risk_blocks: proposal.risk_blocks,
            replay_verified: proposal.replay_verified,
            objective_satisfied: proposal.objective_satisfied,
            event_count: proposal.event_count,
            final_tick: proposal.final_tick,
            stop_reason: proposal.stop_reason.label().to_string(),
            capsule_fingerprint: proposal.capsule_fingerprint,
        },
        conclusion: "Delayed manual control can arrive after conditions change. Local bounded autonomy and advisory proposals can respond within the deterministic control boundary while the kernel remains the execution authority.".to_string(),
    }
}

fn push_branch_markdown(output: &mut String, branch: &DemoBranchSummary) {
    output.push_str("| ");
    output.push_str(branch.control_mode.label());
    output.push_str(" | ");
    output.push_str(control_boundary_label(branch.control_mode));
    output.push_str(" | ");
    output.push_str(bool_label(branch.replay_verified));
    output.push_str(" | ");
    output.push_str(&branch.risk_blocks.to_string());
    output.push_str(" | ");
    output.push_str(&branch.delayed_commands.to_string());
    output.push_str(" | ");
    output.push_str(&branch.stop_reason);
    output.push_str(" | ");
    output.push_str(&branch.capsule_fingerprint);
    output.push_str(" |\n");
}

fn push_branch_lines(output: &mut String, prefix: &str, branch: &DemoBranchSummary) {
    output.push_str(prefix);
    output.push_str("|control_mode|");
    output.push_str(branch.control_mode.label());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|control_boundary|");
    output.push_str(control_boundary_label(branch.control_mode));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|replay_verified|");
    output.push_str(bool_label(branch.replay_verified));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|objective_satisfied|");
    output.push_str(bool_label(branch.objective_satisfied));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|risk_blocks|");
    output.push_str(&branch.risk_blocks.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|delayed_commands|");
    output.push_str(&branch.delayed_commands.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|commands_applied|");
    output.push_str(&branch.commands_applied.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|events|");
    output.push_str(&branch.event_count.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|final_tick|");
    output.push_str(&branch.final_tick.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|stop_reason|");
    output.push_str(&branch.stop_reason);
    output.push('\n');
    output.push_str(prefix);
    output.push_str("|capsule_fingerprint|");
    output.push_str(&branch.capsule_fingerprint);
    output.push('\n');
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn control_boundary_label(control_mode: ControlMode) -> &'static str {
    match control_mode {
        ControlMode::ManualDelayed => "delayed_operator_commands",
        ControlMode::LocalAutonomy => "local_bounded_autonomy",
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        build_demo_report, export_demo_report_lines, export_demo_report_markdown,
        scenario_manifest, validate_scenario_against_manifest, ComparativeOutcome, ControlMode,
        DemoReportError, DemoReportStatus,
    };

    #[test]
    fn latency_risk_demo_report_builds() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        assert_eq!(report.name, "latency-risk-demo");
        assert_eq!(report.status, DemoReportStatus::Passed);
        assert_eq!(
            report.comparative.outcome,
            ComparativeOutcome::AutonomyAvoidedRisk
        );
    }

    #[test]
    fn report_uses_existing_comparative_and_proposal_results() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        assert_eq!(
            report.comparative.manual.control_mode,
            ControlMode::ManualDelayed
        );
        assert_eq!(report.comparative.manual.delayed_commands, 2);
        assert_eq!(report.comparative.manual.risk_blocks, 1);
        assert_eq!(report.comparative.manual.stop_reason, "risk_blocked");
        assert_eq!(
            report.comparative.autonomy.control_mode,
            ControlMode::LocalAutonomy
        );
        assert_eq!(report.comparative.autonomy.delayed_commands, 0);
        assert_eq!(report.comparative.autonomy.risk_blocks, 0);
        assert_eq!(
            report.comparative.autonomy.stop_reason,
            "local_autonomy_avoided_risk"
        );
        assert_eq!(report.proposal.proposals_suggested, 3);
        assert_eq!(report.proposal.proposals_accepted, 3);
        assert!(report.proposal.replay_verified);
        assert_eq!(report.proposal.stop_reason, "proposal_avoided_risk");
    }

    #[test]
    fn fingerprints_are_present_and_formatted() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        assert_fingerprint(&report.comparative.manual.capsule_fingerprint);
        assert_fingerprint(&report.comparative.autonomy.capsule_fingerprint);
        assert_fingerprint(&report.proposal.capsule_fingerprint);
    }

    #[test]
    fn markdown_export_is_deterministic() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        let first = export_demo_report_markdown(&report);
        let second = export_demo_report_markdown(&report);

        assert_eq!(first, second);
        assert!(first.contains("# Demo Report: Latency Risk Demo"));
        assert!(first.contains("execution_authority: kernel\n"));
        assert!(first.contains("proposal_boundary: advisory_only\n"));
        assert!(first.contains(
            "| manual_delayed | delayed_operator_commands | true | 1 | 2 | risk_blocked | fp:"
        ));
        assert!(
            first.contains(
                "| local_autonomy | local_bounded_autonomy | true | 0 | 0 | local_autonomy_avoided_risk | fp:"
            )
        );
        assert!(first.contains("proposals_suggested: 3"));
        assert!(first.contains("proposal_boundary: advisory_only\n"));
    }

    #[test]
    fn line_export_is_deterministic() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        let first = export_demo_report_lines(&report);
        let second = export_demo_report_lines(&report);

        assert_eq!(first, second);
        assert!(first.contains("demo|name|latency-risk-demo\n"));
        assert!(first.contains("demo|execution_authority|kernel\n"));
        assert!(first.contains("demo|proposal_boundary|advisory_only\n"));
        assert!(first.contains("manual|control_boundary|delayed_operator_commands\n"));
        assert!(first.contains("manual|risk_blocks|1\n"));
        assert!(first.contains("autonomy|control_boundary|local_bounded_autonomy\n"));
        assert!(first.contains("autonomy|risk_blocks|0\n"));
        assert!(first.contains("proposal|proposals_suggested|3\n"));
        assert!(first.contains("proposal|boundary|advisory_only\n"));
    }

    #[test]
    fn unsupported_demo_report_fails_deterministically() {
        assert_eq!(
            build_demo_report("missing"),
            Err(DemoReportError::UnsupportedDemoReport(
                "missing".to_string()
            ))
        );
    }

    #[test]
    fn report_output_contains_no_timestamps_or_absolute_paths() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");
        for output in [
            export_demo_report_markdown(&report),
            export_demo_report_lines(&report),
        ] {
            assert!(!output.contains("/home/"));
            assert!(!output.contains("Projects/piestyx"));
            assert!(!output.contains("2026-"));
            assert!(!output.contains("UTC"));
        }
    }

    #[test]
    fn existing_fixed_fingerprints_remain_valid() {
        let validation = validate_scenario_against_manifest("scheduled-mining")
            .expect("scheduled-mining manifest validates");
        let manifest = scenario_manifest("scheduled-mining").expect("scheduled-mining manifest");

        assert!(validation.passed);
        assert_eq!(manifest.expected.capsule_fingerprint, "fp:2561cf6285eb36bc");
    }

    fn assert_fingerprint(value: &str) {
        assert_eq!(value.len(), 19);
        assert!(value.starts_with("fp:"));
        assert!(value[3..].chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(value, value.to_ascii_lowercase());
    }
}
