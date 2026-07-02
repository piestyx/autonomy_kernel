use std::collections::BTreeMap;

use autonomy_core::{AssignmentId, WorkerId};

use crate::{AllocationCandidateTask, AllocationResult, AllocationWorker, WorldState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerCapability {
    Mine,
    Transport,
    Repair,
    Inspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CapabilityRequirement {
    pub capability: WorkerCapability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityCompatibilityReason {
    AllRequirementsMet,
    MissingCapability { required: WorkerCapability },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityCompatibility {
    Compatible(CapabilityCompatibilityReason),
    Incompatible(CapabilityCompatibilityReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilityContextReason {
    AllRequirementsMet,
    MissingWorkerMetadata { worker_id: WorkerId },
    MissingTaskMetadata { assignment_id: AssignmentId },
    MissingCapability { required: WorkerCapability },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityContextEvaluation {
    Compatible {
        worker_capabilities: Vec<WorkerCapability>,
        task_requirements: Vec<CapabilityRequirement>,
        reason: CapabilityContextReason,
    },
    Incompatible {
        reason: CapabilityContextReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CapabilityContext {
    worker_capabilities: BTreeMap<WorkerId, Vec<WorkerCapability>>,
    task_requirements: BTreeMap<AssignmentId, Vec<CapabilityRequirement>>,
}

pub fn evaluate_capability_compatibility(
    worker_capabilities: &[WorkerCapability],
    requirements: &[CapabilityRequirement],
) -> CapabilityCompatibility {
    let capabilities = canonicalize_capabilities(worker_capabilities);
    let ordered_requirements = canonicalize_requirements(requirements);

    for requirement in ordered_requirements {
        if !capabilities.contains(&requirement.capability) {
            return CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::MissingCapability {
                    required: requirement.capability,
                },
            );
        }
    }

    CapabilityCompatibility::Compatible(CapabilityCompatibilityReason::AllRequirementsMet)
}

impl CapabilityRequirement {
    pub const fn new(capability: WorkerCapability) -> Self {
        Self { capability }
    }
}

impl CapabilityContext {
    pub fn from_allocation_inputs(
        workers: &[AllocationWorker],
        candidate_tasks: &[AllocationCandidateTask],
    ) -> Self {
        let mut worker_capabilities = BTreeMap::new();
        for worker in workers {
            worker_capabilities.insert(
                worker.worker_id,
                canonicalize_capabilities(&worker.capabilities),
            );
        }

        let mut task_requirements = BTreeMap::new();
        for candidate in candidate_tasks {
            task_requirements.insert(
                candidate.assignment_id,
                canonicalize_requirements(&candidate.requirements),
            );
        }

        Self {
            worker_capabilities,
            task_requirements,
        }
    }

    pub fn from_world_allocation_inputs(
        state: &WorldState,
        workers: &[AllocationWorker],
        candidate_tasks: &[AllocationCandidateTask],
    ) -> Self {
        let mut context = Self::from_allocation_inputs(workers, candidate_tasks);
        for (worker_id, capabilities) in &state.worker_capabilities {
            context
                .worker_capabilities
                .insert(*worker_id, canonicalize_capabilities(capabilities));
        }
        context
    }

    pub fn from_world_candidate_tasks(
        state: &WorldState,
        candidate_tasks: &[AllocationCandidateTask],
    ) -> Self {
        let mut task_requirements = BTreeMap::new();
        for candidate in candidate_tasks {
            task_requirements.insert(
                candidate.assignment_id,
                canonicalize_requirements(&candidate.requirements),
            );
        }

        Self {
            worker_capabilities: state
                .worker_capabilities
                .iter()
                .map(|(worker_id, capabilities)| {
                    (*worker_id, canonicalize_capabilities(capabilities))
                })
                .collect(),
            task_requirements,
        }
    }

    pub fn from_allocation_result(allocation: &AllocationResult) -> Self {
        let mut context = Self::default();
        for candidate in &allocation.allocations {
            context
                .worker_capabilities
                .entry(candidate.assignment.worker_id)
                .or_default()
                .extend_from_slice(&candidate.worker_capabilities);
            context
                .task_requirements
                .entry(candidate.assignment.id)
                .or_default()
                .extend_from_slice(&candidate.task_requirements);
        }

        for capabilities in context.worker_capabilities.values_mut() {
            *capabilities = canonicalize_capabilities(capabilities);
        }
        for requirements in context.task_requirements.values_mut() {
            *requirements = canonicalize_requirements(requirements);
        }

        context
    }

    pub fn worker_capabilities(&self, worker_id: WorkerId) -> Option<Vec<WorkerCapability>> {
        self.worker_capabilities.get(&worker_id).cloned()
    }

    pub fn task_requirements(
        &self,
        assignment_id: AssignmentId,
    ) -> Option<Vec<CapabilityRequirement>> {
        self.task_requirements.get(&assignment_id).cloned()
    }

    pub fn evaluate_assignment(
        &self,
        worker_id: WorkerId,
        assignment_id: AssignmentId,
    ) -> CapabilityContextEvaluation {
        let Some(worker_capabilities) = self.worker_capabilities(worker_id) else {
            return CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingWorkerMetadata { worker_id },
            };
        };
        let Some(task_requirements) = self.task_requirements(assignment_id) else {
            return CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingTaskMetadata { assignment_id },
            };
        };

        match evaluate_capability_compatibility(&worker_capabilities, &task_requirements) {
            CapabilityCompatibility::Compatible(
                CapabilityCompatibilityReason::AllRequirementsMet,
            )
            | CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::AllRequirementsMet,
            ) => CapabilityContextEvaluation::Compatible {
                worker_capabilities,
                task_requirements,
                reason: CapabilityContextReason::AllRequirementsMet,
            },
            CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::MissingCapability { required },
            ) => CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingCapability { required },
            },
            CapabilityCompatibility::Compatible(
                CapabilityCompatibilityReason::MissingCapability { required },
            ) => CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingCapability { required },
            },
        }
    }
}

pub(crate) fn canonicalize_capabilities(
    capabilities: &[WorkerCapability],
) -> Vec<WorkerCapability> {
    let mut canonical = capabilities.to_vec();
    canonical.sort();
    canonical.dedup();
    canonical
}

fn canonicalize_requirements(requirements: &[CapabilityRequirement]) -> Vec<CapabilityRequirement> {
    let mut canonical = requirements.to_vec();
    canonical.sort();
    canonical.dedup();
    canonical
}

#[cfg(test)]
mod tests {
    use autonomy_core::{AssignmentId, ObjectiveId, Quantity, ResourceNodeId, TaskId, WorkerId};

    use crate::{
        AllocationCandidateTask, AllocationTaskPriority, AllocationWorker, AllocationWorkerStatus,
        Task, TaskKind, WorkerCapability, WorkerRole, WorldState,
    };

    use super::{
        evaluate_capability_compatibility, CapabilityCompatibility, CapabilityCompatibilityReason,
        CapabilityContext, CapabilityContextEvaluation, CapabilityContextReason,
        CapabilityRequirement,
    };

    #[test]
    fn compatible_worker_is_allowed_for_required_task() {
        let result = evaluate_capability_compatibility(
            &[WorkerCapability::Inspect, WorkerCapability::Mine],
            &[CapabilityRequirement::new(WorkerCapability::Mine)],
        );

        assert_eq!(
            result,
            CapabilityCompatibility::Compatible(CapabilityCompatibilityReason::AllRequirementsMet)
        );
    }

    #[test]
    fn incompatible_worker_is_blocked_with_deterministic_reason() {
        let result = evaluate_capability_compatibility(
            &[WorkerCapability::Transport],
            &[
                CapabilityRequirement::new(WorkerCapability::Inspect),
                CapabilityRequirement::new(WorkerCapability::Mine),
            ],
        );

        assert_eq!(
            result,
            CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::MissingCapability {
                    required: WorkerCapability::Mine,
                },
            )
        );
    }

    #[test]
    fn capability_context_reports_missing_metadata_deterministically() {
        let context = CapabilityContext::from_allocation_inputs(
            &[AllocationWorker {
                worker_id: WorkerId::new(1),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![WorkerCapability::Mine],
            }],
            &[],
        );

        assert_eq!(
            context.evaluate_assignment(WorkerId::new(2), AssignmentId::new(10)),
            CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingWorkerMetadata {
                    worker_id: WorkerId::new(2),
                },
            }
        );
        assert_eq!(
            context.evaluate_assignment(WorkerId::new(1), AssignmentId::new(10)),
            CapabilityContextEvaluation::Incompatible {
                reason: CapabilityContextReason::MissingTaskMetadata {
                    assignment_id: AssignmentId::new(10),
                },
            }
        );
    }

    #[test]
    fn capability_context_canonicalizes_metadata_ordering() {
        let context = CapabilityContext::from_allocation_inputs(
            &[AllocationWorker {
                worker_id: WorkerId::new(2),
                role: WorkerRole::Miner,
                status: AllocationWorkerStatus::Available,
                capabilities: vec![
                    WorkerCapability::Inspect,
                    WorkerCapability::Mine,
                    WorkerCapability::Mine,
                ],
            }],
            &[AllocationCandidateTask {
                assignment_id: AssignmentId::new(10),
                task: Task {
                    id: TaskId::new(10),
                    objective_id: ObjectiveId::new(1),
                    decision_id: None,
                    kind: TaskKind::MineResource {
                        resource: crate::ResourceKind::Iron,
                        quantity: Quantity::new(1),
                        node_id: ResourceNodeId::new(1),
                    },
                },
                required_worker_role: WorkerRole::Miner,
                requirements: vec![
                    CapabilityRequirement::new(WorkerCapability::Mine),
                    CapabilityRequirement::new(WorkerCapability::Mine),
                ],
                dependencies: vec![],
                priority: AllocationTaskPriority::Primary,
                blocked: false,
                unsafe_to_allocate: false,
            }],
        );

        assert_eq!(
            context.worker_capabilities(WorkerId::new(2)),
            Some(vec![WorkerCapability::Mine, WorkerCapability::Inspect])
        );
        assert_eq!(
            context.task_requirements(AssignmentId::new(10)),
            Some(vec![CapabilityRequirement::new(WorkerCapability::Mine)])
        );
    }

    #[test]
    fn world_owned_capabilities_are_canonicalized_and_used() {
        let state = WorldState::new().with_worker_capabilities(
            WorkerId::new(2),
            vec![
                WorkerCapability::Inspect,
                WorkerCapability::Mine,
                WorkerCapability::Inspect,
            ],
        );
        let candidates = vec![AllocationCandidateTask {
            assignment_id: AssignmentId::new(10),
            task: Task {
                id: TaskId::new(10),
                objective_id: ObjectiveId::new(1),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: crate::ResourceKind::Iron,
                    quantity: Quantity::new(1),
                    node_id: ResourceNodeId::new(1),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }];

        let context = CapabilityContext::from_world_candidate_tasks(&state, &candidates);

        assert_eq!(
            context.worker_capabilities(WorkerId::new(2)),
            Some(vec![WorkerCapability::Mine, WorkerCapability::Inspect])
        );
        assert_eq!(
            context.evaluate_assignment(WorkerId::new(2), AssignmentId::new(10)),
            CapabilityContextEvaluation::Compatible {
                worker_capabilities: vec![WorkerCapability::Mine, WorkerCapability::Inspect],
                task_requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
                reason: CapabilityContextReason::AllRequirementsMet,
            }
        );
    }

    #[test]
    fn world_capabilities_override_stale_caller_metadata() {
        let state = WorldState::new()
            .with_worker_capabilities(WorkerId::new(1), vec![WorkerCapability::Mine]);
        let workers = vec![AllocationWorker {
            worker_id: WorkerId::new(1),
            role: WorkerRole::Miner,
            status: AllocationWorkerStatus::Available,
            capabilities: vec![WorkerCapability::Transport],
        }];
        let candidates = vec![AllocationCandidateTask {
            assignment_id: AssignmentId::new(10),
            task: Task {
                id: TaskId::new(10),
                objective_id: ObjectiveId::new(1),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: crate::ResourceKind::Iron,
                    quantity: Quantity::new(1),
                    node_id: ResourceNodeId::new(1),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }];

        let context =
            CapabilityContext::from_world_allocation_inputs(&state, &workers, &candidates);

        assert_eq!(
            context.evaluate_assignment(WorkerId::new(1), AssignmentId::new(10)),
            CapabilityContextEvaluation::Compatible {
                worker_capabilities: vec![WorkerCapability::Mine],
                task_requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
                reason: CapabilityContextReason::AllRequirementsMet,
            }
        );
    }

    #[test]
    fn context_evaluation_is_pure_and_non_mutating() {
        let workers = vec![AllocationWorker {
            worker_id: WorkerId::new(1),
            role: WorkerRole::Miner,
            status: AllocationWorkerStatus::Available,
            capabilities: vec![WorkerCapability::Inspect, WorkerCapability::Mine],
        }];
        let candidates = vec![AllocationCandidateTask {
            assignment_id: AssignmentId::new(10),
            task: Task {
                id: TaskId::new(10),
                objective_id: ObjectiveId::new(1),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: crate::ResourceKind::Iron,
                    quantity: Quantity::new(1),
                    node_id: ResourceNodeId::new(1),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies: vec![],
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }];
        let original_workers = workers.clone();
        let original_candidates = candidates.clone();

        let context = CapabilityContext::from_allocation_inputs(&workers, &candidates);
        let _ = context.evaluate_assignment(WorkerId::new(1), AssignmentId::new(10));

        assert_eq!(workers, original_workers);
        assert_eq!(candidates, original_candidates);
    }
}
