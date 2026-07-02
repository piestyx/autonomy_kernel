use std::error::Error;
use std::fmt;

use autonomy_core::{
    AssignmentId, DecisionId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, TaskId,
    Tick, WorkerId,
};
use autonomy_sim::{
    allocate_resources_with_context, build_mining_bootstrap_world, control_decision_to_action,
    evaluate_mission_goal, evaluate_task_recovery_with_context, objective_satisfied,
    replan_for_risk_shift_with_context, schedule_next_action, select_plan_templates,
    selected_template_candidates, task_recovery_decision_to_action, ActionPolicy,
    AllocationCandidateTask, AllocationResult, AllocationTaskPriority, AllocationWorker,
    AllocationWorkerStatus, Assignment, CapabilityContext, CapabilityRequirement,
    ControllerRiskState, Decision, DecisionKind, DependencyContext, MissionContinuationCondition,
    MissionExecutionDisposition, MissionGoal, MissionGoalKind, MissionGoalStatus,
    MissionOutcomeStatus, MissionRiskLevel, MissionSafetyPriority, Objective, ObjectiveKind,
    PlanTemplate, PlanTemplateId, PlanTemplateKind, ReplacementRequirement, ResourceKind,
    ResourceNode, ResumeEligibility, RiskReplanningInput, ScheduleOutcome, Task, TaskDuration,
    TaskExecutionStatus, TaskKind, TaskRecoveryDecision, TaskRecoveryDecisionType,
    TaskRecoveryMode, TaskRecoveryReason, TaskRecoveryRiskState, Worker, WorkerAction,
    WorkerCapability, WorkerRole, WorkerStatus, WorldState, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
    MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_WORKER_ID,
};

use crate::{
    command_latency::{CommandSource, DelayedCommand, DelayedCommandQueue, OperatorCommand},
    controller_harness::{
        execute_controller_tick, ControllerExecutionInput, ControllerExecutionResult,
        ControllerExecutionStatus, TaskRiskProjection,
    },
    event_log::{
        record_action_with_policy, record_command_applied, record_command_submitted,
        record_decision_emitted, record_objective_accepted, record_risk_assessed,
        record_risk_blocked_action, record_task_assigned, record_task_created,
        record_telemetry_updated, EventEnvelope, EventKind, EventLog, ExecutionError,
    },
    mission_loop::{
        execute_mission_loop, MissionExecutionLoopInput, MissionExecutionLoopResult,
        MissionExecutionStopReason, MissionRecoveryExecutionStatus,
    },
    multi_asset_run::build_multi_worker_mining_world,
    risk::{assess_action_risk, gate_task_execution_risk, RiskLevel, TaskExecutionRiskGate},
    run_capsule::build_run_capsule,
    telemetry::{apply_due_telemetry_updates, TelemetryState, TelemetryUpdate, TerrainStability},
    verification::verify_replay,
};

const MANUAL_VS_AUTONOMY_RISK_NAME: &str = "manual-vs-autonomy-risk";
const LATENCY_CRITICAL_MISSION_NAME: &str = "latency-critical-mission";
const MULTI_RISK_MISSION_NAME: &str = "multi-risk-mission";
const CAPABILITY_REASSIGNMENT_MISSION_NAME: &str = "capability-reassignment-mission";
const SEQUENTIAL_RECOVERY_MISSION_NAME: &str = "sequential-recovery-mission";
const PHASE_TRANSITION_MISSION_NAME: &str = "phase-transition-mission";
const TERMINAL_BLOCKED_MISSION_NAME: &str = "terminal-blocked-mission";
const FAILED_OBJECTIVE_MISSION_NAME: &str = "failed-objective-mission";
const TIMED_DEGRADED_MISSION_NAME: &str = "timed-degraded-mission";
const COMPARATIVE_OBJECTIVE_ID: ObjectiveId = ObjectiveId(130);
const COMPARATIVE_OBJECTIVE_MINIMUM: Quantity = Quantity(20);
const LATENCY_CRITICAL_OBJECTIVE_ID: ObjectiveId = ObjectiveId(530);
const LATENCY_CRITICAL_OBJECTIVE_MINIMUM: Quantity = Quantity(10);
const LATENCY_CRITICAL_DECISION_ONE_ID: DecisionId = DecisionId(531);
const LATENCY_CRITICAL_DECISION_TWO_ID: DecisionId = DecisionId(532);
const LATENCY_CRITICAL_DECISION_THREE_ID: DecisionId = DecisionId(533);
const LATENCY_CRITICAL_TASK_ONE_ID: TaskId = TaskId(531);
const LATENCY_CRITICAL_TASK_TWO_ID: TaskId = TaskId(532);
const LATENCY_CRITICAL_TASK_THREE_ID: TaskId = TaskId(533);
const LATENCY_CRITICAL_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(531);
const LATENCY_CRITICAL_ASSIGNMENT_TWO_ID: AssignmentId = AssignmentId(532);
const LATENCY_CRITICAL_ASSIGNMENT_THREE_ID: AssignmentId = AssignmentId(533);
const LATENCY_CRITICAL_WORKER_ONE_ID: WorkerId = WorkerId(1);
const LATENCY_CRITICAL_WORKER_TWO_ID: WorkerId = WorkerId(2);
const LATENCY_CRITICAL_NODE_ONE_ID: ResourceNodeId = ResourceNodeId(1);
const LATENCY_CRITICAL_NODE_TWO_ID: ResourceNodeId = ResourceNodeId(2);
const LATENCY_CRITICAL_STORAGE_ID: StorageId = StorageId(1);
const LATENCY_CRITICAL_MINE_QUANTITY: Quantity = Quantity(10);
const MULTI_RISK_OBJECTIVE_ID: ObjectiveId = ObjectiveId(630);
const MULTI_RISK_OBJECTIVE_MINIMUM: Quantity = Quantity(10);
const MULTI_RISK_DECISION_ONE_ID: DecisionId = DecisionId(631);
const MULTI_RISK_DECISION_TWO_ID: DecisionId = DecisionId(632);
const MULTI_RISK_DECISION_THREE_ID: DecisionId = DecisionId(633);
const MULTI_RISK_TASK_ONE_ID: TaskId = TaskId(631);
const MULTI_RISK_TASK_TWO_ID: TaskId = TaskId(632);
const MULTI_RISK_TASK_THREE_ID: TaskId = TaskId(633);
const MULTI_RISK_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(631);
const MULTI_RISK_ASSIGNMENT_TWO_ID: AssignmentId = AssignmentId(632);
const MULTI_RISK_ASSIGNMENT_THREE_ID: AssignmentId = AssignmentId(633);
const MULTI_RISK_WORKER_ONE_ID: WorkerId = WorkerId(1);
const MULTI_RISK_WORKER_TWO_ID: WorkerId = WorkerId(2);
const MULTI_RISK_NODE_ONE_ID: ResourceNodeId = ResourceNodeId(1);
const MULTI_RISK_NODE_TWO_ID: ResourceNodeId = ResourceNodeId(2);
const MULTI_RISK_STORAGE_ID: StorageId = StorageId(1);
const MULTI_RISK_MINE_QUANTITY: Quantity = Quantity(10);
const MISSION_PACK_STORAGE_ID: StorageId = StorageId(1);
const MISSION_PACK_WORKER_ONE_ID: WorkerId = WorkerId(1);
const MISSION_PACK_WORKER_TWO_ID: WorkerId = WorkerId(2);
const MISSION_PACK_WORKER_THREE_ID: WorkerId = WorkerId(3);
const MISSION_PACK_NODE_ONE_ID: ResourceNodeId = ResourceNodeId(1);
const MISSION_PACK_NODE_THREE_ID: ResourceNodeId = ResourceNodeId(3);
const MISSION_PACK_MINE_QUANTITY: Quantity = Quantity(10);
const MISSION_PACK_OBJECTIVE_MINIMUM: Quantity = Quantity(10);
const CAPABILITY_OBJECTIVE_ID: ObjectiveId = ObjectiveId(730);
const CAPABILITY_DECISION_ONE_ID: DecisionId = DecisionId(731);
const CAPABILITY_DECISION_THREE_ID: DecisionId = DecisionId(733);
const CAPABILITY_TASK_ONE_ID: TaskId = TaskId(731);
const CAPABILITY_TASK_DEPOSIT_ID: TaskId = TaskId(733);
const CAPABILITY_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(731);
const CAPABILITY_ASSIGNMENT_TWO_ID: AssignmentId = AssignmentId(732);
const CAPABILITY_ASSIGNMENT_DEPOSIT_ID: AssignmentId = AssignmentId(733);
const SEQUENTIAL_OBJECTIVE_ID: ObjectiveId = ObjectiveId(740);
const SEQUENTIAL_DECISION_ONE_ID: DecisionId = DecisionId(741);
const SEQUENTIAL_DECISION_TWO_ID: DecisionId = DecisionId(742);
const SEQUENTIAL_TASK_ONE_ID: TaskId = TaskId(741);
const SEQUENTIAL_TASK_DEPOSIT_ID: TaskId = TaskId(742);
const SEQUENTIAL_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(741);
const SEQUENTIAL_ASSIGNMENT_DEPOSIT_ID: AssignmentId = AssignmentId(742);
const PHASE_OBJECTIVE_ID: ObjectiveId = ObjectiveId(750);
const PHASE_DECISION_ONE_ID: DecisionId = DecisionId(751);
const PHASE_DECISION_TWO_ID: DecisionId = DecisionId(752);
const PHASE_TASK_ONE_ID: TaskId = TaskId(751);
const PHASE_TASK_DEPOSIT_ID: TaskId = TaskId(752);
const PHASE_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(751);
const PHASE_ASSIGNMENT_DEPOSIT_ID: AssignmentId = AssignmentId(752);
const TERMINAL_BLOCKED_OBJECTIVE_ID: ObjectiveId = ObjectiveId(760);
const FAILED_OBJECTIVE_ID: ObjectiveId = ObjectiveId(770);
const FAILED_TASK_ID: TaskId = TaskId(771);
const FAILED_ASSIGNMENT_ID: AssignmentId = AssignmentId(771);
const TIMED_DEGRADED_OBJECTIVE_ID: ObjectiveId = ObjectiveId(780);
const TIMED_DEGRADED_TASK_ID: TaskId = TaskId(781);
const TIMED_DEGRADED_ASSIGNMENT_ID: AssignmentId = AssignmentId(781);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    ManualDelayed,
    LocalAutonomy,
}

impl ControlMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ManualDelayed => "manual_delayed",
            Self::LocalAutonomy => "local_autonomy",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeRunConfig {
    pub name: &'static str,
    pub max_steps: u32,
    pub latency_ticks: u64,
}

impl ComparativeRunConfig {
    pub const fn manual_vs_autonomy_risk(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: MANUAL_VS_AUTONOMY_RISK_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn latency_critical_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: LATENCY_CRITICAL_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn multi_risk_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: MULTI_RISK_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn capability_reassignment_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: CAPABILITY_REASSIGNMENT_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn sequential_recovery_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: SEQUENTIAL_RECOVERY_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn phase_transition_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: PHASE_TRANSITION_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn terminal_blocked_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: TERMINAL_BLOCKED_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn failed_objective_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: FAILED_OBJECTIVE_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }

    pub const fn timed_degraded_mission(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: TIMED_DEGRADED_MISSION_NAME,
            max_steps,
            latency_ticks,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeBranchResult {
    pub control_mode: ControlMode,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub telemetry_updates: usize,
    pub risk_assessments: usize,
    pub risk_blocks: usize,
    pub commands_submitted: usize,
    pub commands_applied: usize,
    pub stop_reason: ComparativeBranchStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeBranchStopReason {
    RiskBlocked,
    LocalAutonomyAvoidedRisk,
    ObjectiveSatisfied,
    MaxStepsReached,
    TerminalBlocked,
    FailedObjective,
    TimedOut,
    VerificationFailed,
}

impl ComparativeBranchStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RiskBlocked => "risk_blocked",
            Self::LocalAutonomyAvoidedRisk => "local_autonomy_avoided_risk",
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::TerminalBlocked => "terminal_blocked",
            Self::FailedObjective => "failed_objective",
            Self::TimedOut => "timed_out",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeRunResult {
    pub name: String,
    pub status: ComparativeRunStatus,
    pub max_steps: u32,
    pub latency_ticks: u64,
    pub manual: ComparativeBranchResult,
    pub autonomy: ComparativeBranchResult,
    pub outcome: ComparativeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeRunStatus {
    Passed,
    Failed,
}

impl ComparativeRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeOutcome {
    AutonomyAvoidedRisk,
    NoDifference,
    ManualPerformedBetter,
    Failed,
}

impl ComparativeOutcome {
    pub const fn label(self) -> &'static str {
        match self {
            Self::AutonomyAvoidedRisk => "autonomy_avoided_risk",
            Self::NoDifference => "no_difference",
            Self::ManualPerformedBetter => "manual_performed_better",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComparativeRunError {
    UnsupportedComparativeRun(String),
}

impl fmt::Display for ComparativeRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedComparativeRun(name) => {
                write!(f, "unsupported comparative run '{name}'")
            }
        }
    }
}

impl Error for ComparativeRunError {}

pub fn supported_comparative_run_names() -> &'static [&'static str] {
    &[
        MANUAL_VS_AUTONOMY_RISK_NAME,
        LATENCY_CRITICAL_MISSION_NAME,
        MULTI_RISK_MISSION_NAME,
        CAPABILITY_REASSIGNMENT_MISSION_NAME,
        SEQUENTIAL_RECOVERY_MISSION_NAME,
        PHASE_TRANSITION_MISSION_NAME,
        TERMINAL_BLOCKED_MISSION_NAME,
        FAILED_OBJECTIVE_MISSION_NAME,
        TIMED_DEGRADED_MISSION_NAME,
    ]
}

pub fn run_comparative(
    config: ComparativeRunConfig,
) -> Result<ComparativeRunResult, ComparativeRunError> {
    match config.name {
        MANUAL_VS_AUTONOMY_RISK_NAME => Ok(run_manual_vs_autonomy_risk_with_config(config)),
        LATENCY_CRITICAL_MISSION_NAME => Ok(run_latency_critical_mission_with_config(config)),
        MULTI_RISK_MISSION_NAME => Ok(run_multi_risk_mission_with_config(config)),
        CAPABILITY_REASSIGNMENT_MISSION_NAME => Ok(run_mission_pack_with_config(
            config,
            MissionPackKind::CapabilityReassignment,
        )),
        SEQUENTIAL_RECOVERY_MISSION_NAME => Ok(run_mission_pack_with_config(
            config,
            MissionPackKind::SequentialRecovery,
        )),
        PHASE_TRANSITION_MISSION_NAME => Ok(run_mission_pack_with_config(
            config,
            MissionPackKind::PhaseTransition,
        )),
        TERMINAL_BLOCKED_MISSION_NAME => Ok(run_negative_mission_with_config(
            config,
            NegativeMissionKind::TerminalBlocked,
        )),
        FAILED_OBJECTIVE_MISSION_NAME => Ok(run_negative_mission_with_config(
            config,
            NegativeMissionKind::FailedObjective,
        )),
        TIMED_DEGRADED_MISSION_NAME => Ok(run_negative_mission_with_config(
            config,
            NegativeMissionKind::TimedOut,
        )),
        other => Err(ComparativeRunError::UnsupportedComparativeRun(
            other.to_string(),
        )),
    }
}

pub fn run_manual_vs_autonomy_risk(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::manual_vs_autonomy_risk(
        max_steps,
        latency_ticks,
    ))
    .expect("manual-vs-autonomy-risk is a supported comparative run")
}

pub fn run_latency_critical_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::latency_critical_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("latency-critical-mission is a supported comparative run")
}

pub fn run_multi_risk_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::multi_risk_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("multi-risk-mission is a supported comparative run")
}

pub fn run_capability_reassignment_mission(
    max_steps: u32,
    latency_ticks: u64,
) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::capability_reassignment_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("capability-reassignment-mission is a supported comparative run")
}

