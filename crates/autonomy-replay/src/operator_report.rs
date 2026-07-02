use std::error::Error;
use std::fmt;

use autonomy_core::Quantity;
use autonomy_sim::{
    mining_bootstrap_objective, objective_satisfied, ScheduleOutcome, WorkerAction,
    MINING_BOOTSTRAP_STORAGE_ID,
};

use crate::{
    bounded_proposal::bounded_proposal_label,
    event_log::{EventEnvelope, EventKind},
    run_capsule::{run_capsule_for_scenario, EventSummary, StateSummary},
    scenario::{
        run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
        run_worker_failure_recovery, ScenarioError, ScenarioRun,
    },
    scenario_registry::{
        scenario_manifest, validate_scenario_against_manifest, ScenarioManifest,
        ScenarioRegistryError,
    },
    verifier::{verify_scenario_evidence, VerificationError, VerificationStatus},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorReportStatus {
    Passed,
    Failed,
}

impl OperatorReportStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorReport {
    pub scenario_name: String,
    pub title: String,
    pub category: String,
    pub purpose: String,
    pub status: OperatorReportStatus,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub manifest_validation_passed: bool,
    pub evidence_verification_passed: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub capsule_fingerprint: String,
    pub state_summary: OperatorStateSummary,
    pub event_summary: OperatorEventSummary,
    pub causal_summary: String,
    pub notable_events: Vec<OperatorNotableEvent>,
    pub acceptance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorStateSummary {
    pub initial_tick: u64,
    pub final_tick: u64,
    pub initial_storage_iron: Quantity,
    pub final_storage_iron: Quantity,
    pub initial_resource_iron_remaining: Quantity,
    pub final_resource_iron_remaining: Quantity,
    pub initial_active_workers: usize,
    pub final_active_workers: usize,
    pub initial_disabled_workers: usize,
    pub final_disabled_workers: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorEventSummary {
    pub applied_actions: usize,
    pub rejected_actions: usize,
    pub policy_rejections: usize,
    pub proposal_rejections: usize,
    pub failures: usize,
    pub recoveries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorNotableEvent {
    pub event_id: u64,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperatorReportError {
    UnsupportedScenario(String),
    ScenarioFailed(String),
    ManifestValidationFailed(ScenarioRegistryError),
    EvidenceVerificationFailed(VerificationError),
}

impl fmt::Display for OperatorReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScenario(name) => write!(f, "unsupported scenario '{name}'"),
            Self::ScenarioFailed(reason) => write!(f, "{reason}"),
            Self::ManifestValidationFailed(error) => write!(f, "{error}"),
            Self::EvidenceVerificationFailed(error) => write!(f, "{error}"),
        }
    }
}

impl Error for OperatorReportError {}

pub fn build_operator_report(scenario_name: &str) -> Result<OperatorReport, OperatorReportError> {
    let manifest = scenario_manifest(scenario_name)
        .ok_or_else(|| OperatorReportError::UnsupportedScenario(scenario_name.to_string()))?;
    let run = run_known_scenario(scenario_name)
        .map_err(|error| OperatorReportError::ScenarioFailed(error.to_string()))?;
    let capsule = run_capsule_for_scenario(scenario_name)
        .map_err(|error| OperatorReportError::ScenarioFailed(error.to_string()))?;
    let manifest_validation = validate_scenario_against_manifest(scenario_name)
        .map_err(OperatorReportError::ManifestValidationFailed)?;
    let verification = verify_scenario_evidence(scenario_name)
        .map_err(OperatorReportError::EvidenceVerificationFailed)?;
    let objective_satisfied = objective_satisfied(
        &run.final_state,
        &mining_bootstrap_objective(),
        MINING_BOOTSTRAP_STORAGE_ID,
    );
    let evidence_verification_passed = verification.status == VerificationStatus::Passed;
    let status = if capsule.replay_verified
        && objective_satisfied
        && manifest_validation.passed
        && evidence_verification_passed
    {
        OperatorReportStatus::Passed
    } else {
        OperatorReportStatus::Failed
    };

    Ok(OperatorReport {
        scenario_name: manifest.name.to_string(),
        title: manifest.title.to_string(),
        category: manifest.category.label().to_string(),
        purpose: manifest.purpose.to_string(),
        status,
        replay_verified: capsule.replay_verified,
        objective_satisfied,
        manifest_validation_passed: manifest_validation.passed,
        evidence_verification_passed,
        event_count: capsule.event_summary.event_count,
        final_tick: capsule.final_state.tick.value(),
        capsule_fingerprint: capsule.fingerprints.capsule.to_string(),
        state_summary: operator_state_summary(&capsule.initial_state, &capsule.final_state),
        event_summary: operator_event_summary(&capsule.event_summary),
        causal_summary: causal_summary_from_events(manifest, &run.events),
        notable_events: notable_events_from_events(&run.events),
        acceptance: manifest
            .acceptance
            .iter()
            .map(|criterion| (*criterion).to_string())
            .collect(),
    })
}

pub fn export_operator_report_markdown(report: &OperatorReport) -> String {
    let mut output = String::new();
    output.push_str("# Operator Report: ");
    output.push_str(&report.title);
    output.push_str("\n\n");
    output.push_str("scenario: ");
    output.push_str(&report.scenario_name);
    output.push('\n');
    output.push_str("category: ");
    output.push_str(&report.category);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(report.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(report.objective_satisfied));
    output.push('\n');
    output.push_str("manifest_validation: ");
    output.push_str(pass_label(report.manifest_validation_passed));
    output.push('\n');
    output.push_str("evidence_verification: ");
    output.push_str(pass_label(report.evidence_verification_passed));
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&report.capsule_fingerprint);
    output.push_str("\n\n");

    output.push_str("## Purpose\n\n");
    output.push_str(&report.purpose);
    output.push_str("\n\n");

    output.push_str("## Execution Summary\n\n");
    output.push_str("- events: ");
    output.push_str(&report.event_count.to_string());
    output.push('\n');
    output.push_str("- final_tick: ");
    output.push_str(&report.final_tick.to_string());
    output.push('\n');
    output.push_str("- applied_actions: ");
    output.push_str(&report.event_summary.applied_actions.to_string());
    output.push('\n');
    output.push_str("- rejected_actions: ");
    output.push_str(&report.event_summary.rejected_actions.to_string());
    output.push('\n');
    output.push_str("- policy_rejections: ");
    output.push_str(&report.event_summary.policy_rejections.to_string());
    output.push('\n');
    output.push_str("- proposal_rejections: ");
    output.push_str(&report.event_summary.proposal_rejections.to_string());
    output.push('\n');
    output.push_str("- failures: ");
    output.push_str(&report.event_summary.failures.to_string());
    output.push('\n');
    output.push_str("- recoveries: ");
    output.push_str(&report.event_summary.recoveries.to_string());
    output.push_str("\n\n");

    output.push_str("## State Summary\n\n");
    push_state_summary_markdown(&mut output, &report.state_summary);
    output.push('\n');

    output.push_str("## Causal Summary\n\n");
    output.push_str(&report.causal_summary);
    output.push_str("\n\n");

    output.push_str("## Notable Events\n\n");
    for event in &report.notable_events {
        output.push_str("- event ");
        output.push_str(&event.event_id.to_string());
        output.push_str(": ");
        output.push_str(&event.description);
        output.push('\n');
    }
    if report.notable_events.is_empty() {
        output.push_str("- none\n");
    }
    output.push('\n');

    output.push_str("## Acceptance Criteria\n\n");
    for criterion in &report.acceptance {
        output.push_str("- ");
        output.push_str(criterion);
        output.push('\n');
    }

    output
}

pub fn export_operator_report_lines(report: &OperatorReport) -> String {
    let mut output = String::new();
    push_line(
        &mut output,
        "operator_report|scenario",
        &report.scenario_name,
    );
    push_line(&mut output, "operator_report|title", &report.title);
    push_line(&mut output, "operator_report|category", &report.category);
    output.push_str("operator_report|status|");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("operator_report|replay_verified|");
    output.push_str(bool_label(report.replay_verified));
    output.push('\n');
    output.push_str("operator_report|objective_satisfied|");
    output.push_str(bool_label(report.objective_satisfied));
    output.push('\n');
    output.push_str("operator_report|manifest_validation|");
    output.push_str(pass_label(report.manifest_validation_passed));
    output.push('\n');
    output.push_str("operator_report|evidence_verification|");
    output.push_str(pass_label(report.evidence_verification_passed));
    output.push('\n');
    output.push_str("operator_report|events|");
    output.push_str(&report.event_count.to_string());
    output.push('\n');
    output.push_str("operator_report|final_tick|");
    output.push_str(&report.final_tick.to_string());
    output.push('\n');
    output.push_str("operator_report|capsule_fingerprint|");
    output.push_str(&report.capsule_fingerprint);
    output.push('\n');
    push_line(&mut output, "operator_report|purpose", &report.purpose);
    push_line(
        &mut output,
        "operator_report|causal_summary",
        &report.causal_summary,
    );

    let state = &report.state_summary;
    output.push_str("state|initial_tick|");
    output.push_str(&state.initial_tick.to_string());
    output.push('\n');
    output.push_str("state|final_tick|");
    output.push_str(&state.final_tick.to_string());
    output.push('\n');
    output.push_str("state|initial_storage_iron|");
    output.push_str(&state.initial_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("state|final_storage_iron|");
    output.push_str(&state.final_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("state|initial_resource_iron_remaining|");
    output.push_str(&state.initial_resource_iron_remaining.value().to_string());
    output.push('\n');
    output.push_str("state|final_resource_iron_remaining|");
    output.push_str(&state.final_resource_iron_remaining.value().to_string());
    output.push('\n');
    output.push_str("state|initial_active_workers|");
    output.push_str(&state.initial_active_workers.to_string());
    output.push('\n');
    output.push_str("state|final_active_workers|");
    output.push_str(&state.final_active_workers.to_string());
    output.push('\n');
    output.push_str("state|initial_disabled_workers|");
    output.push_str(&state.initial_disabled_workers.to_string());
    output.push('\n');
    output.push_str("state|final_disabled_workers|");
    output.push_str(&state.final_disabled_workers.to_string());
    output.push('\n');

    let events = &report.event_summary;
    output.push_str("events|applied_actions|");
    output.push_str(&events.applied_actions.to_string());
    output.push('\n');
    output.push_str("events|rejected_actions|");
    output.push_str(&events.rejected_actions.to_string());
    output.push('\n');
    output.push_str("events|policy_rejections|");
    output.push_str(&events.policy_rejections.to_string());
    output.push('\n');
    output.push_str("events|proposal_rejections|");
    output.push_str(&events.proposal_rejections.to_string());
    output.push('\n');
    output.push_str("events|failures|");
    output.push_str(&events.failures.to_string());
    output.push('\n');
    output.push_str("events|recoveries|");
    output.push_str(&events.recoveries.to_string());
    output.push('\n');

    for event in &report.notable_events {
        output.push_str("notable|");
        output.push_str(&event.event_id.to_string());
        output.push('|');
        output.push_str(&escape_line_field(&event.description));
        output.push('\n');
    }

    for criterion in &report.acceptance {
        push_line(&mut output, "acceptance", criterion);
    }

    output
}

fn run_known_scenario(scenario_name: &str) -> Result<ScenarioRun, ScenarioError> {
    match scenario_name {
        "mining-bootstrap" => run_mining_bootstrap(),
        "worker-failure" => run_worker_failure_recovery(),
        "policy-gate" => run_policy_gate(),
        "scheduled-mining" => run_scheduled_mining(),
        "proposal-adapter" => run_proposal_adapter(),
        _ => Err(ScenarioError::ObjectiveNotSatisfied),
    }
}

fn operator_state_summary(
    initial_state: &StateSummary,
    final_state: &StateSummary,
) -> OperatorStateSummary {
    OperatorStateSummary {
        initial_tick: initial_state.tick.value(),
        final_tick: final_state.tick.value(),
        initial_storage_iron: initial_state.total_storage_iron,
        final_storage_iron: final_state.total_storage_iron,
        initial_resource_iron_remaining: initial_state.total_resource_iron_remaining,
        final_resource_iron_remaining: final_state.total_resource_iron_remaining,
        initial_active_workers: initial_state.active_workers,
        final_active_workers: final_state.active_workers,
        initial_disabled_workers: initial_state.disabled_workers,
        final_disabled_workers: final_state.disabled_workers,
    }
}

fn operator_event_summary(summary: &EventSummary) -> OperatorEventSummary {
    OperatorEventSummary {
        applied_actions: summary.action_applied_count,
        rejected_actions: summary.action_rejected_count,
        policy_rejections: summary.policy_rejected_count,
        proposal_rejections: summary.proposal_rejected_count,
        failures: summary.failure_event_count,
        recoveries: summary.recovery_event_count,
    }
}

fn causal_summary_from_events(manifest: &ScenarioManifest, events: &[EventEnvelope]) -> String {
    let mut parts = Vec::new();
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::ObjectiveAccepted { .. }))
    {
        parts.push("objective accepted");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::DecisionEmitted { .. }))
    {
        parts.push("decision emitted");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::TaskAssigned { .. }))
    {
        parts.push("task assigned");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::ProposalRejected { .. }))
    {
        parts.push("proposal rejected");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::ProposalAccepted { .. }))
    {
        parts.push("proposal accepted");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::FailureInjected { .. }))
    {
        parts.push("failure injected");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::RecoveryEmitted { .. }))
    {
        parts.push("recovery emitted");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::SchedulerEmitted { .. }))
    {
        parts.push("scheduler emitted action");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::PolicyRejected { .. }))
    {
        parts.push("policy rejected action");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::PolicyAccepted { .. }))
    {
        parts.push("policy accepted action");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionRejected { .. }))
    {
        parts.push("action rejected");
    }
    if events
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionApplied { .. }))
    {
        parts.push("action applied");
    }
    parts.push("replay verified");

    if parts.len() == 1 {
        return format!("{} evidence replay verified.", manifest.title);
    }

    let mut summary = parts.join(" -> ");
    if let Some(first) = summary.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    summary.push('.');
    summary
}

