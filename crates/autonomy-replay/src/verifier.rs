use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use autonomy_core::{AssignmentId, DecisionId, EventId, Fingerprint, ObjectiveId, TaskId};
use autonomy_sim::{ActionContext, ScheduleOutcome, WorkerAction, WorldState};

use crate::{
    artifact::{build_causal_artifact, export_artifact_lines, CausalArtifact},
    causal_graph::CausalNodeKind,
    event_log::EventEnvelope,
    event_log::EventKind,
    run_capsule::{
        build_run_capsule, fingerprint_causal_artifact_lines, fingerprint_event_stream,
        fingerprint_event_summary, fingerprint_run_capsule, fingerprint_state_summary,
        summarize_events, summarize_state, RunCapsule,
    },
    scenario::{
        run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
        run_worker_failure_recovery, ScenarioError, ScenarioRun,
    },
    verification::verify_replay,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerificationStatus {
    Passed,
    Failed,
}

impl VerificationStatus {
    const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerificationCheckStatus {
    Passed,
    Failed,
}

impl VerificationCheckStatus {
    const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerificationCheckName {
    ReplayVerified,
    EventIdsStrictlyMonotonic,
    EventTicksConsistent,
    LifecycleReferencesValid,
    AssignmentReferencesValid,
    SchedulerBoundaryValid,
    PolicyBoundaryValid,
    ProposalBoundaryValid,
    CausalArtifactConsistent,
    CapsuleSummariesValid,
    CapsuleFingerprintsValid,
}

impl VerificationCheckName {
    pub const ALL: [Self; 11] = [
        Self::ReplayVerified,
        Self::EventIdsStrictlyMonotonic,
        Self::EventTicksConsistent,
        Self::LifecycleReferencesValid,
        Self::AssignmentReferencesValid,
        Self::SchedulerBoundaryValid,
        Self::PolicyBoundaryValid,
        Self::ProposalBoundaryValid,
        Self::CausalArtifactConsistent,
        Self::CapsuleSummariesValid,
        Self::CapsuleFingerprintsValid,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ReplayVerified => "ReplayVerified",
            Self::EventIdsStrictlyMonotonic => "EventIdsStrictlyMonotonic",
            Self::EventTicksConsistent => "EventTicksConsistent",
            Self::LifecycleReferencesValid => "LifecycleReferencesValid",
            Self::AssignmentReferencesValid => "AssignmentReferencesValid",
            Self::SchedulerBoundaryValid => "SchedulerBoundaryValid",
            Self::PolicyBoundaryValid => "PolicyBoundaryValid",
            Self::ProposalBoundaryValid => "ProposalBoundaryValid",
            Self::CausalArtifactConsistent => "CausalArtifactConsistent",
            Self::CapsuleSummariesValid => "CapsuleSummariesValid",
            Self::CapsuleFingerprintsValid => "CapsuleFingerprintsValid",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationCheck {
    pub name: VerificationCheckName,
    pub status: VerificationCheckStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationFailure {
    ReplayMismatch,
    ZeroEventId {
        event_index: usize,
    },
    DuplicateEventId {
        previous: EventId,
        current: EventId,
    },
    NonMonotonicEventId {
        previous: EventId,
        current: EventId,
    },
    EventTickMismatch {
        event_id: EventId,
        detail: &'static str,
    },
    UnknownObjectiveReference {
        event_id: EventId,
        objective_id: ObjectiveId,
    },
    UnknownDecisionReference {
        event_id: EventId,
        decision_id: DecisionId,
    },
    UnknownTaskReference {
        event_id: EventId,
        task_id: TaskId,
    },
    UnknownAssignmentReference {
        event_id: EventId,
        assignment_id: AssignmentId,
    },
    SchedulerWithoutKnownAssignment {
        event_id: EventId,
        assignment_id: AssignmentId,
    },
    SchedulerBoundaryMismatch {
        event_id: EventId,
        detail: &'static str,
    },
    PolicyAcceptedWithoutActionRequest {
        event_id: EventId,
        assignment_id: Option<AssignmentId>,
    },
    PolicyRejectedWithActionRequest {
        event_id: EventId,
        assignment_id: Option<AssignmentId>,
    },
    ProposalRejectedCreatedExecutableWork {
        event_id: EventId,
        offending_event_id: EventId,
    },
    CausalArtifactMetadataMismatch {
        field: &'static str,
    },
    CapsuleSummaryMismatch {
        field: &'static str,
    },
    CapsuleFingerprintMismatch {
        field: &'static str,
    },
}

impl VerificationFailure {
    pub const fn check_name(&self) -> VerificationCheckName {
        match self {
            Self::ReplayMismatch => VerificationCheckName::ReplayVerified,
            Self::ZeroEventId { .. }
            | Self::DuplicateEventId { .. }
            | Self::NonMonotonicEventId { .. } => VerificationCheckName::EventIdsStrictlyMonotonic,
            Self::EventTickMismatch { .. } => VerificationCheckName::EventTicksConsistent,
            Self::UnknownObjectiveReference { .. }
            | Self::UnknownDecisionReference { .. }
            | Self::UnknownTaskReference { .. } => VerificationCheckName::LifecycleReferencesValid,
            Self::UnknownAssignmentReference { .. }
            | Self::SchedulerWithoutKnownAssignment { .. } => {
                VerificationCheckName::AssignmentReferencesValid
            }
            Self::SchedulerBoundaryMismatch { .. } => VerificationCheckName::SchedulerBoundaryValid,
            Self::PolicyAcceptedWithoutActionRequest { .. }
            | Self::PolicyRejectedWithActionRequest { .. } => {
                VerificationCheckName::PolicyBoundaryValid
            }
            Self::ProposalRejectedCreatedExecutableWork { .. } => {
                VerificationCheckName::ProposalBoundaryValid
            }
            Self::CausalArtifactMetadataMismatch { .. } => {
                VerificationCheckName::CausalArtifactConsistent
            }
            Self::CapsuleSummaryMismatch { .. } => VerificationCheckName::CapsuleSummariesValid,
            Self::CapsuleFingerprintMismatch { .. } => {
                VerificationCheckName::CapsuleFingerprintsValid
            }
        }
    }
}

impl fmt::Display for VerificationFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReplayMismatch => write!(f, "ReplayMismatch"),
            Self::ZeroEventId { event_index } => {
                write!(f, "ZeroEventId event_index={event_index}")
            }
            Self::DuplicateEventId { previous, current } => write!(
                f,
                "DuplicateEventId previous={} current={}",
                previous.value(),
                current.value()
            ),
            Self::NonMonotonicEventId { previous, current } => write!(
                f,
                "NonMonotonicEventId previous={} current={}",
                previous.value(),
                current.value()
            ),
            Self::EventTickMismatch { event_id, detail } => {
                write!(
                    f,
                    "EventTickMismatch event_id={} detail={detail}",
                    event_id.value()
                )
            }
            Self::UnknownObjectiveReference {
                event_id,
                objective_id,
            } => write!(
                f,
                "UnknownObjectiveReference event_id={} objective_id={}",
                event_id.value(),
                objective_id.value()
            ),
            Self::UnknownDecisionReference {
                event_id,
                decision_id,
            } => write!(
                f,
                "UnknownDecisionReference event_id={} decision_id={}",
                event_id.value(),
                decision_id.value()
            ),
            Self::UnknownTaskReference { event_id, task_id } => write!(
                f,
                "UnknownTaskReference event_id={} task_id={}",
                event_id.value(),
                task_id.value()
            ),
            Self::UnknownAssignmentReference {
                event_id,
                assignment_id,
            } => write!(
                f,
                "UnknownAssignmentReference event_id={} assignment_id={}",
                event_id.value(),
                assignment_id.value()
            ),
            Self::SchedulerWithoutKnownAssignment {
                event_id,
                assignment_id,
            } => write!(
                f,
                "SchedulerWithoutKnownAssignment event_id={} assignment_id={}",
                event_id.value(),
                assignment_id.value()
            ),
            Self::SchedulerBoundaryMismatch { event_id, detail } => write!(
                f,
                "SchedulerBoundaryMismatch event_id={} detail={detail}",
                event_id.value()
            ),
            Self::PolicyAcceptedWithoutActionRequest {
                event_id,
                assignment_id,
            } => write!(
                f,
                "PolicyAcceptedWithoutActionRequest event_id={} assignment_id={}",
                event_id.value(),
                optional_assignment_label(*assignment_id)
            ),
            Self::PolicyRejectedWithActionRequest {
                event_id,
                assignment_id,
            } => write!(
                f,
                "PolicyRejectedWithActionRequest event_id={} assignment_id={}",
                event_id.value(),
                optional_assignment_label(*assignment_id)
            ),
            Self::ProposalRejectedCreatedExecutableWork {
                event_id,
                offending_event_id,
            } => write!(
                f,
                "ProposalRejectedCreatedExecutableWork event_id={} offending_event_id={}",
                event_id.value(),
                offending_event_id.value()
            ),
            Self::CausalArtifactMetadataMismatch { field } => {
                write!(f, "CausalArtifactMetadataMismatch field={field}")
            }
            Self::CapsuleSummaryMismatch { field } => {
                write!(f, "CapsuleSummaryMismatch field={field}")
            }
            Self::CapsuleFingerprintMismatch { field } => {
                write!(f, "CapsuleFingerprintMismatch field={field}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationReport {
    pub scenario_name: String,
    pub status: VerificationStatus,
    pub replay_verified: bool,
    pub capsule_fingerprint: Fingerprint,
    pub checks: Vec<VerificationCheck>,
    pub failures: Vec<VerificationFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationError {
    UnsupportedScenario(String),
    ScenarioFailed(ScenarioError),
}

impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScenario(name) => {
                write!(f, "unsupported scenario '{name}'")
            }
            Self::ScenarioFailed(error) => write!(f, "{error}"),
        }
    }
}

impl Error for VerificationError {}

pub fn verify_scenario_evidence(
    scenario_name: &str,
) -> Result<VerificationReport, VerificationError> {
    let run = run_known_scenario(scenario_name)?;
    let replay_verified = verify_replay(&run.initial_state, &run.events, &run.final_state).is_ok();
    let artifact = build_causal_artifact(scenario_name, &run.events, replay_verified);
    let capsule = build_run_capsule(
        scenario_name,
        &run.initial_state,
        &run.final_state,
        &run.events,
        replay_verified,
    );

    let mut failures = verify_event_stream(&run.events);
    if !replay_verified {
        failures.push(VerificationFailure::ReplayMismatch);
    }

    if artifact.scenario_name != scenario_name {
        failures.push(VerificationFailure::CausalArtifactMetadataMismatch {
            field: "scenario_name",
        });
    }
    if artifact.replay_verified != replay_verified {
        failures.push(VerificationFailure::CausalArtifactMetadataMismatch {
            field: "replay_verified",
        });
    }
    failures.extend(verify_causal_artifact(&artifact, &run.events));

    if capsule.scenario_name != scenario_name {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "scenario_name",
        });
    }
    if capsule.replay_verified != replay_verified {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "replay_verified",
        });
    }
    failures.extend(verify_capsule(
        &capsule,
        &run.initial_state,
        &run.final_state,
        &run.events,
    ));

    let checks = VerificationCheckName::ALL
        .into_iter()
        .map(|name| VerificationCheck {
            name,
            status: if failures.iter().any(|failure| failure.check_name() == name) {
                VerificationCheckStatus::Failed
            } else {
                VerificationCheckStatus::Passed
            },
        })
        .collect::<Vec<_>>();

    let status = if failures.is_empty() {
        VerificationStatus::Passed
    } else {
        VerificationStatus::Failed
    };

    Ok(VerificationReport {
        scenario_name: scenario_name.to_string(),
        status,
        replay_verified,
        capsule_fingerprint: capsule.fingerprints.capsule,
        checks,
        failures,
    })
}

pub fn verify_event_stream(events: &[EventEnvelope]) -> Vec<VerificationFailure> {
    let mut failures = Vec::new();
    let mut known_objectives = BTreeSet::<ObjectiveId>::new();
    let mut known_decisions = BTreeSet::<DecisionId>::new();
    let mut known_tasks = BTreeSet::<TaskId>::new();
    let mut known_assignments = BTreeSet::<AssignmentId>::new();
    let mut previous_id = None::<EventId>;

    for (index, event) in events.iter().enumerate() {
        if event.id.value() == 0 {
            failures.push(VerificationFailure::ZeroEventId { event_index: index });
        }
        if let Some(previous) = previous_id {
            if event.id.value() == previous.value() {
                failures.push(VerificationFailure::DuplicateEventId {
                    previous,
                    current: event.id,
                });
            } else if event.id.value() < previous.value() {
                failures.push(VerificationFailure::NonMonotonicEventId {
                    previous,
                    current: event.id,
                });
            }
        }
        previous_id = Some(event.id);

        match &event.kind {
            EventKind::CommandSubmitted { .. } | EventKind::CommandApplied { .. } => {}
            EventKind::ObjectiveAccepted { objective } => {
                known_objectives.insert(objective.id);
            }
            EventKind::DecisionEmitted { decision } => {
                if !known_objectives.contains(&decision.objective_id) {
                    failures.push(VerificationFailure::UnknownObjectiveReference {
                        event_id: event.id,
                        objective_id: decision.objective_id,
                    });
                }
                known_decisions.insert(decision.id);
            }
            EventKind::TaskCreated { task } => {
                if !known_objectives.contains(&task.objective_id) {
                    failures.push(VerificationFailure::UnknownObjectiveReference {
                        event_id: event.id,
                        objective_id: task.objective_id,
                    });
                }
                if let Some(decision_id) = task.decision_id {
                    if !known_decisions.contains(&decision_id) {
                        failures.push(VerificationFailure::UnknownDecisionReference {
                            event_id: event.id,
                            decision_id,
                        });
                    }
                }
                known_tasks.insert(task.id);
            }
            EventKind::TaskAssigned { assignment } => {
                if !known_tasks.contains(&assignment.task_id) {
                    failures.push(VerificationFailure::UnknownTaskReference {
                        event_id: event.id,
                        task_id: assignment.task_id,
                    });
                }
                known_assignments.insert(assignment.id);
            }
            EventKind::SchedulerEmitted {
                assignment_id,
                outcome,
            } => {
                if !known_assignments.contains(assignment_id) {
                    failures.push(VerificationFailure::SchedulerWithoutKnownAssignment {
                        event_id: event.id,
                        assignment_id: *assignment_id,
                    });
                }
                if let ScheduleOutcome::Action {
                    assignment_id,
                    action,
                } = outcome
                {
                    let next = events.get(index + 1);
                    if !matches_scheduler_followup(next, *assignment_id, action) {
                        failures.push(VerificationFailure::SchedulerBoundaryMismatch {
                            event_id: event.id,
                            detail: "scheduled action not followed by policy event",
                        });
                    }
                }
            }
            EventKind::PolicyAccepted { action, context } => {
                verify_known_assignment(&mut failures, event.id, context, &known_assignments);
                let next = events.get(index + 1);
                if !matches_action_request(next, context, action) {
                    failures.push(VerificationFailure::PolicyAcceptedWithoutActionRequest {
                        event_id: event.id,
                        assignment_id: context.assignment_id,
                    });
                }
            }
            EventKind::PolicyRejected {
                action, context, ..
            } => {
                verify_known_assignment(&mut failures, event.id, context, &known_assignments);
                let next = events.get(index + 1);
                if matches_action_request(next, context, action) {
                    failures.push(VerificationFailure::PolicyRejectedWithActionRequest {
                        event_id: event.id,
                        assignment_id: context.assignment_id,
                    });
                }
            }
            EventKind::ActionRequested { context, .. }
            | EventKind::ActionRejected { context, .. } => {
                verify_known_assignment(&mut failures, event.id, context, &known_assignments);
            }
            EventKind::ActionApplied {
                context,
                resulting_tick,
                ..
            } => {
                verify_known_assignment(&mut failures, event.id, context, &known_assignments);
                if event.tick != *resulting_tick {
                    failures.push(VerificationFailure::EventTickMismatch {
                        event_id: event.id,
                        detail: "action_applied_tick_result_mismatch",
                    });
                }
            }
            EventKind::ProposalRejected { .. } => {
                if let Some(offending) = next_executable_work_event(events, index + 1) {
                    failures.push(VerificationFailure::ProposalRejectedCreatedExecutableWork {
                        event_id: event.id,
                        offending_event_id: offending.id,
                    });
                }
            }
            EventKind::ProposalReceived { .. }
            | EventKind::ProposalParsed { .. }
            | EventKind::ProposalAccepted { .. }
            | EventKind::TelemetryUpdated { .. }
            | EventKind::RiskAssessed { .. }
            | EventKind::RiskBlockedAction { .. }
            | EventKind::BoundedProposalSuggested { .. }
            | EventKind::BoundedProposalAccepted { .. }
            | EventKind::BoundedProposalRejected { .. }
            | EventKind::BoundedProposalApplied { .. }
            | EventKind::AdapterDeclarationObserved { .. }
            | EventKind::AdapterActionRequestObserved { .. }
            | EventKind::AdapterActionResultObserved { .. }
            | EventKind::AdapterRejectionObserved { .. }
            | EventKind::FailureInjected { .. }
            | EventKind::RecoveryEmitted { .. } => {}
        }
    }

    failures
}

pub fn verify_causal_artifact(
    artifact: &CausalArtifact,
    events: &[EventEnvelope],
) -> Vec<VerificationFailure> {
    let mut failures = Vec::new();

    if artifact.event_count != events.len() {
        failures.push(VerificationFailure::CausalArtifactMetadataMismatch {
            field: "event_count",
        });
    }

    let has_replay_node = artifact
        .graph
        .nodes
        .iter()
        .any(|node| node.kind == CausalNodeKind::ReplayVerification);
    if artifact.replay_verified && !has_replay_node {
        failures.push(VerificationFailure::CausalArtifactMetadataMismatch {
            field: "replay_verification_node",
        });
    }
    if !artifact.replay_verified && has_replay_node {
        failures.push(VerificationFailure::CausalArtifactMetadataMismatch {
            field: "unexpected_replay_verification_node",
        });
    }

    failures
}

pub fn verify_capsule(
    capsule: &RunCapsule,
    initial_state: &WorldState,
    final_state: &WorldState,
    events: &[EventEnvelope],
) -> Vec<VerificationFailure> {
    let mut failures = Vec::new();
    let expected_initial_summary = summarize_state(initial_state);
    let expected_final_summary = summarize_state(final_state);
    let expected_event_summary = summarize_events(events);
    let expected_artifact =
        build_causal_artifact(&capsule.scenario_name, events, capsule.replay_verified);
    let expected_artifact_lines = export_artifact_lines(&expected_artifact);

    if capsule.initial_state != expected_initial_summary {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "initial_state",
        });
    }
    if capsule.final_state != expected_final_summary {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "final_state",
        });
    }
    if capsule.event_summary != expected_event_summary {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "event_summary",
        });
    }
    if capsule.causal_artifact_lines != expected_artifact_lines {
        failures.push(VerificationFailure::CapsuleSummaryMismatch {
            field: "causal_artifact_lines",
        });
    }

    if capsule.fingerprints.initial_state != fingerprint_state_summary(&capsule.initial_state) {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch {
            field: "initial_state",
        });
    }
    if capsule.fingerprints.final_state != fingerprint_state_summary(&capsule.final_state) {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch {
            field: "final_state",
        });
    }
    if capsule.fingerprints.event_stream != fingerprint_event_stream(events) {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch {
            field: "event_stream",
        });
    }
    if capsule.fingerprints.event_summary != fingerprint_event_summary(&capsule.event_summary) {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch {
            field: "event_summary",
        });
    }
    if capsule.fingerprints.causal_artifact
        != fingerprint_causal_artifact_lines(&capsule.causal_artifact_lines)
    {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch {
            field: "causal_artifact",
        });
    }
    if capsule.fingerprints.capsule != fingerprint_run_capsule(capsule) {
        failures.push(VerificationFailure::CapsuleFingerprintMismatch { field: "capsule" });
    }

    failures
}