pub fn run_sequential_recovery_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::sequential_recovery_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("sequential-recovery-mission is a supported comparative run")
}

pub fn run_phase_transition_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::phase_transition_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("phase-transition-mission is a supported comparative run")
}

pub fn run_terminal_blocked_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::terminal_blocked_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("terminal-blocked-mission is a supported comparative run")
}

pub fn run_failed_objective_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::failed_objective_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("failed-objective-mission is a supported comparative run")
}

pub fn run_timed_degraded_mission(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::timed_degraded_mission(
        max_steps,
        latency_ticks,
    ))
    .expect("timed-degraded-mission is a supported comparative run")
}

fn run_manual_vs_autonomy_risk_with_config(config: ComparativeRunConfig) -> ComparativeRunResult {
    let manual = run_manual_branch(config.max_steps, config.latency_ticks);
    let autonomy = run_autonomy_branch(config.max_steps);
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

fn run_manual_branch(max_steps: u32, latency_ticks: u64) -> ComparativeBranchResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = comparative_objective();
    let policy = comparative_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = comparative_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut queue = DelayedCommandQueue::new();
    let mut commands_submitted = 0usize;
    let mut commands_applied = 0usize;
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    for command in manual_operator_commands() {
        let id = queue.submit(
            initial_state.tick,
            latency_ticks,
            CommandSource::ScriptedOperator,
            command.clone(),
        );
        commands_submitted += 1;
        record_command_submitted(
            &mut log,
            initial_state.tick,
            DelayedCommand {
                id,
                submitted_at_tick: initial_state.tick,
                eligible_at_tick: Tick::new(
                    initial_state
                        .tick
                        .value()
                        .checked_add(latency_ticks)
                        .expect("comparative eligible tick overflow"),
                ),
                source: CommandSource::ScriptedOperator,
                command,
            },
        );
    }

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        let eligible = queue.eligible_at_or_before(state.tick);
        if let Some(command) = eligible.into_iter().next() {
            record_command_applied(&mut log, state.tick, command.clone());
            queue.mark_applied(command.id);
            commands_applied += 1;

            match command.command {
                OperatorCommand::Action(action) => {
                    let assessment = assess_action_risk(&telemetry, &action);
                    risk_assessments += 1;
                    record_risk_assessed(&mut log, state.tick, action.clone(), assessment.clone());
                    if assessment.level == RiskLevel::Blocked {
                        risk_blocks += 1;
                        record_risk_blocked_action(&mut log, state.tick, action, assessment);
                        stop_reason = ComparativeBranchStopReason::RiskBlocked;
                        break;
                    }
                    state = record_action_with_policy(&state, &mut log, action, None, &policy)
                        .expect("manual comparative action should be valid if risk allows it");
                }
                OperatorCommand::Stop => {
                    break;
                }
            }
            continue;
        }

        state = record_action_with_policy(
            &state,
            &mut log,
            WorkerAction::Wait {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
            },
            None,
            &policy,
        )
        .expect("manual wait should be valid");
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted,
        commands_applied,
        stop_reason,
    })
}

fn run_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = comparative_objective();
    let policy = comparative_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = comparative_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    let actions = autonomy_actions();

    for step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        let Some(action) = actions.get(step_index as usize).cloned() else {
            break;
        };
        let assessment = assess_action_risk(&telemetry, &action);
        risk_assessments += 1;
        record_risk_assessed(&mut log, state.tick, action.clone(), assessment.clone());

        if assessment.level == RiskLevel::Blocked {
            stop_reason = ComparativeBranchStopReason::LocalAutonomyAvoidedRisk;
            break;
        }

        state = record_action_with_policy(&state, &mut log, action, None, &policy)
            .expect("autonomy comparative action should be valid if risk allows it");
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn run_latency_critical_mission_with_config(config: ComparativeRunConfig) -> ComparativeRunResult {
    let manual = run_latency_critical_manual_branch(config.max_steps, config.latency_ticks);
    let autonomy = run_latency_critical_autonomy_branch(config.max_steps);
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

fn run_multi_risk_mission_with_config(config: ComparativeRunConfig) -> ComparativeRunResult {
    let manual = run_multi_risk_manual_branch(config.max_steps);
    let autonomy = run_multi_risk_autonomy_branch(config.max_steps);
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MissionPackKind {
    CapabilityReassignment,
    SequentialRecovery,
    PhaseTransition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NegativeMissionKind {
    TerminalBlocked,
    FailedObjective,
    TimedOut,
}

fn run_mission_pack_with_config(
    config: ComparativeRunConfig,
    kind: MissionPackKind,
) -> ComparativeRunResult {
    let manual = run_mission_pack_baseline_branch(kind);
    let autonomy = match kind {
        MissionPackKind::CapabilityReassignment => {
            run_capability_reassignment_autonomy_branch(config.max_steps)
        }
        MissionPackKind::SequentialRecovery => {
            run_sequential_recovery_autonomy_branch(config.max_steps)
        }
        MissionPackKind::PhaseTransition => run_phase_transition_autonomy_branch(config.max_steps),
    };
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

fn run_negative_mission_with_config(
    config: ComparativeRunConfig,
    kind: NegativeMissionKind,
) -> ComparativeRunResult {
    let manual = run_negative_mission_baseline_branch(kind);
    let autonomy = run_negative_mission_autonomy_branch(config.max_steps, kind);
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

fn run_negative_mission_baseline_branch(kind: NegativeMissionKind) -> ComparativeBranchResult {
    let initial_state = negative_mission_world(kind);
    let objective = negative_mission_objective(kind);
    let mut log = EventLog::new();

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state: initial_state.clone(),
        final_state: initial_state,
        objective,
        log,
        telemetry_updates: 0,
        risk_assessments: 0,
        risk_blocks: 0,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason: ComparativeBranchStopReason::MaxStepsReached,
    })
}

fn run_negative_mission_autonomy_branch(
    max_steps: u32,
    kind: NegativeMissionKind,
) -> ComparativeBranchResult {
    let initial_state = negative_mission_world(kind);
    let objective = negative_mission_objective(kind);
    let goal = negative_mission_goal(kind);
    let policy = mission_pack_policy();
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());

    let result = execute_negative_mission_loop(
        initial_state.clone(),
        max_steps,
        kind,
        &goal,
        &policy,
        &mut log,
    );
    count_mission_loop_outcomes(&result, &mut risk_assessments, &mut risk_blocks);
    let stop_reason = stop_reason_from_negative_loop(&result);

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: result.final_state,
        objective,
        log,
        telemetry_updates: 0,
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn execute_negative_mission_loop(
    initial_state: WorldState,
    max_steps: u32,
    kind: NegativeMissionKind,
    goal: &MissionGoal,
    policy: &ActionPolicy,
    log: &mut EventLog,
) -> MissionExecutionLoopResult {
    execute_mission_loop(
        MissionExecutionLoopInput {
            initial_state,
            max_ticks: negative_loop_ticks(max_steps, kind),
            goal,
            initial_telemetry: TelemetryState::default(),
            telemetry_updates: &[],
            policy,
            task_risk_projections: &[],
            build_workers: move |state, _telemetry| negative_mission_workers(state, kind),
            build_candidates: move |state, _telemetry| negative_mission_candidates(state, kind),
            evaluate_recovery: move |_state,
                                     _mission,
                                     _allocation,
                                     _capability_context,
                                     _dependency_context,
                                     _telemetry| {
                if kind == NegativeMissionKind::FailedObjective {
                    Some(TaskRecoveryDecision {
                        decision: TaskRecoveryDecisionType::ResumeInterruptedWork {
                            assignment_id: FAILED_ASSIGNMENT_ID,
                            worker_id: WorkerId::new(999),
                            progressed_ticks: TaskDuration::new(1),
                        },
                        resume: ResumeEligibility::Eligible,
                        replacement: ReplacementRequirement::NotRequired,
                        reason: TaskRecoveryReason::ResumeEligible,
                    })
                } else {
                    None
                }
            },
        },
        log,
    )
}

fn negative_loop_ticks(max_steps: u32, kind: NegativeMissionKind) -> u32 {
    match kind {
        NegativeMissionKind::TerminalBlocked | NegativeMissionKind::FailedObjective => {
            max_steps.max(1)
        }
        NegativeMissionKind::TimedOut => 1,
    }
}

fn negative_mission_world(kind: NegativeMissionKind) -> WorldState {
    let mut state = mission_pack_world();
    if kind == NegativeMissionKind::FailedObjective {
        state = autonomy_sim::apply_action(
            &state,
            &WorkerAction::StartTask {
                task_id: FAILED_TASK_ID,
                assignment_id: FAILED_ASSIGNMENT_ID,
                worker_id: MISSION_PACK_WORKER_ONE_ID,
                required_duration: TaskDuration::new(3),
            },
        )
        .expect("failed-objective fixture start task is valid");
        state = autonomy_sim::apply_action(
            &state,
            &WorkerAction::InterruptTask {
                assignment_id: FAILED_ASSIGNMENT_ID,
                worker_id: MISSION_PACK_WORKER_ONE_ID,
            },
        )
        .expect("failed-objective fixture interrupt is valid");
    }
    state
}

fn negative_mission_objective(kind: NegativeMissionKind) -> Objective {
    Objective {
        id: negative_mission_objective_id(kind),
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: MISSION_PACK_OBJECTIVE_MINIMUM,
        },
    }
}

fn negative_mission_goal(kind: NegativeMissionKind) -> MissionGoal {
    MissionGoal {
        id: negative_mission_objective_id(kind),
        name: negative_mission_name(kind),
        kind: MissionGoalKind::MaintainStockpile {
            storage_id: MISSION_PACK_STORAGE_ID,
            resource: ResourceKind::Iron,
            target_quantity: MISSION_PACK_OBJECTIVE_MINIMUM,
        },
        safety: MissionSafetyPriority::CautionAllowed,
        continuation: MissionContinuationCondition::WhileFeasible,
        required_worker_role: WorkerRole::Miner,
    }
}

fn negative_mission_objective_id(kind: NegativeMissionKind) -> ObjectiveId {
    match kind {
        NegativeMissionKind::TerminalBlocked => TERMINAL_BLOCKED_OBJECTIVE_ID,
        NegativeMissionKind::FailedObjective => FAILED_OBJECTIVE_ID,
        NegativeMissionKind::TimedOut => TIMED_DEGRADED_OBJECTIVE_ID,
    }
}

fn negative_mission_name(kind: NegativeMissionKind) -> &'static str {
    match kind {
        NegativeMissionKind::TerminalBlocked => TERMINAL_BLOCKED_MISSION_NAME,
        NegativeMissionKind::FailedObjective => FAILED_OBJECTIVE_MISSION_NAME,
        NegativeMissionKind::TimedOut => TIMED_DEGRADED_MISSION_NAME,
    }
}

fn negative_mission_workers(
    state: &WorldState,
    _kind: NegativeMissionKind,
) -> Vec<AllocationWorker> {
    mission_pack_workers(state, MissionPackKind::SequentialRecovery)
}

fn negative_mission_candidates(
    state: &WorldState,
    kind: NegativeMissionKind,
) -> Vec<AllocationCandidateTask> {
    match kind {
        NegativeMissionKind::TerminalBlocked | NegativeMissionKind::FailedObjective => Vec::new(),
        NegativeMissionKind::TimedOut => {
            if state
                .task_executions
                .contains_key(&TIMED_DEGRADED_ASSIGNMENT_ID)
            {
                Vec::new()
            } else {
                vec![mission_pack_mine_candidate(
                    TIMED_DEGRADED_ASSIGNMENT_ID,
                    Task {
                        id: TIMED_DEGRADED_TASK_ID,
                        objective_id: TIMED_DEGRADED_OBJECTIVE_ID,
                        decision_id: None,
                        kind: TaskKind::MineResource {
                            resource: ResourceKind::Iron,
                            quantity: MISSION_PACK_MINE_QUANTITY,
                            node_id: MISSION_PACK_NODE_ONE_ID,
                        },
                    },
                    AllocationTaskPriority::Primary,
                )]
            }
        }
    }
}

fn stop_reason_from_negative_loop(
    result: &MissionExecutionLoopResult,
) -> ComparativeBranchStopReason {
    match result.outcome.status {
        MissionOutcomeStatus::Complete => ComparativeBranchStopReason::ObjectiveSatisfied,
        MissionOutcomeStatus::CompleteDegraded => ComparativeBranchStopReason::ObjectiveSatisfied,
        MissionOutcomeStatus::BlockedTerminal => ComparativeBranchStopReason::TerminalBlocked,
        MissionOutcomeStatus::FailedObjective | MissionOutcomeStatus::FailedSafety => {
            ComparativeBranchStopReason::FailedObjective
        }
        MissionOutcomeStatus::TimedOut => ComparativeBranchStopReason::TimedOut,
        MissionOutcomeStatus::BlockedRecoverable => match result.stop_reason {
            MissionExecutionStopReason::Blocked => ComparativeBranchStopReason::TerminalBlocked,
            MissionExecutionStopReason::Failed => ComparativeBranchStopReason::FailedObjective,
            MissionExecutionStopReason::Complete => ComparativeBranchStopReason::ObjectiveSatisfied,
            MissionExecutionStopReason::MaxTicks => ComparativeBranchStopReason::MaxStepsReached,
        },
    }
}

fn run_mission_pack_baseline_branch(kind: MissionPackKind) -> ComparativeBranchResult {
    let initial_state = mission_pack_world();
    let objective = mission_pack_objective(kind);
    let mut log = EventLog::new();

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_mission_pack_plan(&mut log, initial_state.tick, kind);

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state: initial_state.clone(),
        final_state: initial_state,
        objective,
        log,
        telemetry_updates: 0,
        risk_assessments: 0,
        risk_blocks: 0,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason: ComparativeBranchStopReason::MaxStepsReached,
    })
}

