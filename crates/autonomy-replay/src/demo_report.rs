use std::error::Error;
use std::fmt;

use autonomy_sim::WorkerAction;

use crate::{
    run_bounded_proposal_risk, run_latency_critical_mission, run_manual_vs_autonomy_risk,
    ComparativeOutcome, ComparativeRunResult, ComparativeRunStatus, ControlMode, EventKind,
    ProposalRunStatus,
};

const LATENCY_RISK_DEMO_NAME: &str = "latency-risk-demo";
const LATENCY_RISK_DEMO_TITLE: &str = "Latency Risk Demo";
const LATENCY_RISK_DEMO_MAX_STEPS: u32 = 10;
const LATENCY_RISK_DEMO_LATENCY_TICKS: u64 = 3;
const LATENCY_CRITICAL_MISSION_EVIDENCE_NAME: &str = "latency-critical-mission-evidence";
const LATENCY_CRITICAL_MISSION_EVIDENCE_TITLE: &str = "Latency Critical Mission Evidence";
const LATENCY_CRITICAL_MISSION_EVIDENCE_MAX_STEPS: u32 = 10;
const LATENCY_CRITICAL_MISSION_EVIDENCE_LATENCY_TICKS: u64 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoReport {
    pub name: String,
    pub title: String,
    pub kind: DemoReportKind,
    pub status: DemoReportStatus,
    pub summary: String,
    pub comparative: DemoBranchComparison,
    pub proposal: Option<DemoProposalSummary>,
    pub evidence_bundle: Option<LatencyMissionEvidenceBundle>,
    pub conclusion: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoReportKind {
    ComparativeDemo,
    EvidenceBundle,
}

impl DemoReportKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ComparativeDemo => "comparative_demo",
            Self::EvidenceBundle => "evidence_bundle",
        }
    }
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
pub struct LatencyMissionEvidenceBundle {
    pub run_name: String,
    pub max_steps: u32,
    pub latency_ticks: u64,
    pub replay_verified: bool,
    pub manual_mission_outcome: String,
    pub autonomy_mission_outcome: String,
    pub objective_comparison: String,
    pub safety_comparison: String,
    pub interrupted_unsafe_work: bool,
    pub reassigned_safe_work: bool,
    pub objective_satisfied_after_mitigation: bool,
    pub limitation_note: String,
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
    &[
        LATENCY_RISK_DEMO_NAME,
        LATENCY_CRITICAL_MISSION_EVIDENCE_NAME,
    ]
}

pub fn build_demo_report(name: &str) -> Result<DemoReport, DemoReportError> {
    match name {
        LATENCY_RISK_DEMO_NAME => Ok(build_latency_risk_demo()),
        LATENCY_CRITICAL_MISSION_EVIDENCE_NAME => Ok(build_latency_critical_mission_evidence()),
        other => Err(DemoReportError::UnsupportedDemoReport(other.to_string())),
    }
}

pub fn export_demo_report_markdown(report: &DemoReport) -> String {
    if report.kind == DemoReportKind::EvidenceBundle {
        return export_evidence_bundle_markdown(report);
    }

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
    let proposal = report
        .proposal
        .as_ref()
        .expect("comparative demo reports always include proposal summary");
    output.push_str("proposals_suggested: ");
    output.push_str(&proposal.proposals_suggested.to_string());
    output.push('\n');
    output.push_str("proposals_accepted: ");
    output.push_str(&proposal.proposals_accepted.to_string());
    output.push('\n');
    output.push_str("proposals_rejected: ");
    output.push_str(&proposal.proposals_rejected.to_string());
    output.push('\n');
    output.push_str("risk_blocks: ");
    output.push_str(&proposal.risk_blocks.to_string());
    output.push('\n');
    output.push_str("proposal_boundary: advisory_only\n");
    output.push_str("execution_authority: kernel\n");
    output.push_str("replay_verified: ");
    output.push_str(bool_label(proposal.replay_verified));
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(&proposal.stop_reason);
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&proposal.capsule_fingerprint);
    output.push_str("\n\n");
    output.push_str("## Conclusion\n\n");
    output.push_str(&report.conclusion);
    output.push('\n');
    output
}

