use autonomy_core::{fingerprint_lines, EventId, Fingerprint, Quantity, SimError, Tick};
use autonomy_sim::{
    DecisionKind, FailureReason, ObjectiveKind, ParsedProposal, PolicyError, ProposalError,
    ProposalRejection, ProposalValidationError, ProposedObjective, RecoveryKind, ResourceKind,
    ScheduleBlockReason, ScheduleOutcome, TaskKind, WorkerAction, WorkerAdapterAction,
    WorkerAdapterActionKind, WorkerAdapterActionRequest, WorkerAdapterActionResult,
    WorkerAdapterActionStatus, WorkerAdapterDeclaration, WorkerAdapterRef,
    WorkerAdapterRejectionReason, WorkerCapability, WorkerStatus, WorldState,
};

use crate::{
    artifact::{build_causal_artifact, export_artifact_lines},
    bounded_proposal::{bounded_proposal_label, ProposalDecision},
    command_latency::{CommandSource, DelayedCommand, OperatorCommand},
    event_log::{EventEnvelope, EventKind},
    risk::{RiskAssessment, RiskLevel, RiskReason},
    scenario::{
        run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
        run_worker_failure_recovery, ScenarioError, ScenarioRun,
    },
    telemetry::{PowerMargin, TelemetryUpdate, TerrainStability},
    verification::verify_replay,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunCapsuleStatus {
    Ok,
    Failed,
}

impl RunCapsuleStatus {
    const fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSummary {
    pub tick: Tick,
    pub worker_count: usize,
    pub active_workers: usize,
    pub disabled_workers: usize,
    pub resource_node_count: usize,
    pub storage_count: usize,
    pub total_storage_iron: Quantity,
    pub total_resource_iron_remaining: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventSummary {
    pub event_count: usize,
    pub first_event_id: Option<EventId>,
    pub last_event_id: Option<EventId>,
    pub action_applied_count: usize,
    pub action_rejected_count: usize,
    pub policy_rejected_count: usize,
    pub proposal_rejected_count: usize,
    pub failure_event_count: usize,
    pub recovery_event_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCapsuleFingerprints {
    pub initial_state: Fingerprint,
    pub final_state: Fingerprint,
    pub event_stream: Fingerprint,
    pub event_summary: Fingerprint,
    pub causal_artifact: Fingerprint,
    pub capsule: Fingerprint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCapsule {
    pub scenario_name: String,
    pub status: RunCapsuleStatus,
    pub replay_verified: bool,
    pub initial_state: StateSummary,
    pub final_state: StateSummary,
    pub event_summary: EventSummary,
    pub causal_artifact_lines: String,
    pub notes: Vec<String>,
    pub fingerprints: RunCapsuleFingerprints,
}

pub fn summarize_state(state: &WorldState) -> StateSummary {
    let active_workers = state
        .workers
        .values()
        .filter(|worker| worker.status == WorkerStatus::Active)
        .count();
    let disabled_workers = state
        .workers
        .values()
        .filter(|worker| worker.status == WorkerStatus::Disabled)
        .count();
    let total_storage_iron = state
        .storage
        .values()
        .filter_map(|storage| storage.inventory.get(&ResourceKind::Iron))
        .copied()
        .fold(Quantity::ZERO, checked_quantity_sum);
    let total_resource_iron_remaining = state
        .resource_nodes
        .values()
        .filter(|node| node.kind == ResourceKind::Iron)
        .map(|node| node.remaining)
        .fold(Quantity::ZERO, checked_quantity_sum);

    StateSummary {
        tick: state.tick,
        worker_count: state.workers.len(),
        active_workers,
        disabled_workers,
        resource_node_count: state.resource_nodes.len(),
        storage_count: state.storage.len(),
        total_storage_iron,
        total_resource_iron_remaining,
    }
}

pub fn summarize_events(events: &[EventEnvelope]) -> EventSummary {
    EventSummary {
        event_count: events.len(),
        first_event_id: events.first().map(|event| event.id),
        last_event_id: events.last().map(|event| event.id),
        action_applied_count: count_events(events, |kind| {
            matches!(kind, EventKind::ActionApplied { .. })
        }),
        action_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::ActionRejected { .. })
        }),
        policy_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::PolicyRejected { .. })
        }),
        proposal_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::ProposalRejected { .. })
        }),
        failure_event_count: count_events(events, |kind| {
            matches!(kind, EventKind::FailureInjected { .. })
        }),
        recovery_event_count: count_events(events, |kind| {
            matches!(kind, EventKind::RecoveryEmitted { .. })
        }),
    }
}

pub fn export_state_summary_lines(label: &str, summary: &StateSummary) -> String {
    let mut output = String::new();
    push_state_summary_lines(&mut output, label, summary);
    output
}

pub fn fingerprint_state_summary(summary: &StateSummary) -> Fingerprint {
    fingerprint_lines(&export_state_summary_lines("state", summary))
}

pub fn export_event_summary_lines(summary: &EventSummary) -> String {
    let mut output = String::new();
    push_event_summary_lines(&mut output, summary);
    output
}

pub fn fingerprint_event_summary(summary: &EventSummary) -> Fingerprint {
    fingerprint_lines(&export_event_summary_lines(summary))
}

pub fn export_event_stream_lines(events: &[EventEnvelope]) -> String {
    let mut output = String::new();
    for event in events {
        output.push_str("event|");
        output.push_str(&event.id.value().to_string());
        output.push_str("|tick=");
        output.push_str(&event.tick.value().to_string());
        output.push('|');
        push_event_kind_lines(&mut output, &event.kind);
        output.push('\n');
    }
    output
}

pub fn fingerprint_event_stream(events: &[EventEnvelope]) -> Fingerprint {
    fingerprint_lines(&export_event_stream_lines(events))
}

pub fn fingerprint_causal_artifact_lines(lines: &str) -> Fingerprint {
    fingerprint_lines(lines)
}

