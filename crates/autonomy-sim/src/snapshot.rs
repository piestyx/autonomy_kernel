use std::collections::BTreeMap;

use autonomy_core::{AssignmentId, Quantity, ResourceNodeId, StorageId, TaskId, Tick, WorkerId};

use crate::{
    capability::canonicalize_capabilities, AllocationAsset, AllocationCandidateTask,
    AllocationResult, AllocationSkipReason, AllocationTaskPriority, AllocationWorker,
    AllocationWorkerStatus, CapabilityRequirement, MissionEvaluation, MissionExecutionDisposition,
    MissionGoalStatus, MissionOutcomeEvaluation, MissionOutcomeReason, MissionOutcomeStatus,
    MissionPhase, MissionPhaseEvaluation, MissionPhaseReason, MissionProgress, MissionRiskLevel,
    ResourceKind, TaskDependency, TaskDuration, TaskExecutionStatus, TaskKind, WorkerCapability,
    WorkerRole, WorkerStatus, WorldState,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotInput<'a> {
    pub state: &'a WorldState,
    pub mission: &'a MissionEvaluation,
    pub phase: Option<&'a MissionPhaseEvaluation>,
    pub outcome: Option<&'a MissionOutcomeEvaluation>,
    pub allocation: Option<&'a AllocationResult>,
    pub workers: &'a [AllocationWorker],
    pub candidate_tasks: &'a [AllocationCandidateTask],
    pub recent_rejections: &'a [MissionSnapshotRejection],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshot {
    pub tick: Tick,
    pub mission: MissionSnapshotMission,
    pub workers: Vec<MissionSnapshotWorker>,
    pub task_executions: Vec<MissionSnapshotTaskExecution>,
    pub resources: Vec<MissionSnapshotResource>,
    pub stockpiles: Vec<MissionSnapshotStockpile>,
    pub candidate_work: Vec<MissionSnapshotCandidateWork>,
    pub allocations: Vec<MissionSnapshotAllocation>,
    pub skipped_allocations: Vec<MissionSnapshotAllocationSkip>,
    pub recent_rejections: Vec<MissionSnapshotRejection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotMission {
    pub status: MissionGoalStatus,
    pub should_continue: bool,
    pub progress: MissionProgress,
    pub risk: MissionSnapshotRisk,
    pub phase: Option<MissionPhase>,
    pub phase_reason: Option<MissionPhaseReason>,
    pub outcome: Option<MissionOutcomeStatus>,
    pub outcome_reason: Option<MissionOutcomeReason>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionSnapshotRisk {
    pub level: MissionRiskLevel,
    pub execution: MissionExecutionDisposition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotWorker {
    pub worker_id: WorkerId,
    pub role: WorkerRole,
    pub world_status: WorkerStatus,
    pub stable_capabilities: Vec<WorkerCapability>,
    pub transient_allocation_status: Option<AllocationWorkerStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotTaskExecution {
    pub assignment_id: AssignmentId,
    pub task_id: TaskId,
    pub worker_id: WorkerId,
    pub started_tick: Tick,
    pub required_duration: TaskDuration,
    pub progressed_ticks: TaskDuration,
    pub remaining_ticks: TaskDuration,
    pub status: TaskExecutionStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotResource {
    pub node_id: ResourceNodeId,
    pub resource: ResourceKind,
    pub remaining_quantity: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotStockpile {
    pub storage_id: StorageId,
    pub resource: ResourceKind,
    pub quantity: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotCandidateWork {
    pub assignment_id: AssignmentId,
    pub task_id: TaskId,
    pub asset: AllocationAsset,
    pub priority: AllocationTaskPriority,
    pub required_worker_role: WorkerRole,
    pub requirements: Vec<CapabilityRequirement>,
    pub dependencies: Vec<TaskDependency>,
    pub blocked: bool,
    pub unsafe_to_allocate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotAllocation {
    pub assignment_id: AssignmentId,
    pub task_id: TaskId,
    pub worker_id: WorkerId,
    pub asset: AllocationAsset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionSnapshotAllocationSkip {
    pub assignment_id: AssignmentId,
    pub task_id: TaskId,
    pub reason: AllocationSkipReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionSnapshotRejectionSource {
    Adapter,
    Proposal,
    Risk,
    Policy,
    Reducer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionSnapshotRejection {
    pub source: MissionSnapshotRejectionSource,
    pub reason: &'static str,
}

pub fn build_mission_snapshot(input: MissionSnapshotInput<'_>) -> MissionSnapshot {
    MissionSnapshot {
        tick: input.state.tick,
        mission: mission_summary(input.mission, input.phase, input.outcome),
        workers: worker_summaries(input.state, input.workers),
        task_executions: task_execution_summaries(input.state),
        resources: resource_summaries(input.state),
        stockpiles: stockpile_summaries(input.state),
        candidate_work: candidate_summaries(input.candidate_tasks),
        allocations: allocation_summaries(input.allocation),
        skipped_allocations: allocation_skip_summaries(input.allocation),
        recent_rejections: rejection_summaries(input.recent_rejections),
    }
}

fn mission_summary(
    mission: &MissionEvaluation,
    phase: Option<&MissionPhaseEvaluation>,
    outcome: Option<&MissionOutcomeEvaluation>,
) -> MissionSnapshotMission {
    MissionSnapshotMission {
        status: mission.status,
        should_continue: mission.should_continue,
        progress: mission.progress.clone(),
        risk: MissionSnapshotRisk {
            level: mission.risk_level,
            execution: mission.execution,
        },
        phase: phase.map(|phase| phase.phase),
        phase_reason: phase.map(|phase| phase.reason),
        outcome: outcome.map(|outcome| outcome.status),
        outcome_reason: outcome.map(|outcome| outcome.reason),
    }
}

fn worker_summaries(
    state: &WorldState,
    workers: &[AllocationWorker],
) -> Vec<MissionSnapshotWorker> {
    let transient_statuses = transient_worker_statuses(workers);
    state
        .workers
        .values()
        .map(|worker| MissionSnapshotWorker {
            worker_id: worker.id,
            role: worker.role,
            world_status: worker.status,
            stable_capabilities: state
                .worker_capabilities
                .get(&worker.id)
                .map(|capabilities| canonicalize_capabilities(capabilities))
                .unwrap_or_default(),
            transient_allocation_status: transient_statuses.get(&worker.id).copied(),
        })
        .collect()
}

fn transient_worker_statuses(
    workers: &[AllocationWorker],
) -> BTreeMap<WorkerId, AllocationWorkerStatus> {
    let mut statuses = BTreeMap::new();
    for worker in workers {
        statuses
            .entry(worker.worker_id)
            .and_modify(|status| {
                if allocation_status_rank(worker.status) > allocation_status_rank(*status) {
                    *status = worker.status;
                }
            })
            .or_insert(worker.status);
    }
    statuses
}

fn task_execution_summaries(state: &WorldState) -> Vec<MissionSnapshotTaskExecution> {
    state
        .task_executions
        .values()
        .map(|execution| MissionSnapshotTaskExecution {
            assignment_id: execution.assignment_id,
            task_id: execution.task_id,
            worker_id: execution.worker_id,
            started_tick: execution.started_tick,
            required_duration: execution.required_duration,
            progressed_ticks: execution.progressed_ticks,
            remaining_ticks: execution.remaining_ticks(),
            status: execution.status,
        })
        .collect()
}

fn resource_summaries(state: &WorldState) -> Vec<MissionSnapshotResource> {
    state
        .resource_nodes
        .values()
        .map(|node| MissionSnapshotResource {
            node_id: node.id,
            resource: node.kind,
            remaining_quantity: node.remaining,
        })
        .collect()
}

fn stockpile_summaries(state: &WorldState) -> Vec<MissionSnapshotStockpile> {
    state
        .storage
        .values()
        .flat_map(|storage| {
            storage
                .inventory
                .iter()
                .map(|(resource, quantity)| MissionSnapshotStockpile {
                    storage_id: storage.id,
                    resource: *resource,
                    quantity: *quantity,
                })
        })
        .collect()
}

fn candidate_summaries(
    candidate_tasks: &[AllocationCandidateTask],
) -> Vec<MissionSnapshotCandidateWork> {
    let mut summaries = candidate_tasks
        .iter()
        .map(|candidate| MissionSnapshotCandidateWork {
            assignment_id: candidate.assignment_id,
            task_id: candidate.task.id,
            asset: asset_for_task(&candidate.task.kind),
            priority: candidate.priority,
            required_worker_role: candidate.required_worker_role,
            requirements: ordered_requirements(&candidate.requirements),
            dependencies: ordered_dependencies(&candidate.dependencies),
            blocked: candidate.blocked,
            unsafe_to_allocate: candidate.unsafe_to_allocate,
        })
        .collect::<Vec<_>>();
    summaries.sort_by_key(|summary| {
        (
            summary.priority,
            asset_rank(summary.asset),
            summary.task_id,
            summary.assignment_id,
        )
    });
    summaries
}

fn allocation_summaries(allocation: Option<&AllocationResult>) -> Vec<MissionSnapshotAllocation> {
    let mut summaries = allocation
        .map(|allocation| {
            allocation
                .allocations
                .iter()
                .map(|allocation| MissionSnapshotAllocation {
                    assignment_id: allocation.assignment.id,
                    task_id: allocation.task.id,
                    worker_id: allocation.assignment.worker_id,
                    asset: allocation.asset,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    summaries.sort_by_key(|summary| {
        (
            summary.assignment_id,
            summary.task_id,
            summary.worker_id,
            asset_rank(summary.asset),
        )
    });
    summaries
}

fn allocation_skip_summaries(
    allocation: Option<&AllocationResult>,
) -> Vec<MissionSnapshotAllocationSkip> {
    let mut summaries = allocation
        .map(|allocation| {
            allocation
                .skipped
                .iter()
                .map(|skip| MissionSnapshotAllocationSkip {
                    assignment_id: skip.assignment_id,
                    task_id: skip.task_id,
                    reason: skip.reason,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    summaries.sort_by_key(|summary| {
        (
            summary.assignment_id,
            summary.task_id,
            allocation_skip_reason_rank(summary.reason),
        )
    });
    summaries
}

fn rejection_summaries(
    recent_rejections: &[MissionSnapshotRejection],
) -> Vec<MissionSnapshotRejection> {
    let mut summaries = recent_rejections.to_vec();
    summaries.sort_by_key(|rejection| (rejection.source, rejection.reason));
    summaries
}

fn asset_for_task(kind: &TaskKind) -> AllocationAsset {
    match kind {
        TaskKind::MineResource { node_id, .. } => AllocationAsset::ResourceNode(*node_id),
        TaskKind::DepositResource { storage_id } => AllocationAsset::Storage(*storage_id),
    }
}

fn ordered_requirements(requirements: &[CapabilityRequirement]) -> Vec<CapabilityRequirement> {
    let mut ordered = requirements.to_vec();
    ordered.sort();
    ordered.dedup();
    ordered
}

fn ordered_dependencies(dependencies: &[TaskDependency]) -> Vec<TaskDependency> {
    let mut ordered = dependencies.to_vec();
    ordered.sort_by_key(|dependency| {
        (
            dependency.prerequisite_assignment_id,
            dependency.required_status,
            dependency.id,
        )
    });
    ordered.dedup();
    ordered
}

fn asset_rank(asset: AllocationAsset) -> (u8, u64) {
    match asset {
        AllocationAsset::ResourceNode(node_id) => (0, node_id.value()),
        AllocationAsset::Storage(storage_id) => (1, storage_id.value()),
    }
}

fn allocation_status_rank(status: AllocationWorkerStatus) -> u8 {
    match status {
        AllocationWorkerStatus::Available => 0,
        AllocationWorkerStatus::Blocked => 1,
        AllocationWorkerStatus::Unsafe => 2,
    }
}

fn allocation_skip_reason_rank(reason: AllocationSkipReason) -> u8 {
    match reason {
        AllocationSkipReason::MissionSatisfied => 0,
        AllocationSkipReason::MissionUnsafe => 1,
        AllocationSkipReason::MissionBlocked => 2,
        AllocationSkipReason::TaskBlocked => 3,
        AllocationSkipReason::TaskUnsafe => 4,
        AllocationSkipReason::AssetUnavailable => 5,
        AllocationSkipReason::DependencyPending => 6,
        AllocationSkipReason::DependencyBlocked => 7,
        AllocationSkipReason::DependencyInvalid => 8,
        AllocationSkipReason::MissingCapabilityMetadata => 9,
        AllocationSkipReason::IncompatibleCapability => 10,
        AllocationSkipReason::NoEligibleWorker => 11,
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
        allocate_resources, build_mission_snapshot, evaluate_mission_goal,
        evaluate_mission_outcome, evaluate_mission_phase, AllocationAsset, AllocationCandidateTask,
        AllocationTaskPriority, AllocationWorker, AllocationWorkerStatus, CapabilityRequirement,
        DependencyId, DependencyRequirementStatus, MissionContinuationCondition,
        MissionExecutionDisposition, MissionGoal, MissionGoalKind, MissionOutcomeExecutionState,
        MissionOutcomeInput, MissionOutcomeRecoveryState, MissionPhaseExecutionState,
        MissionPhaseInput, MissionPhaseRiskState, MissionRiskLevel, MissionSafetyPriority,
        ResourceKind, ResourceNode, Storage, Task, TaskDependency, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, Worker, WorkerCapability, WorkerRole, WorkerStatus,
        WorldState,
    };

    use super::{MissionSnapshotInput, MissionSnapshotRejection, MissionSnapshotRejectionSource};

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

    fn world() -> WorldState {
        let mut state = WorldState::new();
        state.tick = Tick::new(4);
        state.workers.insert(
            worker_id(2),
            Worker {
                id: worker_id(2),
                role: WorkerRole::Hauler,
                position: Position::new(1, 0),
                battery: Quantity::new(8),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.workers.insert(
            worker_id(1),
            Worker {
                id: worker_id(1),
                role: WorkerRole::Miner,
                position: Position::new(0, 0),
                battery: Quantity::new(9),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.worker_capabilities.insert(
            worker_id(1),
            vec![
                WorkerCapability::Transport,
                WorkerCapability::Mine,
                WorkerCapability::Mine,
            ],
        );
        state
            .worker_capabilities
            .insert(worker_id(2), vec![WorkerCapability::Transport]);
        state.resource_nodes.insert(
            node_id(2),
            ResourceNode {
                id: node_id(2),
                kind: ResourceKind::Iron,
                position: Position::new(3, 0),
                remaining: Quantity::new(4),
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
                position: Position::new(0, 2),
                inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::new(3))]),
            },
        );
        state.task_executions.insert(
            assignment_id(30),
            TaskExecution {
                task_id: task_id(30),
                assignment_id: assignment_id(30),
                worker_id: worker_id(1),
                started_tick: Tick::new(1),
                required_duration: TaskDuration::new(3),
                progressed_ticks: TaskDuration::new(1),
                status: TaskExecutionStatus::Interrupted,
            },
        );
        state
    }

    fn goal() -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(10),
            name: "snapshot-test",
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

    fn mission(state: &WorldState) -> crate::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &goal(),
            MissionRiskLevel::Caution,
            MissionExecutionDisposition::Clear,
        )
    }

    fn workers() -> Vec<AllocationWorker> {
        vec![
            AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            },
            AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Unsafe,
                capabilities: vec![WorkerCapability::Transport],
            },
            AllocationWorker {
                worker_id: worker_id(2),
                role: WorkerRole::Hauler,
                status: AllocationWorkerStatus::Blocked,
                capabilities: vec![WorkerCapability::Transport],
            },
        ]
    }

    fn candidate(assignment: u64, task: u64, node: u64) -> AllocationCandidateTask {
        AllocationCandidateTask {
            assignment_id: assignment_id(assignment),
            task: Task {
                id: task_id(task),
                objective_id: ObjectiveId::new(10),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(5),
                    node_id: node_id(node),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![
                CapabilityRequirement::new(WorkerCapability::Mine),
                CapabilityRequirement::new(WorkerCapability::Mine),
            ],
            dependencies: vec![TaskDependency {
                id: DependencyId::new(2),
                prerequisite_assignment_id: assignment_id(30),
                required_status: DependencyRequirementStatus::Completed,
            }],
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }
    }

    #[test]
    fn snapshot_construction_is_deterministic_and_canonical() {
        let state = world();
        let mission = mission(&state);
        let candidates = vec![candidate(20, 20, 2), candidate(10, 10, 1)];
        let allocation = allocate_resources(&state, &mission, &workers(), &candidates);
        let phase = evaluate_mission_phase(
            &state,
            MissionPhaseInput {
                current_tick: state.tick,
                mission: &mission,
                risk: MissionPhaseRiskState::Safe,
                allocation: &allocation,
                recovery: None,
                execution: MissionPhaseExecutionState::Clear,
            },
        );
        let outcome = evaluate_mission_outcome(MissionOutcomeInput {
            current_tick: state.tick,
            max_tick: Tick::new(10),
            mission: &mission,
            phase: phase.phase,
            phase_reason: phase.reason,
            executions: &state.task_executions.values().cloned().collect::<Vec<_>>(),
            recovery: MissionOutcomeRecoveryState::Available,
            allocation_available: !allocation.allocations.is_empty(),
            execution: MissionOutcomeExecutionState::Clear,
        });
        let rejections = [
            MissionSnapshotRejection {
                source: MissionSnapshotRejectionSource::Reducer,
                reason: "invalid_transition",
            },
            MissionSnapshotRejection {
                source: MissionSnapshotRejectionSource::Adapter,
                reason: "unsupported_action",
            },
        ];

        let first = build_mission_snapshot(MissionSnapshotInput {
            state: &state,
            mission: &mission,
            phase: Some(&phase),
            outcome: Some(&outcome),
            allocation: Some(&allocation),
            workers: &workers(),
            candidate_tasks: &candidates,
            recent_rejections: &rejections,
        });
        let second = build_mission_snapshot(MissionSnapshotInput {
            state: &state,
            mission: &mission,
            phase: Some(&phase),
            outcome: Some(&outcome),
            allocation: Some(&allocation),
            workers: &workers(),
            candidate_tasks: &candidates,
            recent_rejections: &rejections,
        });

        assert_eq!(first, second);
        assert_eq!(
            first
                .workers
                .iter()
                .map(|worker| worker.worker_id)
                .collect::<Vec<_>>(),
            vec![worker_id(1), worker_id(2)]
        );
        assert_eq!(
            first.workers[0].stable_capabilities,
            vec![WorkerCapability::Mine, WorkerCapability::Transport]
        );
        assert_eq!(
            first
                .candidate_work
                .iter()
                .map(|candidate| candidate.assignment_id)
                .collect::<Vec<_>>(),
            vec![assignment_id(10), assignment_id(20)]
        );
        assert_eq!(
            first
                .recent_rejections
                .iter()
                .map(|rejection| rejection.source)
                .collect::<Vec<_>>(),
            vec![
                MissionSnapshotRejectionSource::Adapter,
                MissionSnapshotRejectionSource::Reducer,
            ]
        );
    }

    #[test]
    fn snapshot_is_pure_and_does_not_allocate_or_execute() {
        let state = world();
        let before = state.clone();
        let mission = mission(&state);
        let candidates = vec![candidate(10, 10, 1)];

        let snapshot = build_mission_snapshot(MissionSnapshotInput {
            state: &state,
            mission: &mission,
            phase: None,
            outcome: None,
            allocation: None,
            workers: &workers(),
            candidate_tasks: &candidates,
            recent_rejections: &[],
        });

        assert_eq!(state, before);
        assert_eq!(snapshot.candidate_work.len(), 1);
        assert!(snapshot.allocations.is_empty());
        assert!(snapshot.skipped_allocations.is_empty());
        assert_eq!(
            state
                .task_executions
                .get(&assignment_id(30))
                .expect("existing execution is unchanged")
                .status,
            TaskExecutionStatus::Interrupted
        );
    }

    #[test]
    fn snapshot_separates_stable_capability_from_transient_availability() {
        let state = world();
        let mission = mission(&state);
        let transient_workers = [AllocationWorker {
            worker_id: worker_id(1),
            role: WorkerRole::Miner,
            status: AllocationWorkerStatus::Unsafe,
            capabilities: vec![WorkerCapability::Transport],
        }];

        let snapshot = build_mission_snapshot(MissionSnapshotInput {
            state: &state,
            mission: &mission,
            phase: None,
            outcome: None,
            allocation: None,
            workers: &transient_workers,
            candidate_tasks: &[],
            recent_rejections: &[],
        });

        let worker = snapshot
            .workers
            .iter()
            .find(|worker| worker.worker_id == worker_id(1))
            .expect("worker summary exists");
        assert_eq!(
            worker.stable_capabilities,
            vec![WorkerCapability::Mine, WorkerCapability::Transport]
        );
        assert_eq!(
            worker.transient_allocation_status,
            Some(AllocationWorkerStatus::Unsafe)
        );
    }

    #[test]
    fn snapshot_contains_future_input_facts_without_authority() {
        let state = world();
        let mission = mission(&state);
        let candidates = vec![candidate(10, 10, 1)];
        let rejections = [MissionSnapshotRejection {
            source: MissionSnapshotRejectionSource::Policy,
            reason: "battery_reserve",
        }];

        let snapshot = build_mission_snapshot(MissionSnapshotInput {
            state: &state,
            mission: &mission,
            phase: None,
            outcome: None,
            allocation: None,
            workers: &workers(),
            candidate_tasks: &candidates,
            recent_rejections: &rejections,
        });

        assert_eq!(snapshot.tick, Tick::new(4));
        assert_eq!(snapshot.mission.status, mission.status);
        assert_eq!(snapshot.mission.risk.level, MissionRiskLevel::Caution);
        assert_eq!(snapshot.resources.len(), 2);
        assert_eq!(
            snapshot.stockpiles,
            vec![super::MissionSnapshotStockpile {
                storage_id: storage_id(1),
                resource: ResourceKind::Iron,
                quantity: Quantity::new(3),
            }]
        );
        assert_eq!(
            snapshot.candidate_work[0].asset,
            AllocationAsset::ResourceNode(node_id(1))
        );
        assert_eq!(snapshot.recent_rejections, rejections);
    }
}
