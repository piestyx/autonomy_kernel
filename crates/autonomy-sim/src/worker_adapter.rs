use autonomy_core::{
    AssignmentId, Position, Quantity, ResourceNodeId, StorageId, TaskId, WorkerId,
};

use crate::{TaskDuration, WorkerAction, WorkerCapability};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkerAdapterId(pub u64);

impl WorkerAdapterId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkerAdapterRef {
    pub adapter_id: WorkerAdapterId,
    pub worker_id: WorkerId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerAdapterActionKind {
    Move,
    Mine,
    Deposit,
    Recharge,
    Wait,
    DisableWorker,
    RepairWorker,
    StartTask,
    ProgressTask,
    ResumeTask,
    InterruptTask,
    AbortTask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerAdapterDeclaration {
    pub adapter: WorkerAdapterRef,
    capabilities: Vec<WorkerCapability>,
    supported_actions: Vec<WorkerAdapterActionKind>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerAdapterActionRequest {
    pub adapter: WorkerAdapterRef,
    pub action: WorkerAdapterAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerAdapterAction {
    Move {
        to: Position,
    },
    Mine {
        node_id: ResourceNodeId,
        quantity: Quantity,
    },
    Deposit {
        storage_id: StorageId,
    },
    Recharge {
        amount: Quantity,
    },
    Wait,
    DisableWorker,
    RepairWorker,
    StartTask {
        task_id: TaskId,
        assignment_id: AssignmentId,
        required_duration: TaskDuration,
    },
    ProgressTask {
        assignment_id: AssignmentId,
    },
    ResumeTask {
        assignment_id: AssignmentId,
    },
    InterruptTask {
        assignment_id: AssignmentId,
    },
    AbortTask {
        assignment_id: AssignmentId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerAdapterActionResult {
    /// Echo the full request. A completed move cannot authorise a different destination.
    pub request: WorkerAdapterActionRequest,
    pub status: WorkerAdapterActionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerAdapterActionStatus {
    Accepted,
    Completed,
    Rejected(WorkerAdapterRejectionReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerAdapterRejectionReason {
    AdapterMismatch {
        expected: WorkerAdapterRef,
        actual: WorkerAdapterRef,
    },
    UnsupportedActionKind {
        kind: WorkerAdapterActionKind,
    },
    ResultActionKindMismatch {
        expected: WorkerAdapterActionKind,
        actual: WorkerAdapterActionKind,
    },
    ResultActionPayloadMismatch {
        kind: WorkerAdapterActionKind,
    },
    ResultNotCompleted,
}

impl WorkerAdapterRef {
    pub const fn new(adapter_id: WorkerAdapterId, worker_id: WorkerId) -> Self {
        Self {
            adapter_id,
            worker_id,
        }
    }
}

impl WorkerAdapterDeclaration {
    pub fn new(
        adapter: WorkerAdapterRef,
        capabilities: Vec<WorkerCapability>,
        supported_actions: Vec<WorkerAdapterActionKind>,
    ) -> Self {
        Self {
            adapter,
            capabilities: canonicalize(capabilities),
            supported_actions: canonicalize(supported_actions),
        }
    }

    pub fn capabilities(&self) -> &[WorkerCapability] {
        &self.capabilities
    }

    pub fn supported_actions(&self) -> &[WorkerAdapterActionKind] {
        &self.supported_actions
    }

    pub fn supports(&self, kind: WorkerAdapterActionKind) -> bool {
        self.supported_actions.binary_search(&kind).is_ok()
    }
}

impl WorkerAdapterAction {
    pub const fn kind(&self) -> WorkerAdapterActionKind {
        match self {
            Self::Move { .. } => WorkerAdapterActionKind::Move,
            Self::Mine { .. } => WorkerAdapterActionKind::Mine,
            Self::Deposit { .. } => WorkerAdapterActionKind::Deposit,
            Self::Recharge { .. } => WorkerAdapterActionKind::Recharge,
            Self::Wait => WorkerAdapterActionKind::Wait,
            Self::DisableWorker => WorkerAdapterActionKind::DisableWorker,
            Self::RepairWorker => WorkerAdapterActionKind::RepairWorker,
            Self::StartTask { .. } => WorkerAdapterActionKind::StartTask,
            Self::ProgressTask { .. } => WorkerAdapterActionKind::ProgressTask,
            Self::ResumeTask { .. } => WorkerAdapterActionKind::ResumeTask,
            Self::InterruptTask { .. } => WorkerAdapterActionKind::InterruptTask,
            Self::AbortTask { .. } => WorkerAdapterActionKind::AbortTask,
        }
    }
}

impl WorkerAdapterActionRequest {
    pub const fn action_kind(&self) -> WorkerAdapterActionKind {
        self.action.kind()
    }
}

pub fn validate_worker_adapter_request(
    declaration: &WorkerAdapterDeclaration,
    request: &WorkerAdapterActionRequest,
) -> Result<WorkerAction, WorkerAdapterRejectionReason> {
    check_request(declaration, request, None)?;
    Ok(worker_action_from_adapter_request(request))
}

pub fn simulate_worker_adapter_request(
    declaration: &WorkerAdapterDeclaration,
    request: &WorkerAdapterActionRequest,
) -> Result<WorkerAdapterActionResult, WorkerAdapterRejectionReason> {
    check_request(declaration, request, None)?;
    Ok(WorkerAdapterActionResult {
        request: request.clone(),
        status: WorkerAdapterActionStatus::Completed,
    })
}

fn check_request(
    declaration: &WorkerAdapterDeclaration,
    request: &WorkerAdapterActionRequest,
    reported_by: Option<WorkerAdapterRef>,
) -> Result<(), WorkerAdapterRejectionReason> {
    if request.adapter != declaration.adapter {
        return Err(WorkerAdapterRejectionReason::AdapterMismatch {
            expected: declaration.adapter,
            actual: request.adapter,
        });
    }
    if let Some(actual) = reported_by.filter(|adapter| *adapter != request.adapter) {
        return Err(WorkerAdapterRejectionReason::AdapterMismatch {
            expected: request.adapter,
            actual,
        });
    }

    let kind = request.action_kind();
    if !declaration.supports(kind) {
        return Err(WorkerAdapterRejectionReason::UnsupportedActionKind { kind });
    }
    Ok(())
}

pub fn convert_adapter_result_to_worker_action(
    declaration: &WorkerAdapterDeclaration,
    request: &WorkerAdapterActionRequest,
    result: &WorkerAdapterActionResult,
) -> Result<WorkerAction, WorkerAdapterRejectionReason> {
    check_request(declaration, request, Some(result.request.adapter))?;
    let kind = request.action_kind();
    if result.request.action_kind() != kind {
        return Err(WorkerAdapterRejectionReason::ResultActionKindMismatch {
            expected: kind,
            actual: result.request.action_kind(),
        });
    }
    if result.request.action != request.action {
        return Err(WorkerAdapterRejectionReason::ResultActionPayloadMismatch { kind });
    }

    match result.status {
        WorkerAdapterActionStatus::Completed => Ok(worker_action_from_adapter_request(request)),
        WorkerAdapterActionStatus::Accepted => {
            Err(WorkerAdapterRejectionReason::ResultNotCompleted)
        }
        WorkerAdapterActionStatus::Rejected(reason) => Err(reason),
    }
}

fn worker_action_from_adapter_request(request: &WorkerAdapterActionRequest) -> WorkerAction {
    let worker_id = request.adapter.worker_id;
    match request.action {
        WorkerAdapterAction::Move { to } => WorkerAction::Move { worker_id, to },
        WorkerAdapterAction::Mine { node_id, quantity } => WorkerAction::Mine {
            worker_id,
            node_id,
            quantity,
        },
        WorkerAdapterAction::Deposit { storage_id } => WorkerAction::Deposit {
            worker_id,
            storage_id,
        },
        WorkerAdapterAction::Recharge { amount } => WorkerAction::Recharge { worker_id, amount },
        WorkerAdapterAction::Wait => WorkerAction::Wait { worker_id },
        WorkerAdapterAction::DisableWorker => WorkerAction::DisableWorker { worker_id },
        WorkerAdapterAction::RepairWorker => WorkerAction::RepairWorker { worker_id },
        WorkerAdapterAction::StartTask {
            task_id,
            assignment_id,
            required_duration,
        } => WorkerAction::StartTask {
            task_id,
            assignment_id,
            worker_id,
            required_duration,
        },
        WorkerAdapterAction::ProgressTask { assignment_id } => WorkerAction::ProgressTask {
            assignment_id,
            worker_id,
        },
        WorkerAdapterAction::ResumeTask { assignment_id } => WorkerAction::ResumeTask {
            assignment_id,
            worker_id,
        },
        WorkerAdapterAction::InterruptTask { assignment_id } => WorkerAction::InterruptTask {
            assignment_id,
            worker_id,
        },
        WorkerAdapterAction::AbortTask { assignment_id } => WorkerAction::AbortTask {
            assignment_id,
            worker_id,
        },
    }
}

fn canonicalize<T: Ord>(mut values: Vec<T>) -> Vec<T> {
    values.sort();
    values.dedup();
    values
}

#[cfg(test)]
mod tests {
    use autonomy_core::{AssignmentId, Position, Quantity, ResourceNodeId, WorkerId};

    use crate::{
        apply_action, build_mining_bootstrap_world, validate_action_policy, ActionPolicy,
        WorkerAction, WorkerCapability, MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_WORKER_ID,
    };

    use super::{
        convert_adapter_result_to_worker_action, simulate_worker_adapter_request,
        validate_worker_adapter_request, WorkerAdapterAction, WorkerAdapterActionKind,
        WorkerAdapterActionRequest, WorkerAdapterActionResult, WorkerAdapterActionStatus,
        WorkerAdapterDeclaration, WorkerAdapterId, WorkerAdapterRef, WorkerAdapterRejectionReason,
    };

    #[test]
    fn capabilities_and_action_kinds_are_canonicalized() {
        let declaration = declaration_with(
            vec![
                WorkerCapability::Repair,
                WorkerCapability::Mine,
                WorkerCapability::Mine,
                WorkerCapability::Inspect,
            ],
            vec![
                WorkerAdapterActionKind::Mine,
                WorkerAdapterActionKind::Wait,
                WorkerAdapterActionKind::Mine,
            ],
        );

        assert_eq!(
            declaration.capabilities(),
            &[
                WorkerCapability::Mine,
                WorkerCapability::Repair,
                WorkerCapability::Inspect
            ]
        );
        assert_eq!(
            declaration.supported_actions(),
            &[WorkerAdapterActionKind::Mine, WorkerAdapterActionKind::Wait]
        );
    }

    #[test]
    fn unsupported_action_kind_is_rejected_at_contract_boundary() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Mine],
        );
        let request = request(WorkerAdapterAction::Deposit {
            storage_id: crate::MINING_BOOTSTRAP_STORAGE_ID,
        });

        assert_eq!(
            validate_worker_adapter_request(&declaration, &request),
            Err(WorkerAdapterRejectionReason::UnsupportedActionKind {
                kind: WorkerAdapterActionKind::Deposit,
            })
        );
    }

    #[test]
    fn adapter_mismatch_is_rejected_deterministically() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Mine],
        );
        let request = WorkerAdapterActionRequest {
            adapter: WorkerAdapterRef::new(WorkerAdapterId::new(2), MINING_BOOTSTRAP_WORKER_ID),
            action: WorkerAdapterAction::Mine {
                node_id: MINING_BOOTSTRAP_NODE_ID,
                quantity: Quantity::ONE,
            },
        };

        assert_eq!(
            validate_worker_adapter_request(&declaration, &request),
            Err(WorkerAdapterRejectionReason::AdapterMismatch {
                expected: declaration.adapter,
                actual: request.adapter,
            })
        );
    }

    #[test]
    fn adapter_request_is_inert_until_routed_to_reducer() {
        let state = build_mining_bootstrap_world();
        let before = state.clone();
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });

        let action =
            validate_worker_adapter_request(&declaration, &request).expect("request is supported");

        assert_eq!(state, before);
        assert_eq!(
            action,
            WorkerAction::Move {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
                to: Position::new(1, 0),
            }
        );

        let next = apply_action(&state, &action).expect("reducer applies valid action");
        assert_ne!(next, state);
    }

    #[test]
    fn adapter_result_is_an_inert_fact_not_state_mutation() {
        let state = build_mining_bootstrap_world();
        let result = WorkerAdapterActionResult {
            request: request(WorkerAdapterAction::Mine {
                node_id: MINING_BOOTSTRAP_NODE_ID,
                quantity: Quantity::ONE,
            }),
            status: WorkerAdapterActionStatus::Completed,
        };

        assert_eq!(state, build_mining_bootstrap_world());
        assert_eq!(result.status, WorkerAdapterActionStatus::Completed);
    }

    #[test]
    fn simulated_adapter_request_is_deterministic() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });

        let first = simulate_worker_adapter_request(&declaration, &request);
        let second = simulate_worker_adapter_request(&declaration, &request);

        assert_eq!(first, second);
        assert_eq!(
            first,
            Ok(WorkerAdapterActionResult {
                request,
                status: WorkerAdapterActionStatus::Completed,
            })
        );
    }

    #[test]
    fn unsupported_simulated_action_is_adapter_rejection_only() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Mine],
        );
        let request = request(WorkerAdapterAction::Deposit {
            storage_id: crate::MINING_BOOTSTRAP_STORAGE_ID,
        });

        assert_eq!(
            simulate_worker_adapter_request(&declaration, &request),
            Err(WorkerAdapterRejectionReason::UnsupportedActionKind {
                kind: WorkerAdapterActionKind::Deposit,
            })
        );
    }

    #[test]
    fn simulated_adapter_result_does_not_mutate_or_execute_world_state() {
        let state = build_mining_bootstrap_world();
        let before = state.clone();
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });

        let result = simulate_worker_adapter_request(&declaration, &request)
            .expect("supported request should produce simulated result");

        assert_eq!(state, before);
        assert_eq!(result.status, WorkerAdapterActionStatus::Completed);
    }

    #[test]
    fn completed_adapter_result_converts_to_worker_action_explicitly() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });
        let result = simulate_worker_adapter_request(&declaration, &request)
            .expect("supported request should produce simulated result");

        assert_eq!(
            convert_adapter_result_to_worker_action(&declaration, &request, &result),
            Ok(WorkerAction::Move {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
                to: Position::new(1, 0),
            })
        );
    }

    #[test]
    fn completed_mine_cannot_be_reused_for_a_different_quantity() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Mine],
        );
        let mine = |quantity| {
            request(WorkerAdapterAction::Mine {
                node_id: MINING_BOOTSTRAP_NODE_ID,
                quantity,
            })
        };
        let result = simulate_worker_adapter_request(&declaration, &mine(Quantity::ONE)).unwrap();
        assert_eq!(
            convert_adapter_result_to_worker_action(&declaration, &mine(Quantity::new(2)), &result),
            Err(WorkerAdapterRejectionReason::ResultActionPayloadMismatch {
                kind: WorkerAdapterActionKind::Mine,
            })
        );
    }

    #[test]
    fn adapter_result_conversion_rejects_mismatched_result_kind() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });
        let result = WorkerAdapterActionResult {
            request: WorkerAdapterActionRequest {
                adapter: adapter_ref(),
                action: WorkerAdapterAction::Mine {
                    node_id: MINING_BOOTSTRAP_NODE_ID,
                    quantity: Quantity::ONE,
                },
            },
            status: WorkerAdapterActionStatus::Completed,
        };

        assert_eq!(
            convert_adapter_result_to_worker_action(&declaration, &request, &result),
            Err(WorkerAdapterRejectionReason::ResultActionKindMismatch {
                expected: WorkerAdapterActionKind::Move,
                actual: WorkerAdapterActionKind::Mine,
            })
        );
    }

    #[test]
    fn adapter_result_conversion_rejects_incomplete_result() {
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Move],
        );
        let request = request(WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        });
        let result = WorkerAdapterActionResult {
            request: request.clone(),
            status: WorkerAdapterActionStatus::Accepted,
        };

        assert_eq!(
            convert_adapter_result_to_worker_action(&declaration, &request, &result),
            Err(WorkerAdapterRejectionReason::ResultNotCompleted)
        );
    }

    #[test]
    fn validated_request_still_requires_policy_and_reducer_authority() {
        let state = build_mining_bootstrap_world();
        let declaration = declaration_with(
            vec![WorkerCapability::Mine],
            vec![WorkerAdapterActionKind::Mine],
        );
        let request = request(WorkerAdapterAction::Mine {
            node_id: ResourceNodeId::new(999),
            quantity: Quantity::ONE,
        });

        let action =
            validate_worker_adapter_request(&declaration, &request).expect("request is supported");

        assert!(validate_action_policy(&state, &action, &ActionPolicy::default()).is_ok());
        assert!(apply_action(&state, &action).is_err());
    }

    fn declaration_with(
        capabilities: Vec<WorkerCapability>,
        supported_actions: Vec<WorkerAdapterActionKind>,
    ) -> WorkerAdapterDeclaration {
        WorkerAdapterDeclaration::new(adapter_ref(), capabilities, supported_actions)
    }

    fn request(action: WorkerAdapterAction) -> WorkerAdapterActionRequest {
        WorkerAdapterActionRequest {
            adapter: adapter_ref(),
            action,
        }
    }

    fn adapter_ref() -> WorkerAdapterRef {
        WorkerAdapterRef::new(WorkerAdapterId::new(1), WorkerId::new(1))
    }

    #[test]
    fn task_lifecycle_requests_convert_without_direct_execution() {
        let declaration = declaration_with(
            vec![WorkerCapability::Inspect],
            vec![
                WorkerAdapterActionKind::StartTask,
                WorkerAdapterActionKind::ProgressTask,
                WorkerAdapterActionKind::InterruptTask,
            ],
        );
        let start = request(WorkerAdapterAction::StartTask {
            task_id: crate::MINING_BOOTSTRAP_TASK_ID,
            assignment_id: AssignmentId::new(1),
            required_duration: crate::TaskDuration::new(2),
        });

        assert!(matches!(
            validate_worker_adapter_request(&declaration, &start),
            Ok(WorkerAction::StartTask { .. })
        ));
    }
}