pub fn build_run_capsule(
    scenario_name: &str,
    initial_state: &WorldState,
    final_state: &WorldState,
    events: &[EventEnvelope],
    replay_verified: bool,
) -> RunCapsule {
    let artifact = build_causal_artifact(scenario_name, events, replay_verified);
    let initial_state = summarize_state(initial_state);
    let final_state = summarize_state(final_state);
    let event_summary = summarize_events(events);
    let causal_artifact_lines = export_artifact_lines(&artifact);
    let initial_state_fingerprint = fingerprint_state_summary(&initial_state);
    let final_state_fingerprint = fingerprint_state_summary(&final_state);
    let event_stream_fingerprint = fingerprint_event_stream(events);
    let event_summary_fingerprint = fingerprint_event_summary(&event_summary);
    let causal_artifact_fingerprint = fingerprint_causal_artifact_lines(&causal_artifact_lines);

    let mut capsule = RunCapsule {
        scenario_name: scenario_name.to_string(),
        status: if replay_verified {
            RunCapsuleStatus::Ok
        } else {
            RunCapsuleStatus::Failed
        },
        replay_verified,
        initial_state,
        final_state,
        event_summary,
        causal_artifact_lines,
        notes: vec![
            "generated_from_known_scenario".to_string(),
            "no_files_written".to_string(),
        ],
        fingerprints: RunCapsuleFingerprints {
            initial_state: initial_state_fingerprint,
            final_state: final_state_fingerprint,
            event_stream: event_stream_fingerprint,
            event_summary: event_summary_fingerprint,
            causal_artifact: causal_artifact_fingerprint,
            capsule: Fingerprint::new(0),
        },
    };
    capsule.fingerprints.capsule = fingerprint_lines(
        &export_run_capsule_lines_without_capsule_fingerprint(&capsule),
    );
    capsule
}

pub fn run_capsule_for_scenario(scenario_name: &str) -> Result<RunCapsule, ScenarioError> {
    let run = run_known_scenario(scenario_name)?;
    verify_replay(&run.initial_state, &run.events, &run.final_state)
        .map_err(ScenarioError::ReplayFailed)?;

    Ok(build_run_capsule(
        scenario_name,
        &run.initial_state,
        &run.final_state,
        &run.events,
        true,
    ))
}

pub fn export_run_capsule_text(capsule: &RunCapsule) -> String {
    let mut output = String::new();
    output.push_str("# Run Capsule\n\n");
    output.push_str("scenario: ");
    output.push_str(&capsule.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(capsule.status.label());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(capsule.replay_verified));
    output.push_str("\n\n");

    output.push_str("fingerprints:\n");
    output.push_str("initial_state: ");
    output.push_str(&capsule.fingerprints.initial_state.to_string());
    output.push('\n');
    output.push_str("final_state: ");
    output.push_str(&capsule.fingerprints.final_state.to_string());
    output.push('\n');
    output.push_str("event_stream: ");
    output.push_str(&capsule.fingerprints.event_stream.to_string());
    output.push('\n');
    output.push_str("event_summary: ");
    output.push_str(&capsule.fingerprints.event_summary.to_string());
    output.push('\n');
    output.push_str("causal_artifact: ");
    output.push_str(&capsule.fingerprints.causal_artifact.to_string());
    output.push('\n');
    output.push_str("capsule: ");
    output.push_str(&capsule.fingerprints.capsule.to_string());
    output.push_str("\n\n");

    output.push_str("initial_state:\n");
    push_state_summary_text(&mut output, &capsule.initial_state);
    output.push('\n');

    output.push_str("final_state:\n");
    push_state_summary_text(&mut output, &capsule.final_state);
    output.push('\n');

    output.push_str("events:\n");
    push_event_summary_text(&mut output, &capsule.event_summary);
    output.push('\n');

    output.push_str("notes:\n");
    for note in &capsule.notes {
        output.push_str("- ");
        output.push_str(note);
        output.push('\n');
    }
    output.push('\n');

    output.push_str("causal_artifact:\n");
    output.push_str(&capsule.causal_artifact_lines);
    output
}

pub fn export_run_capsule_lines(capsule: &RunCapsule) -> String {
    let mut output = export_run_capsule_lines_without_capsule_fingerprint(capsule);
    output.push_str("fingerprint|capsule|");
    output.push_str(&capsule.fingerprints.capsule.to_string());
    output.push('\n');
    output
}

pub fn fingerprint_run_capsule(capsule: &RunCapsule) -> Fingerprint {
    fingerprint_lines(&export_run_capsule_lines_without_capsule_fingerprint(
        capsule,
    ))
}