fn run_capability_reassignment_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = mission_pack_world();
    let objective = mission_pack_objective(MissionPackKind::CapabilityReassignment);
    let goal = mission_pack_goal(MissionPackKind::CapabilityReassignment);
    let policy = mission_pack_policy();
    let mut state = initial_state.clone();
    let mut log = EventLog::new();
    let mut telemetry = TelemetryState::default();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_mission_pack_plan(
        &mut log,
        initial_state.tick,
        MissionPackKind::CapabilityReassignment,
    );

    if max_steps >= 1 {
        let mission = mission_pack_mission(&state, &goal, &telemetry);
        let workers = mission_pack_workers(&state, MissionPackKind::CapabilityReassignment);
        let candidates = [mission_pack_mine_candidate(
            CAPABILITY_ASSIGNMENT_ONE_ID,
            mission_pack_mine_task(MissionPackKind::CapabilityReassignment),
            AllocationTaskPriority::Primary,
        )];
        let (capability_context, dependency_context, allocation) =
            allocate_with_contexts(&state, &mission, &workers, &candidates);
        let result = execute_controller_tick(
            &state,
            &mut log,
            ControllerExecutionInput {
                mission: &mission,
                risk: ControllerRiskState::Nominal,
                allocation: &allocation,
                capability_context: &capability_context,
                dependency_context: &dependency_context,
                telemetry: &telemetry,
                policy: &policy,
                task_risk_projections: &mission_pack_task_risk_projections(
                    MissionPackKind::CapabilityReassignment,
                ),
            },
        );
        count_controller_outcomes(&result, &mut risk_assessments, &mut risk_blocks);
        state = result.final_state;
    }

    if max_steps >= 2 {
        telemetry.terrain_stability = TerrainStability::Unsafe;
        let mission = mission_pack_mission(&state, &goal, &telemetry);
        let workers = mission_pack_workers(&state, MissionPackKind::CapabilityReassignment);
        let candidates: [AllocationCandidateTask; 0] = [];
        let (capability_context, dependency_context, allocation) =
            allocate_with_contexts(&state, &mission, &workers, &candidates);
        let result = execute_controller_tick(
            &state,
            &mut log,
            ControllerExecutionInput {
                mission: &mission,
                risk: ControllerRiskState::Unsafe,
                allocation: &allocation,
                capability_context: &capability_context,
                dependency_context: &dependency_context,
                telemetry: &telemetry,
                policy: &policy,
                task_risk_projections: &mission_pack_task_risk_projections(
                    MissionPackKind::CapabilityReassignment,
                ),
            },
        );
        count_controller_outcomes(&result, &mut risk_assessments, &mut risk_blocks);
        state = result.final_state;
    }

    if max_steps >= 3 {
        telemetry.terrain_stability = TerrainStability::Stable;
        let mission = mission_pack_mission(&state, &goal, &telemetry);
        let workers = mission_pack_workers(&state, MissionPackKind::CapabilityReassignment);
        let candidates = [mission_pack_mine_candidate(
            CAPABILITY_ASSIGNMENT_TWO_ID,
            mission_pack_mine_task(MissionPackKind::CapabilityReassignment),
            AllocationTaskPriority::Primary,
        )];
        let (capability_context, dependency_context, allocation) =
            allocate_with_contexts(&state, &mission, &workers, &candidates);
        let recovery = evaluate_task_recovery_with_context(
            &state,
            &mission,
            TaskRecoveryRiskState::Safe,
            &allocation,
            &capability_context,
            &dependency_context,
            CAPABILITY_ASSIGNMENT_ONE_ID,
            TaskRecoveryMode::RestartRequired,
        );
        if let Some(action) = task_recovery_decision_to_action(&recovery) {
            match execute_action_with_risk_projected(
                &state,
                &mut log,
                action.clone(),
                mission_pack_assignment_id_for_action(&action),
                &policy,
                &telemetry,
                mission_pack_task_proxy_action(&action, MissionPackKind::CapabilityReassignment),
            ) {
                Ok(next_state) => {
                    risk_assessments += 1;
                    state = next_state;
                }
                Err(RiskAwareExecutionError::Blocked) => {
                    risk_assessments += 1;
                    risk_blocks += 1;
                    stop_reason = ComparativeBranchStopReason::RiskBlocked;
                }
                Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                    risk_assessments += 1;
                    stop_reason = ComparativeBranchStopReason::VerificationFailed;
                }
            }
        }
    }

    if !matches!(
        stop_reason,
        ComparativeBranchStopReason::RiskBlocked | ComparativeBranchStopReason::VerificationFailed
    ) {
        let assignment = Assignment {
            id: CAPABILITY_ASSIGNMENT_TWO_ID,
            task_id: CAPABILITY_TASK_ONE_ID,
            worker_id: MISSION_PACK_WORKER_THREE_ID,
        };
        state = progress_active_task_and_deposit(
            state,
            &mut log,
            &policy,
            &telemetry,
            &mut risk_assessments,
            &mut risk_blocks,
            &mut stop_reason,
            &mission_pack_mine_task(MissionPackKind::CapabilityReassignment),
            &assignment,
            mission_pack_deposit_task(MissionPackKind::CapabilityReassignment),
            mission_pack_deposit_assignment(MissionPackKind::CapabilityReassignment),
        );
    }

    if objective_satisfied(&state, &objective, MISSION_PACK_STORAGE_ID) {
        stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: 0,
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn run_sequential_recovery_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    run_sequential_recovery_loop_autonomy_branch(max_steps)
}

fn run_phase_transition_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    run_phase_transition_loop_autonomy_branch(max_steps)
}

fn run_sequential_recovery_loop_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = mission_pack_world();
    let objective = mission_pack_objective(MissionPackKind::SequentialRecovery);
    let goal = mission_pack_goal(MissionPackKind::SequentialRecovery);
    let policy = mission_pack_policy();
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_mission_pack_plan(
        &mut log,
        initial_state.tick,
        MissionPackKind::SequentialRecovery,
    );

    let loop_result = execute_sequential_recovery_mission_loop(
        initial_state.clone(),
        max_steps,
        &goal,
        &policy,
        &mut log,
    );
    count_mission_loop_outcomes(&loop_result, &mut risk_assessments, &mut risk_blocks);

    let mut state = loop_result.final_state;
    let telemetry = loop_result.final_telemetry;
    match loop_result.stop_reason {
        MissionExecutionStopReason::Complete => {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
        }
        MissionExecutionStopReason::Blocked => {
            stop_reason = if risk_blocks > 0 {
                ComparativeBranchStopReason::RiskBlocked
            } else {
                ComparativeBranchStopReason::MaxStepsReached
            };
        }
        MissionExecutionStopReason::Failed => {
            stop_reason = ComparativeBranchStopReason::VerificationFailed;
        }
        MissionExecutionStopReason::MaxTicks => {}
    }

    if !matches!(
        stop_reason,
        ComparativeBranchStopReason::RiskBlocked | ComparativeBranchStopReason::VerificationFailed
    ) {
        let assignment = Assignment {
            id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
            task_id: SEQUENTIAL_TASK_ONE_ID,
            worker_id: MISSION_PACK_WORKER_ONE_ID,
        };
        state = progress_active_task_and_deposit(
            state,
            &mut log,
            &policy,
            &telemetry,
            &mut risk_assessments,
            &mut risk_blocks,
            &mut stop_reason,
            &mission_pack_mine_task(MissionPackKind::SequentialRecovery),
            &assignment,
            mission_pack_deposit_task(MissionPackKind::SequentialRecovery),
            mission_pack_deposit_assignment(MissionPackKind::SequentialRecovery),
        );
    }

    if objective_satisfied(&state, &objective, MISSION_PACK_STORAGE_ID) {
        stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: sequential_recovery_loop_telemetry_updates().len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn run_phase_transition_loop_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = mission_pack_world();
    let objective = mission_pack_objective(MissionPackKind::PhaseTransition);
    let goal = mission_pack_goal(MissionPackKind::PhaseTransition);
    let policy = mission_pack_policy();
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_mission_pack_plan(
        &mut log,
        initial_state.tick,
        MissionPackKind::PhaseTransition,
    );

    let loop_result = execute_phase_transition_mission_loop(
        initial_state.clone(),
        max_steps,
        &goal,
        &policy,
        &mut log,
    );
    count_mission_loop_outcomes(&loop_result, &mut risk_assessments, &mut risk_blocks);

    let mut state = loop_result.final_state;
    let telemetry = loop_result.final_telemetry;
    match loop_result.stop_reason {
        MissionExecutionStopReason::Complete => {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
        }
        MissionExecutionStopReason::Blocked => {
            stop_reason = if risk_blocks > 0 {
                ComparativeBranchStopReason::RiskBlocked
            } else {
                ComparativeBranchStopReason::MaxStepsReached
            };
        }
        MissionExecutionStopReason::Failed => {
            stop_reason = ComparativeBranchStopReason::VerificationFailed;
        }
        MissionExecutionStopReason::MaxTicks => {}
    }

    if !matches!(
        stop_reason,
        ComparativeBranchStopReason::RiskBlocked | ComparativeBranchStopReason::VerificationFailed
    ) {
        let assignment = Assignment {
            id: PHASE_ASSIGNMENT_ONE_ID,
            task_id: PHASE_TASK_ONE_ID,
            worker_id: MISSION_PACK_WORKER_ONE_ID,
        };
        state = progress_active_task_and_deposit(
            state,
            &mut log,
            &policy,
            &telemetry,
            &mut risk_assessments,
            &mut risk_blocks,
            &mut stop_reason,
            &mission_pack_mine_task(MissionPackKind::PhaseTransition),
            &assignment,
            mission_pack_deposit_task(MissionPackKind::PhaseTransition),
            mission_pack_deposit_assignment(MissionPackKind::PhaseTransition),
        );
    }

    if objective_satisfied(&state, &objective, MISSION_PACK_STORAGE_ID) {
        stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: phase_transition_loop_telemetry_updates().len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn execute_phase_transition_mission_loop(
    initial_state: WorldState,
    max_steps: u32,
    goal: &MissionGoal,
    policy: &ActionPolicy,
    log: &mut EventLog,
) -> MissionExecutionLoopResult {
    let telemetry_updates = phase_transition_loop_telemetry_updates();
    let task_risk_projections =
        mission_pack_task_risk_projections(MissionPackKind::PhaseTransition);
    let plan_templates = phase_transition_plan_templates();

    execute_mission_loop(
        MissionExecutionLoopInput {
            initial_state,
            max_ticks: max_steps.min(5),
            goal,
            initial_telemetry: TelemetryState::default(),
            telemetry_updates: &telemetry_updates,
            policy,
            task_risk_projections: &task_risk_projections,
            build_workers: |state, _telemetry| {
                mission_pack_workers(state, MissionPackKind::PhaseTransition)
            },
            build_candidates: move |state, telemetry| {
                phase_transition_template_candidates(state, goal, telemetry, &plan_templates)
            },
            evaluate_recovery: |state,
                                mission,
                                allocation,
                                capability_context,
                                dependency_context,
                                telemetry| {
                if telemetry.terrain_stability != TerrainStability::Stable
                    || !state
                        .task_executions
                        .get(&PHASE_ASSIGNMENT_ONE_ID)
                        .is_some_and(|execution| {
                            execution.status == TaskExecutionStatus::Interrupted
                        })
                {
                    return None;
                }

                Some(evaluate_task_recovery_with_context(
                    state,
                    mission,
                    TaskRecoveryRiskState::Safe,
                    allocation,
                    capability_context,
                    dependency_context,
                    PHASE_ASSIGNMENT_ONE_ID,
                    TaskRecoveryMode::PreserveProgress,
                ))
            },
        },
        log,
    )
}

fn execute_sequential_recovery_mission_loop(
    initial_state: WorldState,
    max_steps: u32,
    goal: &MissionGoal,
    policy: &ActionPolicy,
    log: &mut EventLog,
) -> MissionExecutionLoopResult {
    let telemetry_updates = sequential_recovery_loop_telemetry_updates();
    let task_risk_projections =
        mission_pack_task_risk_projections(MissionPackKind::SequentialRecovery);
    let plan_templates = sequential_recovery_plan_templates();

    execute_mission_loop(
        MissionExecutionLoopInput {
            initial_state,
            max_ticks: max_steps.min(5),
            goal,
            initial_telemetry: TelemetryState::default(),
            telemetry_updates: &telemetry_updates,
            policy,
            task_risk_projections: &task_risk_projections,
            build_workers: |state, _telemetry| {
                mission_pack_workers(state, MissionPackKind::SequentialRecovery)
            },
            build_candidates: move |state, telemetry| {
                sequential_recovery_template_candidates(state, goal, telemetry, &plan_templates)
            },
            evaluate_recovery: |state,
                                mission,
                                allocation,
                                capability_context,
                                dependency_context,
                                telemetry| {
                if telemetry.terrain_stability != TerrainStability::Stable
                    || !state
                        .task_executions
                        .get(&SEQUENTIAL_ASSIGNMENT_ONE_ID)
                        .is_some_and(|execution| {
                            execution.status == TaskExecutionStatus::Interrupted
                        })
                {
                    return None;
                }

                Some(evaluate_task_recovery_with_context(
                    state,
                    mission,
                    TaskRecoveryRiskState::Safe,
                    allocation,
                    capability_context,
                    dependency_context,
                    SEQUENTIAL_ASSIGNMENT_ONE_ID,
                    TaskRecoveryMode::PreserveProgress,
                ))
            },
        },
        log,
    )
}

fn sequential_recovery_template_candidates(
    state: &WorldState,
    goal: &MissionGoal,
    telemetry: &TelemetryState,
    templates: &[PlanTemplate],
) -> Vec<AllocationCandidateTask> {
    if state
        .task_executions
        .contains_key(&SEQUENTIAL_ASSIGNMENT_ONE_ID)
    {
        Vec::new()
    } else {
        let mission = mission_pack_mission(state, goal, telemetry);
        let workers = mission_pack_workers(state, MissionPackKind::SequentialRecovery);
        let selection = select_plan_templates(state, &mission, &workers, templates);
        selected_template_candidates(&selection)
    }
}

fn sequential_recovery_plan_templates() -> Vec<PlanTemplate> {
    vec![PlanTemplate {
        id: PlanTemplateId::new(752),
        kind: PlanTemplateKind::MineThenTransport,
        priority: 0,
        candidates: vec![mission_pack_mine_candidate(
            SEQUENTIAL_ASSIGNMENT_ONE_ID,
            mission_pack_mine_task(MissionPackKind::SequentialRecovery),
            AllocationTaskPriority::Primary,
        )],
    }]
}

fn sequential_recovery_loop_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(2),
            value: TerrainStability::Unsafe,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(3),
            value: TerrainStability::Stable,
        },
    ]
}

fn phase_transition_template_candidates(
    state: &WorldState,
    goal: &MissionGoal,
    telemetry: &TelemetryState,
    templates: &[PlanTemplate],
) -> Vec<AllocationCandidateTask> {
    if state.task_executions.contains_key(&PHASE_ASSIGNMENT_ONE_ID) {
        Vec::new()
    } else {
        let mission = mission_pack_mission(state, goal, telemetry);
        let workers = mission_pack_workers(state, MissionPackKind::PhaseTransition);
        let selection = select_plan_templates(state, &mission, &workers, templates);
        selected_template_candidates(&selection)
    }
}

fn phase_transition_plan_templates() -> Vec<PlanTemplate> {
    vec![PlanTemplate {
        id: PlanTemplateId::new(751),
        kind: PlanTemplateKind::MineThenTransport,
        priority: 0,
        candidates: vec![mission_pack_mine_candidate(
            PHASE_ASSIGNMENT_ONE_ID,
            mission_pack_mine_task(MissionPackKind::PhaseTransition),
            AllocationTaskPriority::Primary,
        )],
    }]
}

fn phase_transition_loop_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(2),
            value: TerrainStability::Unsafe,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(3),
            value: TerrainStability::Stable,
        },
    ]
}

fn count_mission_loop_outcomes(
    result: &MissionExecutionLoopResult,
    risk_assessments: &mut usize,
    risk_blocks: &mut usize,
) {
    for tick in &result.ticks {
        if let Some(outcome) = &tick.recovery_outcome {
            if outcome.risk_assessment.is_some() {
                *risk_assessments += 1;
            }
            if outcome.status == MissionRecoveryExecutionStatus::RiskBlocked {
                *risk_blocks += 1;
            }
        }
        *risk_assessments += tick
            .controller_outcomes
            .iter()
            .filter(|outcome| outcome.risk_assessment.is_some())
            .count();
        *risk_blocks += tick
            .controller_outcomes
            .iter()
            .filter(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
            .count();
    }
}

#[allow(clippy::too_many_arguments)]
fn progress_active_task_and_deposit(
    mut state: WorldState,
    log: &mut EventLog,
    policy: &ActionPolicy,
    telemetry: &TelemetryState,
    risk_assessments: &mut usize,
    risk_blocks: &mut usize,
    stop_reason: &mut ComparativeBranchStopReason,
    mine_task: &Task,
    mine_assignment: &Assignment,
    deposit_task: Task,
    deposit_assignment: Assignment,
) -> WorldState {
    for _ in 0..3 {
        if state
            .task_executions
            .get(&mine_assignment.id)
            .is_some_and(|execution| execution.status == TaskExecutionStatus::Completed)
        {
            break;
        }

        let mission = evaluate_mission_goal(
            &state,
            &MissionGoal {
                id: mine_task.objective_id,
                name: "mission-pack-progress",
                kind: MissionGoalKind::MaintainStockpile {
                    storage_id: MISSION_PACK_STORAGE_ID,
                    resource: ResourceKind::Iron,
                    target_quantity: MISSION_PACK_OBJECTIVE_MINIMUM,
                },
                safety: MissionSafetyPriority::CautionAllowed,
                continuation: MissionContinuationCondition::WhileFeasible,
                required_worker_role: WorkerRole::Miner,
            },
            mission_risk_from_telemetry(telemetry),
            MissionExecutionDisposition::Clear,
        );
        let result = execute_controller_tick(
            &state,
            log,
            ControllerExecutionInput {
                mission: &mission,
                risk: controller_risk_from_telemetry(telemetry),
                allocation: &empty_allocation(),
                capability_context: &CapabilityContext::default(),
                dependency_context: &DependencyContext::default(),
                telemetry,
                policy,
                task_risk_projections: &[TaskRiskProjection {
                    assignment_id: mine_assignment.id,
                    projected_action: task_risk_proxy_action(mine_assignment.worker_id, mine_task),
                }],
            },
        );
        count_controller_outcomes(&result, risk_assessments, risk_blocks);
        state = result.final_state;
    }

    if *stop_reason == ComparativeBranchStopReason::RiskBlocked
        || *stop_reason == ComparativeBranchStopReason::VerificationFailed
    {
        return state;
    }

    for (task, assignment) in [
        (mine_task.clone(), mine_assignment.clone()),
        (deposit_task, deposit_assignment),
    ] {
        let Some((assignment_id, action)) =
            schedule_action_for_assignment(&state, log, &task, &assignment)
        else {
            continue;
        };
        match execute_action_with_risk_projected(
            &state,
            log,
            action,
            Some(assignment_id),
            policy,
            telemetry,
            None,
        ) {
            Ok(next_state) => {
                *risk_assessments += 1;
                state = next_state;
            }
            Err(RiskAwareExecutionError::Blocked) => {
                *risk_assessments += 1;
                *risk_blocks += 1;
                *stop_reason = ComparativeBranchStopReason::RiskBlocked;
                break;
            }
            Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                *risk_assessments += 1;
                *stop_reason = ComparativeBranchStopReason::VerificationFailed;
                break;
            }
        }
    }

    state
}