fn notable_events_from_events(events: &[EventEnvelope]) -> Vec<OperatorNotableEvent> {
    events.iter().filter_map(notable_event_from_event).collect()
}

fn notable_event_from_event(event: &EventEnvelope) -> Option<OperatorNotableEvent> {
    match &event.kind {
        EventKind::FailureInjected { worker_id, reason } => Some(notable(
            event.id.value(),
            format!(
                "FailureInjected worker={} reason={}.",
                worker_id.value(),
                failure_reason_label(*reason)
            ),
        )),
        EventKind::RecoveryEmitted {
            worker_id,
            recovery,
        } => Some(notable(
            event.id.value(),
            format!(
                "RecoveryEmitted worker={} recovery={}.",
                worker_id.value(),
                recovery_kind_label(*recovery)
            ),
        )),
        EventKind::PolicyRejected {
            action, context, ..
        } => Some(notable(
            event.id.value(),
            format!(
                "PolicyRejected {} assignment={}.",
                action_label(action),
                optional_assignment_label(context.assignment_id)
            ),
        )),
        EventKind::ProposalRejected { .. } => {
            Some(notable(event.id.value(), "ProposalRejected recorded."))
        }
        EventKind::ProposalAccepted { .. } => {
            Some(notable(event.id.value(), "ProposalAccepted recorded."))
        }
        EventKind::TelemetryUpdated { update } => Some(notable(
            event.id.value(),
            format!("TelemetryUpdated {}.", update.label()),
        )),
        EventKind::RiskBlockedAction { action, assessment } => Some(notable(
            event.id.value(),
            format!(
                "RiskBlockedAction {} {}.",
                action_label(action),
                risk_assessment_label(assessment)
            ),
        )),
        EventKind::BoundedProposalSuggested { decision } => Some(notable(
            event.id.value(),
            format!(
                "BoundedProposalSuggested {} reason={}.",
                bounded_proposal_label(&decision.proposal),
                decision.reason
            ),
        )),
        EventKind::BoundedProposalRejected { proposal, reason } => Some(notable(
            event.id.value(),
            format!(
                "BoundedProposalRejected {} reason={reason}.",
                bounded_proposal_label(proposal)
            ),
        )),
        EventKind::BoundedProposalApplied { proposal } => Some(notable(
            event.id.value(),
            format!(
                "BoundedProposalApplied {}.",
                bounded_proposal_label(proposal)
            ),
        )),
        EventKind::SchedulerEmitted {
            assignment_id,
            outcome,
        } => Some(notable(
            event.id.value(),
            format!(
                "Scheduler emitted {} for assignment {}.",
                schedule_outcome_label(outcome),
                assignment_id.value()
            ),
        )),
        EventKind::ActionRejected {
            action, context, ..
        } => Some(notable(
            event.id.value(),
            format!(
                "ActionRejected {} assignment={}.",
                action_label(action),
                optional_assignment_label(context.assignment_id)
            ),
        )),
        EventKind::ActionApplied {
            action,
            context,
            resulting_tick,
        } => Some(notable(
            event.id.value(),
            format!(
                "ActionApplied {} assignment={} resulting_tick={}.",
                action_label(action),
                optional_assignment_label(context.assignment_id),
                resulting_tick.value()
            ),
        )),
        EventKind::CommandSubmitted { .. }
        | EventKind::CommandApplied { .. }
        | EventKind::ProposalReceived { .. }
        | EventKind::ProposalParsed { .. }
        | EventKind::ObjectiveAccepted { .. }
        | EventKind::DecisionEmitted { .. }
        | EventKind::TaskCreated { .. }
        | EventKind::TaskAssigned { .. }
        | EventKind::RiskAssessed { .. }
        | EventKind::BoundedProposalAccepted { .. }
        | EventKind::AdapterDeclarationObserved { .. }
        | EventKind::AdapterActionRequestObserved { .. }
        | EventKind::AdapterActionResultObserved { .. }
        | EventKind::AdapterRejectionObserved { .. }
        | EventKind::PolicyAccepted { .. }
        | EventKind::ActionRequested { .. } => None,
    }
}