pub fn export_demo_report_lines(report: &DemoReport) -> String {
    if report.kind == DemoReportKind::EvidenceBundle {
        return export_evidence_bundle_lines(report);
    }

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
    let proposal = report
        .proposal
        .as_ref()
        .expect("comparative demo reports always include proposal summary");
    output.push_str("proposal|proposals_suggested|");
    output.push_str(&proposal.proposals_suggested.to_string());
    output.push('\n');
    output.push_str("proposal|proposals_accepted|");
    output.push_str(&proposal.proposals_accepted.to_string());
    output.push('\n');
    output.push_str("proposal|proposals_rejected|");
    output.push_str(&proposal.proposals_rejected.to_string());
    output.push('\n');
    output.push_str("proposal|risk_blocks|");
    output.push_str(&proposal.risk_blocks.to_string());
    output.push('\n');
    output.push_str("proposal|boundary|advisory_only\n");
    output.push_str("proposal|execution_authority|kernel\n");
    output.push_str("proposal|replay_verified|");
    output.push_str(bool_label(proposal.replay_verified));
    output.push('\n');
    output.push_str("proposal|objective_satisfied|");
    output.push_str(bool_label(proposal.objective_satisfied));
    output.push('\n');
    output.push_str("proposal|events|");
    output.push_str(&proposal.event_count.to_string());
    output.push('\n');
    output.push_str("proposal|final_tick|");
    output.push_str(&proposal.final_tick.to_string());
    output.push('\n');
    output.push_str("proposal|stop_reason|");
    output.push_str(&proposal.stop_reason);
    output.push('\n');
    output.push_str("proposal|capsule_fingerprint|");
    output.push_str(&proposal.capsule_fingerprint);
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
        kind: DemoReportKind::ComparativeDemo,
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
        proposal: Some(DemoProposalSummary {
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
        }),
        evidence_bundle: None,
        conclusion: "Delayed manual control can arrive after conditions change. Local bounded autonomy and advisory proposals can respond within the deterministic control boundary while the kernel remains the execution authority.".to_string(),
    }
}

fn build_latency_critical_mission_evidence() -> DemoReport {
    let comparative = run_latency_critical_mission(
        LATENCY_CRITICAL_MISSION_EVIDENCE_MAX_STEPS,
        LATENCY_CRITICAL_MISSION_EVIDENCE_LATENCY_TICKS,
    );

    build_latency_critical_mission_evidence_from_result(&comparative)
}

fn build_latency_critical_mission_evidence_from_result(
    comparative: &ComparativeRunResult,
) -> DemoReport {
    let replay_verified =
        comparative.manual.replay_verified && comparative.autonomy.replay_verified;
    let status = if comparative.status == ComparativeRunStatus::Passed && replay_verified {
        DemoReportStatus::Passed
    } else {
        DemoReportStatus::Failed
    };

    let interrupted_unsafe_work = comparative.autonomy.events.iter().any(|event| {
        matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask { .. },
                ..
            }
        )
    });
    let reassigned_safe_work = branch_reassigned_safe_work(comparative);

    DemoReport {
        name: LATENCY_CRITICAL_MISSION_EVIDENCE_NAME.to_string(),
        title: LATENCY_CRITICAL_MISSION_EVIDENCE_TITLE.to_string(),
        kind: DemoReportKind::EvidenceBundle,
        status,
        summary: "Deterministic evidence bundle for the latency-critical mission comparison. It captures the delayed manual miss, the local interruption/reassignment mitigation, and replay-backed branch evidence.".to_string(),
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
                capsule_fingerprint: comparative.manual.capsule_fingerprint.clone(),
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
                capsule_fingerprint: comparative.autonomy.capsule_fingerprint.clone(),
            },
        },
        proposal: None,
        evidence_bundle: Some(LatencyMissionEvidenceBundle {
            run_name: comparative.name.clone(),
            max_steps: comparative.max_steps,
            latency_ticks: comparative.latency_ticks,
            replay_verified,
            manual_mission_outcome: mission_outcome_label(&comparative.manual, false).to_string(),
            autonomy_mission_outcome: mission_outcome_label(
                &comparative.autonomy,
                interrupted_unsafe_work || reassigned_safe_work,
            )
            .to_string(),
            objective_comparison: "manual_failed_objective_autonomy_satisfied_objective".to_string(),
            safety_comparison:
                "manual_missed_mitigation_window_autonomy_interrupted_and_reassigned".to_string(),
            interrupted_unsafe_work,
            reassigned_safe_work,
            objective_satisfied_after_mitigation: comparative.autonomy.objective_satisfied,
            limitation_note:
                "bounded scripted prototype evidence, not a general planner or safety certification"
                    .to_string(),
        }),
        conclusion: "The deterministic contrast is limited but explicit: delayed intervention misses the unsafe window, while local bounded autonomy interrupts unsafe work, starts a safe reassignment, and reaches the mission target under replay-backed evidence.".to_string(),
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

