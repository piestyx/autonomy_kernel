use autonomy_core::{AssignmentId, WorkerId};

use crate::{
    AllocationResult, CapabilityContext, CapabilityContextEvaluation, DependencyContext,
    MissionEvaluation, MissionGoalStatus, Task, TaskDependencyStatus, TaskDuration, TaskExecution,
    TaskExecutionStatus, TaskKind, WorkerAction, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerRiskState {
    Nominal,
    Caution,
    Unsafe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerDecisionReason {
    ContinueAllowed,
    RiskUnsafe,
    AllocationAvailable,
    MissionSatisfied,
    MissionBlocked,
    WaitForSafeConditions,
    NoEligibleWork,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControllerDecisionType {
    ContinueActiveWork {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    InterruptAssignment {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    AbortAssignment {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    StartAllocatedWork {
        assignment: crate::Assignment,
        task: Task,
        required_duration: TaskDuration,
    },
    WaitForSafeConditions,
    NoOp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalAutonomyDecision {
    pub decision: ControllerDecisionType,
    pub reason: ControllerDecisionReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerDecisionResult {
    pub decisions: Vec<LocalAutonomyDecision>,
}

pub fn evaluate_local_autonomy(
    state: &WorldState,
    mission: &MissionEvaluation,
    risk: ControllerRiskState,
    allocation: &AllocationResult,
) -> ControllerDecisionResult {
    let capability_context = CapabilityContext::from_allocation_result(allocation);
    let dependency_context = DependencyContext::from_allocation_result(allocation);
    evaluate_local_autonomy_with_context(
        state,
        mission,
        risk,
        allocation,
        &capability_context,
        &dependency_context,
    )
}

pub fn evaluate_local_autonomy_with_context(
    state: &WorldState,
    mission: &MissionEvaluation,
    risk: ControllerRiskState,
    allocation: &AllocationResult,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
) -> ControllerDecisionResult {
    let active = active_task_executions(state);

    if mission.status == MissionGoalStatus::Satisfied {
        return single(
            ControllerDecisionType::NoOp,
            ControllerDecisionReason::MissionSatisfied,
        );
    }

    if mission.status == MissionGoalStatus::Blocked {
        return single(
            ControllerDecisionType::NoOp,
            ControllerDecisionReason::MissionBlocked,
        );
    }

    if risk == ControllerRiskState::Unsafe || mission.status == MissionGoalStatus::Unsafe {
        if active.is_empty() {
            return single(
                ControllerDecisionType::WaitForSafeConditions,
                ControllerDecisionReason::WaitForSafeConditions,
            );
        }

        return ControllerDecisionResult {
            decisions: active
                .into_iter()
                .map(|execution| LocalAutonomyDecision {
                    decision: ControllerDecisionType::InterruptAssignment {
                        assignment_id: execution.assignment_id,
                        worker_id: execution.worker_id,
                    },
                    reason: ControllerDecisionReason::RiskUnsafe,
                })
                .collect(),
        };
    }

    let mut decisions = active
        .iter()
        .map(|execution| LocalAutonomyDecision {
            decision: ControllerDecisionType::ContinueActiveWork {
                assignment_id: execution.assignment_id,
                worker_id: execution.worker_id,
            },
            reason: ControllerDecisionReason::ContinueAllowed,
        })
        .collect::<Vec<_>>();

    decisions.extend(
        allocation
            .allocations
            .iter()
            .filter(|allocation| {
                matches!(
                    capability_context.evaluate_assignment(
                        allocation.assignment.worker_id,
                        allocation.assignment.id
                    ),
                    CapabilityContextEvaluation::Compatible { .. }
                ) && matches!(
                    dependency_context
                        .evaluate_assignment(state, allocation.assignment.id)
                        .status,
                    TaskDependencyStatus::Satisfied
                )
            })
            .map(|allocation| LocalAutonomyDecision {
                decision: ControllerDecisionType::StartAllocatedWork {
                    assignment: allocation.assignment.clone(),
                    task: allocation.task.clone(),
                    required_duration: default_task_duration(&allocation.task),
                },
                reason: ControllerDecisionReason::AllocationAvailable,
            }),
    );

    if decisions.is_empty() {
        return single(
            ControllerDecisionType::NoOp,
            ControllerDecisionReason::NoEligibleWork,
        );
    }

    decisions.sort_by_key(decision_sort_key);
    ControllerDecisionResult { decisions }
}

pub fn control_decision_to_action(decision: &LocalAutonomyDecision) -> Option<WorkerAction> {
    match &decision.decision {
        ControllerDecisionType::ContinueActiveWork {
            assignment_id,
            worker_id,
        } => Some(WorkerAction::ProgressTask {
            assignment_id: *assignment_id,
            worker_id: *worker_id,
        }),
        ControllerDecisionType::InterruptAssignment {
            assignment_id,
            worker_id,
        } => Some(WorkerAction::InterruptTask {
            assignment_id: *assignment_id,
            worker_id: *worker_id,
        }),
        ControllerDecisionType::AbortAssignment {
            assignment_id,
            worker_id,
        } => Some(WorkerAction::AbortTask {
            assignment_id: *assignment_id,
            worker_id: *worker_id,
        }),
        ControllerDecisionType::StartAllocatedWork {
            assignment,
            task,
            required_duration,
        } => Some(WorkerAction::StartTask {
            task_id: task.id,
            assignment_id: assignment.id,
            worker_id: assignment.worker_id,
            required_duration: *required_duration,
        }),
        ControllerDecisionType::WaitForSafeConditions | ControllerDecisionType::NoOp => None,
    }
}

fn single(
    decision: ControllerDecisionType,
    reason: ControllerDecisionReason,
) -> ControllerDecisionResult {
    ControllerDecisionResult {
        decisions: vec![LocalAutonomyDecision { decision, reason }],
    }
}

fn active_task_executions(state: &WorldState) -> Vec<&TaskExecution> {
    state
        .task_executions
        .values()
        .filter(|execution| execution.status == TaskExecutionStatus::InProgress)
        .collect()
}

fn default_task_duration(task: &Task) -> TaskDuration {
    match task.kind {
        TaskKind::MineResource { .. } => TaskDuration::new(2),
        TaskKind::DepositResource { .. } => TaskDuration::new(1),
    }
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
        CapabilityRequirement, DependencyId, DependencyRequirementStatus,
        MissionContinuationCondition, MissionExecutionDisposition, MissionGoal, MissionGoalKind,
        MissionRiskLevel, MissionSafetyPriority, Task, TaskDependency, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, WorkerAction, WorkerCapability, WorldState,
    };

    use super::{
        control_decision_to_action, evaluate_local_autonomy, ControllerDecisionReason,
        ControllerDecisionType, ControllerRiskState,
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

    fn mission_goal() -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(80),
            name: "controller-goal",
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

    fn allocation_result() -> AllocationResult {
        AllocationResult {
            allocations: vec![crate::ResourceAllocation {
                assignment: Assignment {
                    id: assignment_id(20),
                    task_id: task_id(20),
                    worker_id: worker_id(2),
                },
                task: Task {
                    id: task_id(20),
                    objective_id: ObjectiveId::new(80),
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
            }],
            skipped: Vec::new(),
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
    fn continue_active_work_when_mission_and_risk_allow_it() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
        );

        assert_eq!(result.decisions.len(), 1);
        assert_eq!(
            result.decisions[0],
            super::LocalAutonomyDecision {
                decision: ControllerDecisionType::ContinueActiveWork {
                    assignment_id: assignment_id(10),
                    worker_id: worker_id(1),
                },
                reason: ControllerDecisionReason::ContinueAllowed,
            }
        );
    }

    #[test]
    fn interrupt_active_work_when_risk_becomes_unsafe() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 1));

        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Blocked,
                MissionExecutionDisposition::RiskBlocked,
            ),
            ControllerRiskState::Unsafe,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
        );

        assert_eq!(result.decisions.len(), 1);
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
    fn controller_does_not_mutate_world_state() {
        let state = base_world();
        let original = state.clone();

        let _ = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &allocation_result(),
        );

        assert_eq!(state, original);
    }

    #[test]
    fn allocation_driven_start_decision_is_emitted_for_eligible_worker() {
        let state = base_world();

        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &allocation_result(),
        );

        assert_eq!(result.decisions.len(), 1);
        match &result.decisions[0].decision {
            ControllerDecisionType::StartAllocatedWork {
                assignment,
                task,
                required_duration,
            } => {
                assert_eq!(assignment.id, assignment_id(20));
                assert_eq!(assignment.worker_id, worker_id(2));
                assert_eq!(task.id, task_id(20));
                assert_eq!(*required_duration, TaskDuration::new(2));
            }
            other => panic!("unexpected decision: {other:?}"),
        }
        assert_eq!(
            result.decisions[0].reason,
            ControllerDecisionReason::AllocationAvailable
        );
    }

    #[test]
    fn controller_does_not_emit_start_decision_for_dependency_blocked_work() {
        let state = base_world();
        let mut allocation = allocation_result();
        allocation.allocations[0].dependencies = vec![completed_dependency(99)];

        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &allocation,
        );

        assert_eq!(result.decisions.len(), 1);
        assert_eq!(result.decisions[0].decision, ControllerDecisionType::NoOp);
        assert_eq!(
            result.decisions[0].reason,
            ControllerDecisionReason::NoEligibleWork
        );
    }

    #[test]
    fn wait_or_noop_when_mission_is_satisfied_blocked_or_unsafe() {
        let mut satisfied_state = base_world();
        satisfied_state
            .storage
            .get_mut(&storage_id(1))
            .expect("storage exists")
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(20));
        let satisfied = evaluate_local_autonomy(
            &satisfied_state,
            &mission_eval(
                &satisfied_state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
        );
        assert_eq!(satisfied.decisions.len(), 1);
        assert_eq!(
            satisfied.decisions[0].decision,
            ControllerDecisionType::NoOp
        );

        let mut blocked_state = base_world();
        blocked_state
            .workers
            .values_mut()
            .for_each(|worker| worker.status = WorkerStatus::Disabled);
        let blocked = evaluate_local_autonomy(
            &blocked_state,
            &mission_eval(
                &blocked_state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
        );
        assert_eq!(blocked.decisions.len(), 1);
        assert_eq!(blocked.decisions[0].decision, ControllerDecisionType::NoOp);

        let unsafe_result = evaluate_local_autonomy(
            &base_world(),
            &mission_eval(
                &base_world(),
                MissionRiskLevel::Blocked,
                MissionExecutionDisposition::RiskBlocked,
            ),
            ControllerRiskState::Unsafe,
            &AllocationResult {
                allocations: Vec::new(),
                skipped: Vec::new(),
            },
        );
        assert_eq!(unsafe_result.decisions.len(), 1);
        assert_eq!(
            unsafe_result.decisions[0].decision,
            ControllerDecisionType::WaitForSafeConditions
        );
    }

    #[test]
    fn deterministic_ordering_is_stable_for_multiple_decisions() {
        let mut state = base_world();
        state
            .task_executions
            .insert(assignment_id(30), active_execution(30, 1));
        state
            .task_executions
            .insert(assignment_id(10), active_execution(10, 2));
        let allocation = AllocationResult {
            allocations: vec![
                crate::ResourceAllocation {
                    assignment: Assignment {
                        id: assignment_id(40),
                        task_id: task_id(40),
                        worker_id: worker_id(1),
                    },
                    task: Task {
                        id: task_id(40),
                        objective_id: ObjectiveId::new(80),
                        decision_id: None,
                        kind: TaskKind::DepositResource {
                            storage_id: storage_id(1),
                        },
                    },
                    asset: AllocationAsset::Storage(storage_id(1)),
                    worker_capabilities: vec![WorkerCapability::Transport],
                    task_requirements: vec![CapabilityRequirement::new(
                        WorkerCapability::Transport,
                    )],
                    dependencies: vec![],
                },
                crate::ResourceAllocation {
                    assignment: Assignment {
                        id: assignment_id(20),
                        task_id: task_id(20),
                        worker_id: worker_id(2),
                    },
                    task: Task {
                        id: task_id(20),
                        objective_id: ObjectiveId::new(80),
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
                },
            ],
            skipped: Vec::new(),
        };

        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &allocation,
        );

        assert_eq!(result.decisions.len(), 4);
        assert!(matches!(
            result.decisions[0].decision,
            ControllerDecisionType::ContinueActiveWork {
                assignment_id: id,
                ..
            } if id == assignment_id(10)
        ));
        assert!(matches!(
            result.decisions[1].decision,
            ControllerDecisionType::ContinueActiveWork {
                assignment_id: id,
                ..
            } if id == assignment_id(30)
        ));
        assert!(matches!(
            &result.decisions[2].decision,
            ControllerDecisionType::StartAllocatedWork { assignment, .. }
            if assignment.id == assignment_id(20)
        ));
        assert!(matches!(
            &result.decisions[3].decision,
            ControllerDecisionType::StartAllocatedWork { assignment, .. }
            if assignment.id == assignment_id(40)
        ));
    }

    #[test]
    fn controller_output_remains_distinct_from_policy_rejection_and_reducer_invalidity() {
        let state = base_world();
        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::PolicyRejected,
            ),
            ControllerRiskState::Nominal,
            &allocation_result(),
        );

        assert!(matches!(
            result.decisions[0].decision,
            ControllerDecisionType::StartAllocatedWork { .. }
        ));
        assert_eq!(
            result.decisions[0].reason,
            ControllerDecisionReason::AllocationAvailable
        );
    }

    #[test]
    fn pure_action_conversion_maps_only_actionable_decisions() {
        let state = base_world();
        let result = evaluate_local_autonomy(
            &state,
            &mission_eval(
                &state,
                MissionRiskLevel::Nominal,
                MissionExecutionDisposition::Clear,
            ),
            ControllerRiskState::Nominal,
            &allocation_result(),
        );

        let action = control_decision_to_action(&result.decisions[0]).expect("action should map");
        assert!(matches!(action, WorkerAction::StartTask { .. }));

        let noop = super::LocalAutonomyDecision {
            decision: ControllerDecisionType::NoOp,
            reason: ControllerDecisionReason::NoEligibleWork,
        };
        assert_eq!(control_decision_to_action(&noop), None);
    }
}
