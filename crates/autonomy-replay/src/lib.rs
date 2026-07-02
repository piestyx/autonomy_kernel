pub mod artifact;
pub mod bounded_proposal;
pub mod causal_graph;
pub mod command_latency;
pub mod comparative_run;
pub mod continuous_run;
pub mod controller_harness;
pub mod demo_report;
pub mod event_log;
pub mod mission_loop;
pub mod multi_asset_run;
pub mod operator_report;
pub mod replay;
pub mod risk;
pub mod run_capsule;
pub mod run_catalog;
pub mod scenario;
pub mod scenario_registry;
pub mod telemetry;
pub mod verification;
pub mod verifier;

pub use artifact::{
    build_causal_artifact, export_artifact_lines, export_artifact_text,
    proposal_adapter_causal_artifact, scheduled_mining_causal_artifact, CausalArtifact,
};
pub use bounded_proposal::{
    bounded_proposal_label, reject_bounded_proposal_without_mutation, risk_aware_scripted_proposer,
    run_bounded_proposal_risk, run_proposal, supported_proposal_run_names, BoundedProposal,
    ProposalContext, ProposalDecision, ProposalRunConfig, ProposalRunError, ProposalRunResult,
    ProposalRunStatus, ProposalRunStopReason, ProposalSource,
};
pub use causal_graph::{
    build_causal_graph, export_causal_graph_lines, export_causal_graph_text, CausalEdge,
    CausalEdgeKind, CausalGraph, CausalNode, CausalNodeId, CausalNodeKind,
};
pub use command_latency::{
    latency_run_capsule, run_latency, run_latency_manual_mining, supported_latency_run_names,
    CommandSource, DelayedCommand, DelayedCommandId, DelayedCommandQueue, LatencyRunConfig,
    LatencyRunError, LatencyRunResult, LatencyRunStatus, LatencyRunStopReason, OperatorCommand,
};
pub use comparative_run::{
    run_capability_reassignment_mission, run_comparative, run_failed_objective_mission,
    run_latency_critical_mission, run_manual_vs_autonomy_risk, run_multi_risk_mission,
    run_phase_transition_mission, run_sequential_recovery_mission, run_terminal_blocked_mission,
    run_timed_degraded_mission, supported_comparative_run_names, ComparativeBranchResult,
    ComparativeBranchStopReason, ComparativeOutcome, ComparativeRunConfig, ComparativeRunError,
    ComparativeRunResult, ComparativeRunStatus, ControlMode,
};
pub use continuous_run::{
    continuous_run_capsule, run_continuous, run_continuous_mining, supported_continuous_run_names,
    ContinuousMiningDriver, ContinuousRunConfig, ContinuousRunDriver, ContinuousRunError,
    ContinuousRunResult, ContinuousRunStatus, ContinuousRunStopReason, DriverStep,
};
pub use controller_harness::{
    execute_controller_decisions, execute_controller_tick, ControllerExecutionInput,
    ControllerExecutionOutcome, ControllerExecutionResult, ControllerExecutionStatus,
    TaskRiskProjection,
};
pub use demo_report::{
    build_demo_report, export_demo_report_lines, export_demo_report_markdown,
    supported_demo_report_names, DemoBranchComparison, DemoBranchSummary, DemoProposalSummary,
    DemoReport, DemoReportError, DemoReportKind, DemoReportStatus, LatencyMissionEvidenceBundle,
};
pub use event_log::{
    assignment_for_action_event, events_for_assignment, parse_validate_and_record_proposal,
    record_action, record_action_with_context, record_action_with_policy,
    record_adapter_action_request_observed, record_adapter_action_result_observed,
    record_adapter_declaration_observed, record_adapter_rejection_observed,
    record_bounded_proposal_accepted, record_bounded_proposal_applied,
    record_bounded_proposal_rejected, record_bounded_proposal_suggested, record_command_applied,
    record_command_submitted, record_decision_emitted, record_objective_accepted,
    record_proposal_accepted, record_proposal_parsed, record_proposal_rejected,
    record_proposal_text, record_risk_assessed, record_risk_blocked_action, record_scheduled_step,
    record_task_assigned, record_task_created, record_telemetry_updated, record_worker_failure,
    record_worker_recovery, EventEnvelope, EventKind, EventLog, ExecutionError,
    ScheduledExecutionError,
};
pub use mission_loop::{
    execute_mission_loop, MissionExecutionLoopInput, MissionExecutionLoopResult,
    MissionExecutionStopReason, MissionExecutionTick, MissionRecoveryExecutionOutcome,
    MissionRecoveryExecutionStatus,
};
pub use multi_asset_run::{
    build_multi_worker_mining_world, multi_asset_run_capsule, multi_worker_mining_assignments,
    run_multi_asset, run_multi_worker_mining, supported_multi_asset_run_names, MultiAssetRunConfig,
    MultiAssetRunError, MultiAssetRunResult, MultiAssetRunStatus,
};
pub use operator_report::{
    build_operator_report, export_operator_report_lines, export_operator_report_markdown,
    OperatorEventSummary, OperatorNotableEvent, OperatorReport, OperatorReportError,
    OperatorReportStatus, OperatorStateSummary,
};
pub use replay::{replay_events, ReplayError};
pub use risk::{
    assess_action_risk, assess_action_risk_with_windows, evaluate_risk_windows,
    gate_task_execution_risk, gate_task_execution_risk_with_windows, risk_run_capsule, run_risk,
    run_risk_shift_mining, supported_risk_run_names, RiskAssessment, RiskLevel, RiskReason,
    RiskRunConfig, RiskRunError, RiskRunResult, RiskRunStatus, RiskRunStopReason, RiskWindow,
    RiskWindowActionSelector, RiskWindowBlockReason, RiskWindowEvaluation, RiskWindowId,
    RiskWindowResourceSelector, RiskWindowScope, RiskWindowStatus, RiskZone, TaskExecutionRiskGate,
};
pub use run_capsule::{
    build_run_capsule, export_event_stream_lines, export_event_summary_lines,
    export_run_capsule_lines, export_run_capsule_text, export_state_summary_lines,
    fingerprint_causal_artifact_lines, fingerprint_event_stream, fingerprint_event_summary,
    fingerprint_run_capsule, fingerprint_state_summary, run_capsule_for_scenario, summarize_events,
    summarize_state, EventSummary, RunCapsule, RunCapsuleFingerprints, RunCapsuleStatus,
    StateSummary,
};
pub use run_catalog::{
    run_catalog, run_catalog_entry, supported_run_names, RunCatalogEntry, RunCatalogError, RunKind,
};
pub use scenario::{
    mining_bootstrap_stockpile_quantity, run_mining_bootstrap, run_policy_gate,
    run_proposal_adapter, run_scheduled_mining, run_worker_failure_recovery,
    validate_mining_bootstrap_final_state, validate_policy_gate_final_state,
    validate_scheduled_mining_final_state, validate_worker_failure_recovery_final_state,
    ScenarioError, ScenarioRun,
};
pub use scenario_registry::{
    export_manifest_validation_text, export_scenario_manifest_text, scenario_manifest,
    scenario_manifests, supported_scenario_names, validate_manifest,
    validate_scenario_against_manifest, ScenarioCategory, ScenarioCommand, ScenarioExpectations,
    ScenarioManifest, ScenarioManifestCheck, ScenarioManifestCheckName,
    ScenarioManifestCheckStatus, ScenarioManifestFailure, ScenarioManifestValidation,
    ScenarioRegistryError,
};
pub use telemetry::{
    apply_due_telemetry_updates, PowerMargin, TelemetryState, TelemetryUpdate, TerrainStability,
};
pub use verification::verify_replay;
pub use verifier::{
    export_verification_report_lines, export_verification_report_text, verify_capsule,
    verify_causal_artifact, verify_event_stream, verify_scenario_evidence, VerificationCheck,
    VerificationCheckName, VerificationCheckStatus, VerificationError, VerificationFailure,
    VerificationReport, VerificationStatus,
};