fn export_evidence_bundle_markdown(report: &DemoReport) -> String {
    let evidence = report
        .evidence_bundle
        .as_ref()
        .expect("evidence bundle reports always include evidence summary");
    let mut output = String::new();
    output.push_str("# Evidence Bundle: ");
    output.push_str(&report.title);
    output.push_str("\n\n");
    output.push_str("status: ");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("bundle_kind: ");
    output.push_str(report.kind.label());
    output.push('\n');
    output.push_str("run_name: ");
    output.push_str(&evidence.run_name);
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&evidence.max_steps.to_string());
    output.push('\n');
    output.push_str("latency_ticks: ");
    output.push_str(&evidence.latency_ticks.to_string());
    output.push('\n');
    output.push_str("outcome: ");
    output.push_str(report.comparative.outcome.label());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(evidence.replay_verified));
    output.push('\n');
    output.push_str("manual_mission_outcome: ");
    output.push_str(&evidence.manual_mission_outcome);
    output.push('\n');
    output.push_str("autonomy_mission_outcome: ");
    output.push_str(&evidence.autonomy_mission_outcome);
    output.push_str("\n\n");
    output.push_str("## Branch Summary\n\n");
    output.push_str(
        "| branch | control_boundary | replay | objective_satisfied | risk_blocks | delayed_commands | commands_applied | stop_reason | capsule |\n",
    );
    output.push_str("|---|---|---|---|---:|---:|---:|---|---|\n");
    push_evidence_branch_markdown(&mut output, &report.comparative.manual);
    push_evidence_branch_markdown(&mut output, &report.comparative.autonomy);
    output.push_str("\n## Comparison\n\n");
    output.push_str("objective_comparison: ");
    output.push_str(&evidence.objective_comparison);
    output.push('\n');
    output.push_str("safety_comparison: ");
    output.push_str(&evidence.safety_comparison);
    output.push_str("\n\n");
    output.push_str("## Mitigation Summary\n\n");
    output.push_str("interrupted_unsafe_work: ");
    output.push_str(bool_label(evidence.interrupted_unsafe_work));
    output.push('\n');
    output.push_str("reassigned_safe_work: ");
    output.push_str(bool_label(evidence.reassigned_safe_work));
    output.push('\n');
    output.push_str("objective_satisfied_after_mitigation: ");
    output.push_str(bool_label(evidence.objective_satisfied_after_mitigation));
    output.push_str("\n\n");
    output.push_str("## Limitation\n\n");
    output.push_str(&evidence.limitation_note);
    output.push('\n');
    output
}

fn export_evidence_bundle_lines(report: &DemoReport) -> String {
    let evidence = report
        .evidence_bundle
        .as_ref()
        .expect("evidence bundle reports always include evidence summary");
    let mut output = String::new();
    output.push_str("bundle|name|");
    output.push_str(&report.name);
    output.push('\n');
    output.push_str("bundle|title|");
    output.push_str(&report.title);
    output.push('\n');
    output.push_str("bundle|status|");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("bundle|kind|");
    output.push_str(report.kind.label());
    output.push('\n');
    output.push_str("bundle|run_name|");
    output.push_str(&evidence.run_name);
    output.push('\n');
    output.push_str("bundle|max_steps|");
    output.push_str(&evidence.max_steps.to_string());
    output.push('\n');
    output.push_str("bundle|latency_ticks|");
    output.push_str(&evidence.latency_ticks.to_string());
    output.push('\n');
    output.push_str("bundle|outcome|");
    output.push_str(report.comparative.outcome.label());
    output.push('\n');
    output.push_str("bundle|replay_verified|");
    output.push_str(bool_label(evidence.replay_verified));
    output.push('\n');
    output.push_str("bundle|manual_mission_outcome|");
    output.push_str(&evidence.manual_mission_outcome);
    output.push('\n');
    output.push_str("bundle|autonomy_mission_outcome|");
    output.push_str(&evidence.autonomy_mission_outcome);
    output.push('\n');
    push_branch_lines(&mut output, "manual", &report.comparative.manual);
    push_branch_lines(&mut output, "autonomy", &report.comparative.autonomy);
    output.push_str("comparison|objective|");
    output.push_str(&evidence.objective_comparison);
    output.push('\n');
    output.push_str("comparison|safety|");
    output.push_str(&evidence.safety_comparison);
    output.push('\n');
    output.push_str("mitigation|interrupted_unsafe_work|");
    output.push_str(bool_label(evidence.interrupted_unsafe_work));
    output.push('\n');
    output.push_str("mitigation|reassigned_safe_work|");
    output.push_str(bool_label(evidence.reassigned_safe_work));
    output.push('\n');
    output.push_str("mitigation|objective_satisfied_after_mitigation|");
    output.push_str(bool_label(evidence.objective_satisfied_after_mitigation));
    output.push('\n');
    output.push_str("limitation|note|");
    output.push_str(&evidence.limitation_note);
    output.push('\n');
    output
}

