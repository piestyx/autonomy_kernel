use std::collections::BTreeSet;

use autonomy_core::{AssignmentId, ResourceNodeId, StorageId, TaskId, WorkerId};

use crate::{
    Assignment, CapabilityContext, CapabilityContextEvaluation, CapabilityContextReason,
    CapabilityRequirement, DependencyContext, MissionEvaluation, MissionGoalStatus, Task,
    TaskDependency, TaskDependencyStatus, TaskExecutionStatus, TaskKind, WorkerCapability,
    WorkerRole, WorkerStatus, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationWorkerStatus {
    Available,
    Blocked,
    Unsafe,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationWorker {
    pub worker_id: WorkerId,
    pub role: WorkerRole,
    pub status: AllocationWorkerStatus,
    pub capabilities: Vec<WorkerCapability>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllocationTaskPriority {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllocationAsset {
    ResourceNode(ResourceNodeId),
    Storage(StorageId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationCandidateTask {
    pub assignment_id: AssignmentId,
    pub task: Task,
    pub required_worker_role: WorkerRole,
    pub requirements: Vec<CapabilityRequirement>,
    pub dependencies: Vec<TaskDependency>,
    pub priority: AllocationTaskPriority,
    pub blocked: bool,
    pub unsafe_to_allocate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceAllocation {
    pub assignment: Assignment,
    pub task: Task,
    pub asset: AllocationAsset,
    pub worker_capabilities: Vec<WorkerCapability>,
    pub task_requirements: Vec<CapabilityRequirement>,
    pub dependencies: Vec<TaskDependency>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationSkipReason {
    MissionSatisfied,
    MissionUnsafe,
    MissionBlocked,
    TaskBlocked,
    TaskUnsafe,
    AssetUnavailable,
    DependencyPending,
    DependencyBlocked,
    DependencyInvalid,
    MissingCapabilityMetadata,
    IncompatibleCapability,
    NoEligibleWorker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationSkip {
    pub assignment_id: AssignmentId,
    pub task_id: TaskId,
    pub reason: AllocationSkipReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationResult {
    pub allocations: Vec<ResourceAllocation>,
    pub skipped: Vec<AllocationSkip>,
}

pub fn allocate_resources(
    state: &WorldState,
    mission: &MissionEvaluation,
    workers: &[AllocationWorker],
    candidate_tasks: &[AllocationCandidateTask],
) -> AllocationResult {
    let capability_context =
        CapabilityContext::from_world_allocation_inputs(state, workers, candidate_tasks);
    let dependency_context = DependencyContext::from_candidate_tasks(candidate_tasks);
    allocate_resources_with_context(
        state,
        mission,
        workers,
        candidate_tasks,
        &capability_context,
        &dependency_context,
    )
}

pub fn allocate_resources_with_context(
    state: &WorldState,
    mission: &MissionEvaluation,
    workers: &[AllocationWorker],
    candidate_tasks: &[AllocationCandidateTask],
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
) -> AllocationResult {
    let mut ordered_workers = workers.to_vec();
    ordered_workers.sort_by_key(|worker| (worker_role_rank(worker.role), worker.worker_id));

    let mut ordered_candidates = candidate_tasks.to_vec();
    ordered_candidates.sort_by_key(|candidate| {
        (
            candidate.priority,
            task_kind_rank(&candidate.task.kind),
            candidate.asset(),
            candidate.task.id,
            candidate.assignment_id,
        )
    });

    let Some(mission_reason) = mission_skip_reason(mission.status) else {
        let mut allocated_workers = BTreeSet::<WorkerId>::new();
        let busy_workers = state
            .task_executions
            .values()
            .filter(|execution| execution.status == TaskExecutionStatus::InProgress)
            .map(|execution| execution.worker_id)
            .collect::<BTreeSet<_>>();
        let mut allocations = Vec::new();
        let mut skipped = Vec::new();

        for candidate in ordered_candidates {
            if candidate.blocked {
                skipped.push(candidate.skip(AllocationSkipReason::TaskBlocked));
                continue;
            }
            if candidate.unsafe_to_allocate {
                skipped.push(candidate.skip(AllocationSkipReason::TaskUnsafe));
                continue;
            }
            if !asset_is_available(state, &candidate.task.kind) {
                skipped.push(candidate.skip(AllocationSkipReason::AssetUnavailable));
                continue;
            }
            match dependency_context
                .evaluate_assignment(state, candidate.assignment_id)
                .status
            {
                TaskDependencyStatus::Satisfied => {}
                TaskDependencyStatus::Pending => {
                    skipped.push(candidate.skip(AllocationSkipReason::DependencyPending));
                    continue;
                }
                TaskDependencyStatus::Blocked => {
                    skipped.push(candidate.skip(AllocationSkipReason::DependencyBlocked));
                    continue;
                }
                TaskDependencyStatus::Invalid => {
                    skipped.push(candidate.skip(AllocationSkipReason::DependencyInvalid));
                    continue;
                }
            }

            let structurally_eligible_workers = ordered_workers
                .iter()
                .filter(|worker| {
                    worker.role == candidate.required_worker_role
                        && worker.status == AllocationWorkerStatus::Available
                        && !allocated_workers.contains(&worker.worker_id)
                        && !busy_workers.contains(&worker.worker_id)
                        && matches!(
                            state.workers.get(&worker.worker_id),
                            Some(world_worker) if world_worker.status == WorkerStatus::Active
                        )
                })
                .collect::<Vec<_>>();

            let compatible_worker = structurally_eligible_workers.iter().find_map(|worker| {
                match capability_context
                    .evaluate_assignment(worker.worker_id, candidate.assignment_id)
                {
                    CapabilityContextEvaluation::Compatible {
                        worker_capabilities,
                        task_requirements,
                        ..
                    } => Some((worker, worker_capabilities, task_requirements)),
                    CapabilityContextEvaluation::Incompatible { .. } => None,
                }
            });

            let Some((worker, worker_capabilities, task_requirements)) = compatible_worker else {
                let reason = if structurally_eligible_workers.is_empty() {
                    AllocationSkipReason::NoEligibleWorker
                } else if structurally_eligible_workers.iter().any(|worker| {
                    matches!(
                        capability_context
                            .evaluate_assignment(worker.worker_id, candidate.assignment_id),
                        CapabilityContextEvaluation::Incompatible {
                            reason: CapabilityContextReason::MissingWorkerMetadata { .. }
                                | CapabilityContextReason::MissingTaskMetadata { .. },
                        }
                    )
                }) {
                    AllocationSkipReason::MissingCapabilityMetadata
                } else {
                    AllocationSkipReason::IncompatibleCapability
                };
                skipped.push(candidate.skip(reason));
                continue;
            };

            allocated_workers.insert(worker.worker_id);
            allocations.push(ResourceAllocation {
                assignment: Assignment {
                    id: candidate.assignment_id,
                    task_id: candidate.task.id,
                    worker_id: worker.worker_id,
                },
                task: candidate.task.clone(),
                asset: candidate.asset(),
                worker_capabilities,
                task_requirements,
                dependencies: candidate.dependencies.clone(),
            });
        }

        return AllocationResult {
            allocations,
            skipped,
        };
    };

    AllocationResult {
        allocations: Vec::new(),
        skipped: ordered_candidates
            .into_iter()
            .map(|candidate| candidate.skip(mission_reason))
            .collect(),
    }
}

impl AllocationCandidateTask {
    fn asset(&self) -> AllocationAsset {
        match self.task.kind {
            TaskKind::MineResource { node_id, .. } => AllocationAsset::ResourceNode(node_id),
            TaskKind::DepositResource { storage_id } => AllocationAsset::Storage(storage_id),
        }
    }

    fn skip(&self, reason: AllocationSkipReason) -> AllocationSkip {
        AllocationSkip {
            assignment_id: self.assignment_id,
            task_id: self.task.id,
            reason,
        }
    }
}

fn mission_skip_reason(status: MissionGoalStatus) -> Option<AllocationSkipReason> {
    match status {
        MissionGoalStatus::Pending | MissionGoalStatus::InProgress => None,
        MissionGoalStatus::Satisfied => Some(AllocationSkipReason::MissionSatisfied),
        MissionGoalStatus::Blocked => Some(AllocationSkipReason::MissionBlocked),
        MissionGoalStatus::Unsafe => Some(AllocationSkipReason::MissionUnsafe),
    }
}

fn task_kind_rank(kind: &TaskKind) -> u8 {
    match kind {
        TaskKind::MineResource { .. } => 0,
        TaskKind::DepositResource { .. } => 1,
    }
}

fn worker_role_rank(role: WorkerRole) -> u8 {
    match role {
        WorkerRole::Miner => 0,
        WorkerRole::Hauler => 1,
    }
}

fn asset_is_available(state: &WorldState, kind: &TaskKind) -> bool {
    match kind {
        TaskKind::MineResource { node_id, .. } => state
            .resource_nodes
            .get(node_id)
            .is_some_and(|node| !node.remaining.is_zero()),
        TaskKind::DepositResource { storage_id } => state.storage.contains_key(storage_id),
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
        evaluate_mission_goal, CapabilityRequirement, DependencyId, DependencyRequirementStatus,
        MissionContinuationCondition, MissionExecutionDisposition, MissionGoal, MissionGoalKind,
        MissionRiskLevel, MissionSafetyPriority, Task, TaskDependency, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, WorkerCapability, WorldState,
    };

    use super::{
        allocate_resources, AllocationAsset, AllocationCandidateTask, AllocationSkipReason,
        AllocationTaskPriority, AllocationWorker, AllocationWorkerStatus,
    };

    fn worker_id(value: u64) -> WorkerId {
        WorkerId::new(value)
    }

    fn node_id(value: u64) -> ResourceNodeId {
        ResourceNodeId::new(value)
    }

    fn storage_id(value: u64) -> StorageId {
        StorageId::new(value)
    }

    fn task_id(value: u64) -> TaskId {
        TaskId::new(value)
    }

    fn assignment_id(value: u64) -> AssignmentId {
        AssignmentId::new(value)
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
                role: WorkerRole::Hauler,
                position: Position::new(0, 1),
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
        state.resource_nodes.insert(
            node_id(2),
            ResourceNode {
                id: node_id(2),
                kind: ResourceKind::Iron,
                position: Position::new(3, 0),
                remaining: Quantity::new(10),
            },
        );
        state.storage.insert(
            storage_id(1),
            Storage {
                id: storage_id(1),
                position: Position::new(0, 2),
                inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::ZERO)]),
            },
        );
        state
    }

    fn mission_goal() -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(70),
            name: "allocation-test-goal",
            kind: MissionGoalKind::MaintainStockpile {
                storage_id: storage_id(1),
                resource: ResourceKind::Iron,
                target_quantity: Quantity::new(20),
            },
            safety: MissionSafetyPriority::CautionAllowed,
            continuation: MissionContinuationCondition::WhileFeasible,
            required_worker_role: WorkerRole::Miner,
        }
    }

    fn mission_eval(state: &WorldState) -> crate::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &mission_goal(),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        )
    }

    fn workers() -> Vec<AllocationWorker> {
        vec![
            AllocationWorker {
                worker_id: worker_id(2),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Mine],
            },
            AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Mine],
            },
            AllocationWorker {
                worker_id: worker_id(3),
                role: WorkerRole::Hauler,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            },
        ]
    }

    fn mine_candidate(
        assignment: u64,
        task: u64,
        node: u64,
        priority: AllocationTaskPriority,
    ) -> AllocationCandidateTask {
        AllocationCandidateTask {
            assignment_id: assignment_id(assignment),
            task: Task {
                id: task_id(task),
                objective_id: ObjectiveId::new(70),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(5),
                    node_id: node_id(node),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority,
            blocked: false,
            unsafe_to_allocate: false,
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
    fn multiple_workers_are_allocated_deterministically() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &workers(),
            &[
                mine_candidate(20, 20, 2, AllocationTaskPriority::Secondary),
                mine_candidate(10, 10, 1, AllocationTaskPriority::Primary),
            ],
        );

        assert_eq!(result.skipped, Vec::new());
        assert_eq!(result.allocations.len(), 2);
        assert_eq!(result.allocations[0].assignment.id, assignment_id(10));
        assert_eq!(result.allocations[0].assignment.worker_id, worker_id(1));
        assert_eq!(
            result.allocations[0].asset,
            AllocationAsset::ResourceNode(node_id(1))
        );
        assert_eq!(result.allocations[1].assignment.id, assignment_id(20));
        assert_eq!(result.allocations[1].assignment.worker_id, worker_id(2));
        assert_eq!(
            result.allocations[1].asset,
            AllocationAsset::ResourceNode(node_id(2))
        );
    }

    #[test]
    fn disabled_unsafe_and_blocked_workers_are_excluded() {
        let mut state = base_world();
        state
            .workers
            .get_mut(&worker_id(1))
            .expect("worker exists")
            .status = WorkerStatus::Disabled;

        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[
                AllocationWorker {
                    worker_id: worker_id(1),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Available,
                    capabilities: vec![WorkerCapability::Mine],
                },
                AllocationWorker {
                    worker_id: worker_id(2),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Unsafe,
                    capabilities: vec![WorkerCapability::Mine],
                },
                AllocationWorker {
                    worker_id: worker_id(3),
                    role: WorkerRole::Hauler,
                    status: AllocationWorkerStatus::Blocked,
                    capabilities: vec![WorkerCapability::Transport],
                },
            ],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.allocations, Vec::new());
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::NoEligibleWorker
        );
    }

    #[test]
    fn incompatible_worker_is_excluded_with_deterministic_reason() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            }],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.allocations, Vec::new());
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::IncompatibleCapability
        );
    }

    #[test]
    fn allocation_respects_capability_requirements() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[
                AllocationWorker {
                    worker_id: worker_id(1),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Available,
                    capabilities: vec![WorkerCapability::Transport],
                },
                AllocationWorker {
                    worker_id: worker_id(2),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Available,
                    capabilities: vec![WorkerCapability::Mine],
                },
            ],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.skipped, Vec::new());
        assert_eq!(result.allocations.len(), 1);
        assert_eq!(result.allocations[0].assignment.worker_id, worker_id(2));
        assert_eq!(
            result.allocations[0].task_requirements,
            vec![CapabilityRequirement::new(WorkerCapability::Mine)]
        );
    }

    #[test]
    fn allocation_prefers_world_owned_stable_capabilities() {
        let state =
            base_world().with_worker_capabilities(worker_id(1), vec![WorkerCapability::Mine]);
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            }],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.skipped, Vec::new());
        assert_eq!(result.allocations.len(), 1);
        assert_eq!(result.allocations[0].assignment.worker_id, worker_id(1));
        assert_eq!(
            result.allocations[0].worker_capabilities,
            vec![WorkerCapability::Mine]
        );
    }

    #[test]
    fn stable_capability_does_not_override_transient_blocked_status() {
        let state =
            base_world().with_worker_capabilities(worker_id(1), vec![WorkerCapability::Mine]);
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Blocked,
                capabilities: vec![WorkerCapability::Mine],
            }],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.allocations, Vec::new());
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::NoEligibleWorker
        );
    }

    #[test]
    fn no_allocation_occurs_when_no_compatible_worker_exists() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &[
                AllocationWorker {
                    worker_id: worker_id(1),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Available,
                    capabilities: vec![WorkerCapability::Inspect],
                },
                AllocationWorker {
                    worker_id: worker_id(2),
                    role: WorkerRole::Miner,
                    status: AllocationWorkerStatus::Available,
                    capabilities: vec![WorkerCapability::Repair],
                },
            ],
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.allocations, Vec::new());
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::IncompatibleCapability
        );
    }

    #[test]
    fn allocation_excludes_dependency_blocked_candidates() {
        let state = base_world();
        let mut candidate = mine_candidate(10, 10, 1, AllocationTaskPriority::Primary);
        candidate.dependencies = vec![completed_dependency(99)];

        let result = allocate_resources(&state, &mission_eval(&state), &workers(), &[candidate]);

        assert_eq!(result.allocations, Vec::new());
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::DependencyInvalid
        );
    }

    #[test]
    fn in_progress_workers_are_not_double_assigned() {
        let mut state = base_world();
        state.task_executions.insert(
            assignment_id(90),
            TaskExecution {
                task_id: task_id(90),
                assignment_id: assignment_id(90),
                worker_id: worker_id(1),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(3),
                progressed_ticks: TaskDuration::new(1),
                status: TaskExecutionStatus::InProgress,
            },
        );

        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &workers(),
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(result.allocations.len(), 1);
        assert_eq!(result.allocations[0].assignment.worker_id, worker_id(2));
    }

    #[test]
    fn resource_and_task_tie_break_order_is_stable() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &workers(),
            &[
                mine_candidate(30, 30, 2, AllocationTaskPriority::Primary),
                mine_candidate(20, 20, 1, AllocationTaskPriority::Primary),
                mine_candidate(10, 10, 1, AllocationTaskPriority::Primary),
            ],
        );

        assert_eq!(
            result
                .allocations
                .iter()
                .map(|allocation| allocation.assignment.id.value())
                .collect::<Vec<_>>(),
            vec![10, 20]
        );
        assert_eq!(result.skipped[0].assignment_id, assignment_id(30));
    }

    #[test]
    fn partial_allocation_occurs_when_fewer_workers_exist_than_tasks() {
        let state = base_world();
        let result = allocate_resources(
            &state,
            &mission_eval(&state),
            &workers(),
            &[
                mine_candidate(10, 10, 1, AllocationTaskPriority::Primary),
                mine_candidate(20, 20, 2, AllocationTaskPriority::Primary),
                mine_candidate(30, 30, 1, AllocationTaskPriority::Secondary),
            ],
        );

        assert_eq!(result.allocations.len(), 2);
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(
            result.skipped[0].reason,
            AllocationSkipReason::NoEligibleWorker
        );
    }

    #[test]
    fn no_allocation_occurs_when_mission_is_satisfied_or_unsafe_or_blocked() {
        let mut satisfied_state = base_world();
        satisfied_state
            .storage
            .get_mut(&storage_id(1))
            .expect("storage exists")
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(20));
        let satisfied = allocate_resources(
            &satisfied_state,
            &mission_eval(&satisfied_state),
            &workers(),
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );
        assert_eq!(satisfied.allocations, Vec::new());
        assert_eq!(
            satisfied.skipped[0].reason,
            AllocationSkipReason::MissionSatisfied
        );

        let unsafe_eval = evaluate_mission_goal(
            &base_world(),
            &mission_goal(),
            MissionRiskLevel::Blocked,
            MissionExecutionDisposition::RiskBlocked,
        );
        let unsafe_result = allocate_resources(
            &base_world(),
            &unsafe_eval,
            &workers(),
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );
        assert_eq!(unsafe_result.allocations, Vec::new());
        assert_eq!(
            unsafe_result.skipped[0].reason,
            AllocationSkipReason::MissionUnsafe
        );

        let mut blocked_state = base_world();
        blocked_state
            .workers
            .values_mut()
            .for_each(|worker| worker.status = WorkerStatus::Disabled);
        let blocked = allocate_resources(
            &blocked_state,
            &mission_eval(&blocked_state),
            &workers(),
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );
        assert_eq!(blocked.allocations, Vec::new());
        assert_eq!(
            blocked.skipped[0].reason,
            AllocationSkipReason::MissionBlocked
        );
    }

    #[test]
    fn allocation_output_is_pure_and_does_not_mutate_world_state() {
        let state = base_world();
        let original = state.clone();

        let _result = allocate_resources(
            &state,
            &mission_eval(&state),
            &workers(),
            &[mine_candidate(10, 10, 1, AllocationTaskPriority::Primary)],
        );

        assert_eq!(state, original);
    }
}