pub fn export_verification_report_text(report: &VerificationReport) -> String {
    let mut output = String::new();
    output.push_str("scenario: ");
    output.push_str(&report.scenario_name);
    output.push('\n');
    output.push_str("verification: ");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("checks: ");
    output.push_str(&report.checks.len().to_string());
    output.push('\n');
    output.push_str("failures: ");
    output.push_str(&report.failures.len().to_string());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(report.replay_verified));
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&report.capsule_fingerprint.to_string());
    output.push('\n');
    for check in &report.checks {
        output.push_str("check: ");
        output.push_str(check.name.label());
        output.push(' ');
        output.push_str(check.status.label());
        output.push('\n');
    }
    for failure in &report.failures {
        output.push_str("failure: ");
        output.push_str(&failure.to_string());
        output.push('\n');
    }
    output
}

pub fn export_verification_report_lines(report: &VerificationReport) -> String {
    let mut output = String::new();
    output.push_str("verification|scenario|");
    output.push_str(&escape_line_field(&report.scenario_name));
    output.push('\n');
    output.push_str("verification|status|");
    output.push_str(report.status.label());
    output.push('\n');
    output.push_str("verification|checks|");
    output.push_str(&report.checks.len().to_string());
    output.push('\n');
    output.push_str("verification|failures|");
    output.push_str(&report.failures.len().to_string());
    output.push('\n');
    output.push_str("verification|replay_verified|");
    output.push_str(bool_label(report.replay_verified));
    output.push('\n');
    output.push_str("verification|capsule_fingerprint|");
    output.push_str(&report.capsule_fingerprint.to_string());
    output.push('\n');
    for check in &report.checks {
        output.push_str("check|");
        output.push_str(check.name.label());
        output.push('|');
        output.push_str(check.status.label());
        output.push('\n');
    }
    for failure in &report.failures {
        output.push_str("failure|");
        output.push_str(&escape_line_field(&failure.to_string()));
        output.push('\n');
    }
    output
}