fn push_evidence_branch_markdown(output: &mut String, branch: &DemoBranchSummary) {
    output.push_str("| ");
    output.push_str(branch.control_mode.label());
    output.push_str(" | ");
    output.push_str(control_boundary_label(branch.control_mode));
    output.push_str(" | ");
    output.push_str(bool_label(branch.replay_verified));
    output.push_str(" | ");
    output.push_str(bool_label(branch.objective_satisfied));
    output.push_str(" | ");
    output.push_str(&branch.risk_blocks.to_string());
    output.push_str(" | ");
    output.push_str(&branch.delayed_commands.to_string());
    output.push_str(" | ");
    output.push_str(&branch.commands_applied.to_string());
    output.push_str(" | ");
    output.push_str(&branch.stop_reason);
    output.push_str(" | ");
    output.push_str(&branch.capsule_fingerprint);
    output.push_str(" |\n");
}

fn branch_reassigned_safe_work(comparative: &ComparativeRunResult) -> bool {
    let mut interrupted_seen = false;
    for event in &comparative.autonomy.events {
        match &event.kind {
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask { .. },
                ..
            } => interrupted_seen = true,
            EventKind::ActionApplied {
                action: WorkerAction::StartTask { .. },
                ..
            } if interrupted_seen => return true,
            _ => {}
        }
    }

    false
}

