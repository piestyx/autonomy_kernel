use std::collections::BTreeMap;

use autonomy_core::AssignmentId;

use crate::{
    AllocationCandidateTask, AllocationResult, TaskExecutionStatus, TaskRecoveryMode, WorldState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyId(pub u64);

impl DependencyId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyRequirementStatus {
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskDependency {
    pub id: DependencyId,
    pub prerequisite_assignment_id: AssignmentId,
    pub required_status: DependencyRequirementStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskDependencyStatus {
    Satisfied,
    Pending,
    Blocked,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyContextReason {
    AllSatisfied,
    MissingTaskMetadata {
        assignment_id: AssignmentId,
    },
    MissingPrerequisiteExecution {
        dependency_id: DependencyId,
        prerequisite_assignment_id: AssignmentId,
    },
    SelfDependency {
        dependency_id: DependencyId,
        assignment_id: AssignmentId,
    },
    PrerequisitePending {
        dependency_id: DependencyId,
        prerequisite_assignment_id: AssignmentId,
        actual_status: TaskExecutionStatus,
    },
    PrerequisiteBlocked {
        dependency_id: DependencyId,
        prerequisite_assignment_id: AssignmentId,
        actual_status: TaskExecutionStatus,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependencyContextEvaluation {
    pub status: TaskDependencyStatus,
    pub dependencies: Vec<TaskDependency>,
    pub reason: DependencyContextReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DependencyContext {
    task_dependencies: BTreeMap<AssignmentId, Vec<TaskDependency>>,
}

impl DependencyContext {
    pub fn from_candidate_tasks(candidate_tasks: &[AllocationCandidateTask]) -> Self {
        let mut task_dependencies = BTreeMap::new();
        for candidate in candidate_tasks {
            task_dependencies.insert(
                candidate.assignment_id,
                canonicalize_dependencies(&candidate.dependencies),
            );
        }
        Self { task_dependencies }
    }

    pub fn from_allocation_result(allocation: &AllocationResult) -> Self {
        let mut task_dependencies = BTreeMap::new();
        for candidate in &allocation.allocations {
            task_dependencies.insert(
                candidate.assignment.id,
                canonicalize_dependencies(&candidate.dependencies),
            );
        }
        Self { task_dependencies }
    }

    pub fn task_dependencies(&self, assignment_id: AssignmentId) -> Option<Vec<TaskDependency>> {
        self.task_dependencies.get(&assignment_id).cloned()
    }

    pub fn evaluate_assignment(
        &self,
        state: &WorldState,
        assignment_id: AssignmentId,
    ) -> DependencyContextEvaluation {
        let Some(dependencies) = self.task_dependencies(assignment_id) else {
            return DependencyContextEvaluation {
                status: TaskDependencyStatus::Invalid,
                dependencies: Vec::new(),
                reason: DependencyContextReason::MissingTaskMetadata { assignment_id },
            };
        };

        for dependency in &dependencies {
            if dependency.prerequisite_assignment_id == assignment_id {
                return DependencyContextEvaluation {
                    status: TaskDependencyStatus::Invalid,
                    dependencies: dependencies.clone(),
                    reason: DependencyContextReason::SelfDependency {
                        dependency_id: dependency.id,
                        assignment_id,
                    },
                };
            }

            let Some(execution) = state
                .task_executions
                .get(&dependency.prerequisite_assignment_id)
            else {
                return DependencyContextEvaluation {
                    status: TaskDependencyStatus::Invalid,
                    dependencies: dependencies.clone(),
                    reason: DependencyContextReason::MissingPrerequisiteExecution {
                        dependency_id: dependency.id,
                        prerequisite_assignment_id: dependency.prerequisite_assignment_id,
                    },
                };
            };

            match dependency.required_status {
                DependencyRequirementStatus::Completed => match execution.status {
                    TaskExecutionStatus::Completed => {}
                    TaskExecutionStatus::Aborted => {
                        return DependencyContextEvaluation {
                            status: TaskDependencyStatus::Blocked,
                            dependencies: dependencies.clone(),
                            reason: DependencyContextReason::PrerequisiteBlocked {
                                dependency_id: dependency.id,
                                prerequisite_assignment_id: dependency.prerequisite_assignment_id,
                                actual_status: execution.status,
                            },
                        };
                    }
                    TaskExecutionStatus::NotStarted
                    | TaskExecutionStatus::InProgress
                    | TaskExecutionStatus::Interrupted => {
                        return DependencyContextEvaluation {
                            status: TaskDependencyStatus::Pending,
                            dependencies: dependencies.clone(),
                            reason: DependencyContextReason::PrerequisitePending {
                                dependency_id: dependency.id,
                                prerequisite_assignment_id: dependency.prerequisite_assignment_id,
                                actual_status: execution.status,
                            },
                        };
                    }
                },
            }
        }

        DependencyContextEvaluation {
            status: TaskDependencyStatus::Satisfied,
            dependencies,
            reason: DependencyContextReason::AllSatisfied,
        }
    }

    pub fn recovery_allows_assignment(
        &self,
        state: &WorldState,
        assignment_id: AssignmentId,
        mode: TaskRecoveryMode,
    ) -> DependencyContextEvaluation {
        let evaluation = self.evaluate_assignment(state, assignment_id);

        match (mode, evaluation.status) {
            (_, TaskDependencyStatus::Satisfied)
            | (TaskRecoveryMode::RestartRequired, TaskDependencyStatus::Blocked) => evaluation,
            _ => evaluation,
        }
    }
}

fn canonicalize_dependencies(dependencies: &[TaskDependency]) -> Vec<TaskDependency> {
    let mut canonical = dependencies.to_vec();
    canonical.sort_by_key(|dependency| {
        (
            dependency.prerequisite_assignment_id,
            dependency.required_status,
            dependency.id,
        )
    });
    canonical.dedup();
    canonical
}

#[cfg(test)]
mod tests {
    use autonomy_core::{
        AssignmentId, ObjectiveId, Position, Quantity, ResourceNodeId, TaskId, Tick, WorkerId,
    };

    use crate::{
        entity::{ResourceKind, ResourceNode, Worker, WorkerRole, WorkerStatus},
        AllocationCandidateTask, AllocationTaskPriority, Task, TaskDuration, TaskExecution,
        TaskExecutionStatus, TaskKind, WorkerCapability, WorldState,
    };

    use super::{
        DependencyContext, DependencyContextEvaluation, DependencyContextReason, DependencyId,
        DependencyRequirementStatus, TaskDependency, TaskDependencyStatus,
    };

    fn assignment_id(value: u64) -> AssignmentId {
        AssignmentId::new(value)
    }

    fn worker_id(value: u64) -> WorkerId {
        WorkerId::new(value)
    }

    fn dependency(id: u64, prerequisite_assignment_id: u64) -> TaskDependency {
        TaskDependency {
            id: DependencyId::new(id),
            prerequisite_assignment_id: assignment_id(prerequisite_assignment_id),
            required_status: DependencyRequirementStatus::Completed,
        }
    }

    fn world_with_execution(
        prerequisite_assignment_id: u64,
        status: TaskExecutionStatus,
    ) -> WorldState {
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
        state.resource_nodes.insert(
            ResourceNodeId::new(1),
            ResourceNode {
                id: ResourceNodeId::new(1),
                kind: ResourceKind::Iron,
                position: Position::new(1, 0),
                remaining: Quantity::new(10),
            },
        );
        state.task_executions.insert(
            assignment_id(prerequisite_assignment_id),
            TaskExecution {
                task_id: TaskId::new(prerequisite_assignment_id),
                assignment_id: assignment_id(prerequisite_assignment_id),
                worker_id: worker_id(1),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(1),
                progressed_ticks: TaskDuration::new(1),
                status,
            },
        );
        state
    }

    fn candidate(assignment: u64, dependencies: Vec<TaskDependency>) -> AllocationCandidateTask {
        AllocationCandidateTask {
            assignment_id: assignment_id(assignment),
            task: Task {
                id: TaskId::new(assignment),
                objective_id: ObjectiveId::new(1),
                decision_id: None,
                kind: TaskKind::MineResource {
                    resource: ResourceKind::Iron,
                    quantity: Quantity::new(1),
                    node_id: ResourceNodeId::new(1),
                },
            },
            required_worker_role: WorkerRole::Miner,
            requirements: vec![crate::CapabilityRequirement::new(WorkerCapability::Mine)],
            dependencies,
            priority: AllocationTaskPriority::Primary,
            blocked: false,
            unsafe_to_allocate: false,
        }
    }

    #[test]
    fn task_with_satisfied_prerequisite_is_eligible() {
        let state = world_with_execution(10, TaskExecutionStatus::Completed);
        let context =
            DependencyContext::from_candidate_tasks(&[candidate(20, vec![dependency(1, 10)])]);

        let evaluation = context.evaluate_assignment(&state, assignment_id(20));

        assert_eq!(
            evaluation,
            DependencyContextEvaluation {
                status: TaskDependencyStatus::Satisfied,
                dependencies: vec![dependency(1, 10)],
                reason: DependencyContextReason::AllSatisfied,
            }
        );
    }

    #[test]
    fn task_with_pending_prerequisite_is_blocked_deterministically() {
        let state = world_with_execution(10, TaskExecutionStatus::InProgress);
        let context =
            DependencyContext::from_candidate_tasks(&[candidate(20, vec![dependency(1, 10)])]);

        let evaluation = context.evaluate_assignment(&state, assignment_id(20));

        assert_eq!(evaluation.status, TaskDependencyStatus::Pending);
        assert_eq!(
            evaluation.reason,
            DependencyContextReason::PrerequisitePending {
                dependency_id: DependencyId::new(1),
                prerequisite_assignment_id: assignment_id(10),
                actual_status: TaskExecutionStatus::InProgress,
            }
        );
    }

    #[test]
    fn multiple_dependencies_evaluate_in_stable_order() {
        let mut state = world_with_execution(11, TaskExecutionStatus::Completed);
        state.task_executions.insert(
            assignment_id(10),
            TaskExecution {
                task_id: TaskId::new(10),
                assignment_id: assignment_id(10),
                worker_id: worker_id(1),
                started_tick: Tick::ZERO,
                required_duration: TaskDuration::new(1),
                progressed_ticks: TaskDuration::ZERO,
                status: TaskExecutionStatus::NotStarted,
            },
        );
        let context = DependencyContext::from_candidate_tasks(&[candidate(
            20,
            vec![dependency(2, 11), dependency(1, 10)],
        )]);

        let evaluation = context.evaluate_assignment(&state, assignment_id(20));

        assert_eq!(
            evaluation.dependencies,
            vec![dependency(1, 10), dependency(2, 11)]
        );
        assert_eq!(
            evaluation.reason,
            DependencyContextReason::PrerequisitePending {
                dependency_id: DependencyId::new(1),
                prerequisite_assignment_id: assignment_id(10),
                actual_status: TaskExecutionStatus::NotStarted,
            }
        );
    }

    #[test]
    fn dependency_evaluation_is_pure_and_non_mutating() {
        let state = world_with_execution(10, TaskExecutionStatus::Completed);
        let before = state.clone();
        let context =
            DependencyContext::from_candidate_tasks(&[candidate(20, vec![dependency(1, 10)])]);

        let _ = context.evaluate_assignment(&state, assignment_id(20));

        assert_eq!(state, before);
        assert_eq!(state.task_executions, before.task_executions);
        assert_eq!(
            context.task_dependencies(assignment_id(20)),
            Some(vec![dependency(1, 10)])
        );
    }
}