fn run_known_scenario(scenario_name: &str) -> Result<ScenarioRun, VerificationError> {
    match scenario_name {
        "mining-bootstrap" => run_mining_bootstrap().map_err(VerificationError::ScenarioFailed),
        "worker-failure" => {
            run_worker_failure_recovery().map_err(VerificationError::ScenarioFailed)
        }
        "policy-gate" => run_policy_gate().map_err(VerificationError::ScenarioFailed),
        "scheduled-mining" => run_scheduled_mining().map_err(VerificationError::ScenarioFailed),
        "proposal-adapter" => run_proposal_adapter().map_err(VerificationError::ScenarioFailed),
        _ => Err(VerificationError::UnsupportedScenario(
            scenario_name.to_string(),
        )),
    }
}

fn verify_known_assignment(
    failures: &mut Vec<VerificationFailure>,
    event_id: EventId,
    context: &ActionContext,
    known_assignments: &BTreeSet<AssignmentId>,
) {
    if let Some(assignment_id) = context.assignment_id {
        if !known_assignments.contains(&assignment_id) {
            failures.push(VerificationFailure::UnknownAssignmentReference {
                event_id,
                assignment_id,
            });
        }
    }
}

fn matches_scheduler_followup(
    event: Option<&EventEnvelope>,
    assignment_id: AssignmentId,
    action: &WorkerAction,
) -> bool {
    matches!(
        event.map(|envelope| &envelope.kind),
        Some(EventKind::PolicyAccepted { action: next_action, context })
            if context.assignment_id == Some(assignment_id) && next_action == action
    ) || matches!(
        event.map(|envelope| &envelope.kind),
        Some(EventKind::PolicyRejected { action: next_action, context, .. })
            if context.assignment_id == Some(assignment_id) && next_action == action
    )
}

