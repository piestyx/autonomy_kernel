use autonomy_core::{AssignmentId, Tick};
use autonomy_sim::{
    allocate_resources_with_context, evaluate_mission_goal, evaluate_mission_outcome,
    evaluate_mission_phase, replan_for_risk_shift_with_context, task_recovery_decision_to_action,
    ActionPolicy, AllocationCandidateTask, AllocationResult, AllocationWorker, CapabilityContext,
    ControllerRiskState, DependencyContext, LocalAutonomyDecision, MissionExecutionDisposition,
    MissionGoal, MissionGoalStatus, MissionOutcomeEvaluation, MissionOutcomeExecutionState,
    MissionOutcomeInput, MissionOutcomeRecoveryState, MissionPhase, MissionPhaseEvaluation,
    MissionPhaseExecutionState, MissionPhaseInput, MissionPhaseReason, MissionPhaseRiskState,
    MissionRiskLevel, RiskReplanningInput, TaskRecoveryDecision, TaskRecoveryDecisionType,
    WorkerAction, WorldState,
};

use crate::{
    controller_harness::{
        execute_before_telemetry, ControllerExecutionInput, ControllerExecutionOutcome,
        ControllerExecutionStatus, TaskRiskProjection,
    },
    event_log::{
        record_action_with_policy, record_risk_assessed, record_risk_blocked_action, EventLog,
        ExecutionError,
    },
    risk::{gate_task_execution_risk, RiskAssessment, TaskExecutionRiskGate},
    telemetry::{apply_due_telemetry_updates, TelemetryState, TelemetryUpdate, TerrainStability},
    verification::verify_replay,
};

