use std::collections::BTreeSet;

use autonomy_core::{AssignmentId, TaskId, WorkerId};

use crate::{
    AllocationResult, CapabilityContext, CapabilityContextEvaluation, DependencyContext,
    MissionEvaluation, MissionGoalStatus, ResourceAllocation, TaskDependencyStatus, TaskDuration,
    TaskExecution, TaskExecutionStatus, WorkerAction, WorkerStatus, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskRecoveryRiskState {
    Safe,
    Unsafe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskRecoveryMode {
    PreserveProgress,
    RestartRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeEligibility {
    Eligible,
    Ineligible(TaskRecoveryReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplacementRequirement {
    NotRequired,
    Required(TaskRecoveryReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskRecoveryReason {
    ResumeEligible,
    RestartRequired,
    WorkerDisabled,
    WorkerUnavailable,
    RiskUnsafe,
    MissionSatisfied,
    MissionBlocked,
    MissionUnsafe,
    DependencyPending,
    DependencyBlocked,
    DependencyInvalid,
    AbortedTerminal,
    AlreadyInProgress,
    AlreadyCompleted,
    NotInterrupted,
    ExecutionMissing,
    ReplacementAvailable,
    NoReplacementAvailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskRecoveryDecisionType {
    ResumeInterruptedWork {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
        progressed_ticks: TaskDuration,
    },
    StartReplacementWork {
        original_assignment_id: AssignmentId,
        replacement: ResourceAllocation,
        required_duration: TaskDuration,
    },
    WaitForSafeConditions {
        assignment_id: AssignmentId,
    },
    NoOp {
        assignment_id: AssignmentId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRecoveryDecision {
    pub decision: TaskRecoveryDecisionType,
    pub resume: ResumeEligibility,
    pub replacement: ReplacementRequirement,
    pub reason: TaskRecoveryReason,
}

pub fn evaluate_task_recovery(
    state: &WorldState,
    mission: &MissionEvaluation,
    risk: TaskRecoveryRiskState,
    allocation: &AllocationResult,
    assignment_id: AssignmentId,
    mode: TaskRecoveryMode,
) -> TaskRecoveryDecision {
    let capability_context = CapabilityContext::from_allocation_result(allocation);
    let dependency_context = DependencyContext::from_allocation_result(allocation);
    evaluate_task_recovery_with_context(
        state,
        mission,
        risk,
        allocation,
        &capability_context,
        &dependency_context,
        assignment_id,
        mode,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_task_recovery_with_context(
    state: &WorldState,
    mission: &MissionEvaluation,
    risk: TaskRecoveryRiskState,
    allocation: &AllocationResult,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
    assignment_id: AssignmentId,
    mode: TaskRecoveryMode,
) -> TaskRecoveryDecision {
    let Some(execution) = state.task_executions.get(&assignment_id) else {
        return no_op(
            assignment_id,
            ResumeEligibility::Ineligible(TaskRecoveryReason::ExecutionMissing),
            ReplacementRequirement::Required(TaskRecoveryReason::ExecutionMissing),
            TaskRecoveryReason::ExecutionMissing,
        );
    };

    match execution.status {
        TaskExecutionStatus::Interrupted => {}
        TaskExecutionStatus::Aborted => {
            return no_op(
                assignment_id,
                ResumeEligibility::Ineligible(TaskRecoveryReason::AbortedTerminal),
                ReplacementRequirement::Required(TaskRecoveryReason::AbortedTerminal),
                TaskRecoveryReason::AbortedTerminal,
            );
        }
        TaskExecutionStatus::InProgress => {
            return no_op(
                assignment_id,
                ResumeEligibility::Ineligible(TaskRecoveryReason::AlreadyInProgress),
                ReplacementRequirement::NotRequired,
                TaskRecoveryReason::AlreadyInProgress,
            );
        }
        TaskExecutionStatus::Completed => {
            return no_op(
                assignment_id,
                ResumeEligibility::Ineligible(TaskRecoveryReason::AlreadyCompleted),
                ReplacementRequirement::NotRequired,
                TaskRecoveryReason::AlreadyCompleted,
            );
        }
        TaskExecutionStatus::NotStarted => {
            return no_op(
                assignment_id,
                ResumeEligibility::Ineligible(TaskRecoveryReason::NotInterrupted),
                ReplacementRequirement::Required(TaskRecoveryReason::NotInterrupted),
                TaskRecoveryReason::NotInterrupted,
            );
        }
    }

    if risk == TaskRecoveryRiskState::Unsafe {
        return wait(
            assignment_id,
            ResumeEligibility::Ineligible(TaskRecoveryReason::RiskUnsafe),
            ReplacementRequirement::Required(TaskRecoveryReason::RiskUnsafe),
            TaskRecoveryReason::RiskUnsafe,
        );
    }

    if let Some(reason) = mission_block_reason(mission.status) {
        return no_op(
            assignment_id,
            ResumeEligibility::Ineligible(reason),
            ReplacementRequirement::Required(reason),
            reason,
        );
    }

    if dependency_context
        .task_dependencies(assignment_id)
        .is_some()
    {
        match dependency_context
            .evaluate_assignment(state, assignment_id)
            .status
        {
            TaskDependencyStatus::Satisfied => {}
            TaskDependencyStatus::Pending => {
                return wait(
                    assignment_id,
                    ResumeEligibility::Ineligible(TaskRecoveryReason::DependencyPending),
                    ReplacementRequirement::Required(TaskRecoveryReason::DependencyPending),
                    TaskRecoveryReason::DependencyPending,
                );
            }
            TaskDependencyStatus::Blocked => {
                return no_op(
                    assignment_id,
                    ResumeEligibility::Ineligible(TaskRecoveryReason::DependencyBlocked),
                    ReplacementRequirement::Required(TaskRecoveryReason::DependencyBlocked),
                    TaskRecoveryReason::DependencyBlocked,
                );
            }
            TaskDependencyStatus::Invalid => {
                return no_op(
                    assignment_id,
                    ResumeEligibility::Ineligible(TaskRecoveryReason::DependencyInvalid),
                    ReplacementRequirement::Required(TaskRecoveryReason::DependencyInvalid),
                    TaskRecoveryReason::DependencyInvalid,
                );
            }
        }
    }

    if mode == TaskRecoveryMode::RestartRequired {
        return replacement_or_wait(
            state,
            allocation,
            capability_context,
            dependency_context,
            execution,
            ResumeEligibility::Ineligible(TaskRecoveryReason::RestartRequired),
            ReplacementRequirement::Required(TaskRecoveryReason::RestartRequired),
            TaskRecoveryReason::RestartRequired,
        );
    }

    match state.workers.get(&execution.worker_id) {
        Some(worker) if worker.status == WorkerStatus::Active => TaskRecoveryDecision {
            decision: TaskRecoveryDecisionType::ResumeInterruptedWork {
                assignment_id,
                worker_id: execution.worker_id,
                progressed_ticks: execution.progressed_ticks,
            },
            resume: ResumeEligibility::Eligible,
            replacement: ReplacementRequirement::NotRequired,
            reason: TaskRecoveryReason::ResumeEligible,
        },
        Some(_) => replacement_or_wait(
            state,
            allocation,
            capability_context,
            dependency_context,
            execution,
            ResumeEligibility::Ineligible(TaskRecoveryReason::WorkerDisabled),
            ReplacementRequirement::Required(TaskRecoveryReason::WorkerDisabled),
            TaskRecoveryReason::WorkerDisabled,
        ),
        None => replacement_or_wait(
            state,
            allocation,
            capability_context,
            dependency_context,
            execution,
            ResumeEligibility::Ineligible(TaskRecoveryReason::WorkerUnavailable),
            ReplacementRequirement::Required(TaskRecoveryReason::WorkerUnavailable),
            TaskRecoveryReason::WorkerUnavailable,
        ),
    }
}

pub fn task_recovery_decision_to_action(decision: &TaskRecoveryDecision) -> Option<WorkerAction> {
    match &decision.decision {
        TaskRecoveryDecisionType::ResumeInterruptedWork {
            assignment_id,
            worker_id,
            ..
        } => Some(WorkerAction::ResumeTask {
            assignment_id: *assignment_id,
            worker_id: *worker_id,
        }),
        TaskRecoveryDecisionType::StartReplacementWork {
            replacement,
            required_duration,
            ..
        } => Some(WorkerAction::StartTask {
            task_id: replacement.task.id,
            assignment_id: replacement.assignment.id,
            worker_id: replacement.assignment.worker_id,
            required_duration: *required_duration,
        }),
        TaskRecoveryDecisionType::WaitForSafeConditions { .. }
        | TaskRecoveryDecisionType::NoOp { .. } => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn replacement_or_wait(
    state: &WorldState,
    allocation: &AllocationResult,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
    execution: &TaskExecution,
    resume: ResumeEligibility,
    replacement: ReplacementRequirement,
    reason: TaskRecoveryReason,
) -> TaskRecoveryDecision {
    if let Some(replacement_allocation) = replacement_allocation(
        state,
        allocation,
        capability_context,
        dependency_context,
        execution.task_id,
        execution.assignment_id,
    ) {
        return TaskRecoveryDecision {
            decision: TaskRecoveryDecisionType::StartReplacementWork {
                original_assignment_id: execution.assignment_id,
                replacement: replacement_allocation,
                required_duration: execution.required_duration,
            },
            resume,
            replacement: ReplacementRequirement::Required(TaskRecoveryReason::ReplacementAvailable),
            reason,
        };
    }

    wait(
        execution.assignment_id,
        resume,
        replacement,
        TaskRecoveryReason::NoReplacementAvailable,
    )
}

fn replacement_allocation(
    state: &WorldState,
    allocation: &AllocationResult,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
    task_id: TaskId,
    original_assignment_id: AssignmentId,
) -> Option<ResourceAllocation> {
    let active_workers = state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::InProgress)
        .map(|execution| execution.worker_id)
        .collect::<BTreeSet<_>>();

    let mut candidates = allocation
        .allocations
        .iter()
        .filter(|candidate| {
            candidate.task.id == task_id
                && candidate.assignment.id != original_assignment_id
                && !active_workers.contains(&candidate.assignment.worker_id)
                && matches!(
                    state.workers.get(&candidate.assignment.worker_id),
                    Some(worker) if worker.status == WorkerStatus::Active
                )
                && matches!(
                    capability_context.evaluate_assignment(
                        candidate.assignment.worker_id,
                        candidate.assignment.id
                    ),
                    CapabilityContextEvaluation::Compatible { .. }
                )
                && matches!(
                    dependency_context
                        .evaluate_assignment(state, candidate.assignment.id)
                        .status,
                    TaskDependencyStatus::Satisfied
                )
        })
        .filter_map(|candidate| {
            match capability_context
                .evaluate_assignment(candidate.assignment.worker_id, candidate.assignment.id)
            {
                CapabilityContextEvaluation::Compatible {
                    worker_capabilities,
                    task_requirements,
                    ..
                } => {
                    let mut candidate = candidate.clone();
                    candidate.worker_capabilities = worker_capabilities;
                    candidate.task_requirements = task_requirements;
                    Some(candidate)
                }
                CapabilityContextEvaluation::Incompatible { .. } => None,
            }
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|candidate| {
        (
            candidate.assignment.id,
            candidate.assignment.worker_id,
            candidate.task.id,
        )
    });
    candidates.into_iter().next()
}

fn mission_block_reason(status: MissionGoalStatus) -> Option<TaskRecoveryReason> {
    match status {
        MissionGoalStatus::Pending | MissionGoalStatus::InProgress => None,
        MissionGoalStatus::Satisfied => Some(TaskRecoveryReason::MissionSatisfied),
        MissionGoalStatus::Blocked => Some(TaskRecoveryReason::MissionBlocked),
        MissionGoalStatus::Unsafe => Some(TaskRecoveryReason::MissionUnsafe),
    }
}

fn wait(
    assignment_id: AssignmentId,
    resume: ResumeEligibility,
    replacement: ReplacementRequirement,
    reason: TaskRecoveryReason,
) -> TaskRecoveryDecision {
    TaskRecoveryDecision {
        decision: TaskRecoveryDecisionType::WaitForSafeConditions { assignment_id },
        resume,
        replacement,
        reason,
    }
}

fn no_op(
    assignment_id: AssignmentId,
    resume: ResumeEligibility,
    replacement: ReplacementRequirement,
    reason: TaskRecoveryReason,
) -> TaskRecoveryDecision {
    TaskRecoveryDecision {
        decision: TaskRecoveryDecisionType::NoOp { assignment_id },
        resume,
        replacement,
        reason,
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
        apply_action,
        entity::{ResourceKind, ResourceNode, Storage, Worker, WorkerRole, WorkerStatus},
        evaluate_mission_goal, AllocationAsset, AllocationResult, Assignment,
        CapabilityRequirement, DependencyId, DependencyRequirementStatus,
        MissionContinuationCondition, MissionExecutionDisposition, MissionGoal, MissionGoalKind,
        MissionRiskLevel, MissionSafetyPriority, ResourceAllocation, Task, TaskDependency,
        TaskDuration, TaskExecution, TaskExecutionStatus, TaskKind, WorkerCapability, WorldState,
    };

    use super::{
        evaluate_task_recovery, task_recovery_decision_to_action, ReplacementRequirement,
        ResumeEligibility, TaskRecoveryDecisionType, TaskRecoveryMode, TaskRecoveryReason,
        TaskRecoveryRiskState,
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
        state.workers.insert(worker_id(3), worker(worker_id(3), 2));
        state.resource_nodes.insert(
            node_id(1),
            ResourceNode {
                id: node_id(1),
                kind: ResourceKind::Iron,
                position: Position::new(3, 0),
                remaining: Quantity::new(10),
            },
        );
        state.storage.insert(
            storage_id(1),
            Storage {
                id: storage_id(1),
                position: Position::new(0, 1),
                inventory: BTreeMap::new(),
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
            id: ObjectiveId::new(90),
            name: "task-recovery-goal",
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

    fn mission_eval(state: &WorldState, risk: MissionRiskLevel) -> crate::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &mission_goal(),
            risk,
            MissionExecutionDisposition::Clear,
        )
    }

    fn interrupted_execution() -> TaskExecution {
        TaskExecution {
            task_id: task_id(10),
            assignment_id: assignment_id(10),
            worker_id: worker_id(1),
            started_tick: Tick::new(2),
            required_duration: TaskDuration::new(4),
            progressed_ticks: TaskDuration::new(2),
            status: TaskExecutionStatus::Interrupted,
        }
    }

    fn allocation(assignment: u64, worker: u64) -> ResourceAllocation {
        ResourceAllocation {
            assignment: Assignment {
                id: assignment_id(assignment),
                task_id: task_id(10),
                worker_id: worker_id(worker),
            },
            task: Task {
                id: task_id(10),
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

    fn completed_dependency(prerequisite_assignment: u64) -> TaskDependency {
        TaskDependency {
            id: DependencyId::new(prerequisite_assignment),
            prerequisite_assignment_id: assignment_id(prerequisite_assignment),
            required_status: DependencyRequirementStatus::Completed,
        }
    }

    #[test]
    fn interrupted_task_can_resume_when_worker_assignment_mission_and_risk_are_valid() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        assert_eq!(decision.resume, ResumeEligibility::Eligible);
        assert_eq!(decision.replacement, ReplacementRequirement::NotRequired);
        assert_eq!(decision.reason, TaskRecoveryReason::ResumeEligible);
        assert_eq!(
            decision.decision,
            TaskRecoveryDecisionType::ResumeInterruptedWork {
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
                progressed_ticks: TaskDuration::new(2),
            }
        );
    }

    #[test]
    fn resumed_task_preserves_deterministic_progress() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());
        let before = state.clone();

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );
        let action = task_recovery_decision_to_action(&decision).expect("resume action");
        let resumed = apply_action(&state, &action).expect("resume should apply");

        assert_eq!(state, before);
        let execution = resumed
            .task_executions
            .get(&assignment_id(10))
            .expect("execution remains present");
        assert_eq!(execution.progressed_ticks, TaskDuration::new(2));
        assert_eq!(execution.status, TaskExecutionStatus::InProgress);
    }

    #[test]
    fn aborted_task_cannot_resume() {
        let mut state = base_world();
        let mut execution = interrupted_execution();
        execution.status = TaskExecutionStatus::Aborted;
        state.task_executions.insert(assignment_id(10), execution);

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        assert_eq!(
            decision.resume,
            ResumeEligibility::Ineligible(TaskRecoveryReason::AbortedTerminal)
        );
        assert!(matches!(
            decision.decision,
            TaskRecoveryDecisionType::NoOp { .. }
        ));
        assert!(task_recovery_decision_to_action(&decision).is_none());
    }

    #[test]
    fn unsafe_or_disabled_worker_requires_wait_or_replacement_rather_than_resume() {
        let mut state = base_world();
        state.workers.get_mut(&worker_id(1)).unwrap().status = WorkerStatus::Disabled;
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![allocation(11, 2)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        assert_eq!(
            decision.resume,
            ResumeEligibility::Ineligible(TaskRecoveryReason::WorkerDisabled)
        );
        assert!(matches!(
            decision.decision,
            TaskRecoveryDecisionType::StartReplacementWork { .. }
        ));

        let unsafe_decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Unsafe,
            &AllocationResult {
                allocations: vec![allocation(11, 2)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );
        assert_eq!(unsafe_decision.reason, TaskRecoveryReason::RiskUnsafe);
        assert!(matches!(
            unsafe_decision.decision,
            TaskRecoveryDecisionType::WaitForSafeConditions { .. }
        ));
    }

    #[test]
    fn replacement_assignment_is_deterministic_when_multiple_workers_are_eligible() {
        let mut state = base_world();
        state.workers.get_mut(&worker_id(1)).unwrap().status = WorkerStatus::Disabled;
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![allocation(12, 3), allocation(11, 2)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        match decision.decision {
            TaskRecoveryDecisionType::StartReplacementWork { replacement, .. } => {
                assert_eq!(replacement.assignment.id, assignment_id(11));
                assert_eq!(replacement.assignment.worker_id, worker_id(2));
            }
            other => panic!("expected replacement, got {other:?}"),
        }
    }

    #[test]
    fn replacement_recovery_respects_capability_requirements() {
        let mut state = base_world();
        state.workers.get_mut(&worker_id(1)).unwrap().status = WorkerStatus::Disabled;
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());

        let mut incompatible = allocation(11, 2);
        incompatible.worker_capabilities = vec![WorkerCapability::Transport];
        let compatible = allocation(12, 3);

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![incompatible, compatible],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        match decision.decision {
            TaskRecoveryDecisionType::StartReplacementWork { replacement, .. } => {
                assert_eq!(replacement.assignment.id, assignment_id(12));
                assert_eq!(replacement.assignment.worker_id, worker_id(3));
            }
            other => panic!("expected compatible replacement, got {other:?}"),
        }
    }

    #[test]
    fn recovery_respects_dependency_invalidity() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());
        let mut blocked_allocation = allocation(10, 1);
        blocked_allocation.dependencies = vec![completed_dependency(99)];

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![blocked_allocation],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        assert_eq!(
            decision.resume,
            ResumeEligibility::Ineligible(TaskRecoveryReason::DependencyInvalid)
        );
        assert_eq!(
            decision.replacement,
            ReplacementRequirement::Required(TaskRecoveryReason::DependencyInvalid)
        );
        assert!(matches!(
            decision.decision,
            TaskRecoveryDecisionType::NoOp { .. }
        ));
    }

    #[test]
    fn replacement_does_not_double_assign_already_active_workers() {
        let mut state = base_world();
        state.workers.get_mut(&worker_id(1)).unwrap().status = WorkerStatus::Disabled;
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());
        state.task_executions.insert(
            assignment_id(20),
            TaskExecution {
                task_id: task_id(20),
                assignment_id: assignment_id(20),
                worker_id: worker_id(2),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(2),
                progressed_ticks: TaskDuration::ZERO,
                status: TaskExecutionStatus::InProgress,
            },
        );

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![allocation(11, 2), allocation(12, 3)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        match decision.decision {
            TaskRecoveryDecisionType::StartReplacementWork { replacement, .. } => {
                assert_eq!(replacement.assignment.worker_id, worker_id(3));
            }
            other => panic!("expected replacement, got {other:?}"),
        }
    }

    #[test]
    fn restart_required_task_behavior_is_explicit() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());

        let decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![allocation(11, 2)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::RestartRequired,
        );

        assert_eq!(
            decision.resume,
            ResumeEligibility::Ineligible(TaskRecoveryReason::RestartRequired)
        );
        match decision.decision {
            TaskRecoveryDecisionType::StartReplacementWork {
                required_duration, ..
            } => assert_eq!(required_duration, TaskDuration::new(4)),
            other => panic!("expected restart replacement, got {other:?}"),
        }
    }

    #[test]
    fn recovery_decisions_are_pure_and_non_mutating() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), interrupted_execution());
        let before = state.clone();

        let _decision = evaluate_task_recovery(
            &state,
            &mission_eval(&state, MissionRiskLevel::Nominal),
            TaskRecoveryRiskState::Safe,
            &AllocationResult {
                allocations: vec![allocation(11, 2)],
                skipped: Vec::new(),
            },
            assignment_id(10),
            TaskRecoveryMode::PreserveProgress,
        );

        assert_eq!(state, before);
    }
}