fn matches_action_request(
    event: Option<&EventEnvelope>,
    context: &ActionContext,
    action: &WorkerAction,
) -> bool {
    matches!(
        event.map(|envelope| &envelope.kind),
        Some(EventKind::ActionRequested { action: next_action, context: next_context })
            if next_context == context && next_action == action
    )
}

fn next_executable_work_event(events: &[EventEnvelope], start: usize) -> Option<&EventEnvelope> {
    for event in &events[start..] {
        match event.kind {
            EventKind::CommandSubmitted { .. } | EventKind::CommandApplied { .. } => {}
            EventKind::ProposalReceived { .. } => return None,
            EventKind::ObjectiveAccepted { .. }
            | EventKind::DecisionEmitted { .. }
            | EventKind::TaskCreated { .. }
            | EventKind::TaskAssigned { .. }
            | EventKind::SchedulerEmitted { .. }
            | EventKind::PolicyAccepted { .. }
            | EventKind::PolicyRejected { .. }
            | EventKind::ActionRequested { .. }
            | EventKind::ActionApplied { .. }
            | EventKind::ActionRejected { .. } => return Some(event),
            EventKind::ProposalParsed { .. }
            | EventKind::ProposalAccepted { .. }
            | EventKind::ProposalRejected { .. }
            | EventKind::TelemetryUpdated { .. }
            | EventKind::RiskAssessed { .. }
            | EventKind::RiskBlockedAction { .. }
            | EventKind::BoundedProposalSuggested { .. }
            | EventKind::BoundedProposalAccepted { .. }
            | EventKind::BoundedProposalRejected { .. }
            | EventKind::BoundedProposalApplied { .. }
            | EventKind::AdapterDeclarationObserved { .. }
            | EventKind::AdapterActionRequestObserved { .. }
            | EventKind::AdapterActionResultObserved { .. }
            | EventKind::AdapterRejectionObserved { .. }
            | EventKind::FailureInjected { .. }
            | EventKind::RecoveryEmitted { .. } => {}
        }
    }
    None
}

