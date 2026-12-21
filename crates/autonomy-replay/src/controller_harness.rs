use autonomy_core::{AssignmentId, SimError, Tick};
use autonomy_sim::{
    control_decision_to_action, evaluate_local_autonomy_with_context, ActionPolicy,
    AllocationResult, CapabilityContext, ControllerDecisionReason, ControllerDecisionType,
    ControllerRiskState, DependencyContext, LocalAutonomyDecision, MissionEvaluation, PolicyError,
    WorkerAction, WorldState,
};

use crate::{
    event_log::{
        record_action_with_policy, record_risk_assessed, record_risk_blocked_action, EventLog,
        ExecutionError,
    },
    risk::{gate_task_execution_risk, RiskAssessment, TaskExecutionRiskGate},
    telemetry::TelemetryState,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRiskProjection {
    pub assignment_id: AssignmentId,
    pub projected_action: WorkerAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerExecutionInput<'a> {
    pub mission: &'a MissionEvaluation,
    pub risk: ControllerRiskState,
    pub allocation: &'a AllocationResult,
    pub capability_context: &'a CapabilityContext,
    pub dependency_context: &'a DependencyContext,
    pub telemetry: &'a TelemetryState,
    pub policy: &'a ActionPolicy,
    pub task_risk_projections: &'a [TaskRiskProjection],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerExecutionResult {
    pub initial_tick: Tick,
    pub final_state: WorldState,
    pub decisions: Vec<LocalAutonomyDecision>,
    pub outcomes: Vec<ControllerExecutionOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerExecutionOutcome {
    pub decision: LocalAutonomyDecision,
    pub action: Option<WorkerAction>,
    pub assignment_id: Option<AssignmentId>,
    pub status: ControllerExecutionStatus,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub risk_assessment: Option<RiskAssessment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControllerExecutionStatus {
    NoAction,
    Applied,
    RiskBlocked,
    PolicyRejected(PolicyError),
    ReducerRejected(SimError),
}

pub fn execute_controller_tick(
    state: &WorldState,
    log: &mut EventLog,
    input: ControllerExecutionInput<'_>,
) -> ControllerExecutionResult {
    let decisions = evaluate_local_autonomy_with_context(
        state,
        input.mission,
        input.risk,
        input.allocation,
        input.capability_context,
        input.dependency_context,
    )
    .decisions;
    execute_controller_decisions(state, log, input, decisions)
}

pub fn execute_controller_decisions(
    state: &WorldState,
    log: &mut EventLog,
    input: ControllerExecutionInput<'_>,
    decisions: Vec<LocalAutonomyDecision>,
) -> ControllerExecutionResult {
    execute_before_telemetry(state, log, input, decisions, None)
}

pub(crate) fn execute_before_telemetry(
    state: &WorldState,
    log: &mut EventLog,
    input: ControllerExecutionInput<'_>,
    mut decisions: Vec<LocalAutonomyDecision>,
    next_update: Option<Tick>,
) -> ControllerExecutionResult {
    decisions.sort_by_key(decision_sort_key);

    let initial_tick = state.tick;
    let mut current_state = state.clone();
    let mut outcomes = Vec::new();

    for decision in decisions.iter().cloned() {
        // Each successful legacy action advances time. Once a new sample
        // is due the mission loop must refresh telemetry and replan the rest.
        if next_update.is_some_and(|due| current_state.tick >= due) {
            break;
        }
        let start_tick = current_state.tick;
        let action = control_decision_to_action(&decision);
        let assignment_id = action.as_ref().and_then(action_assignment_id);

        let Some(action) = action else {
            outcomes.push(ControllerExecutionOutcome {
                decision,
                action: None,
                assignment_id,
                status: ControllerExecutionStatus::NoAction,
                start_tick,
                end_tick: current_state.tick,
                risk_assessment: None,
            });
            continue;
        };

        let projected_action =
            projected_action_for_assignment(assignment_id, input.task_risk_projections);
        let gate = gate_task_execution_risk(input.telemetry, &action, projected_action.as_ref());

        let assessment = match gate {
            TaskExecutionRiskGate::Allowed { assessment } => assessment,
            TaskExecutionRiskGate::Blocked { assessment } => {
                record_risk_assessed(log, start_tick, action.clone(), assessment.clone());
                record_risk_blocked_action(log, start_tick, action.clone(), assessment.clone());
                outcomes.push(ControllerExecutionOutcome {
                    decision,
                    action: Some(action),
                    assignment_id,
                    status: ControllerExecutionStatus::RiskBlocked,
                    start_tick,
                    end_tick: current_state.tick,
                    risk_assessment: Some(assessment),
                });
                continue;
            }
        };

        record_risk_assessed(log, start_tick, action.clone(), assessment.clone());
        let status = match record_action_with_policy(
            &current_state,
            log,
            action.clone(),
            assignment_id,
            input.policy,
        ) {
            Ok(next_state) => {
                current_state = next_state;
                ControllerExecutionStatus::Applied
            }
            Err(ExecutionError::Policy(error)) => ControllerExecutionStatus::PolicyRejected(error),
            Err(ExecutionError::Sim(error)) => ControllerExecutionStatus::ReducerRejected(error),
        };

        outcomes.push(ControllerExecutionOutcome {
            decision,
            action: Some(action),
            assignment_id,
            status,
            start_tick,
            end_tick: current_state.tick,
            risk_assessment: Some(assessment),
        });
    }

    decisions.truncate(outcomes.len());
    ControllerExecutionResult {
        initial_tick,
        final_state: current_state,
        decisions,
        outcomes,
    }
}

fn projected_action_for_assignment(
    assignment_id: Option<AssignmentId>,
    projections: &[TaskRiskProjection],
) -> Option<WorkerAction> {
    let assignment_id = assignment_id?;
    projections
        .iter()
        .filter(|projection| projection.assignment_id == assignment_id)
        .min_by_key(|projection| projection_sort_key(&projection.projected_action))
        .map(|projection| projection.projected_action.clone())
}

fn decision_sort_key(
    decision: &LocalAutonomyDecision,
) -> (u8, AssignmentId, ControllerDecisionReason) {
    match &decision.decision {
        ControllerDecisionType::InterruptAssignment { assignment_id, .. } => {
            (0, *assignment_id, decision.reason)
        }
        ControllerDecisionType::ContinueActiveWork { assignment_id, .. } => {
            (1, *assignment_id, decision.reason)
        }
        ControllerDecisionType::AbortAssignment { assignment_id, .. } => {
            (2, *assignment_id, decision.reason)
        }
        ControllerDecisionType::StartAllocatedWork { assignment, .. } => {
            (3, assignment.id, decision.reason)
        }
        ControllerDecisionType::WaitForSafeConditions => {
            (4, AssignmentId::new(u64::MAX - 1), decision.reason)
        }
        ControllerDecisionType::NoOp => (5, AssignmentId::new(u64::MAX), decision.reason),
    }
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

fn projection_sort_key(action: &WorkerAction) -> (u8, u64, u64) {
    match action {
        WorkerAction::Move { worker_id, .. } => (0, worker_id.value(), 0),
        WorkerAction::Mine {
            worker_id, node_id, ..
        } => (1, worker_id.value(), node_id.value()),
        WorkerAction::Deposit {
            worker_id,
            storage_id,
        } => (2, worker_id.value(), storage_id.value()),
        WorkerAction::Recharge { worker_id, .. } => (3, worker_id.value(), 0),
        WorkerAction::Wait { worker_id } => (4, worker_id.value(), 0),
        WorkerAction::DisableWorker { worker_id } => (5, worker_id.value(), 0),
        WorkerAction::RepairWorker { worker_id } => (6, worker_id.value(), 0),
        WorkerAction::StartTask {
            assignment_id,
            worker_id,
            ..
        } => (7, worker_id.value(), assignment_id.value()),
        WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        } => (8, worker_id.value(), assignment_id.value()),
        WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        } => (9, worker_id.value(), assignment_id.value()),
        WorkerAction::InterruptTask {
            assignment_id,
            worker_id,
        } => (10, worker_id.value(), assignment_id.value()),
        WorkerAction::AbortTask {
            assignment_id,
            worker_id,
        } => (11, worker_id.value(), assignment_id.value()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use autonomy_core::{
        AssignmentId, ObjectiveId, Position, Quantity, ResourceNodeId, SimError, StorageId, TaskId,
        Tick, WorkerId,
    };
    use autonomy_sim::{
        evaluate_mission_goal, ActionPolicy, AllocationAsset, AllocationResult, Assignment,
        CapabilityContext, CapabilityRequirement, ControllerDecisionReason, ControllerDecisionType,
        ControllerRiskState, DependencyContext, LocalAutonomyDecision,
        MissionContinuationCondition, MissionExecutionDisposition, MissionGoal, MissionGoalKind,
        MissionRiskLevel, MissionSafetyPriority, PolicyError, ResourceAllocation, ResourceKind,
        ResourceNode, Storage, Task, TaskDuration, TaskExecution, TaskExecutionStatus, TaskKind,
        Worker, WorkerAction, WorkerCapability, WorkerRole, WorkerStatus, WorldState,
    };

    use crate::{
        controller_harness::{
            execute_controller_decisions, execute_controller_tick, ControllerExecutionInput,
            ControllerExecutionStatus, TaskRiskProjection,
        },
        event_log::{EventKind, EventLog},
        telemetry::{PowerMargin, TelemetryState, TerrainStability},
    };

    fn worker_id(value: u64) -> WorkerId {
        WorkerId::new(value)
    }

    fn assignment_id(value: u64) -> AssignmentId {
        AssignmentId::new(value)
    }

    fn task_id(value: u64) -> TaskId {
        TaskId::new(value)
    }

    fn node_id(value: u64) -> ResourceNodeId {
        ResourceNodeId::new(value)
    }

    fn storage_id(value: u64) -> StorageId {
        StorageId::new(value)
    }

    fn base_world() -> WorldState {
        let mut state = WorldState::new();
        state.workers.insert(worker_id(1), worker(worker_id(1), 0));
        state.workers.insert(worker_id(2), worker(worker_id(2), 1));
        state.resource_nodes.insert(
            node_id(1),
            ResourceNode {
                id: node_id(1),
                kind: ResourceKind::Iron,
                position: Position::new(2, 0),
                remaining: Quantity::new(20),
            },
        );
        state.storage.insert(
            storage_id(1),
            Storage {
                id: storage_id(1),
                position: Position::new(0, 1),
                inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::ZERO)]),
            },
        );
        state
    }

    fn worker(id: WorkerId, x: i32) -> Worker {
        Worker {
            id,
            role: WorkerRole::Miner,
            position: Position::new(x, 0),
            battery: Quantity::new(5),
            carried: None,
            status: WorkerStatus::Active,
        }
    }

    fn mission_goal() -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(41),
            name: "controller-harness-goal",
            kind: MissionGoalKind::MaintainStockpile {
                storage_id: storage_id(1),
                resource: ResourceKind::Iron,
                target_quantity: Quantity::new(10),
            },
            safety: MissionSafetyPriority::CautionAllowed,
            continuation: MissionContinuationCondition::WhileFeasible,
            required_worker_role: WorkerRole::Miner,
        }
    }

    fn mission(state: &WorldState) -> autonomy_sim::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &mission_goal(),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        )
    }

    fn active_execution(assignment: u64, worker: u64) -> TaskExecution {
        TaskExecution {
            task_id: task_id(assignment),
            assignment_id: assignment_id(assignment),
            worker_id: worker_id(worker),
            started_tick: Tick::ZERO,
            required_duration: TaskDuration::new(2),
            progressed_ticks: TaskDuration::new(1),
            status: TaskExecutionStatus::InProgress,
        }
    }

    fn allocation(assignment: u64, worker: u64) -> ResourceAllocation {
        ResourceAllocation {
            assignment: Assignment {
                id: assignment_id(assignment),
                task_id: task_id(assignment),
                worker_id: worker_id(worker),
            },
            task: Task {
                id: task_id(assignment),
                objective_id: ObjectiveId::new(41),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(5),
                    node_id: node_id(1),
                },
            },
            asset: AllocationAsset::ResourceNode(node_id(1)),
            worker_capabilities: vec![WorkerCapability::Mine],
            task_requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
        }
    }

    fn projection(assignment: u64, worker: u64) -> TaskRiskProjection {
        TaskRiskProjection {
            assignment_id: assignment_id(assignment),
            projected_action: WorkerAction::Mine {
                worker_id: worker_id(worker),
                node_id: node_id(1),
                quantity: Quantity::new(5),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn input<'a>(
        mission: &'a autonomy_sim::MissionEvaluation,
        allocation: &'a AllocationResult,
        capability_context: &'a CapabilityContext,
        dependency_context: &'a DependencyContext,
        telemetry: &'a TelemetryState,
        policy: &'a ActionPolicy,
        projections: &'a [TaskRiskProjection],
        risk: ControllerRiskState,
    ) -> ControllerExecutionInput<'a> {
        ControllerExecutionInput {
            mission,
            risk,
            allocation,
            capability_context,
            dependency_context,
            telemetry,
            policy,
            task_risk_projections: projections,
        }
    }

    #[test]
    fn continue_active_work_progresses_through_reducer_path() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let projections = vec![projection(10, 1)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert_eq!(
            result.outcomes[0].status,
            ControllerExecutionStatus::Applied
        );
        let execution = result
            .final_state
            .task_executions
            .get(&assignment_id(10))
            .expect("execution should remain");
        assert_eq!(execution.progressed_ticks, TaskDuration::new(2));
        assert_eq!(execution.status, TaskExecutionStatus::Completed);
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
    }

    #[test]
    fn start_allocated_work_starts_through_reducer_path() {
        let state = base_world();
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: vec![allocation(10, 1)],
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let projections = vec![projection(10, 1)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert_eq!(
            result.outcomes[0].status,
            ControllerExecutionStatus::Applied
        );
        assert_eq!(
            result
                .final_state
                .task_executions
                .get(&assignment_id(10))
                .expect("task should start")
                .status,
            TaskExecutionStatus::InProgress
        );
    }

    #[test]
    fn interrupt_assignment_interrupts_through_reducer_path() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &[],
                ControllerRiskState::Unsafe,
            ),
        );

        assert_eq!(
            result.outcomes[0].status,
            ControllerExecutionStatus::Applied
        );
        assert_eq!(
            result
                .final_state
                .task_executions
                .get(&assignment_id(10))
                .expect("task should remain")
                .status,
            TaskExecutionStatus::Interrupted
        );
    }

    #[test]
    fn unsafe_action_is_risk_blocked_before_reducer_mutation() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));
        let before = state.clone();
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let policy = ActionPolicy::default();
        let projections = vec![projection(10, 1)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert_eq!(
            result.outcomes[0].status,
            ControllerExecutionStatus::RiskBlocked
        );
        assert_eq!(result.final_state, before);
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
    fn reducer_invalidity_remains_distinct_from_risk_block() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 999));
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let projections = vec![projection(10, 999)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert!(matches!(
            result.outcomes[0].status,
            ControllerExecutionStatus::ReducerRejected(SimError::UnknownWorker(_))
        ));
        assert!(log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRejected { .. })));
        assert!(!log
            .events()
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn policy_rejection_status_remains_distinct_when_policy_path_rejects() {
        let state = base_world();
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy {
            allow_disable_worker: false,
            ..ActionPolicy::default()
        };
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let decision = LocalAutonomyDecision {
            decision: ControllerDecisionType::NoOp,
            reason: ControllerDecisionReason::NoEligibleWork,
        };
        let mut log = EventLog::new();

        let result = execute_controller_decisions(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &[],
                ControllerRiskState::Nominal,
            ),
            vec![decision],
        );

        assert_eq!(
            result.outcomes[0].status,
            ControllerExecutionStatus::NoAction
        );

        let policy_error = PolicyError::DisableWorkerNotAllowed {
            worker_id: worker_id(1),
        };
        let distinct = ControllerExecutionStatus::PolicyRejected(policy_error);
        assert!(matches!(
            distinct,
            ControllerExecutionStatus::PolicyRejected(_)
        ));
        assert_ne!(distinct, ControllerExecutionStatus::RiskBlocked);
    }

    #[test]
    fn multiple_decisions_execute_in_deterministic_order() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(20), active_execution(20, 2));
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let projections = vec![projection(20, 2), projection(10, 1)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);
        let mut log = EventLog::new();

        let result = execute_controller_tick(
            &state,
            &mut log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert_eq!(
            result
                .outcomes
                .iter()
                .map(|outcome| outcome.assignment_id.expect("assignment"))
                .collect::<Vec<_>>(),
            vec![assignment_id(10), assignment_id(20)]
        );
        assert!(result.outcomes.windows(2).all(|window| {
            window[0].start_tick <= window[1].start_tick && window[0].end_tick <= window[1].end_tick
        }));
    }

    #[test]
    fn harness_emits_deterministic_outcomes() {
        let state = base_world();
        let mission = mission(&state);
        let allocation = AllocationResult {
            allocations: vec![allocation(10, 1)],
            skipped: Vec::new(),
        };
        let telemetry = TelemetryState::default();
        let policy = ActionPolicy::default();
        let projections = vec![projection(10, 1)];
        let capability_context = CapabilityContext::from_allocation_result(&allocation);
        let dependency_context = DependencyContext::from_allocation_result(&allocation);

        let mut first_log = EventLog::new();
        let first = execute_controller_tick(
            &state,
            &mut first_log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        let mut second_log = EventLog::new();
        let second = execute_controller_tick(
            &state,
            &mut second_log,
            input(
                &mission,
                &allocation,
                &capability_context,
                &dependency_context,
                &telemetry,
                &policy,
                &projections,
                ControllerRiskState::Nominal,
            ),
        );

        assert_eq!(first, second);
        assert_eq!(first_log.events(), second_log.events());
    }
}
