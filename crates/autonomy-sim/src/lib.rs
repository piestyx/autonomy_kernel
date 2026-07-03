pub mod action;
pub mod allocation;
pub mod assignment;
pub mod capability;
pub mod controller;
pub mod dependency;
pub mod entity;
pub mod failure;
pub mod mission;
pub mod objective;
pub mod outcome;
pub mod phase;
pub mod plan_template;
pub mod policy;
pub mod proposal;
pub mod recovery;
pub mod reducer;
pub mod replanning;
pub mod scenario;
pub mod scheduler;
pub mod scripted_proposal;
pub mod snapshot;
pub mod task;
pub mod worker_adapter;
pub mod world;

pub use action::WorkerAction;
pub use allocation::{
    allocate_resources, allocate_resources_with_context, AllocationAsset, AllocationCandidateTask,
    AllocationResult, AllocationSkip, AllocationSkipReason, AllocationTaskPriority,
    AllocationWorker, AllocationWorkerStatus, ResourceAllocation,
};
pub use assignment::{ActionContext, Assignment, CausalParent};
pub use capability::{
    evaluate_capability_compatibility, CapabilityCompatibility, CapabilityCompatibilityReason,
    CapabilityContext, CapabilityContextEvaluation, CapabilityContextReason, CapabilityRequirement,
    WorkerCapability,
};
pub use controller::{
    control_decision_to_action, evaluate_local_autonomy, evaluate_local_autonomy_with_context,
    ControllerDecisionReason, ControllerDecisionResult, ControllerDecisionType,
    ControllerRiskState, LocalAutonomyDecision,
};
pub use dependency::{
    DependencyContext, DependencyContextEvaluation, DependencyContextReason, DependencyId,
    DependencyRequirementStatus, TaskDependency, TaskDependencyStatus,
};
pub use entity::{
    CarriedResource, ResourceKind, ResourceNode, Storage, Worker, WorkerRole, WorkerStatus,
};
pub use failure::{FailureReason, RecoveryKind};
pub use mission::{
    evaluate_mission_goal, MissionContinuationCondition, MissionEvaluation,
    MissionExecutionDisposition, MissionGoal, MissionGoalKind, MissionGoalStatus, MissionProgress,
    MissionResourceSummary, MissionRiskLevel, MissionSafetyPriority, MissionWorkerSummary,
};
pub use objective::{Objective, ObjectiveKind};
pub use outcome::{
    evaluate_mission_outcome, MissionOutcomeEvaluation, MissionOutcomeExecutionState,
    MissionOutcomeInput, MissionOutcomeReason, MissionOutcomeRecoveryState, MissionOutcomeStatus,
};
pub use phase::{
    evaluate_mission_phase, MissionPhase, MissionPhaseEvaluation, MissionPhaseExecutionState,
    MissionPhaseInput, MissionPhaseReason, MissionPhaseRiskState,
};
pub use plan_template::{
    select_plan_templates, selected_template_candidates, PlanTemplate, PlanTemplateEvaluation,
    PlanTemplateId, PlanTemplateKind, PlanTemplateReason, PlanTemplateSelectionResult,
    PlanTemplateStatus,
};
pub use policy::{validate_action_policy, ActionPolicy, PolicyError};
pub use proposal::{
    accepted_proposal_to_plan, parse_proposal_text, validate_proposal_against_world,
    ParsedProposal, ProposalError, ProposalPlan, ProposalPlanIds, ProposalRejection, ProposalText,
    ProposalValidationError, ProposedObjective,
};
pub use recovery::{
    evaluate_task_recovery, evaluate_task_recovery_with_context, task_recovery_decision_to_action,
    ReplacementRequirement, ResumeEligibility, TaskRecoveryDecision, TaskRecoveryDecisionType,
    TaskRecoveryMode, TaskRecoveryReason, TaskRecoveryRiskState,
};
pub use reducer::apply_action;
pub use replanning::{
    replan_for_risk_shift, replan_for_risk_shift_with_context, RiskReplanningInput,
    RiskReplanningResult, RiskReplanningSummary,
};
pub use scenario::{
    build_mining_bootstrap_world, mining_bootstrap_actions, mining_bootstrap_assignment,
    mining_bootstrap_decision, mining_bootstrap_objective, mining_bootstrap_task,
    objective_satisfied, stockpile_quantity, MINING_BOOTSTRAP_ASSIGNMENT_ID,
    MINING_BOOTSTRAP_DECISION_ID, MINING_BOOTSTRAP_EXPECTED_FINAL_TICK,
    MINING_BOOTSTRAP_EXPECTED_NODE_IRON, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
    MINING_BOOTSTRAP_INITIAL_NODE_IRON, MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_OBJECTIVE_ID,
    MINING_BOOTSTRAP_STOCKPILE_MINIMUM, MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_TASK_ID,
    MINING_BOOTSTRAP_WORKER_BATTERY, MINING_BOOTSTRAP_WORKER_ID,
};
pub use scheduler::{schedule_next_action, ScheduleBlockReason, ScheduleOutcome};
pub use scripted_proposal::{
    generate_scripted_intelligence_proposals, ScriptedIntelligenceProposal,
    ScriptedIntelligenceProposalKind, ScriptedIntelligenceProposalReason,
    ScriptedIntelligenceProposalResult,
};
pub use snapshot::{
    build_mission_snapshot, MissionSnapshot, MissionSnapshotAllocation,
    MissionSnapshotAllocationSkip, MissionSnapshotCandidateWork, MissionSnapshotInput,
    MissionSnapshotMission, MissionSnapshotRejection, MissionSnapshotRejectionSource,
    MissionSnapshotResource, MissionSnapshotRisk, MissionSnapshotStockpile,
    MissionSnapshotTaskExecution, MissionSnapshotWorker,
};
pub use task::{
    Decision, DecisionKind, Task, TaskDuration, TaskExecution, TaskExecutionStatus, TaskKind,
};
pub use worker_adapter::{
    convert_adapter_result_to_worker_action, simulate_worker_adapter_request,
    validate_worker_adapter_request, WorkerAdapterAction, WorkerAdapterActionKind,
    WorkerAdapterActionRequest, WorkerAdapterActionResult, WorkerAdapterActionStatus,
    WorkerAdapterDeclaration, WorkerAdapterId, WorkerAdapterRef, WorkerAdapterRejectionReason,
};
pub use world::WorldState;