fn optional_assignment_label(value: Option<AssignmentId>) -> String {
    match value {
        Some(id) => id.value().to_string(),
        None => "none".to_string(),
    }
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
    use autonomy_core::{AssignmentId, EventId, Fingerprint, Tick};

    use super::{
        export_verification_report_lines, export_verification_report_text, verify_capsule,
        verify_causal_artifact, verify_event_stream, verify_scenario_evidence,
        VerificationCheckName, VerificationFailure, VerificationStatus,
    };
    use crate::{
        artifact::build_causal_artifact,
        event_log::EventKind,
        run_capsule::{build_run_capsule, export_run_capsule_lines},
        scenario::{
            run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
            run_worker_failure_recovery,
        },
    };

    #[test]
    fn verification_passes_for_mining_bootstrap() {
        let report = verify_scenario_evidence("mining-bootstrap").expect("verification should run");
        assert_eq!(report.status, VerificationStatus::Passed);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn verification_passes_for_worker_failure() {
        let report = verify_scenario_evidence("worker-failure").expect("verification should run");
        assert_eq!(report.status, VerificationStatus::Passed);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn verification_passes_for_policy_gate() {
        let report = verify_scenario_evidence("policy-gate").expect("verification should run");
        assert_eq!(report.status, VerificationStatus::Passed);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn verification_passes_for_scheduled_mining() {
        let report = verify_scenario_evidence("scheduled-mining").expect("verification should run");
        assert_eq!(report.status, VerificationStatus::Passed);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn verification_passes_for_proposal_adapter() {
        let report = verify_scenario_evidence("proposal-adapter").expect("verification should run");
        assert_eq!(report.status, VerificationStatus::Passed);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn verification_report_text_export_is_deterministic() {
        let first =
            export_verification_report_text(&verify_scenario_evidence("scheduled-mining").unwrap());
        let second =
            export_verification_report_text(&verify_scenario_evidence("scheduled-mining").unwrap());
        assert_eq!(first, second);
        assert!(first.contains("verification: passed"));
    }

    #[test]
    fn verification_report_line_export_is_deterministic() {
        let first = export_verification_report_lines(
            &verify_scenario_evidence("scheduled-mining").unwrap(),
        );
        let second = export_verification_report_lines(
            &verify_scenario_evidence("scheduled-mining").unwrap(),
        );
        assert_eq!(first, second);
        assert!(first.contains("verification|status|passed\n"));
    }

    #[test]
    fn duplicate_event_ids_are_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut events = run.events;
        events[1].id = events[0].id;

        let failures = verify_event_stream(&events);
        assert!(failures
            .iter()
            .any(|failure| matches!(failure, VerificationFailure::DuplicateEventId { .. })));
    }

    #[test]
    fn non_monotonic_event_ids_are_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut events = run.events;
        events[1].id = EventId::new(0);
        events[2].id = EventId::new(1);

        let failures = verify_event_stream(&events);
        assert!(failures
            .iter()
            .any(|failure| matches!(failure, VerificationFailure::NonMonotonicEventId { .. })));
    }

    #[test]
    fn zero_event_id_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut events = run.events;
        events[0].id = EventId::new(0);

        let failures = verify_event_stream(&events);
        assert!(failures
            .iter()
            .any(|failure| matches!(failure, VerificationFailure::ZeroEventId { .. })));
    }

    #[test]
    fn unknown_assignment_reference_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut events = run.events;
        let target = events
            .iter_mut()
            .find(|event| matches!(event.kind, EventKind::ActionRequested { .. }))
            .expect("action requested should exist");
        if let EventKind::ActionRequested { context, .. } = &mut target.kind {
            context.assignment_id = Some(AssignmentId::new(999));
        }

        let failures = verify_event_stream(&events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::UnknownAssignmentReference { assignment_id, .. }
            if *assignment_id == AssignmentId::new(999)
        )));
    }

    #[test]
    fn scheduler_event_referencing_unknown_assignment_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut events = run.events;
        let target = events
            .iter_mut()
            .find(|event| matches!(event.kind, EventKind::SchedulerEmitted { .. }))
            .expect("scheduler event should exist");
        if let EventKind::SchedulerEmitted { assignment_id, .. } = &mut target.kind {
            *assignment_id = AssignmentId::new(999);
        }

        let failures = verify_event_stream(&events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::SchedulerWithoutKnownAssignment { assignment_id, .. }
            if *assignment_id == AssignmentId::new(999)
        )));
    }

    #[test]
    fn policy_rejection_followed_by_action_request_is_detected() {
        let run = run_policy_gate().expect("scenario should run");
        let mut events = run.events;
        let rejected_index = events
            .iter()
            .position(|event| matches!(event.kind, EventKind::PolicyRejected { .. }))
            .expect("policy rejection should exist");
        let rejected = events[rejected_index].clone();
        let next = events
            .get_mut(rejected_index + 1)
            .expect("next event should exist");
        if let EventKind::PolicyRejected {
            action, context, ..
        } = rejected.kind
        {
            next.tick = Tick::ZERO;
            next.kind = EventKind::ActionRequested { action, context };
        }

        let failures = verify_event_stream(&events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::PolicyRejectedWithActionRequest { .. }
        )));
    }

    #[test]
    fn proposal_rejection_creating_executable_work_is_detected() {
        let run = run_proposal_adapter().expect("scenario should run");
        let mut events = run.events;
        let rejected_index = events
            .iter()
            .position(|event| matches!(event.kind, EventKind::ProposalRejected { .. }))
            .expect("proposal rejection should exist");
        let objective_event = events
            .iter()
            .find(|event| matches!(event.kind, EventKind::ObjectiveAccepted { .. }))
            .cloned()
            .expect("objective event should exist");
        let next = events
            .get_mut(rejected_index + 1)
            .expect("next event should exist");
        next.kind = objective_event.kind;

        let failures = verify_event_stream(&events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::ProposalRejectedCreatedExecutableWork { .. }
        )));
    }

    #[test]
    fn causal_artifact_metadata_mismatch_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut artifact = build_causal_artifact("scheduled-mining", &run.events, true);
        artifact.event_count += 1;

        let failures = verify_causal_artifact(&artifact, &run.events);
        assert_eq!(
            failures,
            vec![VerificationFailure::CausalArtifactMetadataMismatch {
                field: "event_count",
            }]
        );
    }

    #[test]
    fn capsule_event_summary_mismatch_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "scheduled-mining",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.event_summary.event_count += 1;

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleSummaryMismatch {
                field: "event_summary"
            }
        )));
    }

    #[test]
    fn capsule_state_summary_mismatch_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "scheduled-mining",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.initial_state.worker_count += 1;

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleSummaryMismatch {
                field: "initial_state"
            }
        )));
    }

    #[test]
    fn capsule_initial_state_fingerprint_mismatch_is_detected() {
        let run = run_mining_bootstrap().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "mining-bootstrap",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.fingerprints.initial_state = Fingerprint::new(1);

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleFingerprintMismatch {
                field: "initial_state"
            }
        )));
    }

    #[test]
    fn capsule_final_state_fingerprint_mismatch_is_detected() {
        let run = run_worker_failure_recovery().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "worker-failure",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.fingerprints.final_state = Fingerprint::new(2);

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleFingerprintMismatch {
                field: "final_state"
            }
        )));
    }

    #[test]
    fn capsule_event_stream_fingerprint_mismatch_is_detected() {
        let run = run_policy_gate().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "policy-gate",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.fingerprints.event_stream = Fingerprint::new(3);

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleFingerprintMismatch {
                field: "event_stream"
            }
        )));
    }

    #[test]
    fn capsule_causal_artifact_fingerprint_mismatch_is_detected() {
        let run = run_proposal_adapter().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "proposal-adapter",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.fingerprints.causal_artifact = Fingerprint::new(4);

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleFingerprintMismatch {
                field: "causal_artifact"
            }
        )));
    }

    #[test]
    fn capsule_fingerprint_mismatch_is_detected() {
        let run = run_scheduled_mining().expect("scenario should run");
        let mut capsule = build_run_capsule(
            "scheduled-mining",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        capsule.fingerprints.capsule = Fingerprint::new(5);

        let failures = verify_capsule(&capsule, &run.initial_state, &run.final_state, &run.events);
        assert!(failures.iter().any(|failure| matches!(
            failure,
            VerificationFailure::CapsuleFingerprintMismatch { field: "capsule" }
        )));
    }

    #[test]
    fn verification_output_contains_expected_check_names() {
        let report = verify_scenario_evidence("scheduled-mining").expect("verification should run");
        assert!(report
            .checks
            .iter()
            .any(|check| check.name == VerificationCheckName::ReplayVerified));
        assert!(report
            .checks
            .iter()
            .any(|check| check.name == VerificationCheckName::CapsuleFingerprintsValid));
    }

    #[test]
    fn verification_output_contains_no_timestamps_or_paths() {
        let text =
            export_verification_report_text(&verify_scenario_evidence("scheduled-mining").unwrap());
        let lines = export_verification_report_lines(
            &verify_scenario_evidence("proposal-adapter").unwrap(),
        );

        for output in [text, lines] {
            assert!(!output.contains("/home/"));
            assert!(!output.contains("Projects/piestyx"));
            assert!(!output.contains("2026-"));
            assert!(!output.contains("UTC"));
        }
    }

    #[test]
    fn capsule_line_export_still_includes_capsule_fingerprint() {
        let run = run_scheduled_mining().expect("scenario should run");
        let capsule = build_run_capsule(
            "scheduled-mining",
            &run.initial_state,
            &run.final_state,
            &run.events,
            true,
        );
        let output = export_run_capsule_lines(&capsule);

        assert!(output.contains("fingerprint|capsule|fp:"));
    }
}