fn export_run_capsule_lines_without_capsule_fingerprint(capsule: &RunCapsule) -> String {
    let mut output = String::new();
    output.push_str("capsule|scenario|");
    output.push_str(&escape_line_field(&capsule.scenario_name));
    output.push('\n');
    output.push_str("capsule|status|");
    output.push_str(capsule.status.label());
    output.push('\n');
    output.push_str("capsule|replay_verified|");
    output.push_str(bool_label(capsule.replay_verified));
    output.push('\n');
    output.push_str("fingerprint|initial_state|");
    output.push_str(&capsule.fingerprints.initial_state.to_string());
    output.push('\n');
    output.push_str("fingerprint|final_state|");
    output.push_str(&capsule.fingerprints.final_state.to_string());
    output.push('\n');
    output.push_str("fingerprint|event_stream|");
    output.push_str(&capsule.fingerprints.event_stream.to_string());
    output.push('\n');
    output.push_str("fingerprint|event_summary|");
    output.push_str(&capsule.fingerprints.event_summary.to_string());
    output.push('\n');
    output.push_str("fingerprint|causal_artifact|");
    output.push_str(&capsule.fingerprints.causal_artifact.to_string());
    output.push('\n');

    push_state_summary_lines(&mut output, "initial", &capsule.initial_state);
    push_state_summary_lines(&mut output, "final", &capsule.final_state);
    push_event_summary_lines(&mut output, &capsule.event_summary);

    for note in &capsule.notes {
        output.push_str("note|");
        output.push_str(&escape_line_field(note));
        output.push('\n');
    }

    output.push_str("causal_artifact_begin\n");
    output.push_str(&capsule.causal_artifact_lines);
    if !capsule.causal_artifact_lines.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("causal_artifact_end\n");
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

fn push_event_kind_lines(output: &mut String, kind: &EventKind) {
    match kind {
        EventKind::CommandSubmitted { command } => {
            output.push_str("CommandSubmitted|");
            output.push_str(&delayed_command_label(command));
        }
        EventKind::CommandApplied { command } => {
            output.push_str("CommandApplied|");
            output.push_str(&delayed_command_label(command));
        }
        EventKind::TelemetryUpdated { update } => {
            output.push_str("TelemetryUpdated|");
            output.push_str(&telemetry_update_label(*update));
        }
        EventKind::RiskAssessed { action, assessment } => {
            output.push_str("RiskAssessed|action=");
            output.push_str(&action_label(action));
            output.push('|');
            output.push_str(&risk_assessment_label(assessment));
        }
        EventKind::RiskBlockedAction { action, assessment } => {
            output.push_str("RiskBlockedAction|action=");
            output.push_str(&action_label(action));
            output.push('|');
            output.push_str(&risk_assessment_label(assessment));
        }
        EventKind::BoundedProposalSuggested { decision } => {
            output.push_str("BoundedProposalSuggested|");
            output.push_str(&bounded_proposal_decision_label(decision));
        }
        EventKind::BoundedProposalAccepted { proposal } => {
            output.push_str("BoundedProposalAccepted|proposal=");
            output.push_str(&bounded_proposal_label(proposal));
        }
        EventKind::BoundedProposalRejected { proposal, reason } => {
            output.push_str("BoundedProposalRejected|proposal=");
            output.push_str(&bounded_proposal_label(proposal));
            output.push_str("|reason=");
            output.push_str(reason);
        }
        EventKind::BoundedProposalApplied { proposal } => {
            output.push_str("BoundedProposalApplied|proposal=");
            output.push_str(&bounded_proposal_label(proposal));
        }
        EventKind::AdapterDeclarationObserved { declaration } => {
            output.push_str("AdapterDeclarationObserved|");
            output.push_str(&adapter_declaration_label(declaration));
        }
        EventKind::AdapterActionRequestObserved { request } => {
            output.push_str("AdapterActionRequestObserved|");
            output.push_str(&adapter_action_request_label(request));
        }
        EventKind::AdapterActionResultObserved { result } => {
            output.push_str("AdapterActionResultObserved|");
            output.push_str(&adapter_action_result_label(result));
        }
        EventKind::AdapterRejectionObserved { adapter, reason } => {
            output.push_str("AdapterRejectionObserved|");
            output.push_str(&adapter_ref_label(adapter));
            output.push_str("|reason=");
            output.push_str(&adapter_rejection_label(reason));
        }
        EventKind::ProposalReceived { text } => {
            output.push_str("ProposalReceived|text_fp=");
            output.push_str(&fingerprint_lines(text).to_string());
            output.push_str("|lines=");
            output.push_str(&text.lines().count().to_string());
        }
        EventKind::ProposalParsed { proposal } => {
            output.push_str("ProposalParsed|");
            output.push_str(&parsed_proposal_label(proposal));
        }
        EventKind::ProposalAccepted { proposal } => {
            output.push_str("ProposalAccepted|");
            output.push_str(&parsed_proposal_label(proposal));
        }
        EventKind::ProposalRejected { rejection } => {
            output.push_str("ProposalRejected|");
            output.push_str(&proposal_rejection_label(rejection));
        }
        EventKind::ObjectiveAccepted { objective } => {
            output.push_str("ObjectiveAccepted|objective=");
            output.push_str(&objective.id.value().to_string());
            match &objective.kind {
                ObjectiveKind::MaintainStockpile { resource, minimum } => {
                    output.push_str("|kind=MaintainStockpile|resource=");
                    output.push_str(resource_label(*resource));
                    output.push_str("|minimum=");
                    output.push_str(&minimum.value().to_string());
                }
            }
        }
        EventKind::DecisionEmitted { decision } => {
            output.push_str("DecisionEmitted|decision=");
            output.push_str(&decision.id.value().to_string());
            output.push_str("|objective=");
            output.push_str(&decision.objective_id.value().to_string());
            match &decision.kind {
                DecisionKind::CreateTask { task_id } => {
                    output.push_str("|kind=CreateTask|task=");
                    output.push_str(&task_id.value().to_string());
                }
            }
        }
        EventKind::TaskCreated { task } => {
            output.push_str("TaskCreated|task=");
            output.push_str(&task.id.value().to_string());
            output.push_str("|objective=");
            output.push_str(&task.objective_id.value().to_string());
            output.push_str("|decision=");
            output.push_str(&optional_id_label(task.decision_id.map(|id| id.value())));
            match &task.kind {
                TaskKind::MineResource {
                    resource,
                    quantity,
                    node_id,
                } => {
                    output.push_str("|kind=MineResource|resource=");
                    output.push_str(resource_label(*resource));
                    output.push_str("|quantity=");
                    output.push_str(&quantity.value().to_string());
                    output.push_str("|node=");
                    output.push_str(&node_id.value().to_string());
                }
                TaskKind::DepositResource { storage_id } => {
                    output.push_str("|kind=DepositResource|storage=");
                    output.push_str(&storage_id.value().to_string());
                }
            }
        }
        EventKind::TaskAssigned { assignment } => {
            output.push_str("TaskAssigned|assignment=");
            output.push_str(&assignment.id.value().to_string());
            output.push_str("|task=");
            output.push_str(&assignment.task_id.value().to_string());
            output.push_str("|worker=");
            output.push_str(&assignment.worker_id.value().to_string());
        }
        EventKind::FailureInjected { worker_id, reason } => {
            output.push_str("FailureInjected|worker=");
            output.push_str(&worker_id.value().to_string());
            output.push_str("|reason=");
            output.push_str(failure_reason_label(*reason));
        }
        EventKind::RecoveryEmitted {
            worker_id,
            recovery,
        } => {
            output.push_str("RecoveryEmitted|worker=");
            output.push_str(&worker_id.value().to_string());
            output.push_str("|recovery=");
            output.push_str(recovery_kind_label(*recovery));
        }
        EventKind::SchedulerEmitted {
            assignment_id,
            outcome,
        } => {
            output.push_str("SchedulerEmitted|assignment=");
            output.push_str(&assignment_id.value().to_string());
            output.push('|');
            output.push_str(&schedule_outcome_label(outcome));
        }
        EventKind::PolicyAccepted { action, context } => {
            output.push_str("PolicyAccepted|assignment=");
            output.push_str(&optional_id_label(
                context.assignment_id.map(|id| id.value()),
            ));
            output.push_str("|action=");
            output.push_str(&action_label(action));
        }
        EventKind::PolicyRejected {
            action,
            context,
            error,
        } => {
            output.push_str("PolicyRejected|assignment=");
            output.push_str(&optional_id_label(
                context.assignment_id.map(|id| id.value()),
            ));
            output.push_str("|action=");
            output.push_str(&action_label(action));
            output.push_str("|error=");
            output.push_str(&policy_error_label(error));
        }
        EventKind::ActionRequested { action, context } => {
            output.push_str("ActionRequested|assignment=");
            output.push_str(&optional_id_label(
                context.assignment_id.map(|id| id.value()),
            ));
            output.push_str("|action=");
            output.push_str(&action_label(action));
        }
        EventKind::ActionApplied {
            action,
            context,
            resulting_tick,
        } => {
            output.push_str("ActionApplied|assignment=");
            output.push_str(&optional_id_label(
                context.assignment_id.map(|id| id.value()),
            ));
            output.push_str("|action=");
            output.push_str(&action_label(action));
            output.push_str("|resulting_tick=");
            output.push_str(&resulting_tick.value().to_string());
        }
        EventKind::ActionRejected {
            action,
            context,
            error,
        } => {
            output.push_str("ActionRejected|assignment=");
            output.push_str(&optional_id_label(
                context.assignment_id.map(|id| id.value()),
            ));
            output.push_str("|action=");
            output.push_str(&action_label(action));
            output.push_str("|error=");
            output.push_str(&sim_error_label(error));
        }
    }
}

fn parsed_proposal_label(proposal: &ParsedProposal) -> String {
    let ProposedObjective::MaintainStockpile { resource, minimum } = &proposal.objective;
    format!(
        "objective=MaintainStockpile|resource={}|minimum={}|worker={}|node={}|storage={}|mine_quantity={}",
        resource_label(*resource),
        minimum.value(),
        proposal.worker_id.value(),
        proposal.resource_node_id.value(),
        proposal.storage_id.value(),
        proposal.mine_quantity.value()
    )
}

fn adapter_declaration_label(declaration: &WorkerAdapterDeclaration) -> String {
    let capabilities = declaration
        .capabilities()
        .iter()
        .map(|capability| worker_capability_label(*capability))
        .collect::<Vec<_>>()
        .join(",");
    let actions = declaration
        .supported_actions()
        .iter()
        .map(|kind| adapter_action_kind_label(*kind))
        .collect::<Vec<_>>()
        .join(",");

    format!(
        "{}|capabilities={capabilities}|supported_actions={actions}",
        adapter_ref_label(&declaration.adapter)
    )
}

fn adapter_action_request_label(request: &WorkerAdapterActionRequest) -> String {
    format!(
        "{}|action={}",
        adapter_ref_label(&request.adapter),
        adapter_action_label(&request.action)
    )
}

fn adapter_action_result_label(result: &WorkerAdapterActionResult) -> String {
    format!(
        "{}|status={}",
        adapter_action_request_label(&result.request),
        adapter_action_status_label(result.status)
    )
}

fn adapter_action_status_label(status: WorkerAdapterActionStatus) -> String {
    match status {
        WorkerAdapterActionStatus::Accepted => "accepted".to_string(),
        WorkerAdapterActionStatus::Completed => "completed".to_string(),
        WorkerAdapterActionStatus::Rejected(reason) => {
            format!("rejected:{}", adapter_rejection_label(&reason))
        }
    }
}

fn adapter_rejection_label(reason: &WorkerAdapterRejectionReason) -> String {
    match reason {
        WorkerAdapterRejectionReason::AdapterMismatch { expected, actual } => format!(
            "adapter_mismatch|expected={}|actual={}",
            adapter_ref_label(expected),
            adapter_ref_label(actual)
        ),
        WorkerAdapterRejectionReason::UnsupportedActionKind { kind } => {
            format!(
                "unsupported_action_kind|kind={}",
                adapter_action_kind_label(*kind)
            )
        }
        WorkerAdapterRejectionReason::ResultActionKindMismatch { expected, actual } => format!(
            "result_action_kind_mismatch|expected={}|actual={}",
            adapter_action_kind_label(*expected),
            adapter_action_kind_label(*actual)
        ),
        WorkerAdapterRejectionReason::ResultActionPayloadMismatch { kind } => format!(
            "result_action_payload_mismatch|kind={}",
            adapter_action_kind_label(*kind)
        ),
        WorkerAdapterRejectionReason::ResultNotCompleted => "result_not_completed".to_string(),
    }
}

fn adapter_ref_label(adapter: &WorkerAdapterRef) -> String {
    format!(
        "adapter={}|worker={}",
        adapter.adapter_id.value(),
        adapter.worker_id.value()
    )
}

fn adapter_action_label(action: &WorkerAdapterAction) -> String {
    match action {
        WorkerAdapterAction::Move { to } => format!("Move|to={},{}", to.x, to.y),
        WorkerAdapterAction::Mine { node_id, quantity } => {
            format!(
                "Mine|node={}|quantity={}",
                node_id.value(),
                quantity.value()
            )
        }
        WorkerAdapterAction::Deposit { storage_id } => {
            format!("Deposit|storage={}", storage_id.value())
        }
        WorkerAdapterAction::Recharge { amount } => {
            format!("Recharge|amount={}", amount.value())
        }
        WorkerAdapterAction::Wait => "Wait".to_string(),
        WorkerAdapterAction::DisableWorker => "DisableWorker".to_string(),
        WorkerAdapterAction::RepairWorker => "RepairWorker".to_string(),
        WorkerAdapterAction::StartTask {
            task_id,
            assignment_id,
            required_duration,
        } => format!(
            "StartTask|task={}|assignment={}|required_duration={}",
            task_id.value(),
            assignment_id.value(),
            required_duration.value()
        ),
        WorkerAdapterAction::ProgressTask { assignment_id } => {
            format!("ProgressTask|assignment={}", assignment_id.value())
        }
        WorkerAdapterAction::ResumeTask { assignment_id } => {
            format!("ResumeTask|assignment={}", assignment_id.value())
        }
        WorkerAdapterAction::InterruptTask { assignment_id } => {
            format!("InterruptTask|assignment={}", assignment_id.value())
        }
        WorkerAdapterAction::AbortTask { assignment_id } => {
            format!("AbortTask|assignment={}", assignment_id.value())
        }
    }
}

fn adapter_action_kind_label(kind: WorkerAdapterActionKind) -> &'static str {
    match kind {
        WorkerAdapterActionKind::Move => "move",
        WorkerAdapterActionKind::Mine => "mine",
        WorkerAdapterActionKind::Deposit => "deposit",
        WorkerAdapterActionKind::Recharge => "recharge",
        WorkerAdapterActionKind::Wait => "wait",
        WorkerAdapterActionKind::DisableWorker => "disable_worker",
        WorkerAdapterActionKind::RepairWorker => "repair_worker",
        WorkerAdapterActionKind::StartTask => "start_task",
        WorkerAdapterActionKind::ProgressTask => "progress_task",
        WorkerAdapterActionKind::ResumeTask => "resume_task",
        WorkerAdapterActionKind::InterruptTask => "interrupt_task",
        WorkerAdapterActionKind::AbortTask => "abort_task",
    }
}