fn count_controller_outcomes(
    result: &ControllerExecutionResult,
    risk_assessments: &mut usize,
    risk_blocks: &mut usize,
) {
    *risk_assessments += result
        .outcomes
        .iter()
        .filter(|outcome| outcome.risk_assessment.is_some())
        .count();
    *risk_blocks += result
        .outcomes
        .iter()
        .filter(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
        .count();
}

fn empty_allocation() -> AllocationResult {
    AllocationResult {
        allocations: Vec::new(),
        skipped: Vec::new(),
    }
}

fn allocate_with_contexts(
    state: &WorldState,
    mission: &autonomy_sim::MissionEvaluation,
    workers: &[AllocationWorker],
    candidates: &[AllocationCandidateTask],
) -> (CapabilityContext, DependencyContext, AllocationResult) {
    let capability_context =
        CapabilityContext::from_world_allocation_inputs(state, workers, candidates);
    let dependency_context = DependencyContext::from_candidate_tasks(candidates);
    let allocation = allocate_resources_with_context(
        state,
        mission,
        workers,
        candidates,
        &capability_context,
        &dependency_context,
    );
    (capability_context, dependency_context, allocation)
}

fn mission_pack_world() -> WorldState {
    let mut state = build_multi_worker_mining_world();
    state.workers.insert(
        MISSION_PACK_WORKER_THREE_ID,
        Worker {
            id: MISSION_PACK_WORKER_THREE_ID,
            role: WorkerRole::Miner,
            position: Position::new(1, 0),
            battery: Quantity::new(10),
            carried: None,
            status: WorkerStatus::Active,
        },
    );
    state.resource_nodes.insert(
        MISSION_PACK_NODE_THREE_ID,
        ResourceNode {
            id: MISSION_PACK_NODE_THREE_ID,
            kind: ResourceKind::Iron,
            position: Position::new(2, 0),
            remaining: Quantity::new(50),
        },
    );
    state
}

fn mission_pack_objective(kind: MissionPackKind) -> Objective {
    Objective {
        id: mission_pack_objective_id(kind),
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: MISSION_PACK_OBJECTIVE_MINIMUM,
        },
    }
}

fn mission_pack_goal(kind: MissionPackKind) -> MissionGoal {
    MissionGoal {
        id: mission_pack_objective_id(kind),
        name: mission_pack_name(kind),
        kind: MissionGoalKind::MaintainStockpile {
            storage_id: MISSION_PACK_STORAGE_ID,
            resource: ResourceKind::Iron,
            target_quantity: MISSION_PACK_OBJECTIVE_MINIMUM,
        },
        safety: MissionSafetyPriority::CautionAllowed,
        continuation: MissionContinuationCondition::WhileFeasible,
        required_worker_role: WorkerRole::Miner,
    }
}

fn mission_pack_mission(
    state: &WorldState,
    goal: &MissionGoal,
    telemetry: &TelemetryState,
) -> autonomy_sim::MissionEvaluation {
    evaluate_mission_goal(
        state,
        goal,
        mission_risk_from_telemetry(telemetry),
        MissionExecutionDisposition::Clear,
    )
}

fn mission_pack_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ZERO),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MISSION_PACK_MINE_QUANTITY),
    }
}

fn mission_pack_workers(state: &WorldState, kind: MissionPackKind) -> Vec<AllocationWorker> {
    let interrupted_workers = state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::Interrupted)
        .map(|execution| execution.worker_id)
        .collect::<Vec<_>>();

    state
        .workers
        .values()
        .map(|worker| AllocationWorker {
            worker_id: worker.id,
            role: worker.role,
            status: if worker.status != WorkerStatus::Active
                || (kind == MissionPackKind::CapabilityReassignment
                    && interrupted_workers.contains(&worker.id))
            {
                AllocationWorkerStatus::Blocked
            } else {
                AllocationWorkerStatus::Available
            },
            capabilities: mission_pack_worker_capabilities(kind, worker.id),
        })
        .collect()
}

fn mission_pack_worker_capabilities(
    kind: MissionPackKind,
    worker_id: WorkerId,
) -> Vec<WorkerCapability> {
    match (kind, worker_id) {
        (MissionPackKind::CapabilityReassignment, MISSION_PACK_WORKER_TWO_ID) => {
            vec![WorkerCapability::Transport]
        }
        (MissionPackKind::CapabilityReassignment, _) => vec![WorkerCapability::Mine],
        (_, _) => vec![WorkerCapability::Mine],
    }
}

fn mission_pack_mine_candidate(
    assignment_id: AssignmentId,
    task: Task,
    priority: AllocationTaskPriority,
) -> AllocationCandidateTask {
    AllocationCandidateTask {
        assignment_id,
        task,
        required_worker_role: WorkerRole::Miner,
        requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
        dependencies: vec![],
        priority,
        blocked: false,
        unsafe_to_allocate: false,
    }
}

fn record_mission_pack_plan(log: &mut EventLog, tick: Tick, kind: MissionPackKind) {
    let mine_decision = mission_pack_mine_decision(kind);
    let deposit_decision = mission_pack_deposit_decision(kind);
    record_decision_emitted(log, tick, mine_decision);
    record_decision_emitted(log, tick, deposit_decision);
    record_task_created(log, tick, mission_pack_mine_task(kind));
    record_task_created(log, tick, mission_pack_deposit_task(kind));
    record_task_assigned(log, tick, mission_pack_primary_assignment(kind));
    if kind == MissionPackKind::CapabilityReassignment {
        record_task_assigned(
            log,
            tick,
            Assignment {
                id: CAPABILITY_ASSIGNMENT_TWO_ID,
                task_id: CAPABILITY_TASK_ONE_ID,
                worker_id: MISSION_PACK_WORKER_THREE_ID,
            },
        );
    }
    record_task_assigned(log, tick, mission_pack_deposit_assignment(kind));
}

fn mission_pack_task_risk_projections(kind: MissionPackKind) -> Vec<TaskRiskProjection> {
    let mine_task = mission_pack_mine_task(kind);
    let mut projections = vec![TaskRiskProjection {
        assignment_id: mission_pack_primary_assignment_id(kind),
        projected_action: task_risk_proxy_action(MISSION_PACK_WORKER_ONE_ID, &mine_task),
    }];

    if kind == MissionPackKind::CapabilityReassignment {
        projections.push(TaskRiskProjection {
            assignment_id: CAPABILITY_ASSIGNMENT_TWO_ID,
            projected_action: task_risk_proxy_action(MISSION_PACK_WORKER_THREE_ID, &mine_task),
        });
    }

    projections
}

fn mission_pack_task_proxy_action(
    action: &WorkerAction,
    kind: MissionPackKind,
) -> Option<WorkerAction> {
    match action {
        WorkerAction::StartTask {
            assignment_id,
            worker_id,
            ..
        }
        | WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        }
        | WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        } => mission_pack_task_for_assignment(*assignment_id, kind)
            .map(|task| task_risk_proxy_action(*worker_id, &task)),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. }
        | WorkerAction::InterruptTask { .. }
        | WorkerAction::AbortTask { .. } => None,
    }
}

fn mission_pack_assignment_id_for_action(action: &WorkerAction) -> Option<AssignmentId> {
    match action {
        WorkerAction::StartTask { assignment_id, .. }
        | WorkerAction::ProgressTask { assignment_id, .. }
        | WorkerAction::ResumeTask { assignment_id, .. }
        | WorkerAction::InterruptTask { assignment_id, .. }
        | WorkerAction::AbortTask { assignment_id, .. } => Some(*assignment_id),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. } => None,
    }
}

#[cfg(test)]
fn mission_pack_phase_sequence() -> Vec<autonomy_sim::MissionPhase> {
    let initial_state = mission_pack_world();
    let goal = mission_pack_goal(MissionPackKind::PhaseTransition);
    let policy = mission_pack_policy();
    let mut log = EventLog::new();
    let mut phases = Vec::new();

    let result = execute_phase_transition_mission_loop(initial_state, 10, &goal, &policy, &mut log);
    for tick in result.ticks {
        if !phases.contains(&tick.phase) {
            phases.push(tick.phase);
        }
    }

    phases.push(autonomy_sim::MissionPhase::Complete);
    phases
}

fn mission_pack_task_for_assignment(
    assignment_id: AssignmentId,
    kind: MissionPackKind,
) -> Option<Task> {
    match (kind, assignment_id) {
        (MissionPackKind::CapabilityReassignment, CAPABILITY_ASSIGNMENT_ONE_ID)
        | (MissionPackKind::CapabilityReassignment, CAPABILITY_ASSIGNMENT_TWO_ID) => {
            Some(mission_pack_mine_task(kind))
        }
        (MissionPackKind::CapabilityReassignment, CAPABILITY_ASSIGNMENT_DEPOSIT_ID)
        | (MissionPackKind::SequentialRecovery, SEQUENTIAL_ASSIGNMENT_DEPOSIT_ID)
        | (MissionPackKind::PhaseTransition, PHASE_ASSIGNMENT_DEPOSIT_ID) => {
            Some(mission_pack_deposit_task(kind))
        }
        (MissionPackKind::SequentialRecovery, SEQUENTIAL_ASSIGNMENT_ONE_ID)
        | (MissionPackKind::PhaseTransition, PHASE_ASSIGNMENT_ONE_ID) => {
            Some(mission_pack_mine_task(kind))
        }
        _ => None,
    }
}

fn mission_pack_name(kind: MissionPackKind) -> &'static str {
    match kind {
        MissionPackKind::CapabilityReassignment => CAPABILITY_REASSIGNMENT_MISSION_NAME,
        MissionPackKind::SequentialRecovery => SEQUENTIAL_RECOVERY_MISSION_NAME,
        MissionPackKind::PhaseTransition => PHASE_TRANSITION_MISSION_NAME,
    }
}

fn mission_pack_objective_id(kind: MissionPackKind) -> ObjectiveId {
    match kind {
        MissionPackKind::CapabilityReassignment => CAPABILITY_OBJECTIVE_ID,
        MissionPackKind::SequentialRecovery => SEQUENTIAL_OBJECTIVE_ID,
        MissionPackKind::PhaseTransition => PHASE_OBJECTIVE_ID,
    }
}

fn mission_pack_primary_assignment_id(kind: MissionPackKind) -> AssignmentId {
    match kind {
        MissionPackKind::CapabilityReassignment => CAPABILITY_ASSIGNMENT_ONE_ID,
        MissionPackKind::SequentialRecovery => SEQUENTIAL_ASSIGNMENT_ONE_ID,
        MissionPackKind::PhaseTransition => PHASE_ASSIGNMENT_ONE_ID,
    }
}

fn mission_pack_mine_decision(kind: MissionPackKind) -> Decision {
    Decision {
        id: match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_DECISION_ONE_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_DECISION_ONE_ID,
            MissionPackKind::PhaseTransition => PHASE_DECISION_ONE_ID,
        },
        objective_id: mission_pack_objective_id(kind),
        kind: DecisionKind::CreateTask {
            task_id: mission_pack_mine_task(kind).id,
        },
    }
}

fn mission_pack_deposit_decision(kind: MissionPackKind) -> Decision {
    Decision {
        id: match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_DECISION_THREE_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_DECISION_TWO_ID,
            MissionPackKind::PhaseTransition => PHASE_DECISION_TWO_ID,
        },
        objective_id: mission_pack_objective_id(kind),
        kind: DecisionKind::CreateTask {
            task_id: mission_pack_deposit_task(kind).id,
        },
    }
}

fn mission_pack_mine_task(kind: MissionPackKind) -> Task {
    Task {
        id: match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_TASK_ONE_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_TASK_ONE_ID,
            MissionPackKind::PhaseTransition => PHASE_TASK_ONE_ID,
        },
        objective_id: mission_pack_objective_id(kind),
        decision_id: Some(match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_DECISION_ONE_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_DECISION_ONE_ID,
            MissionPackKind::PhaseTransition => PHASE_DECISION_ONE_ID,
        }),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: MISSION_PACK_MINE_QUANTITY,
            node_id: match kind {
                MissionPackKind::CapabilityReassignment => MISSION_PACK_NODE_THREE_ID,
                MissionPackKind::SequentialRecovery => MISSION_PACK_NODE_ONE_ID,
                MissionPackKind::PhaseTransition => MISSION_PACK_NODE_ONE_ID,
            },
        },
    }
}

fn mission_pack_deposit_task(kind: MissionPackKind) -> Task {
    Task {
        id: match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_TASK_DEPOSIT_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_TASK_DEPOSIT_ID,
            MissionPackKind::PhaseTransition => PHASE_TASK_DEPOSIT_ID,
        },
        objective_id: mission_pack_objective_id(kind),
        decision_id: Some(match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_DECISION_THREE_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_DECISION_TWO_ID,
            MissionPackKind::PhaseTransition => PHASE_DECISION_TWO_ID,
        }),
        kind: TaskKind::DepositResource {
            storage_id: MISSION_PACK_STORAGE_ID,
        },
    }
}

fn mission_pack_primary_assignment(kind: MissionPackKind) -> Assignment {
    Assignment {
        id: mission_pack_primary_assignment_id(kind),
        task_id: mission_pack_mine_task(kind).id,
        worker_id: MISSION_PACK_WORKER_ONE_ID,
    }
}

fn mission_pack_deposit_assignment(kind: MissionPackKind) -> Assignment {
    Assignment {
        id: match kind {
            MissionPackKind::CapabilityReassignment => CAPABILITY_ASSIGNMENT_DEPOSIT_ID,
            MissionPackKind::SequentialRecovery => SEQUENTIAL_ASSIGNMENT_DEPOSIT_ID,
            MissionPackKind::PhaseTransition => PHASE_ASSIGNMENT_DEPOSIT_ID,
        },
        task_id: mission_pack_deposit_task(kind).id,
        worker_id: match kind {
            MissionPackKind::CapabilityReassignment => MISSION_PACK_WORKER_THREE_ID,
            MissionPackKind::SequentialRecovery | MissionPackKind::PhaseTransition => {
                MISSION_PACK_WORKER_ONE_ID
            }
        },
    }
}

