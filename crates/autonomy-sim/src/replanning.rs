use autonomy_core::{AssignmentId, Tick};

use crate::{
    evaluate_local_autonomy_with_context, AllocationResult, CapabilityContext,
    ControllerDecisionResult, ControllerDecisionType, ControllerRiskState, DependencyContext,
    LocalAutonomyDecision, MissionEvaluation, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiskReplanningInput {
    pub current_tick: Tick,
    pub previous_risk: ControllerRiskState,
    pub current_risk: ControllerRiskState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskReplanningSummary {
    pub risk_changed: bool,
    pub interrupted_assignments: Vec<AssignmentId>,
    pub continued_assignments: Vec<AssignmentId>,
    pub started_assignments: Vec<AssignmentId>,
    pub wait_count: usize,
    pub noop_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskReplanningResult {
    pub tick: Tick,
    pub input: RiskReplanningInput,
    pub decisions: Vec<LocalAutonomyDecision>,
    pub summary: RiskReplanningSummary,
}

pub fn replan_for_risk_shift(
    state: &WorldState,
    mission: &MissionEvaluation,
    allocation: &AllocationResult,
    input: RiskReplanningInput,
) -> RiskReplanningResult {
    let capability_context = CapabilityContext::from_allocation_result(allocation);
    let dependency_context = DependencyContext::from_allocation_result(allocation);
    replan_for_risk_shift_with_context(
        state,
        mission,
        allocation,
        &capability_context,
        &dependency_context,
        input,
    )
}

pub fn replan_for_risk_shift_with_context(
    state: &WorldState,
    mission: &MissionEvaluation,
    allocation: &AllocationResult,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
    input: RiskReplanningInput,
) -> RiskReplanningResult {
    let ControllerDecisionResult { mut decisions } = evaluate_local_autonomy_with_context(
        state,
        mission,
        input.current_risk,
        allocation,
        capability_context,
        dependency_context,
    );
    decisions.sort_by_key(decision_sort_key);

    RiskReplanningResult {
        tick: input.current_tick,
        summary: build_summary(&decisions, input),
        input,
        decisions,
    }
}

fn build_summary(
    decisions: &[LocalAutonomyDecision],
    input: RiskReplanningInput,
) -> RiskReplanningSummary {
    let mut interrupted_assignments = Vec::new();
    let mut continued_assignments = Vec::new();
    let mut started_assignments = Vec::new();
    let mut wait_count = 0usize;
    let mut noop_count = 0usize;

    for decision in decisions {
        match &decision.decision {
            ControllerDecisionType::InterruptAssignment { assignment_id, .. } => {
                interrupted_assignments.push(*assignment_id);
            }
            ControllerDecisionType::ContinueActiveWork { assignment_id, .. } => {
                continued_assignments.push(*assignment_id);
            }
            ControllerDecisionType::StartAllocatedWork { assignment, .. } => {
                started_assignments.push(assignment.id);
            }
            ControllerDecisionType::WaitForSafeConditions => {
                wait_count += 1;
            }
            ControllerDecisionType::NoOp => {
                noop_count += 1;
            }
            ControllerDecisionType::AbortAssignment { .. } => {}
        }
    }

    RiskReplanningSummary {
        risk_changed: input.previous_risk != input.current_risk,
        interrupted_assignments,
        continued_assignments,
        started_assignments,
        wait_count,
        noop_count,
    }
}

fn decision_sort_key(decision: &LocalAutonomyDecision) -> (u8, AssignmentId) {
    match &decision.decision {
        ControllerDecisionType::InterruptAssignment { assignment_id, .. } => (0, *assignment_id),
        ControllerDecisionType::ContinueActiveWork { assignment_id, .. } => (1, *assignment_id),
        ControllerDecisionType::AbortAssignment { assignment_id, .. } => (2, *assignment_id),
        ControllerDecisionType::StartAllocatedWork { assignment, .. } => (3, assignment.id),
        ControllerDecisionType::WaitForSafeConditions => (4, AssignmentId::new(u64::MAX - 1)),
        ControllerDecisionType::NoOp => (5, AssignmentId::new(u64::MAX)),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use autonomy_core::{
        AssignmentId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, TaskId, Tick,
        WorkerId,
    };

    use crate::{
        entity::{ResourceKind, ResourceNode, Storage, Worker, WorkerRole, WorkerStatus},
        evaluate_mission_goal, AllocationAsset, AllocationResult, Assignment,
        CapabilityRequirement, ControllerDecisionReason, ControllerDecisionType,
        ControllerRiskState, MissionContinuationCondition, MissionExecutionDisposition,
        MissionGoal, MissionGoalKind, MissionRiskLevel, MissionSafetyPriority, ResourceAllocation,
        Task, TaskDuration, TaskExecution, TaskExecutionStatus, TaskKind, WorkerCapability,
        WorldState,
    };

    use super::{replan_for_risk_shift, RiskReplanningInput};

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
        state.workers.insert(
            worker_id(1),
            Worker {
                id: worker_id(1),
                role: WorkerRole::Miner,
                position: Position::new(0, 0),
                battery: Quantity::new(5),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.workers.insert(
            worker_id(2),
            Worker {
                id: worker_id(2),
                role: WorkerRole::Miner,
                position: Position::new(1, 0),
                battery: Quantity::new(5),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.workers.insert(
            worker_id(3),
            Worker {
                id: worker_id(3),
                role: WorkerRole::Miner,
                position: Position::new(2, 0),
                battery: Quantity::new(5),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.resource_nodes.insert(
            node_id(1),
            ResourceNode {
                id: node_id(1),
                kind: ResourceKind::Iron,
                position: Position::new(3, 0),
                remaining: Quantity::new(10),
            },
        );
        state.resource_nodes.insert(
            node_id(2),
            ResourceNode {
                id: node_id(2),
                kind: ResourceKind::Iron,
                position: Position::new(4, 0),
                remaining: Quantity::new(10),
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

    fn mission_goal() -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(90),
            name: "risk-replan-goal",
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

    fn mission_eval(
        state: &WorldState,
        risk: MissionRiskLevel,
        execution: MissionExecutionDisposition,
    ) -> crate::MissionEvaluation {
        evaluate_mission_goal(state, &mission_goal(), risk, execution)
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

    fn mine_allocation(assignment: u64, worker: u64, node: u64) -> ResourceAllocation {
        ResourceAllocation {
            assignment: Assignment {
                id: assignment_id(assignment),
                task_id: task_id(assignment),
                worker_id: worker_id(worker),
            },
            task: Task {
                id: task_id(assignment),
                objective_id: ObjectiveId::new(90),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(5),
                    node_id: node_id(node),
                },
            },
            asset: AllocationAsset::ResourceNode(node_id(node)),
            worker_capabilities: vec![WorkerCapability::Mine],
            task_requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
        }
    }

    #[test]
    fn unsafe_risk_shift_interrupts_active_in_progress_work() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Blocked,
                MissionExecutionDisposition::RiskBlocked,
            ),
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Unsafe,
            },
        );

        assert!(result.summary.risk_changed);
        assert_eq!(
            result.summary.interrupted_assignments,
            vec![assignment_id(10)]
        );
        assert_eq!(
            result.decisions[0].decision,
            ControllerDecisionType::InterruptAssignment {
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
            }
        );
        assert_eq!(
            result.decisions[0].reason,
            ControllerDecisionReason::RiskUnsafe
        );
    }

    #[test]
    fn safe_unchanged_risk_continues_active_work() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Nominal,
            },
        );

        assert!(!result.summary.risk_changed);
        assert_eq!(
            result.summary.continued_assignments,
            vec![assignment_id(10)]
        );
        assert_eq!(
            result.decisions[0].decision,
            ControllerDecisionType::ContinueActiveWork {
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
            }
        );
    }

    #[test]
    fn blocked_or_unsafe_worker_is_not_reassigned() {
        let state = base_world();
        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Caution,
                current_risk: ControllerRiskState::Nominal,
            },
        );

        assert_eq!(result.summary.started_assignments, Vec::new());
        assert_eq!(
            result.decisions,
            vec![crate::LocalAutonomyDecision {
                decision: ControllerDecisionType::NoOp,
                reason: ControllerDecisionReason::NoEligibleWork,
            }]
        );
    }

    #[test]
    fn eligible_worker_can_receive_reassignment_start_decision() {
        let state = base_world();
        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: vec![mine_allocation(20, 2, 1)],
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Unsafe,
                current_risk: ControllerRiskState::Nominal,
            },
        );

        assert_eq!(result.summary.started_assignments, vec![assignment_id(20)]);
        assert!(matches!(
            result.decisions[0].decision,
            ControllerDecisionType::StartAllocatedWork { ref assignment, .. }
            if assignment.id == assignment_id(20) && assignment.worker_id == worker_id(2)
        ));
    }

    #[test]
    fn wait_or_noop_when_no_safe_allocation_exists() {
        let state = base_world();
        let unsafe_result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Blocked,
                MissionExecutionDisposition::RiskBlocked,
            ),
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Unsafe,
            },
        );
        assert_eq!(unsafe_result.summary.wait_count, 1);
        assert_eq!(
            unsafe_result.decisions[0].decision,
            ControllerDecisionType::WaitForSafeConditions
        );

        let noop_result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Nominal,
            },
        );
        assert_eq!(noop_result.summary.noop_count, 1);
        assert_eq!(
            noop_result.decisions[0].decision,
            ControllerDecisionType::NoOp
        );
    }

    #[test]
    fn deterministic_ordering_across_multiple_active_tasks_and_workers() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(30), active_execution(30, 3));
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: vec![mine_allocation(20, 2, 1), mine_allocation(40, 3, 2)],
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Caution,
                current_risk: ControllerRiskState::Nominal,
            },
        );

        assert_eq!(
            result.summary.continued_assignments,
            vec![assignment_id(10), assignment_id(30)]
        );
        assert_eq!(
            result.summary.started_assignments,
            vec![assignment_id(20), assignment_id(40)]
        );
        assert!(matches!(
            result.decisions[0].decision,
            ControllerDecisionType::ContinueActiveWork {
                assignment_id: current_assignment_id,
                ..
            }
            if current_assignment_id == assignment_id(10)
        ));
        assert!(matches!(
            result.decisions[1].decision,
            ControllerDecisionType::ContinueActiveWork {
                assignment_id: current_assignment_id,
                ..
            }
            if current_assignment_id == assignment_id(30)
        ));
        assert!(matches!(
            result.decisions[2].decision,
            ControllerDecisionType::StartAllocatedWork { ref assignment, .. }
            if assignment.id == assignment_id(20)
        ));
        assert!(matches!(
            result.decisions[3].decision,
            ControllerDecisionType::StartAllocatedWork { ref assignment, .. }
            if assignment.id == assignment_id(40)
        ));
    }

    #[test]
    fn replanning_output_is_pure_and_non_mutating() {
        let state = base_world();
        let original = state.clone();

        let _ = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            &AllocationResult {
                allocations: vec![mine_allocation(20, 2, 1)],
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Caution,
            },
        );

        assert_eq!(state, original);
    }

    #[test]
    fn risk_blocked_mitigation_remains_distinct_from_policy_rejection_and_reducer_invalidity() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = replan_for_risk_shift(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Blocked,
                MissionExecutionDisposition::RiskBlocked,
            ),
            &AllocationResult {
                allocations: vec![mine_allocation(20, 2, 1)],
                skipped: Vec::new(),
            },
            RiskReplanningInput {
                current_tick: Tick::new(5),
                previous_risk: ControllerRiskState::Nominal,
                current_risk: ControllerRiskState::Unsafe,
            },
        );

        assert_eq!(
            result.summary.interrupted_assignments,
            vec![assignment_id(10)]
        );
        assert!(result.summary.started_assignments.is_empty());
        assert!(result
            .decisions
            .iter()
            .all(|decision| decision.reason != ControllerDecisionReason::AllocationAvailable));
    }
}