fn worker_capability_label(capability: WorkerCapability) -> &'static str {
    match capability {
        WorkerCapability::Mine => "mine",
        WorkerCapability::Transport => "transport",
        WorkerCapability::Repair => "repair",
        WorkerCapability::Inspect => "inspect",
    }
}

fn delayed_command_label(command: &DelayedCommand) -> String {
    format!(
        "id={}|submitted_at={}|eligible_at={}|source={}|command={}",
        command.id.value(),
        command.submitted_at_tick.value(),
        command.eligible_at_tick.value(),
        command_source_label(command.source),
        operator_command_label(&command.command)
    )
}

fn bounded_proposal_decision_label(decision: &ProposalDecision) -> String {
    format!(
        "source={}|proposal={}|reason={}",
        decision.source.label(),
        bounded_proposal_label(&decision.proposal),
        decision.reason
    )
}

fn command_source_label(source: CommandSource) -> &'static str {
    source.label()
}

fn operator_command_label(command: &OperatorCommand) -> String {
    match command {
        OperatorCommand::Action(action) => action_label(action),
        OperatorCommand::Stop => "Stop".to_string(),
    }
}

fn telemetry_update_label(update: TelemetryUpdate) -> String {
    match update {
        TelemetryUpdate::TerrainStability { tick, value } => format!(
            "kind=TerrainStability|tick={}|value={}",
            tick.value(),
            terrain_stability_label(value)
        ),
        TelemetryUpdate::PowerMargin { tick, value } => format!(
            "kind=PowerMargin|tick={}|value={}",
            tick.value(),
            power_margin_label(value)
        ),
    }
}