fn run_latency_critical_manual_branch(
    max_steps: u32,
    latency_ticks: u64,
) -> ComparativeBranchResult {
    let initial_state = build_multi_worker_mining_world();
    let objective = latency_critical_objective();
    let policy = latency_critical_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = latency_critical_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut queue = DelayedCommandQueue::new();
    let mut commands_submitted = 0usize;
    let mut commands_applied = 0usize;
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut mitigation_submitted = false;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_latency_critical_initial_plan(&mut log, initial_state.tick);

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, LATENCY_CRITICAL_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        if !mitigation_submitted && telemetry.terrain_stability == TerrainStability::Unsafe {
            mitigation_submitted = true;
            for command in latency_critical_manual_commands() {
                let id = queue.submit(
                    state.tick,
                    latency_ticks,
                    CommandSource::ScriptedOperator,
                    command.clone(),
                );
                commands_submitted += 1;
                record_command_submitted(
                    &mut log,
                    state.tick,
                    DelayedCommand {
                        id,
                        submitted_at_tick: state.tick,
                        eligible_at_tick: Tick::new(
                            state
                                .tick
                                .value()
                                .checked_add(latency_ticks)
                                .expect("latency-critical eligible tick overflow"),
                        ),
                        source: CommandSource::ScriptedOperator,
                        command,
                    },
                );
            }
        }

        let eligible = queue.eligible_at_or_before(state.tick);
        if let Some(command) = eligible.into_iter().next() {
            record_command_applied(&mut log, state.tick, command.clone());
            queue.mark_applied(command.id);
            commands_applied += 1;

            match command.command {
                OperatorCommand::Action(action) => {
                    match execute_action_with_risk(
                        &state,
                        &mut log,
                        action.clone(),
                        latency_critical_assignment_id_for_action(&action),
                        &policy,
                        &telemetry,
                    ) {
                        Ok(next_state) => {
                            risk_assessments += 1;
                            state = next_state;
                            continue;
                        }
                        Err(RiskAwareExecutionError::Blocked) => {
                            risk_assessments += 1;
                            risk_blocks += 1;
                            stop_reason = ComparativeBranchStopReason::RiskBlocked;
                            break;
                        }
                        Err(RiskAwareExecutionError::Policy) => {
                            risk_assessments += 1;
                            stop_reason = ComparativeBranchStopReason::VerificationFailed;
                            break;
                        }
                        Err(RiskAwareExecutionError::Reducer) => {
                            risk_assessments += 1;
                            stop_reason = ComparativeBranchStopReason::VerificationFailed;
                            break;
                        }
                    }
                }
                OperatorCommand::Stop => break,
            }
        }

        let action = latency_critical_manual_fallback_action(&state);
        match execute_action_with_risk(
            &state,
            &mut log,
            action.clone(),
            latency_critical_assignment_id_for_action(&action),
            &policy,
            &telemetry,
        ) {
            Ok(next_state) => {
                risk_assessments += 1;
                state = next_state;
            }
            Err(RiskAwareExecutionError::Blocked) => {
                risk_assessments += 1;
                risk_blocks += 1;
                stop_reason = ComparativeBranchStopReason::RiskBlocked;
                break;
            }
            Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                risk_assessments += 1;
                stop_reason = ComparativeBranchStopReason::VerificationFailed;
                break;
            }
        }
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted,
        commands_applied,
        stop_reason,
    })
}

fn run_latency_critical_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = build_multi_worker_mining_world();
    let objective = latency_critical_objective();
    let goal = latency_critical_goal();
    let policy = latency_critical_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = latency_critical_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;
    let mut previous_risk = controller_risk_from_telemetry(&telemetry);
    let mut task_two_resource_mined = false;
    let mut deposit_plan_recorded = false;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_latency_critical_initial_plan(&mut log, initial_state.tick);

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, LATENCY_CRITICAL_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        if latency_critical_task_execution_completed(&state, LATENCY_CRITICAL_ASSIGNMENT_TWO_ID)
            && !task_two_resource_mined
        {
            if let Some((assignment_id, action)) = schedule_action_for_assignment(
                &state,
                &mut log,
                &latency_critical_task_two(),
                &latency_critical_assignment_two(),
            ) {
                match execute_action_with_risk(
                    &state,
                    &mut log,
                    action,
                    Some(assignment_id),
                    &policy,
                    &telemetry,
                ) {
                    Ok(next_state) => {
                        risk_assessments += 1;
                        task_two_resource_mined = true;
                        state = next_state;
                        continue;
                    }
                    Err(RiskAwareExecutionError::Blocked) => {
                        risk_assessments += 1;
                        risk_blocks += 1;
                        stop_reason = ComparativeBranchStopReason::RiskBlocked;
                        break;
                    }
                    Err(RiskAwareExecutionError::Policy)
                    | Err(RiskAwareExecutionError::Reducer) => {
                        risk_assessments += 1;
                        stop_reason = ComparativeBranchStopReason::VerificationFailed;
                        break;
                    }
                }
            }
        }

        if task_two_resource_mined
            && state
                .workers
                .get(&LATENCY_CRITICAL_WORKER_TWO_ID)
                .and_then(|worker| worker.carried.as_ref())
                .is_some()
        {
            if !deposit_plan_recorded {
                deposit_plan_recorded = true;
                record_decision_emitted(&mut log, state.tick, latency_critical_decision_three());
                record_task_created(&mut log, state.tick, latency_critical_task_three());
                record_task_assigned(&mut log, state.tick, latency_critical_assignment_three());
            }

            if let Some((assignment_id, action)) = schedule_action_for_assignment(
                &state,
                &mut log,
                &latency_critical_task_three(),
                &latency_critical_assignment_three(),
            ) {
                match execute_action_with_risk(
                    &state,
                    &mut log,
                    action,
                    Some(assignment_id),
                    &policy,
                    &telemetry,
                ) {
                    Ok(next_state) => {
                        risk_assessments += 1;
                        state = next_state;
                        continue;
                    }
                    Err(RiskAwareExecutionError::Blocked) => {
                        risk_assessments += 1;
                        risk_blocks += 1;
                        stop_reason = ComparativeBranchStopReason::RiskBlocked;
                        break;
                    }
                    Err(RiskAwareExecutionError::Policy)
                    | Err(RiskAwareExecutionError::Reducer) => {
                        risk_assessments += 1;
                        stop_reason = ComparativeBranchStopReason::VerificationFailed;
                        break;
                    }
                }
            }
        }

        let current_risk = controller_risk_from_telemetry(&telemetry);
        let mission = evaluate_mission_goal(
            &state,
            &goal,
            mission_risk_from_telemetry(&telemetry),
            MissionExecutionDisposition::Clear,
        );
        let workers = latency_critical_workers(&state);
        let candidates = latency_critical_candidates(&state);
        let (capability_context, dependency_context, allocation) =
            allocate_with_contexts(&state, &mission, &workers, &candidates);
        let replanning = replan_for_risk_shift_with_context(
            &state,
            &mission,
            &allocation,
            &capability_context,
            &dependency_context,
            RiskReplanningInput {
                current_tick: state.tick,
                previous_risk,
                current_risk,
            },
        );
        previous_risk = current_risk;

        let Some(action) = replanning
            .decisions
            .iter()
            .find_map(control_decision_to_action)
        else {
            if matches!(mission.status, MissionGoalStatus::Unsafe)
                && state.task_executions.is_empty()
            {
                stop_reason = ComparativeBranchStopReason::LocalAutonomyAvoidedRisk;
                break;
            }
            continue;
        };

        let assignment_id = latency_critical_assignment_id_for_action(&action);
        match execute_action_with_risk(&state, &mut log, action, assignment_id, &policy, &telemetry)
        {
            Ok(next_state) => {
                risk_assessments += 1;
                state = next_state;
            }
            Err(RiskAwareExecutionError::Blocked) => {
                risk_assessments += 1;
                risk_blocks += 1;
                stop_reason = ComparativeBranchStopReason::RiskBlocked;
                break;
            }
            Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                risk_assessments += 1;
                stop_reason = ComparativeBranchStopReason::VerificationFailed;
                break;
            }
        }
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn run_multi_risk_manual_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = build_multi_worker_mining_world();
    let objective = multi_risk_objective();
    let policy = multi_risk_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = multi_risk_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_multi_risk_initial_plan(&mut log, initial_state.tick);

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MULTI_RISK_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        let action = multi_risk_manual_action(&state);
        match execute_action_with_risk_projected(
            &state,
            &mut log,
            action.clone(),
            multi_risk_assignment_id_for_action(&action),
            &policy,
            &telemetry,
            multi_risk_task_proxy_action(&action),
        ) {
            Ok(next_state) => {
                risk_assessments += 1;
                state = next_state;
            }
            Err(RiskAwareExecutionError::Blocked) => {
                risk_assessments += 1;
                risk_blocks += 1;
                stop_reason = ComparativeBranchStopReason::RiskBlocked;
                break;
            }
            Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                risk_assessments += 1;
                stop_reason = ComparativeBranchStopReason::VerificationFailed;
                break;
            }
        }
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

fn run_multi_risk_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = build_multi_worker_mining_world();
    let objective = multi_risk_objective();
    let goal = multi_risk_goal();
    let policy = multi_risk_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = multi_risk_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut task_two_resource_mined = false;
    let mut deposit_plan_recorded = false;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_multi_risk_initial_plan(&mut log, initial_state.tick);

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MULTI_RISK_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        if let Some(action) = multi_risk_recovery_action(&state, &goal, &telemetry) {
            match execute_action_with_risk_projected(
                &state,
                &mut log,
                action.clone(),
                multi_risk_assignment_id_for_action(&action),
                &policy,
                &telemetry,
                multi_risk_task_proxy_action(&action),
            ) {
                Ok(next_state) => {
                    risk_assessments += 1;
                    state = next_state;
                    continue;
                }
                Err(RiskAwareExecutionError::Blocked) => {
                    risk_assessments += 1;
                    risk_blocks += 1;
                    stop_reason = ComparativeBranchStopReason::RiskBlocked;
                    break;
                }
                Err(RiskAwareExecutionError::Policy) | Err(RiskAwareExecutionError::Reducer) => {
                    risk_assessments += 1;
                    stop_reason = ComparativeBranchStopReason::VerificationFailed;
                    break;
                }
            }
        }

        if multi_risk_task_execution_completed(&state, MULTI_RISK_ASSIGNMENT_TWO_ID)
            && !task_two_resource_mined
        {
            if let Some((assignment_id, action)) = schedule_action_for_assignment(
                &state,
                &mut log,
                &multi_risk_task_two(),
                &multi_risk_assignment_two(),
            ) {
                match execute_action_with_risk_projected(
                    &state,
                    &mut log,
                    action,
                    Some(assignment_id),
                    &policy,
                    &telemetry,
                    None,
                ) {
                    Ok(next_state) => {
                        risk_assessments += 1;
                        task_two_resource_mined = state
                            .workers
                            .get(&MULTI_RISK_WORKER_TWO_ID)
                            .and_then(|worker| worker.carried.as_ref())
                            .is_none()
                            && next_state
                                .workers
                                .get(&MULTI_RISK_WORKER_TWO_ID)
                                .and_then(|worker| worker.carried.as_ref())
                                .is_some();
                        state = next_state;
                        continue;
                    }
                    Err(RiskAwareExecutionError::Blocked) => {
                        risk_assessments += 1;
                        risk_blocks += 1;
                        stop_reason = ComparativeBranchStopReason::RiskBlocked;
                        break;
                    }
                    Err(RiskAwareExecutionError::Policy)
                    | Err(RiskAwareExecutionError::Reducer) => {
                        risk_assessments += 1;
                        stop_reason = ComparativeBranchStopReason::VerificationFailed;
                        break;
                    }
                }
            }
        }

        if task_two_resource_mined
            && state
                .workers
                .get(&MULTI_RISK_WORKER_TWO_ID)
                .and_then(|worker| worker.carried.as_ref())
                .is_some()
        {
            if !deposit_plan_recorded {
                deposit_plan_recorded = true;
                record_decision_emitted(&mut log, state.tick, multi_risk_decision_three());
                record_task_created(&mut log, state.tick, multi_risk_task_three());
                record_task_assigned(&mut log, state.tick, multi_risk_assignment_three());
            }

            if !state
                .task_executions
                .contains_key(&MULTI_RISK_ASSIGNMENT_THREE_ID)
            {
                let mission = evaluate_mission_goal(
                    &state,
                    &goal,
                    mission_risk_from_telemetry(&telemetry),
                    MissionExecutionDisposition::Clear,
                );
                let workers = multi_risk_workers(&state);
                let candidates = multi_risk_candidates(&state);
                let (capability_context, dependency_context, allocation) =
                    allocate_with_contexts(&state, &mission, &workers, &candidates);
                let projections = multi_risk_task_risk_projections();
                let result = execute_controller_tick(
                    &state,
                    &mut log,
                    ControllerExecutionInput {
                        mission: &mission,
                        risk: controller_risk_from_telemetry(&telemetry),
                        allocation: &allocation,
                        capability_context: &capability_context,
                        dependency_context: &dependency_context,
                        telemetry: &telemetry,
                        policy: &policy,
                        task_risk_projections: &projections,
                    },
                );
                risk_assessments += result
                    .outcomes
                    .iter()
                    .filter(|outcome| outcome.risk_assessment.is_some())
                    .count();
                risk_blocks += result
                    .outcomes
                    .iter()
                    .filter(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
                    .count();
                state = result.final_state;
                continue;
            }

            if multi_risk_task_execution_completed(&state, MULTI_RISK_ASSIGNMENT_THREE_ID) {
                if let Some((assignment_id, action)) = schedule_action_for_assignment(
                    &state,
                    &mut log,
                    &multi_risk_task_three(),
                    &multi_risk_assignment_three(),
                ) {
                    match execute_action_with_risk_projected(
                        &state,
                        &mut log,
                        action,
                        Some(assignment_id),
                        &policy,
                        &telemetry,
                        None,
                    ) {
                        Ok(next_state) => {
                            risk_assessments += 1;
                            state = next_state;
                            continue;
                        }
                        Err(RiskAwareExecutionError::Blocked) => {
                            risk_assessments += 1;
                            risk_blocks += 1;
                            stop_reason = ComparativeBranchStopReason::RiskBlocked;
                            break;
                        }
                        Err(RiskAwareExecutionError::Policy)
                        | Err(RiskAwareExecutionError::Reducer) => {
                            risk_assessments += 1;
                            stop_reason = ComparativeBranchStopReason::VerificationFailed;
                            break;
                        }
                    }
                }
            }
        }

        let mission = evaluate_mission_goal(
            &state,
            &goal,
            mission_risk_from_telemetry(&telemetry),
            MissionExecutionDisposition::Clear,
        );
        let workers = multi_risk_workers(&state);
        let candidates = multi_risk_candidates(&state);
        let (capability_context, dependency_context, allocation) =
            allocate_with_contexts(&state, &mission, &workers, &candidates);
        let projections = multi_risk_task_risk_projections();
        let result = execute_controller_tick(
            &state,
            &mut log,
            ControllerExecutionInput {
                mission: &mission,
                risk: controller_risk_from_telemetry(&telemetry),
                allocation: &allocation,
                capability_context: &capability_context,
                dependency_context: &dependency_context,
                telemetry: &telemetry,
                policy: &policy,
                task_risk_projections: &projections,
            },
        );
        risk_assessments += result
            .outcomes
            .iter()
            .filter(|outcome| outcome.risk_assessment.is_some())
            .count();
        risk_blocks += result
            .outcomes
            .iter()
            .filter(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
            .count();

        if result
            .outcomes
            .iter()
            .any(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
        {
            stop_reason = ComparativeBranchStopReason::RiskBlocked;
            state = result.final_state;
            break;
        }
        if result.outcomes.iter().any(|outcome| {
            matches!(
                outcome.status,
                ControllerExecutionStatus::PolicyRejected(_)
                    | ControllerExecutionStatus::ReducerRejected(_)
            )
        }) {
            stop_reason = ComparativeBranchStopReason::VerificationFailed;
            state = result.final_state;
            break;
        }

        state = result.final_state;
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RiskAwareExecutionError {
    Blocked,
    Policy,
    Reducer,
}

fn execute_action_with_risk(
    state: &WorldState,
    log: &mut EventLog,
    action: WorkerAction,
    assignment_id: Option<AssignmentId>,
    policy: &ActionPolicy,
    telemetry: &TelemetryState,
) -> Result<WorldState, RiskAwareExecutionError> {
    execute_action_with_risk_projected(
        state,
        log,
        action.clone(),
        assignment_id,
        policy,
        telemetry,
        latency_critical_task_proxy_action(&action),
    )
}

fn execute_action_with_risk_projected(
    state: &WorldState,
    log: &mut EventLog,
    action: WorkerAction,
    assignment_id: Option<AssignmentId>,
    policy: &ActionPolicy,
    telemetry: &TelemetryState,
    projected_action: Option<WorkerAction>,
) -> Result<WorldState, RiskAwareExecutionError> {
    let gate = gate_task_execution_risk(telemetry, &action, projected_action.as_ref());
    let assessment = match gate {
        TaskExecutionRiskGate::Allowed { assessment } => assessment,
        TaskExecutionRiskGate::Blocked { assessment } => {
            record_risk_assessed(log, state.tick, action.clone(), assessment.clone());
            record_risk_blocked_action(log, state.tick, action, assessment);
            return Err(RiskAwareExecutionError::Blocked);
        }
    };
    record_risk_assessed(log, state.tick, action.clone(), assessment);

    record_action_with_policy(state, log, action, assignment_id, policy).map_err(
        |error| match error {
            ExecutionError::Policy(_) => RiskAwareExecutionError::Policy,
            ExecutionError::Sim(_) => RiskAwareExecutionError::Reducer,
        },
    )
}

fn task_risk_proxy_action(worker_id: WorkerId, task: &Task) -> WorkerAction {
    match task.kind {
        TaskKind::MineResource {
            quantity, node_id, ..
        } => WorkerAction::Mine {
            worker_id,
            node_id,
            quantity,
        },
        TaskKind::DepositResource { storage_id } => WorkerAction::Deposit {
            worker_id,
            storage_id,
        },
    }
}

fn latency_critical_task_proxy_action(action: &WorkerAction) -> Option<WorkerAction> {
    match action {
        WorkerAction::StartTask {
            assignment_id,
            worker_id,
            ..
        }
        | WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        }
        | WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        } => latency_critical_task_for_assignment(*assignment_id)
            .map(|task| task_risk_proxy_action(*worker_id, &task)),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. }
        | WorkerAction::InterruptTask { .. }
        | WorkerAction::AbortTask { .. } => None,
    }
}

