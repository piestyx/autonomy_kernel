use autonomy_core::AssignmentId;

use crate::{
    AllocationCandidateTask, AllocationWorker, AllocationWorkerStatus, CapabilityContext,
    CapabilityContextEvaluation, CapabilityContextReason, DependencyContext,
    DependencyContextReason, MissionEvaluation, MissionGoalStatus, TaskDependencyStatus,
    WorkerRole, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanTemplateId(pub u64);

impl PlanTemplateId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlanTemplateKind {
    MineThenTransport,
    GenericOrderedWork,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanTemplate {
    pub id: PlanTemplateId,
    pub kind: PlanTemplateKind,
    pub priority: u16,
    pub candidates: Vec<AllocationCandidateTask>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanTemplateStatus {
    Selected,
    Eligible,
    Blocked,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanTemplateReason {
    Selected,
    EligibleNotSelected {
        selected_template_id: PlanTemplateId,
    },
    MissionSatisfied,
    MissionBlocked,
    MissionUnsafe,
    MissingWorkerRole {
        assignment_id: AssignmentId,
        required_role: WorkerRole,
    },
    MissingCapability {
        assignment_id: AssignmentId,
        required_role: WorkerRole,
    },
    MissingCapabilityMetadata {
        assignment_id: AssignmentId,
    },
    DependencyPending {
        assignment_id: AssignmentId,
    },
    DependencyBlocked {
        assignment_id: AssignmentId,
    },
    DependencyInvalid {
        assignment_id: AssignmentId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanTemplateEvaluation {
    pub id: PlanTemplateId,
    pub kind: PlanTemplateKind,
    pub priority: u16,
    pub status: PlanTemplateStatus,
    pub reason: PlanTemplateReason,
    pub candidates: Vec<AllocationCandidateTask>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanTemplateSelectionResult {
    pub templates: Vec<PlanTemplateEvaluation>,
}

pub fn select_plan_templates(
    state: &WorldState,
    mission: &MissionEvaluation,
    workers: &[AllocationWorker],
    templates: &[PlanTemplate],
) -> PlanTemplateSelectionResult {
    let mut ordered_templates = templates.to_vec();
    ordered_templates.sort_by_key(|template| (template.priority, template.kind, template.id));

    let mut selected_template_id = None;
    let mut evaluations = Vec::new();

    for template in ordered_templates {
        let mut evaluation = evaluate_template(state, mission, workers, &template);
        match evaluation.status {
            PlanTemplateStatus::Eligible if selected_template_id.is_none() => {
                evaluation.status = PlanTemplateStatus::Selected;
                evaluation.reason = PlanTemplateReason::Selected;
                selected_template_id = Some(template.id);
            }
            PlanTemplateStatus::Eligible => {
                evaluation.reason = PlanTemplateReason::EligibleNotSelected {
                    selected_template_id: selected_template_id
                        .expect("selected template id exists for later eligible templates"),
                };
            }
            PlanTemplateStatus::Selected
            | PlanTemplateStatus::Blocked
            | PlanTemplateStatus::Invalid => {}
        }
        evaluations.push(evaluation);
    }

    PlanTemplateSelectionResult {
        templates: evaluations,
    }
}

pub fn selected_template_candidates(
    selection: &PlanTemplateSelectionResult,
) -> Vec<AllocationCandidateTask> {
    selection
        .templates
        .iter()
        .find(|template| template.status == PlanTemplateStatus::Selected)
        .map(|template| template.candidates.clone())
        .unwrap_or_default()
}

fn evaluate_template(
    state: &WorldState,
    mission: &MissionEvaluation,
    workers: &[AllocationWorker],
    template: &PlanTemplate,
) -> PlanTemplateEvaluation {
    let candidates = ordered_candidates(&template.candidates);

    let mission_reason = match mission.status {
        MissionGoalStatus::Satisfied => Some(PlanTemplateReason::MissionSatisfied),
        MissionGoalStatus::Blocked => Some(PlanTemplateReason::MissionBlocked),
        MissionGoalStatus::Unsafe => Some(PlanTemplateReason::MissionUnsafe),
        MissionGoalStatus::Pending | MissionGoalStatus::InProgress => None,
    };
    if let Some(reason) = mission_reason {
        return PlanTemplateEvaluation {
            id: template.id,
            kind: template.kind,
            priority: template.priority,
            status: PlanTemplateStatus::Blocked,
            reason,
            candidates,
        };
    }

    let capability_context =
        CapabilityContext::from_world_allocation_inputs(state, workers, &candidates);
    let dependency_context = DependencyContext::from_candidate_tasks(&candidates);

    let mut has_ready_candidate = false;
    let mut first_block = None;

    for candidate in &candidates {
        match candidate_eligibility(
            state,
            workers,
            candidate,
            &capability_context,
            &dependency_context,
        ) {
            CandidateEligibility::Ready => {
                has_ready_candidate = true;
            }
            CandidateEligibility::Blocked { status, reason } => {
                if first_block.is_none() {
                    first_block = Some((status, reason));
                }
            }
        }
    }

    let (status, reason) = if has_ready_candidate {
        (PlanTemplateStatus::Eligible, PlanTemplateReason::Selected)
    } else {
        first_block.unwrap_or((
            PlanTemplateStatus::Blocked,
            PlanTemplateReason::MissionBlocked,
        ))
    };

    PlanTemplateEvaluation {
        id: template.id,
        kind: template.kind,
        priority: template.priority,
        status,
        reason,
        candidates,
    }
}

enum CandidateEligibility {
    Ready,
    Blocked {
        status: PlanTemplateStatus,
        reason: PlanTemplateReason,
    },
}

fn candidate_eligibility(
    state: &WorldState,
    workers: &[AllocationWorker],
    candidate: &AllocationCandidateTask,
    capability_context: &CapabilityContext,
    dependency_context: &DependencyContext,
) -> CandidateEligibility {
    let eligible_workers = workers
        .iter()
        .filter(|worker| {
            worker.role == candidate.required_worker_role
                && worker.status == AllocationWorkerStatus::Available
        })
        .collect::<Vec<_>>();

    if eligible_workers.is_empty() {
        return CandidateEligibility::Blocked {
            status: PlanTemplateStatus::Blocked,
            reason: PlanTemplateReason::MissingWorkerRole {
                assignment_id: candidate.assignment_id,
                required_role: candidate.required_worker_role,
            },
        };
    }

    let has_compatible_worker = eligible_workers.iter().any(|worker| {
        matches!(
            capability_context.evaluate_assignment(worker.worker_id, candidate.assignment_id),
            CapabilityContextEvaluation::Compatible { .. }
        )
    });

    if !has_compatible_worker {
        let reason = eligible_workers
            .iter()
            .find_map(|worker| {
                match capability_context
                    .evaluate_assignment(worker.worker_id, candidate.assignment_id)
                {
                    CapabilityContextEvaluation::Incompatible {
                        reason:
                            CapabilityContextReason::MissingWorkerMetadata { .. }
                            | CapabilityContextReason::MissingTaskMetadata { .. },
                    } => Some(PlanTemplateReason::MissingCapabilityMetadata {
                        assignment_id: candidate.assignment_id,
                    }),
                    CapabilityContextEvaluation::Incompatible {
                        reason: CapabilityContextReason::AllRequirementsMet,
                    } => Some(PlanTemplateReason::MissingCapabilityMetadata {
                        assignment_id: candidate.assignment_id,
                    }),
                    CapabilityContextEvaluation::Incompatible {
                        reason: CapabilityContextReason::MissingCapability { .. },
                    } => Some(PlanTemplateReason::MissingCapability {
                        assignment_id: candidate.assignment_id,
                        required_role: candidate.required_worker_role,
                    }),
                    CapabilityContextEvaluation::Compatible { .. } => None,
                }
            })
            .unwrap_or(PlanTemplateReason::MissingCapability {
                assignment_id: candidate.assignment_id,
                required_role: candidate.required_worker_role,
            });

        return CandidateEligibility::Blocked {
            status: PlanTemplateStatus::Blocked,
            reason,
        };
    }

    match dependency_context
        .evaluate_assignment(state, candidate.assignment_id)
        .status
    {
        TaskDependencyStatus::Satisfied => CandidateEligibility::Ready,
        TaskDependencyStatus::Pending => CandidateEligibility::Blocked {
            status: PlanTemplateStatus::Blocked,
            reason: PlanTemplateReason::DependencyPending {
                assignment_id: candidate.assignment_id,
            },
        },
        TaskDependencyStatus::Blocked => CandidateEligibility::Blocked {
            status: PlanTemplateStatus::Blocked,
            reason: PlanTemplateReason::DependencyBlocked {
                assignment_id: candidate.assignment_id,
            },
        },
        TaskDependencyStatus::Invalid => {
            let reason = match dependency_context
                .evaluate_assignment(state, candidate.assignment_id)
                .reason
            {
                DependencyContextReason::MissingTaskMetadata { .. }
                | DependencyContextReason::MissingPrerequisiteExecution { .. }
                | DependencyContextReason::SelfDependency { .. } => {
                    PlanTemplateReason::DependencyInvalid {
                        assignment_id: candidate.assignment_id,
                    }
                }
                DependencyContextReason::AllSatisfied
                | DependencyContextReason::PrerequisitePending { .. }
                | DependencyContextReason::PrerequisiteBlocked { .. } => {
                    PlanTemplateReason::DependencyInvalid {
                        assignment_id: candidate.assignment_id,
                    }
                }
            };
            CandidateEligibility::Blocked {
                status: PlanTemplateStatus::Invalid,
                reason,
            }
        }
    }
}

fn ordered_candidates(candidates: &[AllocationCandidateTask]) -> Vec<AllocationCandidateTask> {
    let mut ordered = candidates.to_vec();
    ordered.sort_by_key(|candidate| {
        (
            candidate.priority,
            candidate.task.id,
            candidate.assignment_id,
        )
    });
    ordered
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use autonomy_core::{
        AssignmentId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, TaskId, Tick,
        WorkerId,
    };

    use crate::{
        allocate_resources,
        entity::{ResourceKind, ResourceNode, Storage, Worker, WorkerRole, WorkerStatus},
        evaluate_mission_goal, AllocationCandidateTask, AllocationTaskPriority,
        AllocationWorkerStatus, CapabilityRequirement, DependencyId, DependencyRequirementStatus,
        MissionContinuationCondition, MissionExecutionDisposition, MissionGoal, MissionGoalKind,
        MissionRiskLevel, MissionSafetyPriority, Task, TaskDependency, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, WorkerCapability, WorldState,
    };

    use super::{
        select_plan_templates, selected_template_candidates, PlanTemplate, PlanTemplateId,
        PlanTemplateKind, PlanTemplateReason, PlanTemplateStatus,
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
                role: WorkerRole::Hauler,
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
                inventory: BTreeMap::new(),
            },
        );
        state
    }

    fn mission(state: &WorldState) -> crate::MissionEvaluation {
        evaluate_mission_goal(
            state,
            &MissionGoal {
                id: ObjectiveId::new(490),
                name: "plan-template-goal",
                kind: MissionGoalKind::MaintainStockpile {
                    storage_id: storage_id(1),
                    resource: ResourceKind::Iron,
                    target_quantity: Quantity::new(10),
                },
                safety: MissionSafetyPriority::CautionAllowed,
                continuation: MissionContinuationCondition::WhileFeasible,
                required_worker_role: WorkerRole::Miner,
            },
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        )
    }

    fn workers() -> Vec<crate::AllocationWorker> {
        vec![
            crate::AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Mine],
            },
            crate::AllocationWorker {
                worker_id: worker_id(2),
                role: WorkerRole::Hauler,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            },
        ]
    }

    fn mine_candidate(assignment: u64, task: u64) -> AllocationCandidateTask {
        AllocationCandidateTask {
            assignment_id: assignment_id(assignment),
            task: Task {
                id: task_id(task),
                objective_id: ObjectiveId::new(490),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(5),
                    node_id: node_id(1),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }
    }

    fn transport_candidate(
        assignment: u64,
        task: u64,
        dependency_assignment: u64,
    ) -> AllocationCandidateTask {
        AllocationCandidateTask {
            assignment_id: assignment_id(assignment),
            task: Task {
                id: task_id(task),
                objective_id: ObjectiveId::new(490),
                decision_id: None,
                kind: TaskKind::DepositResource {
                    storage_id: storage_id(1),
                },
            },
            required_worker_role: WorkerRole::Hauler,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Transport)],
            dependencies: vec![TaskDependency {
                id: DependencyId::new(dependency_assignment),
                prerequisite_assignment_id: assignment_id(dependency_assignment),
                required_status: DependencyRequirementStatus::Completed,
            }],
            priority: AllocationTaskPriority::Secondary,
            blocked: false,
            unsafe_to_allocate: false,
        }
    }

    fn template(id: u64, priority: u16, candidates: Vec<AllocationCandidateTask>) -> PlanTemplate {
        PlanTemplate {
            id: PlanTemplateId::new(id),
            kind: PlanTemplateKind::MineThenTransport,
            priority,
            candidates,
        }
    }

    #[test]
    fn eligible_template_selected_deterministically() {
        let state = base_world();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[
                template(2, 1, vec![mine_candidate(20, 20)]),
                template(1, 1, vec![mine_candidate(10, 10)]),
            ],
        );

        assert_eq!(selection.templates[0].id, PlanTemplateId::new(1));
        assert_eq!(selection.templates[0].status, PlanTemplateStatus::Selected);
        assert_eq!(selection.templates[1].status, PlanTemplateStatus::Eligible);
    }

    #[test]
    fn lower_priority_template_skipped_when_higher_priority_eligible_exists() {
        let state = base_world();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[
                template(1, 0, vec![mine_candidate(10, 10)]),
                template(2, 1, vec![mine_candidate(20, 20)]),
            ],
        );

        assert_eq!(selection.templates[0].status, PlanTemplateStatus::Selected);
        assert_eq!(
            selection.templates[1].reason,
            PlanTemplateReason::EligibleNotSelected {
                selected_template_id: PlanTemplateId::new(1),
            }
        );
    }

    #[test]
    fn unmet_dependency_blocks_template() {
        let mut state = base_world();
        state.task_executions.insert(
            assignment_id(10),
            TaskExecution {
                task_id: task_id(10),
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(2),
                progressed_ticks: TaskDuration::new(1),
                status: TaskExecutionStatus::InProgress,
            },
        );
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[template(1, 0, vec![transport_candidate(20, 20, 10)])],
        );

        assert_eq!(selection.templates[0].status, PlanTemplateStatus::Blocked);
        assert_eq!(
            selection.templates[0].reason,
            PlanTemplateReason::DependencyPending {
                assignment_id: assignment_id(20),
            }
        );
    }

    #[test]
    fn missing_capability_blocks_template() {
        let state = base_world();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &[crate::AllocationWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Transport],
            }],
            &[template(1, 0, vec![mine_candidate(10, 10)])],
        );

        assert_eq!(selection.templates[0].status, PlanTemplateStatus::Blocked);
        assert_eq!(
            selection.templates[0].reason,
            PlanTemplateReason::MissingCapability {
                assignment_id: assignment_id(10),
                required_role: WorkerRole::Miner,
            }
        );
    }

    #[test]
    fn generated_candidates_preserve_stable_ordering() {
        let state = base_world();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[template(
                1,
                0,
                vec![transport_candidate(20, 20, 10), mine_candidate(10, 10)],
            )],
        );

        assert_eq!(
            selection.templates[0]
                .candidates
                .iter()
                .map(|candidate| candidate.assignment_id.value())
                .collect::<Vec<_>>(),
            vec![10, 20]
        );
    }

    #[test]
    fn template_output_feeds_allocation_without_mutation() {
        let state = base_world();
        let before = state.clone();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[template(1, 0, vec![mine_candidate(10, 10)])],
        );
        let candidates = selected_template_candidates(&selection);
        let allocation = allocate_resources(&state, &mission(&state), &workers(), &candidates);

        assert_eq!(state, before);
        assert_eq!(allocation.allocations.len(), 1);
        assert_eq!(allocation.allocations[0].assignment.id, assignment_id(10));
    }

    #[test]
    fn no_direct_reducer_or_action_execution_from_template_layer() {
        let mut state = base_world();
        state.task_executions.insert(
            assignment_id(10),
            TaskExecution {
                task_id: task_id(10),
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(1),
                progressed_ticks: TaskDuration::new(1),
                status: TaskExecutionStatus::Completed,
            },
        );
        let before = state.clone();
        let selection = select_plan_templates(
            &state,
            &mission(&state),
            &workers(),
            &[template(
                1,
                0,
                vec![mine_candidate(10, 10), transport_candidate(20, 20, 10)],
            )],
        );

        assert_eq!(state, before);
        assert_eq!(selected_template_candidates(&selection).len(), 2);
    }
}