fn terrain_stability_label(value: TerrainStability) -> &'static str {
    value.label()
}

fn power_margin_label(value: PowerMargin) -> &'static str {
    value.label()
}

fn risk_assessment_label(assessment: &RiskAssessment) -> String {
    let mut output = String::from("level=");
    output.push_str(risk_level_label(assessment.level));
    output.push_str("|reasons=");
    if assessment.reasons.is_empty() {
        output.push_str("none");
    } else {
        for (index, reason) in assessment.reasons.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            output.push_str(risk_reason_label(*reason));
        }
    }
    output
}

fn risk_level_label(level: RiskLevel) -> &'static str {
    level.label()
}

fn risk_reason_label(reason: RiskReason) -> &'static str {
    reason.label()
}

fn proposal_rejection_label(rejection: &ProposalRejection) -> String {
    match rejection {
        ProposalRejection::Parse(error) => {
            format!("category=Parse|{}", proposal_error_label(error))
        }
        ProposalRejection::Validation(error) => {
            format!(
                "category=Validation|{}",
                proposal_validation_error_label(error)
            )
        }
    }
}

fn proposal_error_label(error: &ProposalError) -> String {
    match error {
        ProposalError::EmptyInput => "error=EmptyInput".to_string(),
        ProposalError::MalformedLine(line) => {
            format!("error=MalformedLine|line_fp={}", fingerprint_lines(line))
        }
        ProposalError::UnknownKey(key) => {
            format!("error=UnknownKey|key={}", escape_line_field(key))
        }
        ProposalError::DuplicateKey(key) => {
            format!("error=DuplicateKey|key={}", escape_line_field(key))
        }
        ProposalError::MissingKey(key) => format!("error=MissingKey|key={key}"),
        ProposalError::InvalidInteger { key, value } => format!(
            "error=InvalidInteger|key={key}|value={}",
            escape_line_field(value)
        ),
        ProposalError::UnsupportedObjective(value) => format!(
            "error=UnsupportedObjective|value={}",
            escape_line_field(value)
        ),
        ProposalError::UnsupportedResource(value) => {
            format!(
                "error=UnsupportedResource|value={}",
                escape_line_field(value)
            )
        }
        ProposalError::InvalidQuantity { key } => format!("error=InvalidQuantity|key={key}"),
    }
}

fn proposal_validation_error_label(error: &ProposalValidationError) -> String {
    match error {
        ProposalValidationError::UnknownWorker { worker_id } => {
            format!("error=UnknownWorker|worker={}", worker_id.value())
        }
        ProposalValidationError::UnknownResourceNode { node_id } => {
            format!("error=UnknownResourceNode|node={}", node_id.value())
        }
        ProposalValidationError::UnknownStorage { storage_id } => {
            format!("error=UnknownStorage|storage={}", storage_id.value())
        }
        ProposalValidationError::ResourceMismatch { expected, actual } => format!(
            "error=ResourceMismatch|expected={}|actual={}",
            resource_label(*expected),
            resource_label(*actual)
        ),
        ProposalValidationError::InvalidQuantity { key } => {
            format!("error=InvalidQuantity|key={key}")
        }
        ProposalValidationError::InsufficientResource {
            node_id,
            requested,
            remaining,
        } => format!(
            "error=InsufficientResource|node={}|requested={}|remaining={}",
            node_id.value(),
            requested.value(),
            remaining.value()
        ),
    }
}

fn schedule_outcome_label(outcome: &ScheduleOutcome) -> String {
    match outcome {
        ScheduleOutcome::Action {
            assignment_id,
            action,
        } => format!(
            "outcome=Action|assignment={}|action={}",
            assignment_id.value(),
            action_label(action)
        ),
        ScheduleOutcome::Complete { assignment_id } => {
            format!("outcome=Complete|assignment={}", assignment_id.value())
        }
        ScheduleOutcome::Blocked {
            assignment_id,
            reason,
        } => format!(
            "outcome=Blocked|assignment={}|reason={}",
            assignment_id.value(),
            schedule_block_reason_label(*reason)
        ),
    }
}