fn mission_outcome_label(branch: &crate::ComparativeBranchResult, degraded: bool) -> &'static str {
    if branch.objective_satisfied && (degraded || branch.risk_blocks > 0) {
        "complete_degraded"
    } else if branch.objective_satisfied {
        "complete"
    } else if branch.risk_blocks > 0 {
        "failed_objective"
    } else {
        match branch.stop_reason {
            crate::ComparativeBranchStopReason::MaxStepsReached => "timed_out",
            crate::ComparativeBranchStopReason::VerificationFailed => "failed_objective",
            crate::ComparativeBranchStopReason::RiskBlocked => "failed_objective",
            crate::ComparativeBranchStopReason::ObjectiveSatisfied => "complete",
            crate::ComparativeBranchStopReason::LocalAutonomyAvoidedRisk => "complete_degraded",
            crate::ComparativeBranchStopReason::TerminalBlocked => "blocked_terminal",
            crate::ComparativeBranchStopReason::FailedObjective => "failed_objective",
            crate::ComparativeBranchStopReason::TimedOut => "timed_out",
        }
    }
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
        run_latency_critical_mission, scenario_manifest, validate_scenario_against_manifest,
        ComparativeOutcome, ControlMode, DemoReportError, DemoReportKind, DemoReportStatus,
    };

    #[test]
    fn latency_risk_demo_report_builds() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");

        assert_eq!(report.name, "latency-risk-demo");
        assert_eq!(report.kind, DemoReportKind::ComparativeDemo);
        assert_eq!(report.status, DemoReportStatus::Passed);
        assert_eq!(
            report.comparative.outcome,
            ComparativeOutcome::AutonomyAvoidedRisk
        );
    }

    #[test]
    fn report_uses_existing_comparative_and_proposal_results() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");
        let proposal = report
            .proposal
            .as_ref()
            .expect("latency-risk-demo should include proposal summary");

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
        assert_eq!(proposal.proposals_suggested, 3);
        assert_eq!(proposal.proposals_accepted, 3);
        assert!(proposal.replay_verified);
        assert_eq!(proposal.stop_reason, "proposal_avoided_risk");
    }

    #[test]
    fn fingerprints_are_present_and_formatted() {
        let report = build_demo_report("latency-risk-demo").expect("demo report should build");
        let proposal = report
            .proposal
            .as_ref()
            .expect("latency-risk-demo should include proposal summary");

        assert_fingerprint(&report.comparative.manual.capsule_fingerprint);
        assert_fingerprint(&report.comparative.autonomy.capsule_fingerprint);
        assert_fingerprint(&proposal.capsule_fingerprint);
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
        for name in ["latency-risk-demo", "latency-critical-mission-evidence"] {
            let report = build_demo_report(name).expect("demo report should build");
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
    }

    #[test]
    fn latency_critical_mission_evidence_bundle_builds() {
        let report = build_demo_report("latency-critical-mission-evidence")
            .expect("evidence bundle should build");
        let evidence = report
            .evidence_bundle
            .as_ref()
            .expect("evidence bundle should exist");

        assert_eq!(report.kind, DemoReportKind::EvidenceBundle);
        assert_eq!(report.status, DemoReportStatus::Passed);
        assert_eq!(evidence.run_name, "latency-critical-mission");
        assert_eq!(evidence.max_steps, 10);
        assert_eq!(evidence.latency_ticks, 3);
        assert!(evidence.replay_verified);
        assert_eq!(evidence.manual_mission_outcome, "failed_objective");
        assert_eq!(evidence.autonomy_mission_outcome, "complete_degraded");
    }

    #[test]
    fn evidence_bundle_records_manual_and_autonomy_outcomes() {
        let report = build_demo_report("latency-critical-mission-evidence")
            .expect("evidence bundle should build");

        assert_eq!(report.comparative.manual.stop_reason, "risk_blocked");
        assert!(!report.comparative.manual.objective_satisfied);
        assert_eq!(
            report.comparative.autonomy.stop_reason,
            "objective_satisfied"
        );
        assert!(report.comparative.autonomy.objective_satisfied);
    }

    #[test]
    fn evidence_bundle_includes_deterministic_fingerprints_and_mitigation_summary() {
        let report = build_demo_report("latency-critical-mission-evidence")
            .expect("evidence bundle should build");
        let evidence = report
            .evidence_bundle
            .as_ref()
            .expect("evidence bundle should exist");

        assert_fingerprint(&report.comparative.manual.capsule_fingerprint);
        assert_fingerprint(&report.comparative.autonomy.capsule_fingerprint);
        assert!(evidence.interrupted_unsafe_work);
        assert!(evidence.reassigned_safe_work);
        assert!(evidence.objective_satisfied_after_mitigation);
    }

    #[test]
    fn evidence_bundle_output_order_is_stable() {
        let report = build_demo_report("latency-critical-mission-evidence")
            .expect("evidence bundle should build");

        let first_markdown = export_demo_report_markdown(&report);
        let second_markdown = export_demo_report_markdown(&report);
        let first_lines = export_demo_report_lines(&report);
        let second_lines = export_demo_report_lines(&report);

        assert_eq!(first_markdown, second_markdown);
        assert_eq!(first_lines, second_lines);
        assert!(first_markdown.contains("# Evidence Bundle: Latency Critical Mission Evidence"));
        assert!(first_markdown.contains("run_name: latency-critical-mission\n"));
        assert!(first_markdown.contains(
            "objective_comparison: manual_failed_objective_autonomy_satisfied_objective\n"
        ));
        assert!(first_markdown.contains("manual_mission_outcome: failed_objective\n"));
        assert!(first_markdown.contains("autonomy_mission_outcome: complete_degraded\n"));
        assert!(first_lines.contains("bundle|name|latency-critical-mission-evidence\n"));
        assert!(first_lines.contains("bundle|manual_mission_outcome|failed_objective\n"));
        assert!(first_lines.contains("bundle|autonomy_mission_outcome|complete_degraded\n"));
        assert!(first_lines.contains("mitigation|reassigned_safe_work|true\n"));
    }

    #[test]
    fn evidence_bundle_does_not_mutate_run_state() {
        let before = run_latency_critical_mission(10, 3);
        let _report = build_demo_report("latency-critical-mission-evidence")
            .expect("evidence bundle should build");
        let after = run_latency_critical_mission(10, 3);

        assert_eq!(before, after);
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