fn schedule_action_for_assignment(
    state: &WorldState,
    log: &mut EventLog,
    task: &Task,
    assignment: &Assignment,
) -> Option<(AssignmentId, WorkerAction)> {
    let outcome = schedule_next_action(state, task, assignment);
    log.append(
        state.tick,
        EventKind::SchedulerEmitted {
            assignment_id: assignment.id,
            outcome: outcome.clone(),
        },
    );

    match outcome {
        ScheduleOutcome::Action {
            assignment_id,
            action,
        } => Some((assignment_id, action)),
        ScheduleOutcome::Complete { .. } | ScheduleOutcome::Blocked { .. } => None,
    }
}

fn latency_critical_objective() -> Objective {
    Objective {
        id: LATENCY_CRITICAL_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: LATENCY_CRITICAL_OBJECTIVE_MINIMUM,
        },
    }
}

fn latency_critical_goal() -> MissionGoal {
    MissionGoal {
        id: LATENCY_CRITICAL_OBJECTIVE_ID,
        name: "latency-critical-mission",
        kind: MissionGoalKind::MaintainStockpile {
            storage_id: LATENCY_CRITICAL_STORAGE_ID,
            resource: ResourceKind::Iron,
            target_quantity: LATENCY_CRITICAL_OBJECTIVE_MINIMUM,
        },
        safety: MissionSafetyPriority::CautionAllowed,
        continuation: MissionContinuationCondition::WhileFeasible,
        required_worker_role: WorkerRole::Miner,
    }
}

fn latency_critical_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(LATENCY_CRITICAL_MINE_QUANTITY),
    }
}

fn latency_critical_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(2),
            value: TerrainStability::Unsafe,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(3),
            value: TerrainStability::Stable,
        },
    ]
}

fn record_latency_critical_initial_plan(log: &mut EventLog, tick: Tick) {
    for decision in [
        latency_critical_decision_one(),
        latency_critical_decision_two(),
    ] {
        record_decision_emitted(log, tick, decision);
    }
    for task in [latency_critical_task_one(), latency_critical_task_two()] {
        record_task_created(log, tick, task);
    }
    for assignment in [
        latency_critical_assignment_one(),
        latency_critical_assignment_two(),
    ] {
        record_task_assigned(log, tick, assignment);
    }
}

fn latency_critical_manual_commands() -> Vec<OperatorCommand> {
    vec![
        OperatorCommand::Action(WorkerAction::InterruptTask {
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
            worker_id: LATENCY_CRITICAL_WORKER_ONE_ID,
        }),
        OperatorCommand::Action(WorkerAction::StartTask {
            task_id: LATENCY_CRITICAL_TASK_TWO_ID,
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_TWO_ID,
            worker_id: LATENCY_CRITICAL_WORKER_TWO_ID,
            required_duration: TaskDuration::new(2),
        }),
    ]
}

fn latency_critical_manual_fallback_action(state: &WorldState) -> WorkerAction {
    if state
        .task_executions
        .get(&LATENCY_CRITICAL_ASSIGNMENT_TWO_ID)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::InProgress)
    {
        WorkerAction::ProgressTask {
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_TWO_ID,
            worker_id: LATENCY_CRITICAL_WORKER_TWO_ID,
        }
    } else if state
        .task_executions
        .get(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::InProgress)
    {
        WorkerAction::ProgressTask {
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
            worker_id: LATENCY_CRITICAL_WORKER_ONE_ID,
        }
    } else if state
        .task_executions
        .contains_key(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID)
    {
        WorkerAction::Wait {
            worker_id: LATENCY_CRITICAL_WORKER_ONE_ID,
        }
    } else {
        WorkerAction::StartTask {
            task_id: LATENCY_CRITICAL_TASK_ONE_ID,
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
            worker_id: LATENCY_CRITICAL_WORKER_ONE_ID,
            required_duration: TaskDuration::new(2),
        }
    }
}

fn latency_critical_workers(state: &WorldState) -> Vec<AllocationWorker> {
    state
        .workers
        .values()
        .map(|worker| AllocationWorker {
            worker_id: worker.id,
            role: worker.role,
            status: if worker.status == WorkerStatus::Active {
                AllocationWorkerStatus::Available
            } else {
                AllocationWorkerStatus::Blocked
            },
            capabilities: worker_capabilities(worker.role),
        })
        .collect()
}

fn latency_critical_candidates(state: &WorldState) -> Vec<AllocationCandidateTask> {
    let task_one_in_progress = state
        .task_executions
        .get(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::InProgress);

    vec![
        AllocationCandidateTask {
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
            task: latency_critical_task_one(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: state
                .task_executions
                .contains_key(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID),
            unsafe_to_allocate: false,
        },
        AllocationCandidateTask {
            assignment_id: LATENCY_CRITICAL_ASSIGNMENT_TWO_ID,
            task: latency_critical_task_two(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Secondary,
            blocked: task_one_in_progress
                || state
                    .task_executions
                    .contains_key(&LATENCY_CRITICAL_ASSIGNMENT_TWO_ID),
            unsafe_to_allocate: false,
        },
    ]
}

fn controller_risk_from_telemetry(telemetry: &TelemetryState) -> ControllerRiskState {
    match telemetry.terrain_stability {
        TerrainStability::Stable => ControllerRiskState::Nominal,
        TerrainStability::Degraded => ControllerRiskState::Caution,
        TerrainStability::Unsafe => ControllerRiskState::Unsafe,
    }
}

fn worker_capabilities(role: WorkerRole) -> Vec<WorkerCapability> {
    match role {
        WorkerRole::Miner => vec![WorkerCapability::Mine, WorkerCapability::Inspect],
        WorkerRole::Hauler => vec![WorkerCapability::Transport, WorkerCapability::Inspect],
    }
}

fn mission_risk_from_telemetry(telemetry: &TelemetryState) -> MissionRiskLevel {
    match telemetry.terrain_stability {
        TerrainStability::Stable => MissionRiskLevel::Nominal,
        TerrainStability::Degraded => MissionRiskLevel::Caution,
        TerrainStability::Unsafe => MissionRiskLevel::Blocked,
    }
}

fn latency_critical_assignment_id_for_action(action: &WorkerAction) -> Option<AssignmentId> {
    match action {
        WorkerAction::StartTask { assignment_id, .. }
        | WorkerAction::ProgressTask { assignment_id, .. }
        | WorkerAction::ResumeTask { assignment_id, .. }
        | WorkerAction::InterruptTask { assignment_id, .. }
        | WorkerAction::AbortTask { assignment_id, .. } => Some(*assignment_id),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. } => None,
    }
}

fn latency_critical_task_execution_completed(
    state: &WorldState,
    assignment_id: AssignmentId,
) -> bool {
    state
        .task_executions
        .get(&assignment_id)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::Completed)
}

fn latency_critical_task_for_assignment(assignment_id: AssignmentId) -> Option<Task> {
    match assignment_id {
        LATENCY_CRITICAL_ASSIGNMENT_ONE_ID => Some(latency_critical_task_one()),
        LATENCY_CRITICAL_ASSIGNMENT_TWO_ID => Some(latency_critical_task_two()),
        LATENCY_CRITICAL_ASSIGNMENT_THREE_ID => Some(latency_critical_task_three()),
        _ => None,
    }
}

fn latency_critical_decision_one() -> Decision {
    Decision {
        id: LATENCY_CRITICAL_DECISION_ONE_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: LATENCY_CRITICAL_TASK_ONE_ID,
        },
    }
}

fn latency_critical_decision_two() -> Decision {
    Decision {
        id: LATENCY_CRITICAL_DECISION_TWO_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: LATENCY_CRITICAL_TASK_TWO_ID,
        },
    }
}

fn latency_critical_decision_three() -> Decision {
    Decision {
        id: LATENCY_CRITICAL_DECISION_THREE_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: LATENCY_CRITICAL_TASK_THREE_ID,
        },
    }
}

fn latency_critical_task_one() -> Task {
    Task {
        id: LATENCY_CRITICAL_TASK_ONE_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        decision_id: Some(LATENCY_CRITICAL_DECISION_ONE_ID),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: LATENCY_CRITICAL_MINE_QUANTITY,
            node_id: LATENCY_CRITICAL_NODE_ONE_ID,
        },
    }
}

fn latency_critical_task_two() -> Task {
    Task {
        id: LATENCY_CRITICAL_TASK_TWO_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        decision_id: Some(LATENCY_CRITICAL_DECISION_TWO_ID),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: LATENCY_CRITICAL_MINE_QUANTITY,
            node_id: LATENCY_CRITICAL_NODE_TWO_ID,
        },
    }
}

fn latency_critical_task_three() -> Task {
    Task {
        id: LATENCY_CRITICAL_TASK_THREE_ID,
        objective_id: LATENCY_CRITICAL_OBJECTIVE_ID,
        decision_id: Some(LATENCY_CRITICAL_DECISION_THREE_ID),
        kind: TaskKind::DepositResource {
            storage_id: LATENCY_CRITICAL_STORAGE_ID,
        },
    }
}

fn latency_critical_assignment_one() -> Assignment {
    Assignment {
        id: LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
        task_id: LATENCY_CRITICAL_TASK_ONE_ID,
        worker_id: LATENCY_CRITICAL_WORKER_ONE_ID,
    }
}

fn latency_critical_assignment_two() -> Assignment {
    Assignment {
        id: LATENCY_CRITICAL_ASSIGNMENT_TWO_ID,
        task_id: LATENCY_CRITICAL_TASK_TWO_ID,
        worker_id: LATENCY_CRITICAL_WORKER_TWO_ID,
    }
}

fn latency_critical_assignment_three() -> Assignment {
    Assignment {
        id: LATENCY_CRITICAL_ASSIGNMENT_THREE_ID,
        task_id: LATENCY_CRITICAL_TASK_THREE_ID,
        worker_id: LATENCY_CRITICAL_WORKER_TWO_ID,
    }
}

fn multi_risk_objective() -> Objective {
    Objective {
        id: MULTI_RISK_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: MULTI_RISK_OBJECTIVE_MINIMUM,
        },
    }
}

fn multi_risk_goal() -> MissionGoal {
    MissionGoal {
        id: MULTI_RISK_OBJECTIVE_ID,
        name: "multi-risk-mission",
        kind: MissionGoalKind::MaintainStockpile {
            storage_id: MULTI_RISK_STORAGE_ID,
            resource: ResourceKind::Iron,
            target_quantity: MULTI_RISK_OBJECTIVE_MINIMUM,
        },
        safety: MissionSafetyPriority::CautionAllowed,
        continuation: MissionContinuationCondition::WhileFeasible,
        required_worker_role: WorkerRole::Miner,
    }
}

fn multi_risk_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ZERO),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MULTI_RISK_MINE_QUANTITY),
    }
}

fn multi_risk_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(2),
            value: TerrainStability::Unsafe,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(3),
            value: TerrainStability::Stable,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(5),
            value: TerrainStability::Unsafe,
        },
        TelemetryUpdate::TerrainStability {
            tick: Tick::new(6),
            value: TerrainStability::Stable,
        },
    ]
}

fn record_multi_risk_initial_plan(log: &mut EventLog, tick: Tick) {
    for decision in [multi_risk_decision_one(), multi_risk_decision_two()] {
        record_decision_emitted(log, tick, decision);
    }
    for task in [multi_risk_task_one(), multi_risk_task_two()] {
        record_task_created(log, tick, task);
    }
    for assignment in [multi_risk_assignment_one(), multi_risk_assignment_two()] {
        record_task_assigned(log, tick, assignment);
    }
}

fn multi_risk_manual_action(state: &WorldState) -> WorkerAction {
    if state
        .task_executions
        .get(&MULTI_RISK_ASSIGNMENT_ONE_ID)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::InProgress)
    {
        WorkerAction::ProgressTask {
            assignment_id: MULTI_RISK_ASSIGNMENT_ONE_ID,
            worker_id: MULTI_RISK_WORKER_ONE_ID,
        }
    } else if state
        .task_executions
        .contains_key(&MULTI_RISK_ASSIGNMENT_ONE_ID)
    {
        WorkerAction::Wait {
            worker_id: MULTI_RISK_WORKER_ONE_ID,
        }
    } else {
        WorkerAction::StartTask {
            task_id: MULTI_RISK_TASK_ONE_ID,
            assignment_id: MULTI_RISK_ASSIGNMENT_ONE_ID,
            worker_id: MULTI_RISK_WORKER_ONE_ID,
            required_duration: TaskDuration::new(3),
        }
    }
}

fn multi_risk_recovery_action(
    state: &WorldState,
    goal: &MissionGoal,
    telemetry: &TelemetryState,
) -> Option<WorkerAction> {
    if controller_risk_from_telemetry(telemetry) == ControllerRiskState::Unsafe {
        return None;
    }

    let assignment_id = MULTI_RISK_ASSIGNMENT_TWO_ID;
    if !state
        .task_executions
        .get(&assignment_id)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::Interrupted)
    {
        return None;
    }
    let mission = evaluate_mission_goal(
        state,
        goal,
        mission_risk_from_telemetry(telemetry),
        MissionExecutionDisposition::Clear,
    );
    let workers = multi_risk_workers(state);
    let candidates = multi_risk_candidates(state);
    let (capability_context, dependency_context, allocation) =
        allocate_with_contexts(state, &mission, &workers, &candidates);
    let recovery = evaluate_task_recovery_with_context(
        state,
        &mission,
        TaskRecoveryRiskState::Safe,
        &allocation,
        &capability_context,
        &dependency_context,
        assignment_id,
        TaskRecoveryMode::PreserveProgress,
    );

    task_recovery_decision_to_action(&recovery)
}