fn action_label(action: &WorkerAction) -> String {
    match action {
        WorkerAction::Move { worker_id, to } => {
            format!("Move|worker={}|to={},{}", worker_id.value(), to.x, to.y)
        }
        WorkerAction::Mine {
            worker_id,
            node_id,
            quantity,
        } => format!(
            "Mine|worker={}|node={}|quantity={}",
            worker_id.value(),
            node_id.value(),
            quantity.value()
        ),
        WorkerAction::Deposit {
            worker_id,
            storage_id,
        } => format!(
            "Deposit|worker={}|storage={}",
            worker_id.value(),
            storage_id.value()
        ),
        WorkerAction::Recharge { worker_id, amount } => {
            format!(
                "Recharge|worker={}|amount={}",
                worker_id.value(),
                amount.value()
            )
        }
        WorkerAction::Wait { worker_id } => format!("Wait|worker={}", worker_id.value()),
        WorkerAction::DisableWorker { worker_id } => {
            format!("DisableWorker|worker={}", worker_id.value())
        }
        WorkerAction::RepairWorker { worker_id } => {
            format!("RepairWorker|worker={}", worker_id.value())
        }
        WorkerAction::StartTask {
            task_id,
            assignment_id,
            worker_id,
            required_duration,
        } => format!(
            "StartTask|task={}|assignment={}|worker={}|required_duration={}",
            task_id.value(),
            assignment_id.value(),
            worker_id.value(),
            required_duration.value()
        ),
        WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        } => format!(
            "ProgressTask|assignment={}|worker={}",
            assignment_id.value(),
            worker_id.value()
        ),
        WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        } => format!(
            "ResumeTask|assignment={}|worker={}",
            assignment_id.value(),
            worker_id.value()
        ),
        WorkerAction::InterruptTask {
            assignment_id,
            worker_id,
        } => format!(
            "InterruptTask|assignment={}|worker={}",
            assignment_id.value(),
            worker_id.value()
        ),
        WorkerAction::AbortTask {
            assignment_id,
            worker_id,
        } => format!(
            "AbortTask|assignment={}|worker={}",
            assignment_id.value(),
            worker_id.value()
        ),
    }
}

fn policy_error_label(error: &PolicyError) -> String {
    match error {
        PolicyError::BatteryReserveViolation {
            worker_id,
            current,
            required_reserve,
            action_cost,
        } => format!(
            "BatteryReserveViolation|worker={}|current={}|reserve={}|cost={}",
            worker_id.value(),
            current.value(),
            required_reserve.value(),
            action_cost.value()
        ),
        PolicyError::DisableWorkerNotAllowed { worker_id } => {
            format!("DisableWorkerNotAllowed|worker={}", worker_id.value())
        }
        PolicyError::RepairWorkerNotAllowed { worker_id } => {
            format!("RepairWorkerNotAllowed|worker={}", worker_id.value())
        }
        PolicyError::MineQuantityLimitExceeded { requested, maximum } => format!(
            "MineQuantityLimitExceeded|requested={}|maximum={}",
            requested.value(),
            maximum.value()
        ),
        PolicyError::UnknownWorker { worker_id } => {
            format!("UnknownWorker|worker={}", worker_id.value())
        }
    }
}

fn sim_error_label(error: &SimError) -> String {
    match error {
        SimError::UnknownWorker(worker_id) => {
            format!("UnknownWorker|worker={}", worker_id.value())
        }
        SimError::UnknownResourceNode(node_id) => {
            format!("UnknownResourceNode|node={}", node_id.value())
        }
        SimError::UnknownStorage(storage_id) => {
            format!("UnknownStorage|storage={}", storage_id.value())
        }
        SimError::WorkerDisabled(worker_id) => {
            format!("WorkerDisabled|worker={}", worker_id.value())
        }
        SimError::InvalidAction(reason) => {
            format!("InvalidAction|reason={}", escape_line_field(reason))
        }
        SimError::InsufficientBattery {
            worker_id,
            required,
            available,
        } => format!(
            "InsufficientBattery|worker={}|required={}|available={}",
            worker_id.value(),
            required.value(),
            available.value()
        ),
        SimError::InsufficientResource {
            resource_node_id,
            requested,
            available,
        } => format!(
            "InsufficientResource|node={}|requested={}|available={}",
            resource_node_id.value(),
            requested.value(),
            available.value()
        ),
        SimError::NotAdjacent { from, to } => format!(
            "NotAdjacent|from={},{}|to={},{}",
            from.x, from.y, to.x, to.y
        ),
        SimError::CapacityExceeded { current, added } => format!(
            "CapacityExceeded|current={}|added={}",
            current.value(),
            added.value()
        ),
        SimError::TickOverflow => "TickOverflow".to_string(),
    }
}

fn schedule_block_reason_label(reason: ScheduleBlockReason) -> &'static str {
    match reason {
        ScheduleBlockReason::UnknownWorker => "UnknownWorker",
        ScheduleBlockReason::UnknownTask => "UnknownTask",
        ScheduleBlockReason::UnknownResourceNode => "UnknownResourceNode",
        ScheduleBlockReason::UnknownStorage => "UnknownStorage",
        ScheduleBlockReason::WorkerDisabled => "WorkerDisabled",
        ScheduleBlockReason::WorkerAlreadyCarrying => "WorkerAlreadyCarrying",
        ScheduleBlockReason::WorkerNotCarrying => "WorkerNotCarrying",
        ScheduleBlockReason::UnsupportedTask => "UnsupportedTask",
    }
}

fn failure_reason_label(reason: FailureReason) -> &'static str {
    match reason {
        FailureReason::Injected => "Injected",
    }
}

fn recovery_kind_label(recovery: RecoveryKind) -> &'static str {
    match recovery {
        RecoveryKind::RepairWorker => "RepairWorker",
    }
}

fn resource_label(resource: ResourceKind) -> &'static str {
    match resource {
        ResourceKind::Iron => "Iron",
    }
}