fn notable(event_id: u64, description: impl Into<String>) -> OperatorNotableEvent {
    OperatorNotableEvent {
        event_id,
        description: description.into(),
    }
}

fn push_state_summary_markdown(output: &mut String, summary: &OperatorStateSummary) {
    output.push_str("initial_tick: ");
    output.push_str(&summary.initial_tick.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&summary.final_tick.to_string());
    output.push('\n');
    output.push_str("initial_storage_iron: ");
    output.push_str(&summary.initial_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("final_storage_iron: ");
    output.push_str(&summary.final_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("initial_resource_iron_remaining: ");
    output.push_str(&summary.initial_resource_iron_remaining.value().to_string());
    output.push('\n');
    output.push_str("final_resource_iron_remaining: ");
    output.push_str(&summary.final_resource_iron_remaining.value().to_string());
    output.push('\n');
    output.push_str("initial_active_workers: ");
    output.push_str(&summary.initial_active_workers.to_string());
    output.push('\n');
    output.push_str("final_active_workers: ");
    output.push_str(&summary.final_active_workers.to_string());
    output.push('\n');
    output.push_str("initial_disabled_workers: ");
    output.push_str(&summary.initial_disabled_workers.to_string());
    output.push('\n');
    output.push_str("final_disabled_workers: ");
    output.push_str(&summary.final_disabled_workers.to_string());
    output.push('\n');
}

fn push_line(output: &mut String, key: &str, value: &str) {
    output.push_str(key);
    output.push('|');
    output.push_str(&escape_line_field(value));
    output.push('\n');
}

fn escape_line_field(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('\n', "\\n")
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn pass_label(value: bool) -> &'static str {
    if value {
        "passed"
    } else {
        "failed"
    }
}

fn action_label(action: &WorkerAction) -> &'static str {
    match action {
        WorkerAction::Move { .. } => "Move",
        WorkerAction::Mine { .. } => "Mine",
        WorkerAction::Deposit { .. } => "Deposit",
        WorkerAction::Recharge { .. } => "Recharge",
        WorkerAction::Wait { .. } => "Wait",
        WorkerAction::DisableWorker { .. } => "DisableWorker",
        WorkerAction::RepairWorker { .. } => "RepairWorker",
        WorkerAction::StartTask { .. } => "StartTask",
        WorkerAction::ProgressTask { .. } => "ProgressTask",
        WorkerAction::ResumeTask { .. } => "ResumeTask",
        WorkerAction::InterruptTask { .. } => "InterruptTask",
        WorkerAction::AbortTask { .. } => "AbortTask",
    }
}

fn schedule_outcome_label(outcome: &ScheduleOutcome) -> String {
    match outcome {
        ScheduleOutcome::Action { action, .. } => format!("Action {}", action_label(action)),
        ScheduleOutcome::Complete { .. } => "Complete".to_string(),
        ScheduleOutcome::Blocked { reason, .. } => format!("Blocked {reason:?}"),
    }
}

fn optional_assignment_label(assignment_id: Option<autonomy_core::AssignmentId>) -> String {
    assignment_id
        .map(|id| id.value().to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn failure_reason_label(reason: autonomy_sim::FailureReason) -> &'static str {
    match reason {
        autonomy_sim::FailureReason::Injected => "Injected",
    }
}

fn recovery_kind_label(recovery: autonomy_sim::RecoveryKind) -> &'static str {
    match recovery {
        autonomy_sim::RecoveryKind::RepairWorker => "RepairWorker",
    }
}

fn risk_assessment_label(assessment: &crate::risk::RiskAssessment) -> String {
    let reasons = if assessment.reasons.is_empty() {
        "none".to_string()
    } else {
        assessment
            .reasons
            .iter()
            .map(|reason| reason.label())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!("level={} reasons={reasons}", assessment.level.label())
}

#[cfg(test)]
mod tests {
    use super::{
        build_operator_report, export_operator_report_lines, export_operator_report_markdown,
        OperatorReportStatus,
    };

    const SCENARIOS: &[&str] = &[
        "mining-bootstrap",
        "worker-failure",
        "policy-gate",
        "scheduled-mining",
        "proposal-adapter",
    ];

    #[test]
    fn operator_report_builds_for_all_known_scenarios() {
        for scenario in SCENARIOS {
            let report = build_operator_report(scenario).expect("report should build");

            assert_eq!(report.scenario_name, *scenario);
            assert_eq!(report.status, OperatorReportStatus::Passed);
            assert!(report.replay_verified);
            assert!(report.objective_satisfied);
            assert!(report.manifest_validation_passed);
            assert!(report.evidence_verification_passed);
            assert!(report.capsule_fingerprint.starts_with("fp:"));
            assert!(!report.title.is_empty());
            assert!(!report.category.is_empty());
            assert!(!report.purpose.is_empty());
            assert!(!report.acceptance.is_empty());
        }
    }

    #[test]
    fn operator_report_includes_summary_fields() {
        let report = build_operator_report("scheduled-mining").expect("report should build");

        assert_eq!(report.event_count, 14);
        assert_eq!(report.final_tick, 2);
        assert_eq!(report.event_summary.applied_actions, 2);
        assert_eq!(report.event_summary.rejected_actions, 0);
        assert_eq!(report.state_summary.initial_storage_iron.value(), 0);
        assert_eq!(report.state_summary.final_storage_iron.value(), 10);
        assert_eq!(
            report.state_summary.initial_resource_iron_remaining.value(),
            100
        );
        assert_eq!(
            report.state_summary.final_resource_iron_remaining.value(),
            90
        );
    }

    #[test]
    fn worker_failure_report_includes_failure_and_recovery_notables() {
        let report = build_operator_report("worker-failure").expect("report should build");
        let text = notable_text(&report);

        assert!(text.contains("FailureInjected"));
        assert!(text.contains("RecoveryEmitted"));
    }

    #[test]
    fn policy_gate_report_includes_policy_rejection_notable() {
        let report = build_operator_report("policy-gate").expect("report should build");
        let text = notable_text(&report);

        assert!(text.contains("PolicyRejected"));
    }

    #[test]
    fn proposal_adapter_report_includes_rejected_and_accepted_proposal_notables() {
        let report = build_operator_report("proposal-adapter").expect("report should build");
        let text = notable_text(&report);

        assert!(text.contains("ProposalRejected"));
        assert!(text.contains("ProposalAccepted"));
    }

    #[test]
    fn scheduled_mining_report_includes_scheduler_notables() {
        let report = build_operator_report("scheduled-mining").expect("report should build");
        let text = notable_text(&report);

        assert!(text.contains("Scheduler emitted"));
        assert!(text.contains("ActionApplied"));
    }

    #[test]
    fn markdown_export_is_deterministic() {
        let report = build_operator_report("scheduled-mining").expect("report should build");
        let first = export_operator_report_markdown(&report);
        let second = export_operator_report_markdown(&report);

        assert_eq!(first, second);
        assert!(first.starts_with("# Operator Report: Scheduled Mining\n"));
        assert!(first.contains("capsule_fingerprint: fp:2561cf6285eb36bc\n"));
    }

    #[test]
    fn line_export_is_deterministic() {
        let report = build_operator_report("proposal-adapter").expect("report should build");
        let first = export_operator_report_lines(&report);
        let second = export_operator_report_lines(&report);

        assert_eq!(first, second);
        assert!(first.contains("operator_report|scenario|proposal-adapter\n"));
        assert!(first.contains("operator_report|status|passed\n"));
        assert!(first.contains("notable|"));
    }

    #[test]
    fn running_report_generation_twice_produces_identical_output() {
        let first = export_operator_report_markdown(
            &build_operator_report("proposal-adapter").expect("report should build"),
        );
        let second = export_operator_report_markdown(
            &build_operator_report("proposal-adapter").expect("report should build"),
        );

        assert_eq!(first, second);
    }

    #[test]
    fn report_output_has_no_timestamps_or_absolute_paths() {
        let report = build_operator_report("proposal-adapter").expect("report should build");
        let output = export_operator_report_markdown(&report);

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn unknown_scenario_is_rejected() {
        assert!(build_operator_report("missing").is_err());
    }

    fn notable_text(report: &super::OperatorReport) -> String {
        report
            .notable_events
            .iter()
            .map(|event| event.description.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