fn multi_risk_workers(state: &WorldState) -> Vec<AllocationWorker> {
    let interrupted_workers = state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::Interrupted)
        .map(|execution| execution.worker_id)
        .collect::<Vec<_>>();

    state
        .workers
        .values()
        .map(|worker| AllocationWorker {
            worker_id: worker.id,
            role: worker.role,
            status: if worker.status != WorkerStatus::Active
                || interrupted_workers.contains(&worker.id)
            {
                AllocationWorkerStatus::Blocked
            } else {
                AllocationWorkerStatus::Available
            },
            capabilities: worker_capabilities(worker.role),
        })
        .collect()
}

fn multi_risk_candidates(state: &WorldState) -> Vec<AllocationCandidateTask> {
    let assignment_one_active = state
        .task_executions
        .get(&MULTI_RISK_ASSIGNMENT_ONE_ID)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::InProgress);
    let worker_two_carrying = state
        .workers
        .get(&MULTI_RISK_WORKER_TWO_ID)
        .and_then(|worker| worker.carried.as_ref())
        .is_some();

    vec![
        AllocationCandidateTask {
            assignment_id: MULTI_RISK_ASSIGNMENT_ONE_ID,
            task: multi_risk_task_one(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: state
                .task_executions
                .contains_key(&MULTI_RISK_ASSIGNMENT_ONE_ID),
            unsafe_to_allocate: false,
        },
        AllocationCandidateTask {
            assignment_id: MULTI_RISK_ASSIGNMENT_TWO_ID,
            task: multi_risk_task_two(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Secondary,
            blocked: assignment_one_active
                || state
                    .task_executions
                    .contains_key(&MULTI_RISK_ASSIGNMENT_TWO_ID),
            unsafe_to_allocate: false,
        },
        AllocationCandidateTask {
            assignment_id: MULTI_RISK_ASSIGNMENT_THREE_ID,
            task: multi_risk_task_three(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Secondary,
            blocked: !worker_two_carrying
                || state
                    .task_executions
                    .contains_key(&MULTI_RISK_ASSIGNMENT_THREE_ID),
            unsafe_to_allocate: false,
        },
    ]
}

fn multi_risk_task_risk_projections() -> Vec<TaskRiskProjection> {
    vec![
        TaskRiskProjection {
            assignment_id: MULTI_RISK_ASSIGNMENT_ONE_ID,
            projected_action: task_risk_proxy_action(
                MULTI_RISK_WORKER_ONE_ID,
                &multi_risk_task_one(),
            ),
        },
        TaskRiskProjection {
            assignment_id: MULTI_RISK_ASSIGNMENT_TWO_ID,
            projected_action: task_risk_proxy_action(
                MULTI_RISK_WORKER_TWO_ID,
                &multi_risk_task_two(),
            ),
        },
        TaskRiskProjection {
            assignment_id: MULTI_RISK_ASSIGNMENT_THREE_ID,
            projected_action: task_risk_proxy_action(
                MULTI_RISK_WORKER_TWO_ID,
                &multi_risk_task_three(),
            ),
        },
    ]
}

fn multi_risk_assignment_id_for_action(action: &WorkerAction) -> Option<AssignmentId> {
    match action {
        WorkerAction::StartTask { assignment_id, .. }
        | WorkerAction::ProgressTask { assignment_id, .. }
        | WorkerAction::ResumeTask { assignment_id, .. }
        | WorkerAction::InterruptTask { assignment_id, .. }
        | WorkerAction::AbortTask { assignment_id, .. } => Some(*assignment_id),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. } => None,
    }
}

fn multi_risk_task_proxy_action(action: &WorkerAction) -> Option<WorkerAction> {
    match action {
        WorkerAction::StartTask {
            assignment_id,
            worker_id,
            ..
        }
        | WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        }
        | WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        } => multi_risk_task_for_assignment(*assignment_id)
            .map(|task| task_risk_proxy_action(*worker_id, &task)),
        WorkerAction::Move { .. }
        | WorkerAction::Mine { .. }
        | WorkerAction::Deposit { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. }
        | WorkerAction::InterruptTask { .. }
        | WorkerAction::AbortTask { .. } => None,
    }
}

fn multi_risk_task_execution_completed(state: &WorldState, assignment_id: AssignmentId) -> bool {
    state
        .task_executions
        .get(&assignment_id)
        .is_some_and(|execution| execution.status == TaskExecutionStatus::Completed)
}

fn multi_risk_task_for_assignment(assignment_id: AssignmentId) -> Option<Task> {
    match assignment_id {
        MULTI_RISK_ASSIGNMENT_ONE_ID => Some(multi_risk_task_one()),
        MULTI_RISK_ASSIGNMENT_TWO_ID => Some(multi_risk_task_two()),
        MULTI_RISK_ASSIGNMENT_THREE_ID => Some(multi_risk_task_three()),
        _ => None,
    }
}

fn multi_risk_decision_one() -> Decision {
    Decision {
        id: MULTI_RISK_DECISION_ONE_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: MULTI_RISK_TASK_ONE_ID,
        },
    }
}

fn multi_risk_decision_two() -> Decision {
    Decision {
        id: MULTI_RISK_DECISION_TWO_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: MULTI_RISK_TASK_TWO_ID,
        },
    }
}

fn multi_risk_decision_three() -> Decision {
    Decision {
        id: MULTI_RISK_DECISION_THREE_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: MULTI_RISK_TASK_THREE_ID,
        },
    }
}

fn multi_risk_task_one() -> Task {
    Task {
        id: MULTI_RISK_TASK_ONE_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        decision_id: Some(MULTI_RISK_DECISION_ONE_ID),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: MULTI_RISK_MINE_QUANTITY,
            node_id: MULTI_RISK_NODE_ONE_ID,
        },
    }
}

fn multi_risk_task_two() -> Task {
    Task {
        id: MULTI_RISK_TASK_TWO_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        decision_id: Some(MULTI_RISK_DECISION_TWO_ID),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: MULTI_RISK_MINE_QUANTITY,
            node_id: MULTI_RISK_NODE_TWO_ID,
        },
    }
}

fn multi_risk_task_three() -> Task {
    Task {
        id: MULTI_RISK_TASK_THREE_ID,
        objective_id: MULTI_RISK_OBJECTIVE_ID,
        decision_id: Some(MULTI_RISK_DECISION_THREE_ID),
        kind: TaskKind::DepositResource {
            storage_id: MULTI_RISK_STORAGE_ID,
        },
    }
}

fn multi_risk_assignment_one() -> Assignment {
    Assignment {
        id: MULTI_RISK_ASSIGNMENT_ONE_ID,
        task_id: MULTI_RISK_TASK_ONE_ID,
        worker_id: MULTI_RISK_WORKER_ONE_ID,
    }
}

fn multi_risk_assignment_two() -> Assignment {
    Assignment {
        id: MULTI_RISK_ASSIGNMENT_TWO_ID,
        task_id: MULTI_RISK_TASK_TWO_ID,
        worker_id: MULTI_RISK_WORKER_TWO_ID,
    }
}

fn multi_risk_assignment_three() -> Assignment {
    Assignment {
        id: MULTI_RISK_ASSIGNMENT_THREE_ID,
        task_id: MULTI_RISK_TASK_THREE_ID,
        worker_id: MULTI_RISK_WORKER_TWO_ID,
    }
}

struct BranchFinishInput {
    control_mode: ControlMode,
    initial_state: WorldState,
    final_state: WorldState,
    objective: Objective,
    log: EventLog,
    telemetry_updates: usize,
    risk_assessments: usize,
    risk_blocks: usize,
    commands_submitted: usize,
    commands_applied: usize,
    stop_reason: ComparativeBranchStopReason,
}

fn finish_branch(input: BranchFinishInput) -> ComparativeBranchResult {
    let events = input.log.events().to_vec();
    let replay_verified = verify_replay(&input.initial_state, &events, &input.final_state).is_ok();
    let mut stop_reason = input.stop_reason;
    if !replay_verified {
        stop_reason = ComparativeBranchStopReason::VerificationFailed;
    }
    let objective_satisfied = objective_satisfied(
        &input.final_state,
        &input.objective,
        MINING_BOOTSTRAP_STORAGE_ID,
    );
    let capsule = build_run_capsule(
        input.control_mode.label(),
        &input.initial_state,
        &input.final_state,
        &events,
        replay_verified,
    );

    ComparativeBranchResult {
        control_mode: input.control_mode,
        replay_verified,
        objective_satisfied,
        event_count: events.len(),
        final_tick: input.final_state.tick.value(),
        telemetry_updates: input.telemetry_updates,
        risk_assessments: input.risk_assessments,
        risk_blocks: input.risk_blocks,
        commands_submitted: input.commands_submitted,
        commands_applied: input.commands_applied,
        stop_reason,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state: input.initial_state,
        final_state: input.final_state,
        events,
    }
}

fn comparative_outcome(
    manual: &ComparativeBranchResult,
    autonomy: &ComparativeBranchResult,
) -> ComparativeOutcome {
    if !manual.replay_verified || !autonomy.replay_verified {
        ComparativeOutcome::Failed
    } else if manual.risk_blocks > 0
        && autonomy.risk_blocks == 0
        && (autonomy.stop_reason == ComparativeBranchStopReason::LocalAutonomyAvoidedRisk
            || autonomy.objective_satisfied)
    {
        ComparativeOutcome::AutonomyAvoidedRisk
    } else if manual.objective_satisfied && !autonomy.objective_satisfied {
        ComparativeOutcome::ManualPerformedBetter
    } else {
        ComparativeOutcome::NoDifference
    }
}

fn comparative_objective() -> Objective {
    Objective {
        id: COMPARATIVE_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: COMPARATIVE_OBJECTIVE_MINIMUM,
        },
    }
}

fn comparative_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON),
    }
}

fn comparative_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![TelemetryUpdate::TerrainStability {
        tick: Tick::new(2),
        value: TerrainStability::Unsafe,
    }]
}

fn manual_operator_commands() -> Vec<OperatorCommand> {
    vec![
        OperatorCommand::Action(WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }),
        OperatorCommand::Action(WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        }),
    ]
}