pub struct MissionExecutionLoopInput<'a, BuildWorkers, BuildCandidates, BuildRecovery>
where
    BuildWorkers: Fn(&WorldState, &TelemetryState) -> Vec<AllocationWorker>,
    BuildCandidates: Fn(&WorldState, &TelemetryState) -> Vec<AllocationCandidateTask>,
    BuildRecovery: Fn(
        &WorldState,
        &autonomy_sim::MissionEvaluation,
        &AllocationResult,
        &CapabilityContext,
        &DependencyContext,
        &TelemetryState,
    ) -> Option<TaskRecoveryDecision>,
{
    pub initial_state: WorldState,
    pub max_ticks: u32,
    pub goal: &'a MissionGoal,
    pub initial_telemetry: TelemetryState,
    pub telemetry_updates: &'a [TelemetryUpdate],
    pub policy: &'a ActionPolicy,
    pub task_risk_projections: &'a [TaskRiskProjection],
    pub build_workers: BuildWorkers,
    pub build_candidates: BuildCandidates,
    pub evaluate_recovery: BuildRecovery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionExecutionLoopResult {
    pub initial_tick: Tick,
    pub final_state: WorldState,
    pub final_telemetry: TelemetryState,
    pub stop_reason: MissionExecutionStopReason,
    pub outcome: MissionOutcomeEvaluation,
    pub replay_verified: bool,
    pub ticks: Vec<MissionExecutionTick>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionExecutionStopReason {
    Complete,
    Blocked,
    Failed,
    MaxTicks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionExecutionTick {
    pub tick: Tick,
    pub mission_status: MissionGoalStatus,
    pub phase: MissionPhase,
    pub phase_reason: MissionPhaseReason,
    pub controller_risk: ControllerRiskState,
    pub allocation_count: usize,
    pub recovery: Option<TaskRecoveryDecision>,
    pub recovery_outcome: Option<MissionRecoveryExecutionOutcome>,
    pub decisions: Vec<LocalAutonomyDecision>,
    pub controller_outcomes: Vec<ControllerExecutionOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionRecoveryExecutionOutcome {
    pub action: Option<WorkerAction>,
    pub assignment_id: Option<AssignmentId>,
    pub status: MissionRecoveryExecutionStatus,
    pub risk_assessment: Option<RiskAssessment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionRecoveryExecutionStatus {
    NoAction,
    Applied,
    RiskBlocked,
    PolicyRejected,
    ReducerRejected,
}

pub fn execute_mission_loop<BuildWorkers, BuildCandidates, BuildRecovery>(
    input: MissionExecutionLoopInput<'_, BuildWorkers, BuildCandidates, BuildRecovery>,
    log: &mut EventLog,
) -> MissionExecutionLoopResult
where
    BuildWorkers: Fn(&WorldState, &TelemetryState) -> Vec<AllocationWorker>,
    BuildCandidates: Fn(&WorldState, &TelemetryState) -> Vec<AllocationCandidateTask>,
    BuildRecovery: Fn(
        &WorldState,
        &autonomy_sim::MissionEvaluation,
        &AllocationResult,
        &CapabilityContext,
        &DependencyContext,
        &TelemetryState,
    ) -> Option<TaskRecoveryDecision>,
{
    let initial_state = input.initial_state.clone();
    let initial_tick = initial_state.tick;
    let mut state = input.initial_state;
    let mut telemetry = input.initial_telemetry;
    let mut applied_updates = vec![false; input.telemetry_updates.len()];
    let mut previous_risk = controller_risk_from_telemetry(&telemetry);
    let mut ticks = Vec::new();
    let mut stop_reason = MissionExecutionStopReason::MaxTicks;

    for _ in 0..input.max_ticks {
        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            input.telemetry_updates,
            &mut applied_updates,
        ) {
            crate::event_log::record_telemetry_updated(log, state.tick, update);
        }

        let current_risk = controller_risk_from_telemetry(&telemetry);
        let workers = (input.build_workers)(&state, &telemetry);
        let candidates = (input.build_candidates)(&state, &telemetry);
        let capability_context =
            CapabilityContext::from_world_allocation_inputs(&state, &workers, &candidates);
        let dependency_context = DependencyContext::from_candidate_tasks(&candidates);
        let mission = evaluate_mission_goal(
            &state,
            input.goal,
            mission_risk_from_telemetry(&telemetry),
            MissionExecutionDisposition::Clear,
        );
        let allocation = allocate_resources_with_context(
            &state,
            &mission,
            &workers,
            &candidates,
            &capability_context,
            &dependency_context,
        );
        let recovery = (input.evaluate_recovery)(
            &state,
            &mission,
            &allocation,
            &capability_context,
            &dependency_context,
            &telemetry,
        );
        let phase = evaluate_phase(&state, &mission, &allocation, recovery.as_ref(), &telemetry);

        let mut tick = MissionExecutionTick {
            tick: state.tick,
            mission_status: mission.status,
            phase: phase.phase,
            phase_reason: phase.reason,
            controller_risk: current_risk,
            allocation_count: allocation.allocations.len(),
            recovery: recovery.clone(),
            recovery_outcome: None,
            decisions: Vec::new(),
            controller_outcomes: Vec::new(),
        };

        if phase.phase == MissionPhase::Complete {
            stop_reason = MissionExecutionStopReason::Complete;
            ticks.push(tick);
            break;
        }

        if recovery
            .as_ref()
            .is_some_and(|recovery| task_recovery_decision_to_action(recovery).is_some())
        {
            let recovery = recovery.as_ref().expect("recovery was checked above");
            let execution = execute_recovery_decision(
                &state,
                log,
                recovery,
                input.policy,
                &telemetry,
                input.task_risk_projections,
            );
            match execution.outcome.status {
                MissionRecoveryExecutionStatus::Applied => {
                    state = execution
                        .next_state
                        .expect("applied recovery execution returns next state");
                }
                MissionRecoveryExecutionStatus::RiskBlocked => {
                    stop_reason = MissionExecutionStopReason::Blocked;
                }
                MissionRecoveryExecutionStatus::PolicyRejected
                | MissionRecoveryExecutionStatus::ReducerRejected => {
                    stop_reason = MissionExecutionStopReason::Failed;
                }
                MissionRecoveryExecutionStatus::NoAction => {}
            }
            tick.recovery_outcome = Some(execution.outcome);
            ticks.push(tick);

            if stop_reason != MissionExecutionStopReason::MaxTicks {
                break;
            }
            previous_risk = current_risk;
            continue;
        }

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

        let next_update = input
            .telemetry_updates
            .iter()
            .map(|update| update.tick())
            .filter(|tick| *tick > state.tick)
            .min();
        let execution = execute_before_telemetry(
            &state,
            log,
            ControllerExecutionInput {
                mission: &mission,
                risk: current_risk,
                allocation: &allocation,
                capability_context: &capability_context,
                dependency_context: &dependency_context,
                telemetry: &telemetry,
                policy: input.policy,
                task_risk_projections: input.task_risk_projections,
            },
            replanning.decisions,
            next_update,
        );
        tick.decisions = execution.decisions;
        tick.controller_outcomes = execution.outcomes;
        state = execution.final_state;

        if tick
            .controller_outcomes
            .iter()
            .any(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
        {
            stop_reason = MissionExecutionStopReason::Blocked;
        } else if tick.controller_outcomes.iter().any(|outcome| {
            matches!(
                outcome.status,
                ControllerExecutionStatus::PolicyRejected(_)
                    | ControllerExecutionStatus::ReducerRejected(_)
            )
        }) {
            stop_reason = MissionExecutionStopReason::Failed;
        } else if should_stop_blocked(&phase, &tick) {
            stop_reason = MissionExecutionStopReason::Blocked;
        }

        ticks.push(tick);

        if stop_reason != MissionExecutionStopReason::MaxTicks {
            break;
        }
    }

    let replay_verified = verify_replay(&initial_state, log.events(), &state).is_ok();
    let outcome = evaluate_loop_outcome(
        &state,
        &telemetry,
        input.goal,
        initial_tick,
        input.max_ticks,
        &ticks,
    );

    MissionExecutionLoopResult {
        initial_tick,
        final_state: state,
        final_telemetry: telemetry,
        stop_reason,
        outcome,
        replay_verified,
        ticks,
    }
}

fn evaluate_loop_outcome(
    state: &WorldState,
    telemetry: &TelemetryState,
    goal: &MissionGoal,
    initial_tick: Tick,
    max_ticks: u32,
    ticks: &[MissionExecutionTick],
) -> MissionOutcomeEvaluation {
    let mission = evaluate_mission_goal(
        state,
        goal,
        mission_risk_from_telemetry(telemetry),
        MissionExecutionDisposition::Clear,
    );
    let executions = state.task_executions.values().cloned().collect::<Vec<_>>();
    let max_tick = Tick::new(
        initial_tick
            .value()
            .checked_add(u64::from(max_ticks))
            .expect("mission loop max tick remains within tick bounds"),
    );
    let (phase, phase_reason) = ticks
        .last()
        .map(|tick| (tick.phase, tick.phase_reason))
        .unwrap_or_else(|| terminal_phase_for_mission(mission.status));

    evaluate_mission_outcome(MissionOutcomeInput {
        current_tick: state.tick,
        max_tick,
        mission: &mission,
        phase,
        phase_reason,
        executions: &executions,
        recovery: outcome_recovery_state(ticks),
        allocation_available: ticks.last().is_some_and(|tick| tick.allocation_count > 0),
        execution: outcome_execution_state(ticks),
    })
}

fn terminal_phase_for_mission(status: MissionGoalStatus) -> (MissionPhase, MissionPhaseReason) {
    match status {
        MissionGoalStatus::Satisfied => {
            (MissionPhase::Complete, MissionPhaseReason::MissionSatisfied)
        }
        MissionGoalStatus::Unsafe => (MissionPhase::Mitigate, MissionPhaseReason::MissionUnsafe),
        MissionGoalStatus::Blocked => (MissionPhase::Blocked, MissionPhaseReason::MissionBlocked),
        MissionGoalStatus::Pending | MissionGoalStatus::InProgress => {
            (MissionPhase::Blocked, MissionPhaseReason::NoSafeWork)
        }
    }
}

fn outcome_recovery_state(ticks: &[MissionExecutionTick]) -> MissionOutcomeRecoveryState {
    let Some(recovery) = ticks.last().and_then(|tick| tick.recovery.as_ref()) else {
        return MissionOutcomeRecoveryState::None;
    };

    if matches!(
        recovery.decision,
        TaskRecoveryDecisionType::ResumeInterruptedWork { .. }
            | TaskRecoveryDecisionType::StartReplacementWork { .. }
    ) {
        MissionOutcomeRecoveryState::Available
    } else {
        MissionOutcomeRecoveryState::Unavailable
    }
}

fn outcome_execution_state(ticks: &[MissionExecutionTick]) -> MissionOutcomeExecutionState {
    if ticks.iter().any(|tick| {
        tick.recovery_outcome.as_ref().is_some_and(|outcome| {
            outcome.status == MissionRecoveryExecutionStatus::ReducerRejected
        }) || tick.controller_outcomes.iter().any(|outcome| {
            matches!(
                outcome.status,
                ControllerExecutionStatus::ReducerRejected(_)
            )
        })
    }) {
        return MissionOutcomeExecutionState::ReducerRejected;
    }

    if ticks.iter().any(|tick| {
        tick.recovery_outcome
            .as_ref()
            .is_some_and(|outcome| outcome.status == MissionRecoveryExecutionStatus::PolicyRejected)
            || tick.controller_outcomes.iter().any(|outcome| {
                matches!(outcome.status, ControllerExecutionStatus::PolicyRejected(_))
            })
    }) {
        return MissionOutcomeExecutionState::PolicyRejected;
    }

    if ticks.iter().any(|tick| {
        tick.recovery_outcome
            .as_ref()
            .is_some_and(|outcome| outcome.status == MissionRecoveryExecutionStatus::RiskBlocked)
            || tick
                .controller_outcomes
                .iter()
                .any(|outcome| outcome.status == ControllerExecutionStatus::RiskBlocked)
    }) {
        return MissionOutcomeExecutionState::RiskBlocked;
    }

    MissionOutcomeExecutionState::Clear
}

fn evaluate_phase(
    state: &WorldState,
    mission: &autonomy_sim::MissionEvaluation,
    allocation: &AllocationResult,
    recovery: Option<&TaskRecoveryDecision>,
    telemetry: &TelemetryState,
) -> MissionPhaseEvaluation {
    evaluate_mission_phase(
        state,
        MissionPhaseInput {
            current_tick: state.tick,
            mission,
            risk: phase_risk_from_telemetry(telemetry),
            allocation,
            recovery,
            execution: MissionPhaseExecutionState::Clear,
        },
    )
}

fn execute_recovery_decision(
    state: &WorldState,
    log: &mut EventLog,
    recovery: &TaskRecoveryDecision,
    policy: &ActionPolicy,
    telemetry: &TelemetryState,
    projections: &[TaskRiskProjection],
) -> RecoveryExecution {
    let action = task_recovery_decision_to_action(recovery);
    let assignment_id = action.as_ref().and_then(action_assignment_id);
    let Some(action) = action else {
        return RecoveryExecution {
            outcome: MissionRecoveryExecutionOutcome {
                action: None,
                assignment_id,
                status: MissionRecoveryExecutionStatus::NoAction,
                risk_assessment: None,
            },
            next_state: None,
        };
    };

    let projected_action = assignment_id.and_then(|assignment_id| {
        projections
            .iter()
            .find(|projection| projection.assignment_id == assignment_id)
            .map(|projection| projection.projected_action.clone())
    });
    let gate = gate_task_execution_risk(telemetry, &action, projected_action.as_ref());
    let assessment = match gate {
        TaskExecutionRiskGate::Allowed { assessment } => assessment,
        TaskExecutionRiskGate::Blocked { assessment } => {
            record_risk_assessed(log, state.tick, action.clone(), assessment.clone());
            record_risk_blocked_action(log, state.tick, action.clone(), assessment.clone());
            return RecoveryExecution {
                outcome: MissionRecoveryExecutionOutcome {
                    action: Some(action),
                    assignment_id,
                    status: MissionRecoveryExecutionStatus::RiskBlocked,
                    risk_assessment: Some(assessment),
                },
                next_state: None,
            };
        }
    };

    record_risk_assessed(log, state.tick, action.clone(), assessment.clone());
    let (status, next_state) =
        match record_action_with_policy(state, log, action.clone(), assignment_id, policy) {
            Ok(next_state) => (MissionRecoveryExecutionStatus::Applied, Some(next_state)),
            Err(ExecutionError::Policy(_)) => {
                (MissionRecoveryExecutionStatus::PolicyRejected, None)
            }
            Err(ExecutionError::Sim(_)) => (MissionRecoveryExecutionStatus::ReducerRejected, None),
        };

    RecoveryExecution {
        outcome: MissionRecoveryExecutionOutcome {
            action: Some(action),
            assignment_id,
            status,
            risk_assessment: Some(assessment),
        },
        next_state,
    }
}

struct RecoveryExecution {
    outcome: MissionRecoveryExecutionOutcome,
    next_state: Option<WorldState>,
}

fn action_assignment_id(action: &WorkerAction) -> Option<AssignmentId> {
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

fn should_stop_blocked(phase: &MissionPhaseEvaluation, tick: &MissionExecutionTick) -> bool {
    phase.phase == MissionPhase::Blocked
        && tick
            .controller_outcomes
            .iter()
            .all(|outcome| outcome.status == ControllerExecutionStatus::NoAction)
}

fn controller_risk_from_telemetry(telemetry: &TelemetryState) -> ControllerRiskState {
    match telemetry.terrain_stability {
        TerrainStability::Stable => ControllerRiskState::Nominal,
        TerrainStability::Degraded => ControllerRiskState::Caution,
        TerrainStability::Unsafe => ControllerRiskState::Unsafe,
    }
}

fn mission_risk_from_telemetry(telemetry: &TelemetryState) -> MissionRiskLevel {
    match telemetry.terrain_stability {
        TerrainStability::Stable => MissionRiskLevel::Nominal,
        TerrainStability::Degraded => MissionRiskLevel::Caution,
        TerrainStability::Unsafe => MissionRiskLevel::Blocked,
    }
}

fn phase_risk_from_telemetry(telemetry: &TelemetryState) -> MissionPhaseRiskState {
    match telemetry.terrain_stability {
        TerrainStability::Stable | TerrainStability::Degraded => MissionPhaseRiskState::Safe,
        TerrainStability::Unsafe => MissionPhaseRiskState::Unsafe,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use autonomy_core::{
        AssignmentId, DecisionId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId,
        TaskId, Tick, WorkerId,
    };
    use autonomy_sim::{
        ActionPolicy, AllocationCandidateTask, AllocationTaskPriority, AllocationWorker,
        AllocationWorkerStatus, CapabilityRequirement, MissionContinuationCondition, MissionGoal,
        MissionGoalKind, MissionOutcomeReason, MissionOutcomeStatus, MissionSafetyPriority,
        ResourceKind, ResourceNode, Storage, Task, TaskDuration, TaskExecutionStatus, TaskKind,
        TaskRecoveryMode, TaskRecoveryRiskState, Worker, WorkerAction, WorkerCapability,
        WorkerRole, WorkerStatus, WorldState,
    };

    use super::{
        execute_mission_loop, MissionExecutionLoopInput, MissionExecutionStopReason,
        MissionRecoveryExecutionStatus,
    };
    use crate::{
        controller_harness::TaskRiskProjection,
        event_log::{record_objective_accepted, EventKind, EventLog},
        telemetry::{PowerMargin, TelemetryState, TelemetryUpdate},
    };

    const OBJECTIVE_ID: ObjectiveId = ObjectiveId(901);
    const TASK_ID: TaskId = TaskId(902);
    const ASSIGNMENT_ID: AssignmentId = AssignmentId(903);
    const SECOND_ASSIGNMENT_ID: AssignmentId = AssignmentId(904);
    const SECOND_TASK_ID: TaskId = TaskId(905);
    const WORKER_ID: WorkerId = WorkerId(1);
    const SECOND_WORKER_ID: WorkerId = WorkerId(2);
    const NODE_ID: ResourceNodeId = ResourceNodeId(1);
    const SECOND_NODE_ID: ResourceNodeId = ResourceNodeId(2);
    const STORAGE_ID: StorageId = StorageId(1);

    fn world() -> WorldState {
        let mut state = WorldState::new();
        state.workers.insert(
            WORKER_ID,
            Worker {
                id: WORKER_ID,
                role: WorkerRole::Miner,
                position: Position::new(1, 0),
                battery: Quantity::new(10),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.resource_nodes.insert(
            NODE_ID,
            ResourceNode {
                id: NODE_ID,
                kind: ResourceKind::Iron,
                position: Position::new(2, 0),
                remaining: Quantity::new(50),
            },
        );
        state.storage.insert(
            STORAGE_ID,
            Storage {
                id: STORAGE_ID,
                position: Position::new(0, 0),
                inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::ZERO)]),
            },
        );
        state
    }

    fn two_worker_world() -> WorldState {
        let mut state = world();
        state.workers.insert(
            SECOND_WORKER_ID,
            Worker {
                id: SECOND_WORKER_ID,
                role: WorkerRole::Miner,
                position: Position::new(0, 1),
                battery: Quantity::new(10),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.resource_nodes.insert(
            SECOND_NODE_ID,
            ResourceNode {
                id: SECOND_NODE_ID,
                kind: ResourceKind::Iron,
                position: Position::new(0, 2),
                remaining: Quantity::new(50),
            },
        );
        state
    }

    fn goal(target_quantity: Quantity) -> MissionGoal {
        MissionGoal {
            id: OBJECTIVE_ID,
            name: "mission-loop-test",
            kind: MissionGoalKind::MaintainStockpile {
                storage_id: STORAGE_ID,
                resource: ResourceKind::Iron,
                target_quantity,
            },
            safety: MissionSafetyPriority::CautionAllowed,
            continuation: MissionContinuationCondition::WhileFeasible,
            required_worker_role: WorkerRole::Miner,
        }
    }

    fn task() -> Task {
        Task {
            id: TASK_ID,
            objective_id: OBJECTIVE_ID,
            decision_id: Some(DecisionId::new(901)),
            kind: TaskKind::MineResource {
                resource: ResourceKind::Iron,
                quantity: Quantity::new(10),
                node_id: NODE_ID,
            },
        }
    }

    fn second_task() -> Task {
        Task {
            id: SECOND_TASK_ID,
            objective_id: OBJECTIVE_ID,
            decision_id: Some(DecisionId::new(902)),
            kind: TaskKind::MineResource {
                resource: ResourceKind::Iron,
                quantity: Quantity::new(10),
                node_id: SECOND_NODE_ID,
            },
        }
    }

    fn policy() -> ActionPolicy {
        ActionPolicy {
            min_battery_reserve: Some(Quantity::ZERO),
            allow_disable_worker: false,
            allow_repair_worker: false,
            max_mine_quantity: Some(Quantity::new(10)),
        }
    }

    fn workers(state: &WorldState, _telemetry: &TelemetryState) -> Vec<AllocationWorker> {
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
                capabilities: vec![WorkerCapability::Mine],
            })
            .collect()
    }

    fn candidates(state: &WorldState, _telemetry: &TelemetryState) -> Vec<AllocationCandidateTask> {
        vec![AllocationCandidateTask {
            assignment_id: ASSIGNMENT_ID,
            task: task(),
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: state.task_executions.contains_key(&ASSIGNMENT_ID),
            unsafe_to_allocate: false,
        }]
    }

    fn two_candidates(
        state: &WorldState,
        _telemetry: &TelemetryState,
    ) -> Vec<AllocationCandidateTask> {
        [
            (ASSIGNMENT_ID, task()),
            (SECOND_ASSIGNMENT_ID, second_task()),
        ]
        .into_iter()
        .map(|(assignment_id, task)| AllocationCandidateTask {
            assignment_id,
            task,
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: state.task_executions.contains_key(&assignment_id),
            unsafe_to_allocate: false,
        })
        .collect()
    }

    fn run_loop(
        state: WorldState,
        target_quantity: Quantity,
        telemetry: TelemetryState,
        telemetry_updates: &[TelemetryUpdate],
        max_ticks: u32,
    ) -> (EventLog, super::MissionExecutionLoopResult) {
        let goal = goal(target_quantity);
        let policy = policy();
        let mut log = EventLog::new();
        record_objective_accepted(
            &mut log,
            state.tick,
            autonomy_sim::Objective {
                id: OBJECTIVE_ID,
                kind: autonomy_sim::ObjectiveKind::MaintainStockpile {
                    resource: ResourceKind::Iron,
                    minimum: target_quantity,
                },
            },
        );

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: state,
                max_ticks,
                goal: &goal,
                initial_telemetry: telemetry,
                telemetry_updates,
                policy: &policy,
                task_risk_projections: &[],
                build_workers: workers,
                build_candidates: candidates,
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );
        (log, result)
    }

    #[test]
    fn loop_progresses_ticks_deterministically() {
        let (_, first) = run_loop(
            world(),
            Quantity::new(10),
            TelemetryState::default(),
            &[],
            2,
        );
        let (_, second) = run_loop(
            world(),
            Quantity::new(10),
            TelemetryState::default(),
            &[],
            2,
        );

        assert_eq!(first, second);
        assert_eq!(first.initial_tick, Tick::ZERO);
        assert_eq!(first.final_state.tick, Tick::new(2));
        assert_eq!(first.ticks.len(), 2);
        assert!(first.replay_verified);
    }

    #[test]
    fn loop_stops_complete_when_mission_is_satisfied() {
        let mut state = world();
        state
            .storage
            .get_mut(&STORAGE_ID)
            .expect("storage exists")
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(10));

        let (_, result) = run_loop(state, Quantity::new(10), TelemetryState::default(), &[], 4);

        assert_eq!(result.stop_reason, MissionExecutionStopReason::Complete);
        assert_eq!(result.outcome.status, MissionOutcomeStatus::Complete);
        assert_eq!(
            result.outcome.reason,
            MissionOutcomeReason::ObjectiveSatisfied
        );
        assert_eq!(result.final_state.tick, Tick::ZERO);
        assert_eq!(result.ticks.len(), 1);
    }

    #[test]
    fn loop_stops_blocked_when_no_safe_compatible_work_exists() {
        let state = world();
        let goal = goal(Quantity::new(10));
        let policy = policy();
        let mut log = EventLog::new();

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: state,
                max_ticks: 4,
                goal: &goal,
                initial_telemetry: TelemetryState::default(),
                telemetry_updates: &[],
                policy: &policy,
                task_risk_projections: &[],
                build_workers: workers,
                build_candidates: |_, _| Vec::new(),
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );

        assert_eq!(result.stop_reason, MissionExecutionStopReason::Blocked);
        assert_eq!(result.outcome.status, MissionOutcomeStatus::BlockedTerminal);
        assert_eq!(
            result.outcome.reason,
            MissionOutcomeReason::NoSafeRecoveryOrAllocation
        );
        assert_eq!(result.ticks[0].allocation_count, 0);
    }

    #[test]
    fn loop_risk_blocks_before_reducer_mutation() {
        let state = world();
        let goal = goal(Quantity::new(10));
        let policy = policy();
        let telemetry = TelemetryState {
            power_margin: PowerMargin::Critical,
            ..TelemetryState::default()
        };
        let projections = [TaskRiskProjection {
            assignment_id: ASSIGNMENT_ID,
            projected_action: WorkerAction::Mine {
                worker_id: WORKER_ID,
                node_id: NODE_ID,
                quantity: Quantity::new(10),
            },
        }];
        let mut log = EventLog::new();

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: state,
                max_ticks: 4,
                goal: &goal,
                initial_telemetry: telemetry,
                telemetry_updates: &[],
                policy: &policy,
                task_risk_projections: &projections,
                build_workers: workers,
                build_candidates: candidates,
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );

        assert_eq!(result.stop_reason, MissionExecutionStopReason::Blocked);
        assert_eq!(result.final_state.tick, Tick::ZERO);
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
        assert!(!log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRequested { .. })));
    }

    #[test]
    fn loop_applies_risk_shift_before_progress_reducer_mutation() {
        let goal = goal(Quantity::new(10));
        let policy = policy();
        let projections = [TaskRiskProjection {
            assignment_id: ASSIGNMENT_ID,
            projected_action: WorkerAction::Mine {
                worker_id: WORKER_ID,
                node_id: NODE_ID,
                quantity: Quantity::new(10),
            },
        }];
        let telemetry_updates = [TelemetryUpdate::PowerMargin {
            tick: Tick::new(1),
            value: PowerMargin::Critical,
        }];
        let mut log = EventLog::new();

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: world(),
                max_ticks: 3,
                goal: &goal,
                initial_telemetry: TelemetryState::default(),
                telemetry_updates: &telemetry_updates,
                policy: &policy,
                task_risk_projections: &projections,
                build_workers: workers,
                build_candidates: candidates,
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );

        assert_eq!(result.stop_reason, MissionExecutionStopReason::Blocked);
        assert_eq!(result.final_state.tick, Tick::new(1));
        assert_eq!(
            result
                .final_state
                .task_executions
                .get(&ASSIGNMENT_ID)
                .expect("task started before risk shift")
                .status,
            TaskExecutionStatus::InProgress
        );
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn controller_decisions_execute_through_harness() {
        let (log, result) = run_loop(
            world(),
            Quantity::new(10),
            TelemetryState::default(),
            &[],
            1,
        );

        assert_eq!(result.final_state.tick, Tick::new(1));
        assert!(result.ticks[0]
            .controller_outcomes
            .iter()
            .any(|outcome| outcome.status == crate::ControllerExecutionStatus::Applied));
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::PolicyAccepted { .. })));
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
    }

    #[test]
    fn a_mid_batch_fault_prevents_the_second_worker_starting() {
        let mut log = EventLog::new();
        let projections = [
            (ASSIGNMENT_ID, WORKER_ID, NODE_ID),
            (SECOND_ASSIGNMENT_ID, SECOND_WORKER_ID, SECOND_NODE_ID),
        ]
        .map(|(assignment_id, worker_id, node_id)| TaskRiskProjection {
            assignment_id,
            projected_action: WorkerAction::Mine {
                worker_id,
                node_id,
                quantity: Quantity::new(10),
            },
        });
        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: two_worker_world(),
                max_ticks: 3,
                goal: &goal(Quantity::new(20)),
                initial_telemetry: TelemetryState::default(),
                telemetry_updates: &[TelemetryUpdate::PowerMargin {
                    tick: Tick::new(1),
                    value: PowerMargin::Critical,
                }],
                policy: &policy(),
                task_risk_projections: &projections,
                build_workers: workers,
                build_candidates: two_candidates,
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );
        assert_eq!(result.final_state.tick, Tick::new(1));
        assert_eq!(result.final_telemetry.power_margin, PowerMargin::Critical);
        assert_eq!(result.ticks[0].controller_outcomes.len(), 1);
        assert_eq!(result.ticks[0].decisions.len(), 1);
        assert!(!result
            .final_state
            .task_executions
            .contains_key(&SECOND_ASSIGNMENT_ID));
        assert_eq!(result.stop_reason, MissionExecutionStopReason::Blocked);
        assert!(result.replay_verified);
    }

    #[test]
    fn multiple_controller_decisions_keep_deterministic_order() {
        let goal = goal(Quantity::new(20));
        let policy = policy();
        let mut log = EventLog::new();

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: two_worker_world(),
                max_ticks: 1,
                goal: &goal,
                initial_telemetry: TelemetryState::default(),
                telemetry_updates: &[],
                policy: &policy,
                task_risk_projections: &[],
                build_workers: workers,
                build_candidates: two_candidates,
                evaluate_recovery: |_, _, _, _, _, _| None,
            },
            &mut log,
        );

        let assignment_ids = result.ticks[0]
            .controller_outcomes
            .iter()
            .filter_map(|outcome| outcome.assignment_id)
            .collect::<Vec<_>>();

        assert_eq!(assignment_ids, vec![ASSIGNMENT_ID, SECOND_ASSIGNMENT_ID]);
        assert_eq!(result.final_state.tick, Tick::new(2));
        assert!(result.replay_verified);
    }

    #[test]
    fn recovery_path_can_resume_existing_interrupted_work() {
        let mut state = world();
        let goal = goal(Quantity::new(10));
        let policy = policy();
        let mut log = EventLog::new();

        let start = WorkerAction::StartTask {
            task_id: TASK_ID,
            assignment_id: ASSIGNMENT_ID,
            worker_id: WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        state = autonomy_sim::apply_action(&state, &start).expect("start task applies");
        state = autonomy_sim::apply_action(
            &state,
            &WorkerAction::InterruptTask {
                assignment_id: ASSIGNMENT_ID,
                worker_id: WORKER_ID,
            },
        )
        .expect("interrupt applies");

        let result = execute_mission_loop(
            MissionExecutionLoopInput {
                initial_state: state,
                max_ticks: 1,
                goal: &goal,
                initial_telemetry: TelemetryState::default(),
                telemetry_updates: &[],
                policy: &policy,
                task_risk_projections: &[],
                build_workers: workers,
                build_candidates: candidates,
                evaluate_recovery: |state,
                                    mission,
                                    allocation,
                                    capability_context,
                                    dependency_context,
                                    _| {
                    Some(autonomy_sim::evaluate_task_recovery_with_context(
                        state,
                        mission,
                        TaskRecoveryRiskState::Safe,
                        allocation,
                        capability_context,
                        dependency_context,
                        ASSIGNMENT_ID,
                        TaskRecoveryMode::PreserveProgress,
                    ))
                },
            },
            &mut log,
        );

        assert_eq!(result.final_state.tick, Tick::new(3));
        assert_eq!(
            result
                .final_state
                .task_executions
                .get(&ASSIGNMENT_ID)
                .expect("execution exists")
                .status,
            TaskExecutionStatus::InProgress
        );
        assert_eq!(
            result.ticks[0]
                .recovery_outcome
                .as_ref()
                .expect("recovery outcome exists")
                .status,
            MissionRecoveryExecutionStatus::Applied
        );
    }
}