fn optional_id_label(value: Option<u64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn push_state_summary_text(output: &mut String, summary: &StateSummary) {
    output.push_str("tick: ");
    output.push_str(&summary.tick.value().to_string());
    output.push('\n');
    output.push_str("worker_count: ");
    output.push_str(&summary.worker_count.to_string());
    output.push('\n');
    output.push_str("active_workers: ");
    output.push_str(&summary.active_workers.to_string());
    output.push('\n');
    output.push_str("disabled_workers: ");
    output.push_str(&summary.disabled_workers.to_string());
    output.push('\n');
    output.push_str("resource_node_count: ");
    output.push_str(&summary.resource_node_count.to_string());
    output.push('\n');
    output.push_str("storage_count: ");
    output.push_str(&summary.storage_count.to_string());
    output.push('\n');
    output.push_str("total_storage_iron: ");
    output.push_str(&summary.total_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("total_resource_iron_remaining: ");
    output.push_str(&summary.total_resource_iron_remaining.value().to_string());
    output.push('\n');
}

fn push_event_summary_text(output: &mut String, summary: &EventSummary) {
    output.push_str("event_count: ");
    output.push_str(&summary.event_count.to_string());
    output.push('\n');
    output.push_str("first_event_id: ");
    output.push_str(&optional_event_id_label(summary.first_event_id));
    output.push('\n');
    output.push_str("last_event_id: ");
    output.push_str(&optional_event_id_label(summary.last_event_id));
    output.push('\n');
    output.push_str("action_applied_count: ");
    output.push_str(&summary.action_applied_count.to_string());
    output.push('\n');
    output.push_str("action_rejected_count: ");
    output.push_str(&summary.action_rejected_count.to_string());
    output.push('\n');
    output.push_str("policy_rejected_count: ");
    output.push_str(&summary.policy_rejected_count.to_string());
    output.push('\n');
    output.push_str("proposal_rejected_count: ");
    output.push_str(&summary.proposal_rejected_count.to_string());
    output.push('\n');
    output.push_str("failure_event_count: ");
    output.push_str(&summary.failure_event_count.to_string());
    output.push('\n');
    output.push_str("recovery_event_count: ");
    output.push_str(&summary.recovery_event_count.to_string());
    output.push('\n');
}

fn push_state_summary_lines(output: &mut String, prefix: &str, summary: &StateSummary) {
    push_line(output, prefix, "tick", summary.tick.value());
    push_line(output, prefix, "worker_count", summary.worker_count);
    push_line(output, prefix, "active_workers", summary.active_workers);
    push_line(output, prefix, "disabled_workers", summary.disabled_workers);
    push_line(
        output,
        prefix,
        "resource_node_count",
        summary.resource_node_count,
    );
    push_line(output, prefix, "storage_count", summary.storage_count);
    push_line(
        output,
        prefix,
        "total_storage_iron",
        summary.total_storage_iron.value(),
    );
    push_line(
        output,
        prefix,
        "total_resource_iron_remaining",
        summary.total_resource_iron_remaining.value(),
    );
}

fn push_event_summary_lines(output: &mut String, summary: &EventSummary) {
    push_line(output, "events", "event_count", summary.event_count);
    push_optional_event_id_line(output, "events", "first_event_id", summary.first_event_id);
    push_optional_event_id_line(output, "events", "last_event_id", summary.last_event_id);
    push_line(
        output,
        "events",
        "action_applied_count",
        summary.action_applied_count,
    );
    push_line(
        output,
        "events",
        "action_rejected_count",
        summary.action_rejected_count,
    );
    push_line(
        output,
        "events",
        "policy_rejected_count",
        summary.policy_rejected_count,
    );
    push_line(
        output,
        "events",
        "proposal_rejected_count",
        summary.proposal_rejected_count,
    );
    push_line(
        output,
        "events",
        "failure_event_count",
        summary.failure_event_count,
    );
    push_line(
        output,
        "events",
        "recovery_event_count",
        summary.recovery_event_count,
    );
}

fn push_line(output: &mut String, section: &str, key: &str, value: impl ToString) {
    output.push_str(section);
    output.push('|');
    output.push_str(key);
    output.push('|');
    output.push_str(&value.to_string());
    output.push('\n');
}

fn push_optional_event_id_line(
    output: &mut String,
    section: &str,
    key: &str,
    value: Option<EventId>,
) {
    output.push_str(section);
    output.push('|');
    output.push_str(key);
    output.push('|');
    output.push_str(&optional_event_id_label(value));
    output.push('\n');
}

fn optional_event_id_label(value: Option<EventId>) -> String {
    value
        .map(|event_id| event_id.value().to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn count_events(events: &[EventEnvelope], predicate: impl Fn(&EventKind) -> bool) -> usize {
    events.iter().filter(|event| predicate(&event.kind)).count()
}

fn checked_quantity_sum(accumulator: Quantity, quantity: Quantity) -> Quantity {
    accumulator
        .checked_add(quantity)
        .expect("quantity overflow while summarizing run capsule")
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn escape_line_field(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use autonomy_core::{fingerprint_lines, EventId, Quantity};
    use autonomy_sim::{
        build_mining_bootstrap_world, WorkerStatus, MINING_BOOTSTRAP_INITIAL_NODE_IRON,
        MINING_BOOTSTRAP_WORKER_ID,
    };

    use crate::{
        artifact::{build_causal_artifact, export_artifact_lines},
        run_capsule::{
            export_event_stream_lines, export_event_summary_lines, export_run_capsule_lines,
            export_run_capsule_lines_without_capsule_fingerprint, export_run_capsule_text,
            export_state_summary_lines, fingerprint_causal_artifact_lines,
            fingerprint_event_stream, fingerprint_event_summary, fingerprint_state_summary,
            run_capsule_for_scenario, summarize_events, summarize_state,
        },
        scenario::{
            run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
            run_worker_failure_recovery,
        },
    };

    #[test]
    fn state_summary_for_initial_mining_bootstrap_world_is_deterministic() {
        let state = build_mining_bootstrap_world();
        let summary = summarize_state(&state);

        assert_eq!(summary.tick.value(), 0);
        assert_eq!(summary.worker_count, 1);
        assert_eq!(summary.active_workers, 1);
        assert_eq!(summary.disabled_workers, 0);
        assert_eq!(summary.resource_node_count, 1);
        assert_eq!(summary.storage_count, 1);
        assert_eq!(summary.total_storage_iron, Quantity::ZERO);
        assert_eq!(
            summary.total_resource_iron_remaining,
            MINING_BOOTSTRAP_INITIAL_NODE_IRON
        );

        assert_eq!(
            export_state_summary_lines("state", &summary),
            "state|tick|0\nstate|worker_count|1\nstate|active_workers|1\nstate|disabled_workers|0\nstate|resource_node_count|1\nstate|storage_count|1\nstate|total_storage_iron|0\nstate|total_resource_iron_remaining|100\n"
        );
        assert_eq!(
            fingerprint_state_summary(&summary),
            fingerprint_state_summary(&summary)
        );
    }

    #[test]
    fn state_summary_counts_active_and_disabled_workers_correctly() {
        let mut state = build_mining_bootstrap_world();
        state
            .workers
            .get_mut(&MINING_BOOTSTRAP_WORKER_ID)
            .expect("worker should exist")
            .status = WorkerStatus::Disabled;

        let summary = summarize_state(&state);

        assert_eq!(summary.worker_count, 1);
        assert_eq!(summary.active_workers, 0);
        assert_eq!(summary.disabled_workers, 1);
    }

    #[test]
    fn event_summary_counts_mining_bootstrap_events() {
        let run = run_mining_bootstrap().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 12);
        assert_eq!(summary.first_event_id, Some(EventId(1)));
        assert_eq!(summary.last_event_id, Some(EventId(12)));
        assert_eq!(summary.action_applied_count, 4);
        assert_eq!(summary.action_rejected_count, 0);
        assert_eq!(summary.policy_rejected_count, 0);
        assert_eq!(summary.proposal_rejected_count, 0);
        assert_eq!(summary.failure_event_count, 0);
        assert_eq!(summary.recovery_event_count, 0);
        assert_eq!(
            export_event_summary_lines(&summary),
            "events|event_count|12\nevents|first_event_id|1\nevents|last_event_id|12\nevents|action_applied_count|4\nevents|action_rejected_count|0\nevents|policy_rejected_count|0\nevents|proposal_rejected_count|0\nevents|failure_event_count|0\nevents|recovery_event_count|0\n"
        );
        assert_eq!(
            fingerprint_event_summary(&summary),
            fingerprint_event_summary(&summary)
        );
    }

    #[test]
    fn event_summary_counts_reducer_rejections_failures_and_recoveries() {
        let run = run_worker_failure_recovery().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 20);
        assert_eq!(summary.action_rejected_count, 1);
        assert_eq!(summary.failure_event_count, 1);
        assert_eq!(summary.recovery_event_count, 1);
    }

    #[test]
    fn event_summary_counts_policy_rejections() {
        let run = run_policy_gate().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 11);
        assert_eq!(summary.policy_rejected_count, 1);
    }

    #[test]
    fn event_summary_counts_proposal_rejections() {
        let run = run_proposal_adapter().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 19);
        assert_eq!(summary.proposal_rejected_count, 1);
    }

    #[test]
    fn run_capsule_generation_works_for_all_known_scenarios() {
        for scenario in [
            "mining-bootstrap",
            "worker-failure",
            "policy-gate",
            "scheduled-mining",
            "proposal-adapter",
        ] {
            let capsule = run_capsule_for_scenario(scenario).expect("capsule should build");

            assert_eq!(capsule.scenario_name, scenario);
            assert!(capsule.replay_verified);
            assert!(capsule.event_summary.event_count > 0);
            assert!(capsule.causal_artifact_lines.contains("artifact|scenario|"));
            assert!(capsule
                .fingerprints
                .initial_state
                .to_string()
                .starts_with("fp:"));
            assert!(capsule
                .fingerprints
                .final_state
                .to_string()
                .starts_with("fp:"));
            assert!(capsule
                .fingerprints
                .event_stream
                .to_string()
                .starts_with("fp:"));
            assert!(capsule
                .fingerprints
                .event_summary
                .to_string()
                .starts_with("fp:"));
            assert!(capsule
                .fingerprints
                .causal_artifact
                .to_string()
                .starts_with("fp:"));
            assert!(capsule.fingerprints.capsule.to_string().starts_with("fp:"));
        }
    }

    #[test]
    fn event_stream_canonical_lines_and_fingerprint_are_deterministic() {
        let run = run_scheduled_mining().expect("scenario should run");
        let first_lines = export_event_stream_lines(&run.events);
        let second_lines = export_event_stream_lines(&run.events);

        assert_eq!(first_lines, second_lines);
        assert!(first_lines.contains("event|1|tick=0|ObjectiveAccepted|objective=1"));
        assert!(first_lines.contains("ActionApplied|assignment=1|action=Mine"));
        assert_eq!(
            fingerprint_event_stream(&run.events),
            fingerprint_event_stream(&run.events)
        );
    }

    #[test]
    fn event_stream_fingerprint_changes_when_event_stream_changes() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut truncated_events = run.events.clone();
        truncated_events.pop();

        assert_ne!(
            fingerprint_event_stream(&run.events),
            fingerprint_event_stream(&truncated_events)
        );
    }

    #[test]
    fn causal_artifact_fingerprint_is_deterministic() {
        let run = run_scheduled_mining().expect("scenario should run");
        let artifact = build_causal_artifact("scheduled-mining", &run.events, true);
        let lines = export_artifact_lines(&artifact);

        assert_eq!(
            fingerprint_causal_artifact_lines(&lines),
            fingerprint_causal_artifact_lines(&lines)
        );
    }

    #[test]
    fn human_readable_capsule_export_is_deterministic() {
        let first = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let second = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");

        assert_eq!(
            export_run_capsule_text(&first),
            export_run_capsule_text(&second)
        );
        assert!(export_run_capsule_text(&first).contains("# Run Capsule"));
        assert!(export_run_capsule_text(&first).contains("scenario: scheduled-mining"));
        assert!(export_run_capsule_text(&first).contains("fingerprints:\n"));
        assert!(export_run_capsule_text(&first).contains("capsule: fp:"));
    }

    #[test]
    fn line_based_capsule_export_is_deterministic() {
        let first = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let second = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");

        assert_eq!(
            export_run_capsule_lines(&first),
            export_run_capsule_lines(&second)
        );
        assert!(export_run_capsule_lines(&first).contains("capsule|scenario|scheduled-mining\n"));
        assert!(export_run_capsule_lines(&first).contains("fingerprint|initial_state|fp:"));
        assert!(export_run_capsule_lines(&first).contains("fingerprint|capsule|fp:"));
    }

    #[test]
    fn capsule_fingerprint_excludes_its_own_fingerprint_line() {
        let capsule = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let fingerprint_input = export_run_capsule_lines_without_capsule_fingerprint(&capsule);

        assert!(!fingerprint_input.contains("fingerprint|capsule|"));
        assert_eq!(
            fingerprint_lines(&fingerprint_input),
            capsule.fingerprints.capsule
        );
        assert!(export_run_capsule_lines(&capsule).ends_with(&format!(
            "fingerprint|capsule|{}\n",
            capsule.fingerprints.capsule
        )));
    }

    #[test]
    fn repeated_capsule_generation_produces_identical_fingerprints() {
        let first = run_capsule_for_scenario("proposal-adapter").expect("capsule should build");
        let second = run_capsule_for_scenario("proposal-adapter").expect("capsule should build");

        assert_eq!(first.fingerprints, second.fingerprints);
        assert_eq!(first.fingerprints.capsule, second.fingerprints.capsule);
    }

    #[test]
    fn different_known_scenarios_produce_different_capsule_fingerprints() {
        let scheduled = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let proposal = run_capsule_for_scenario("proposal-adapter").expect("capsule should build");

        assert_ne!(
            scheduled.fingerprints.capsule,
            proposal.fingerprints.capsule
        );
    }

    #[test]
    fn capsule_export_omits_paths_and_timestamps() {
        let capsule = run_capsule_for_scenario("proposal-adapter").expect("capsule should build");
        let output = export_run_capsule_text(&capsule);

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn capsule_generation_does_not_mutate_scenario_state() {
        let before = run_mining_bootstrap().expect("scenario should run");
        let _capsule = run_capsule_for_scenario("mining-bootstrap").expect("capsule should build");
        let after = run_mining_bootstrap().expect("scenario should run");

        assert_eq!(before, after);
    }
}
