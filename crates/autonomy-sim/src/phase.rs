use autonomy_core::{AssignmentId, Tick};

use crate::{
    AllocationResult, MissionEvaluation, MissionGoalStatus, TaskExecutionStatus,
    TaskRecoveryDecision, TaskRecoveryDecisionType, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionPhase {
    Prepare,
    Execute,
    Mitigate,
    Recover,
    Complete,
    Blocked,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionPhaseReason {
    MissionSatisfied,
    MissionUnsafe,
    MissionBlocked,
    ReducerRejected,
    PolicyRejected,
    RiskBlocked,
    UnsafeActiveWork,
    RecoveryAvailable,
    WorkAvailable,
    ActiveWorkSafe,
    NoSafeWork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionPhaseRiskState {
    Safe,
    Unsafe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionPhaseExecutionState {
    Clear,
    RiskBlocked,
    PolicyRejected,
    ReducerRejected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionPhaseInput<'a> {
    pub current_tick: Tick,
    pub mission: &'a MissionEvaluation,
    pub risk: MissionPhaseRiskState,
    pub allocation: &'a AllocationResult,
    pub recovery: Option<&'a TaskRecoveryDecision>,
    pub execution: MissionPhaseExecutionState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionPhaseEvaluation {
    pub tick: Tick,
    pub phase: MissionPhase,
    pub reason: MissionPhaseReason,
    pub active_assignments: Vec<AssignmentId>,
    pub interrupted_assignments: Vec<AssignmentId>,
    pub available_assignments: Vec<AssignmentId>,
}

pub fn evaluate_mission_phase(
    state: &WorldState,
    input: MissionPhaseInput<'_>,
) -> MissionPhaseEvaluation {
    let mut active_assignments = state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::InProgress)
        .map(|execution| execution.assignment_id)
        .collect::<Vec<_>>();
    active_assignments.sort();

    let mut interrupted_assignments = state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::Interrupted)
        .map(|execution| execution.assignment_id)
        .collect::<Vec<_>>();
    interrupted_assignments.sort();

    let mut available_assignments = input
        .allocation
        .allocations
        .iter()
        .map(|allocation| allocation.assignment.id)
        .collect::<Vec<_>>();
    available_assignments.sort();

    let (phase, reason) = phase_and_reason(
        input.mission.status,
        input.risk,
        input.execution,
        input.recovery,
        !active_assignments.is_empty(),
        !interrupted_assignments.is_empty(),
        !available_assignments.is_empty(),
    );

    MissionPhaseEvaluation {
        tick: input.current_tick,
        phase,
        reason,
        active_assignments,
        interrupted_assignments,
        available_assignments,
    }
}

fn phase_and_reason(
    mission_status: MissionGoalStatus,
    risk: MissionPhaseRiskState,
    execution: MissionPhaseExecutionState,
    recovery: Option<&TaskRecoveryDecision>,
    has_active_work: bool,
    has_interrupted_work: bool,
    has_available_work: bool,
) -> (MissionPhase, MissionPhaseReason) {
    if mission_status == MissionGoalStatus::Satisfied {
        return (MissionPhase::Complete, MissionPhaseReason::MissionSatisfied);
    }

    match execution {
        MissionPhaseExecutionState::ReducerRejected => {
            return (MissionPhase::Failed, MissionPhaseReason::ReducerRejected);
        }
        MissionPhaseExecutionState::PolicyRejected => {
            return (MissionPhase::Failed, MissionPhaseReason::PolicyRejected);
        }
        MissionPhaseExecutionState::RiskBlocked => {
            return (MissionPhase::Mitigate, MissionPhaseReason::RiskBlocked);
        }
        MissionPhaseExecutionState::Clear => {}
    }

    if mission_status == MissionGoalStatus::Unsafe {
        return (MissionPhase::Mitigate, MissionPhaseReason::MissionUnsafe);
    }

    if risk == MissionPhaseRiskState::Unsafe && has_active_work {
        return (MissionPhase::Mitigate, MissionPhaseReason::UnsafeActiveWork);
    }

    if recovery.is_some_and(recovery_is_actionable) {
        return (MissionPhase::Recover, MissionPhaseReason::RecoveryAvailable);
    }

    if mission_status == MissionGoalStatus::Blocked {
        return (MissionPhase::Blocked, MissionPhaseReason::MissionBlocked);
    }

    if has_active_work {
        return (MissionPhase::Execute, MissionPhaseReason::ActiveWorkSafe);
    }

    if has_available_work {
        return (MissionPhase::Prepare, MissionPhaseReason::WorkAvailable);
    }

    if has_interrupted_work {
        return (MissionPhase::Blocked, MissionPhaseReason::NoSafeWork);
    }

    (MissionPhase::Blocked, MissionPhaseReason::NoSafeWork)
}

fn recovery_is_actionable(recovery: &TaskRecoveryDecision) -> bool {
    matches!(
        recovery.decision,
        TaskRecoveryDecisionType::ResumeInterruptedWork { .. }
            | TaskRecoveryDecisionType::StartReplacementWork { .. }
    )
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
        evaluate_mission_goal, evaluate_task_recovery, AllocationAsset, AllocationResult,
        Assignment, CapabilityRequirement, MissionContinuationCondition,
        MissionExecutionDisposition, MissionGoal, MissionGoalKind, MissionRiskLevel,
        MissionSafetyPriority, ResourceAllocation, Task, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, TaskRecoveryMode, TaskRecoveryRiskState, WorkerCapability,
        WorldState,
    };

    use super::{
        evaluate_mission_phase, MissionPhase, MissionPhaseExecutionState, MissionPhaseInput,
        MissionPhaseReason, MissionPhaseRiskState,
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
        state.resource_nodes.insert(
            node_id(1),
            ResourceNode {
                id: node_id(1),
                kind: ResourceKind::Iron,
                position: Position::new(2, 0),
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

    fn mission_goal(target: u64) -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(90),
            name: "mission-phase-goal",
            kind: MissionGoalKind::MaintainStockpile {
                storage_id: storage_id(1),
                resource: ResourceKind::Iron,
                target_quantity: Quantity::new(target),
            },
            safety: MissionSafetyPriority::CautionAllowed,
            continuation: MissionContinuationCondition::WhileFeasible,
            required_worker_role: WorkerRole::Miner,
        }
    }

    fn mission_eval(
        state: &WorldState,
        target: u64,
        risk: MissionRiskLevel,
    ) -> crate::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &mission_goal(target),
            risk,
            MissionExecutionDisposition::Clear,
        )
    }

    fn active_execution(assignment: u64) -> TaskExecution {
        TaskExecution {
            task_id: task_id(assignment),
            assignment_id: assignment_id(assignment),
            worker_id: worker_id(1),
            started_tick: Tick::ZERO,
            required_duration: TaskDuration::new(3),
            progressed_ticks: TaskDuration::new(1),
            status: TaskExecutionStatus::InProgress,
        }
    }

    fn interrupted_execution(assignment: u64) -> TaskExecution {
        TaskExecution {
            status: TaskExecutionStatus::Interrupted,
            ..active_execution(assignment)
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
                objective_id: ObjectiveId::new(90),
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

    fn phase(
        state: &WorldState,
        allocation: &AllocationResult,
        target: u64,
        risk: MissionPhaseRiskState,
        execution: MissionPhaseExecutionState,
    ) -> super::MissionPhaseEvaluation {
        let mission = mission_eval(
            state,
            target,
            match risk {
                MissionPhaseRiskState::Safe => MissionRiskLevel::Nominal,
                MissionPhaseRiskState::Unsafe => MissionRiskLevel::Blocked,
            },
        );

        evaluate_mission_phase(
            state,
            MissionPhaseInput {
                current_tick: Tick::new(7),
                mission: &mission,
                risk,
                allocation,
                recovery: None,
                execution,
            },
        )
    }

    #[test]
    fn pending_mission_with_available_work_enters_prepare_deterministically() {
        let state = base_world();
        let allocation = AllocationResult {
            allocations: vec![allocation(20, 1), allocation(10, 2)],
            skipped: Vec::new(),
        };

        let evaluation = phase(
            &state,
            &allocation,
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );

        assert_eq!(evaluation.phase, MissionPhase::Prepare);
        assert_eq!(evaluation.reason, MissionPhaseReason::WorkAvailable);
        assert_eq!(
            evaluation.available_assignments,
            vec![assignment_id(10), assignment_id(20)]
        );
    }

    #[test]
    fn active_safe_work_enters_execute() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10));

        let evaluation = phase(
            &state,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );

        assert_eq!(evaluation.phase, MissionPhase::Execute);
        assert_eq!(evaluation.reason, MissionPhaseReason::ActiveWorkSafe);
        assert_eq!(evaluation.active_assignments, vec![assignment_id(10)]);
    }

    #[test]
    fn unsafe_active_work_enters_mitigate() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10));

        let evaluation = phase(
            &state,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            10,
            MissionPhaseRiskState::Unsafe,
            MissionPhaseExecutionState::Clear,
        );

        assert_eq!(evaluation.phase, MissionPhase::Mitigate);
        assert_eq!(evaluation.reason, MissionPhaseReason::MissionUnsafe);
    }

    #[test]
    fn interrupted_resumable_work_enters_recover() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution(10));
        let mission = mission_eval(&state, 10, MissionRiskLevel::Nominal);
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };
        let recovery = evaluate_task_recovery(
            &state,
            &mission,
            TaskRecoveryRiskState::Safe,
            &allocation,
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        let evaluation = evaluate_mission_phase(
            &state,
            MissionPhaseInput {
                current_tick: Tick::new(7),
                mission: &mission,
                risk: MissionPhaseRiskState::Safe,
                allocation: &allocation,
                recovery: Some(&recovery),
                execution: MissionPhaseExecutionState::Clear,
            },
        );

        assert_eq!(evaluation.phase, MissionPhase::Recover);
        assert_eq!(evaluation.reason, MissionPhaseReason::RecoveryAvailable);
        assert_eq!(evaluation.interrupted_assignments, vec![assignment_id(10)]);
    }

    #[test]
    fn satisfied_mission_enters_complete() {
        let mut state = base_world();
        state
            .storage
            .get_mut(&storage_id(1))
            .unwrap()
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(10));

        let evaluation = phase(
            &state,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );

        assert_eq!(evaluation.phase, MissionPhase::Complete);
        assert_eq!(evaluation.reason, MissionPhaseReason::MissionSatisfied);
    }

    #[test]
    fn blocked_or_no_safe_work_enters_blocked() {
        let mut disabled = base_world();
        disabled.workers.get_mut(&worker_id(1)).unwrap().status = WorkerStatus::Disabled;
        disabled.workers.get_mut(&worker_id(2)).unwrap().status = WorkerStatus::Disabled;

        let blocked = phase(
            &disabled,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );
        assert_eq!(blocked.phase, MissionPhase::Blocked);
        assert_eq!(blocked.reason, MissionPhaseReason::MissionBlocked);

        let pending = base_world();
        let no_safe_work = phase(
            &pending,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );
        assert_eq!(no_safe_work.phase, MissionPhase::Blocked);
        assert_eq!(no_safe_work.reason, MissionPhaseReason::NoSafeWork);
    }

    #[test]
    fn failed_state_has_explicit_deterministic_conditions() {
        let state = base_world();
        let allocation = AllocationResult {
            allocations: Vec::new(),
            skipped: Vec::new(),
        };

        let reducer_failure = phase(
            &state,
            &allocation,
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::ReducerRejected,
        );
        assert_eq!(reducer_failure.phase, MissionPhase::Failed);
        assert_eq!(reducer_failure.reason, MissionPhaseReason::ReducerRejected);

        let policy_failure = phase(
            &state,
            &allocation,
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::PolicyRejected,
        );
        assert_eq!(policy_failure.phase, MissionPhase::Failed);
        assert_eq!(policy_failure.reason, MissionPhaseReason::PolicyRejected);
    }

    #[test]
    fn phase_evaluation_is_pure_and_ordering_is_stable() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(20), active_execution(20));
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution(10));
        let before = state.clone();
        let allocation = AllocationResult {
            allocations: vec![allocation(30, 2), allocation(25, 1)],
            skipped: Vec::new(),
        };

        let evaluation = phase(
            &state,
            &allocation,
            10,
            MissionPhaseRiskState::Safe,
            MissionPhaseExecutionState::Clear,
        );

        assert_eq!(state, before);
        assert_eq!(evaluation.active_assignments, vec![assignment_id(20)]);
        assert_eq!(evaluation.interrupted_assignments, vec![assignment_id(10)]);
        assert_eq!(
            evaluation.available_assignments,
            vec![assignment_id(25), assignment_id(30)]
        );
    }
}