fn autonomy_actions() -> Vec<WorkerAction> {
    vec![
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        },
        WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        },
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        mission_pack_mine_candidate, mission_pack_mine_task, mission_pack_phase_sequence,
        phase_transition_plan_templates, phase_transition_template_candidates,
        run_capability_reassignment_mission, run_comparative, run_failed_objective_mission,
        run_latency_critical_mission, run_manual_vs_autonomy_risk, run_multi_risk_mission,
        run_phase_transition_mission, run_sequential_recovery_mission,
        run_terminal_blocked_mission, run_timed_degraded_mission, supported_comparative_run_names,
        ComparativeBranchStopReason, ComparativeOutcome, ComparativeRunConfig, ComparativeRunError,
        CAPABILITY_ASSIGNMENT_TWO_ID, FAILED_ASSIGNMENT_ID, LATENCY_CRITICAL_ASSIGNMENT_ONE_ID,
        LATENCY_CRITICAL_ASSIGNMENT_TWO_ID, MISSION_PACK_WORKER_THREE_ID,
        MISSION_PACK_WORKER_TWO_ID, MULTI_RISK_ASSIGNMENT_ONE_ID, MULTI_RISK_ASSIGNMENT_THREE_ID,
        MULTI_RISK_ASSIGNMENT_TWO_ID, PHASE_ASSIGNMENT_ONE_ID, SEQUENTIAL_ASSIGNMENT_ONE_ID,
        TIMED_DEGRADED_ASSIGNMENT_ID,
    };
    use crate::{
        event_log::EventKind,
        replay::replay_events,
        telemetry::{TelemetryUpdate, TerrainStability},
        validate_scenario_against_manifest,
    };
    use autonomy_core::{AssignmentId, Quantity, StorageId};
    use autonomy_sim::{
        AllocationTaskPriority, CapabilityRequirement, DependencyId, DependencyRequirementStatus,
        MissionPhase, PlanTemplate, PlanTemplateId, PlanTemplateKind, ResourceKind, TaskDependency,
        TaskExecutionStatus, WorkerAction, WorkerCapability,
    };

    #[test]
    fn comparative_registry_contains_manual_vs_autonomy_risk() {
        assert_eq!(
            supported_comparative_run_names(),
            &[
                "manual-vs-autonomy-risk",
                "latency-critical-mission",
                "multi-risk-mission",
                "capability-reassignment-mission",
                "sequential-recovery-mission",
                "phase-transition-mission",
                "terminal-blocked-mission",
                "failed-objective-mission",
                "timed-degraded-mission"
            ]
        );
    }

    #[test]
    fn same_config_produces_identical_comparative_result() {
        let first = run_manual_vs_autonomy_risk(10, 3);
        let second = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(first, second);
        assert_eq!(first.manual.events, second.manual.events);
        assert_eq!(first.autonomy.events, second.autonomy.events);
    }

    #[test]
    fn both_branches_replay_verify() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert!(result.manual.replay_verified);
        assert!(result.autonomy.replay_verified);
        assert_eq!(
            replay_events(&result.manual.initial_state, &result.manual.events)
                .expect("manual replay should work"),
            result.manual.final_state
        );
        assert_eq!(
            replay_events(&result.autonomy.initial_state, &result.autonomy.events)
                .expect("autonomy replay should work"),
            result.autonomy.final_state
        );
    }

    #[test]
    fn branches_share_same_initial_state_assumptions_and_telemetry_schedule() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.manual.initial_state, result.autonomy.initial_state);
        assert_eq!(result.manual.telemetry_updates, 1);
        assert_eq!(result.autonomy.telemetry_updates, 1);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
        assert!(result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
    }

    #[test]
    fn manual_branch_uses_delayed_commands_and_autonomy_does_not() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.manual.commands_submitted, 2);
        assert_eq!(result.manual.commands_applied, 1);
        assert_eq!(result.autonomy.commands_submitted, 0);
        assert_eq!(result.autonomy.commands_applied, 0);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::CommandSubmitted { .. })));
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::CommandSubmitted { .. })));
    }

    #[test]
    fn risk_blocked_action_does_not_mutate_reducer_state() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(
            result.manual.stop_reason,
            ComparativeBranchStopReason::RiskBlocked
        );
        assert_eq!(result.manual.risk_blocks, 1);
        assert_eq!(result.manual.final_tick, 3);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
        assert!(!result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRejected { .. })));
    }

    #[test]
    fn autonomy_branch_avoids_risk_without_delayed_command_or_risk_block_event() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(
            result.autonomy.stop_reason,
            ComparativeBranchStopReason::LocalAutonomyAvoidedRisk
        );
        assert_eq!(result.autonomy.risk_blocks, 0);
        assert_eq!(result.autonomy.final_tick, 2);
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn outcome_is_autonomy_avoided_risk() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.outcome, ComparativeOutcome::AutonomyAvoidedRisk);
        assert!(!result.manual.objective_satisfied);
        assert!(!result.autonomy.objective_satisfied);
    }

    #[test]
    fn unsupported_comparative_run_fails_deterministically() {
        assert_eq!(
            run_comparative(ComparativeRunConfig {
                name: "missing",
                max_steps: 10,
                latency_ticks: 3,
            }),
            Err(ComparativeRunError::UnsupportedComparativeRun(
                "missing".to_string()
            ))
        );
    }

    #[test]
    fn fixed_scenario_manifest_fingerprints_remain_valid() {
        let validation = validate_scenario_against_manifest("scheduled-mining")
            .expect("scheduled-mining manifest validates");

        assert!(validation.passed);
    }

    #[test]
    fn latency_critical_mission_is_deterministic_for_same_config() {
        let first = run_latency_critical_mission(10, 3);
        let second = run_latency_critical_mission(10, 3);

        assert_eq!(first, second);
        assert_eq!(first.manual.events, second.manual.events);
        assert_eq!(first.autonomy.events, second.autonomy.events);
    }

    #[test]
    fn latency_critical_manual_branch_misses_intervention_window_due_to_latency() {
        let result = run_latency_critical_mission(10, 3);

        assert_eq!(
            result.manual.stop_reason,
            ComparativeBranchStopReason::RiskBlocked
        );
        assert_eq!(result.manual.commands_submitted, 2);
        assert_eq!(result.manual.commands_applied, 0);
        assert_eq!(result.manual.risk_blocks, 1);
        assert_eq!(
            result
                .manual
                .final_state
                .task_executions
                .get(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID)
                .expect("active task should remain recorded")
                .status,
            TaskExecutionStatus::InProgress
        );
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::CommandSubmitted { .. })));
    }

    #[test]
    fn latency_critical_autonomy_branch_interrupts_and_reassigns_before_unsafe_mutation() {
        let result = run_latency_critical_mission(10, 3);

        assert!(result.autonomy.replay_verified);
        assert_eq!(result.autonomy.risk_blocks, 0);
        assert!(result.autonomy.objective_satisfied);
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&LATENCY_CRITICAL_ASSIGNMENT_ONE_ID)
                .expect("first assignment should exist")
                .status,
            TaskExecutionStatus::Interrupted
        );
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&LATENCY_CRITICAL_ASSIGNMENT_TWO_ID)
                .expect("second assignment should exist")
                .status,
            TaskExecutionStatus::Completed
        );
        assert_eq!(
            result
                .autonomy
                .final_state
                .storage
                .get(&StorageId::new(1))
                .and_then(|storage| storage.inventory.get(&ResourceKind::Iron))
                .copied(),
            Some(Quantity::new(10))
        );
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask { .. },
                ..
            }
        )));
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn latency_critical_mission_uses_multiple_workers_and_resources() {
        let result = run_latency_critical_mission(10, 3);

        assert_eq!(result.manual.initial_state.workers.len(), 2);
        assert_eq!(result.manual.initial_state.resource_nodes.len(), 2);
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::TaskAssigned { ref assignment }
                if assignment.id == LATENCY_CRITICAL_ASSIGNMENT_TWO_ID
        )));
    }

    #[test]
    fn latency_critical_mission_outcome_compares_safety_and_progress() {
        let result = run_latency_critical_mission(10, 3);

        assert_eq!(result.outcome, ComparativeOutcome::AutonomyAvoidedRisk);
        assert!(!result.manual.objective_satisfied);
        assert!(result.autonomy.objective_satisfied);
    }

    #[test]
    fn latency_critical_mission_branch_fingerprints_remain_stable() {
        let result = run_latency_critical_mission(10, 3);

        assert_eq!(result.manual.capsule_fingerprint, "fp:3b120b03ec54f7c9");
        assert_eq!(result.autonomy.capsule_fingerprint, "fp:a8b72a2c8847ca6a");
    }

    #[test]
    fn multi_risk_mission_handles_multiple_risk_events_in_order() {
        let result = run_multi_risk_mission(14, 3);

        let updates = result
            .autonomy
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::TelemetryUpdated {
                    update: TelemetryUpdate::TerrainStability { tick: _, value },
                } => Some(*value),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(
            updates,
            vec![
                TerrainStability::Unsafe,
                TerrainStability::Stable,
                TerrainStability::Unsafe,
                TerrainStability::Stable,
            ]
        );
        assert_eq!(result.autonomy.telemetry_updates, 4);
    }

    #[test]
    fn multi_risk_first_shift_interrupts_unsafe_active_work() {
        let result = run_multi_risk_mission(14, 3);

        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask {
                    assignment_id: MULTI_RISK_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&MULTI_RISK_ASSIGNMENT_ONE_ID)
                .expect("first assignment should exist")
                .status,
            TaskExecutionStatus::Interrupted
        );
    }

    #[test]
    fn multi_risk_later_shift_recovers_and_continues_safe_progress() {
        let result = run_multi_risk_mission(14, 3);

        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask {
                    assignment_id: MULTI_RISK_ASSIGNMENT_TWO_ID,
                    ..
                },
                ..
            }
        )));
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::ResumeTask {
                    assignment_id: MULTI_RISK_ASSIGNMENT_TWO_ID,
                    ..
                },
                ..
            }
        )));
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&MULTI_RISK_ASSIGNMENT_TWO_ID)
                .expect("second assignment should exist")
                .status,
            TaskExecutionStatus::Completed
        );
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&MULTI_RISK_ASSIGNMENT_THREE_ID)
                .expect("deposit assignment should exist")
                .status,
            TaskExecutionStatus::Completed
        );
        assert!(result.autonomy.objective_satisfied);
    }

    #[test]
    fn multi_risk_manual_branch_is_risk_blocked_before_reducer_mutation() {
        let result = run_multi_risk_mission(14, 3);

        assert_eq!(
            result.manual.stop_reason,
            ComparativeBranchStopReason::RiskBlocked
        );
        assert_eq!(result.manual.risk_blocks, 1);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
        assert!(!result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRejected { .. })));
        assert_eq!(
            result
                .manual
                .final_state
                .task_executions
                .get(&MULTI_RISK_ASSIGNMENT_ONE_ID)
                .expect("manual task should remain active")
                .status,
            TaskExecutionStatus::InProgress
        );
    }

    #[test]
    fn multi_risk_policy_and_reducer_failures_remain_distinct_from_risk_block() {
        let result = run_multi_risk_mission(14, 3);

        assert_eq!(result.autonomy.risk_blocks, 0);
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::PolicyRejected { .. })));
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRejected { .. })));
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn multi_risk_objective_safety_and_fingerprints_are_deterministic() {
        let first = run_multi_risk_mission(14, 3);
        let second = run_multi_risk_mission(14, 3);

        assert_eq!(first, second);
        assert_eq!(first.outcome, ComparativeOutcome::AutonomyAvoidedRisk);
        assert!(!first.manual.objective_satisfied);
        assert!(first.autonomy.objective_satisfied);
        assert!(first.manual.replay_verified);
        assert!(first.autonomy.replay_verified);
        assert_eq!(first.manual.capsule_fingerprint, "fp:cae2db2087ff7354");
        assert_eq!(first.autonomy.capsule_fingerprint, "fp:46853f8a047edb8e");
        assert_eq!(
            replay_events(&first.autonomy.initial_state, &first.autonomy.events)
                .expect("autonomy replay should work"),
            first.autonomy.final_state
        );
    }

    #[test]
    fn mission_pack_runs_have_deterministic_outcomes_and_replay() {
        for (run, repeated) in [
            (
                run_capability_reassignment_mission(10, 3),
                run_capability_reassignment_mission(10, 3),
            ),
            (
                run_sequential_recovery_mission(10, 3),
                run_sequential_recovery_mission(10, 3),
            ),
            (
                run_phase_transition_mission(10, 3),
                run_phase_transition_mission(10, 3),
            ),
        ] {
            assert_eq!(run, repeated);
            assert!(run.manual.replay_verified);
            assert!(run.autonomy.replay_verified);
            assert!(!run.manual.objective_satisfied);
            assert!(run.autonomy.objective_satisfied);
            assert_eq!(
                replay_events(&run.autonomy.initial_state, &run.autonomy.events)
                    .expect("autonomy replay should work"),
                run.autonomy.final_state
            );
        }
    }

    #[test]
    fn negative_mission_runs_have_distinct_terminal_outcomes_and_replay() {
        let terminal = run_terminal_blocked_mission(10, 3);
        let failed = run_failed_objective_mission(10, 3);
        let timed = run_timed_degraded_mission(10, 3);

        assert_eq!(
            terminal.autonomy.stop_reason,
            ComparativeBranchStopReason::TerminalBlocked
        );
        assert_eq!(
            failed.autonomy.stop_reason,
            ComparativeBranchStopReason::FailedObjective
        );
        assert_eq!(
            timed.autonomy.stop_reason,
            ComparativeBranchStopReason::TimedOut
        );

        for result in [&terminal, &failed, &timed] {
            assert!(result.manual.replay_verified);
            assert!(result.autonomy.replay_verified);
            assert!(!result.manual.objective_satisfied);
            assert!(!result.autonomy.objective_satisfied);
            assert_eq!(
                replay_events(&result.autonomy.initial_state, &result.autonomy.events)
                    .expect("autonomy replay should work"),
                result.autonomy.final_state
            );
        }
    }

    #[test]
    fn negative_missions_exercise_authoritative_event_paths() {
        let terminal = run_terminal_blocked_mission(10, 3);
        let failed = run_failed_objective_mission(10, 3);
        let timed = run_timed_degraded_mission(10, 3);

        assert!(!terminal
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
        assert!(failed.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionRejected {
                action: WorkerAction::ResumeTask {
                    assignment_id: FAILED_ASSIGNMENT_ID,
                    ..
                },
                ..
            }
        )));
        assert!(timed.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::StartTask {
                    assignment_id: TIMED_DEGRADED_ASSIGNMENT_ID,
                    ..
                },
                ..
            }
        )));
    }

    #[test]
    fn capability_reassignment_excludes_incompatible_worker_and_uses_compatible_replacement() {
        let result = run_capability_reassignment_mission(10, 3);

        assert!(result.autonomy.objective_satisfied);
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::StartTask {
                    assignment_id: CAPABILITY_ASSIGNMENT_TWO_ID,
                    worker_id: MISSION_PACK_WORKER_THREE_ID,
                    ..
                },
                ..
            }
        )));
        assert!(!result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::StartTask {
                    assignment_id: CAPABILITY_ASSIGNMENT_TWO_ID,
                    worker_id: MISSION_PACK_WORKER_TWO_ID,
                    ..
                },
                ..
            }
        )));
    }

    #[test]
    fn sequential_recovery_resumes_interrupted_work_deterministically() {
        let result = run_sequential_recovery_mission(10, 3);

        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::ResumeTask {
                    assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert_eq!(
            result
                .autonomy
                .final_state
                .task_executions
                .get(&SEQUENTIAL_ASSIGNMENT_ONE_ID)
                .expect("sequential task should exist")
                .status,
            TaskExecutionStatus::Completed
        );
        assert!(result.autonomy.objective_satisfied);
    }

    #[test]
    fn sequential_recovery_mission_uses_shared_loop_recovery_path() {
        let result = run_sequential_recovery_mission(10, 3);

        let updates = result
            .autonomy
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::TelemetryUpdated {
                    update: TelemetryUpdate::TerrainStability { value, .. },
                } => Some(*value),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            updates,
            vec![TerrainStability::Unsafe, TerrainStability::Stable]
        );
        assert_eq!(result.autonomy.telemetry_updates, 2);

        let start_risk = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::RiskAssessed {
                        action: WorkerAction::StartTask {
                            assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("shared loop start should be risk assessed");
        let start_policy = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::PolicyAccepted {
                        action: WorkerAction::StartTask {
                            assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("shared loop start should pass policy gate");
        let start_applied = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::ActionApplied {
                        action: WorkerAction::StartTask {
                            assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("shared loop start should apply through reducer event path");
        assert!(start_risk < start_policy);
        assert!(start_policy < start_applied);

        let phases = {
            let initial_state = super::mission_pack_world();
            let goal = super::mission_pack_goal(super::MissionPackKind::SequentialRecovery);
            let policy = super::mission_pack_policy();
            let mut log = crate::event_log::EventLog::new();
            super::execute_sequential_recovery_mission_loop(
                initial_state,
                10,
                &goal,
                &policy,
                &mut log,
            )
            .ticks
            .into_iter()
            .map(|tick| tick.phase)
            .collect::<Vec<_>>()
        };
        assert!(phases.contains(&MissionPhase::Mitigate));
        assert!(phases.contains(&MissionPhase::Recover));

        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask {
                    assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::ResumeTask {
                    assignment_id: SEQUENTIAL_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert_eq!(
            replay_events(&result.autonomy.initial_state, &result.autonomy.events)
                .expect("autonomy replay should work"),
            result.autonomy.final_state
        );
    }

    #[test]
    fn phase_transition_mission_uses_expected_phase_progression() {
        assert_eq!(
            mission_pack_phase_sequence(),
            vec![
                MissionPhase::Prepare,
                MissionPhase::Execute,
                MissionPhase::Mitigate,
                MissionPhase::Recover,
                MissionPhase::Complete,
            ]
        );

        let result = run_phase_transition_mission(10, 3);
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::TelemetryUpdated {
                update: TelemetryUpdate::TerrainStability {
                    value: TerrainStability::Unsafe,
                    ..
                },
            }
        )));
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::StartTask {
                    assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        let start_risk = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::RiskAssessed {
                        action: WorkerAction::StartTask {
                            assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("template-fed start should be risk assessed");
        let start_policy = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::PolicyAccepted {
                        action: WorkerAction::StartTask {
                            assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("template-fed start should pass policy gate");
        let start_applied = result
            .autonomy
            .events
            .iter()
            .position(|event| {
                matches!(
                    event.kind,
                    EventKind::ActionApplied {
                        action: WorkerAction::StartTask {
                            assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("template-fed start should apply through reducer event path");
        assert!(start_risk < start_policy);
        assert!(start_policy < start_applied);
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::InterruptTask {
                    assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert!(result.autonomy.events.iter().any(|event| matches!(
            event.kind,
            EventKind::ActionApplied {
                action: WorkerAction::ResumeTask {
                    assignment_id: PHASE_ASSIGNMENT_ONE_ID,
                    ..
                },
                ..
            }
        )));
        assert!(result.autonomy.objective_satisfied);
    }

    #[test]
    fn phase_transition_loop_candidates_are_template_generated_only() {
        let state = super::mission_pack_world();
        let goal = super::mission_pack_goal(super::MissionPackKind::PhaseTransition);
        let telemetry = super::TelemetryState::default();
        let before = state.clone();

        let candidates = phase_transition_template_candidates(
            &state,
            &goal,
            &telemetry,
            &phase_transition_plan_templates(),
        );

        assert_eq!(state, before);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].assignment_id, PHASE_ASSIGNMENT_ONE_ID);
        assert!(state.task_executions.is_empty());
    }

    #[test]
    fn template_ineligible_candidate_cannot_bypass_capability_or_dependency_gates() {
        let state = super::mission_pack_world();
        let goal = super::mission_pack_goal(super::MissionPackKind::PhaseTransition);
        let telemetry = super::TelemetryState::default();

        let mut incompatible_candidate = mission_pack_mine_candidate(
            PHASE_ASSIGNMENT_ONE_ID,
            mission_pack_mine_task(super::MissionPackKind::PhaseTransition),
            AllocationTaskPriority::Primary,
        );
        incompatible_candidate.requirements =
            vec![CapabilityRequirement::new(WorkerCapability::Transport)];
        let incompatible_template = PlanTemplate {
            id: PlanTemplateId::new(900),
            kind: PlanTemplateKind::GenericOrderedWork,
            priority: 0,
            candidates: vec![incompatible_candidate],
        };
        assert!(phase_transition_template_candidates(
            &state,
            &goal,
            &telemetry,
            &[incompatible_template],
        )
        .is_empty());

        let mut dependency_blocked_candidate = mission_pack_mine_candidate(
            PHASE_ASSIGNMENT_ONE_ID,
            mission_pack_mine_task(super::MissionPackKind::PhaseTransition),
            AllocationTaskPriority::Primary,
        );
        dependency_blocked_candidate.dependencies = vec![TaskDependency {
            id: DependencyId::new(1),
            prerequisite_assignment_id: AssignmentId::new(999),
            required_status: DependencyRequirementStatus::Completed,
        }];
        let dependency_blocked_template = PlanTemplate {
            id: PlanTemplateId::new(901),
            kind: PlanTemplateKind::GenericOrderedWork,
            priority: 0,
            candidates: vec![dependency_blocked_candidate],
        };
        assert!(phase_transition_template_candidates(
            &state,
            &goal,
            &telemetry,
            &[dependency_blocked_template],
        )
        .is_empty());
    }
}
