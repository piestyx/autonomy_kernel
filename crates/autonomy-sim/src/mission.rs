use autonomy_core::{ObjectiveId, Quantity, ResourceNodeId, StorageId, WorkerId};

use crate::{ResourceKind, WorkerRole, WorkerStatus, WorldState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionGoal {
    pub id: ObjectiveId,
    pub name: &'static str,
    pub kind: MissionGoalKind,
    pub safety: MissionSafetyPriority,
    pub continuation: MissionContinuationCondition,
    pub required_worker_role: WorkerRole,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissionGoalKind {
    MaintainStockpile {
        storage_id: StorageId,
        resource: ResourceKind,
        target_quantity: Quantity,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionSafetyPriority {
    NominalOnly,
    CautionAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionContinuationCondition {
    UntilSatisfied,
    WhileFeasible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionGoalStatus {
    Pending,
    InProgress,
    Satisfied,
    Blocked,
    Unsafe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionRiskLevel {
    Nominal,
    Caution,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionExecutionDisposition {
    Clear,
    RiskBlocked,
    PolicyRejected,
    ReducerRejected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionProgress {
    pub current_quantity: Quantity,
    pub target_quantity: Quantity,
    pub remaining_quantity: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionWorkerSummary {
    pub worker_id: WorkerId,
    pub role: WorkerRole,
    pub status: WorkerStatus,
    pub carrying_target_resource: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionResourceSummary {
    pub node_id: ResourceNodeId,
    pub resource: ResourceKind,
    pub remaining_quantity: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionEvaluation {
    pub status: MissionGoalStatus,
    pub should_continue: bool,
    pub progress: MissionProgress,
    pub risk_level: MissionRiskLevel,
    pub execution: MissionExecutionDisposition,
    pub worker_summary: Vec<MissionWorkerSummary>,
    pub resource_summary: Vec<MissionResourceSummary>,
}

pub fn evaluate_mission_goal(
    state: &WorldState,
    goal: &MissionGoal,
    risk_level: MissionRiskLevel,
    execution: MissionExecutionDisposition,
) -> MissionEvaluation {
    let MissionGoalKind::MaintainStockpile {
        storage_id,
        resource,
        target_quantity,
    } = goal.kind;

    let current_quantity = state
        .storage
        .get(&storage_id)
        .and_then(|storage| storage.inventory.get(&resource))
        .copied()
        .unwrap_or(Quantity::ZERO);
    let remaining_quantity = target_quantity
        .checked_sub(current_quantity)
        .unwrap_or(Quantity::ZERO);
    let progress = MissionProgress {
        current_quantity,
        target_quantity,
        remaining_quantity,
    };

    let worker_summary = state
        .workers
        .values()
        .filter(|worker| worker.role == goal.required_worker_role)
        .map(|worker| MissionWorkerSummary {
            worker_id: worker.id,
            role: worker.role,
            status: worker.status,
            carrying_target_resource: matches!(
                worker.carried.as_ref(),
                Some(carried) if carried.kind == resource && !carried.quantity.is_zero()
            ),
        })
        .collect::<Vec<_>>();
    let resource_summary = state
        .resource_nodes
        .values()
        .filter(|node| node.kind == resource)
        .map(|node| MissionResourceSummary {
            node_id: node.id,
            resource: node.kind,
            remaining_quantity: node.remaining,
        })
        .collect::<Vec<_>>();

    let carried_quantity = state
        .workers
        .values()
        .filter_map(|worker| worker.carried.as_ref())
        .filter(|carried| carried.kind == resource)
        .fold(Quantity::ZERO, |total, carried| {
            total
                .checked_add(carried.quantity)
                .expect("carried resource totals remain within quantity bounds")
        });
    let remaining_resource_quantity =
        resource_summary.iter().fold(Quantity::ZERO, |total, node| {
            total
                .checked_add(node.remaining_quantity)
                .expect("resource totals remain within quantity bounds")
        });

    let status = if progress.current_quantity >= progress.target_quantity {
        MissionGoalStatus::Satisfied
    } else if risk_exceeds_priority(goal.safety, risk_level)
        || execution == MissionExecutionDisposition::RiskBlocked
    {
        MissionGoalStatus::Unsafe
    } else if worker_summary.is_empty()
        || worker_summary
            .iter()
            .all(|worker| worker.status == WorkerStatus::Disabled)
        || current_quantity
            .checked_add(carried_quantity)
            .and_then(|value| value.checked_add(remaining_resource_quantity))
            .expect("available resource totals remain within quantity bounds")
            < target_quantity
    {
        MissionGoalStatus::Blocked
    } else if progress.current_quantity.is_zero() {
        MissionGoalStatus::Pending
    } else {
        MissionGoalStatus::InProgress
    };

    let should_continue = match goal.continuation {
        MissionContinuationCondition::UntilSatisfied => !matches!(
            status,
            MissionGoalStatus::Satisfied | MissionGoalStatus::Unsafe
        ),
        MissionContinuationCondition::WhileFeasible => {
            matches!(
                status,
                MissionGoalStatus::Pending | MissionGoalStatus::InProgress
            )
        }
    };

    MissionEvaluation {
        status,
        should_continue,
        progress,
        risk_level,
        execution,
        worker_summary,
        resource_summary,
    }
}

fn risk_exceeds_priority(priority: MissionSafetyPriority, risk_level: MissionRiskLevel) -> bool {
    match priority {
        MissionSafetyPriority::NominalOnly => risk_level > MissionRiskLevel::Nominal,
        MissionSafetyPriority::CautionAllowed => risk_level >= MissionRiskLevel::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use autonomy_core::{ObjectiveId, Position, Quantity, ResourceNodeId, WorkerId};

    use crate::{
        build_mining_bootstrap_world, ResourceKind, ResourceNode, Storage, Worker, WorkerRole,
        WorkerStatus, MINING_BOOTSTRAP_STORAGE_ID,
    };

    use super::{
        evaluate_mission_goal, MissionContinuationCondition, MissionExecutionDisposition,
        MissionGoal, MissionGoalKind, MissionGoalStatus, MissionRiskLevel, MissionSafetyPriority,
    };

    fn stockpile_goal(target_quantity: u64) -> MissionGoal {
        MissionGoal {
            id: ObjectiveId::new(31),
            name: "remote-stockpile",
            kind: MissionGoalKind::MaintainStockpile {
                storage_id: MINING_BOOTSTRAP_STORAGE_ID,
                resource: ResourceKind::Iron,
                target_quantity: Quantity::new(target_quantity),
            },
            safety: MissionSafetyPriority::CautionAllowed,
            continuation: MissionContinuationCondition::WhileFeasible,
            required_worker_role: WorkerRole::Miner,
        }
    }

    #[test]
    fn mission_goal_is_satisfied_when_target_quantity_is_met() {
        let mut state = build_mining_bootstrap_world();
        state.storage.insert(
            MINING_BOOTSTRAP_STORAGE_ID,
            Storage {
                id: MINING_BOOTSTRAP_STORAGE_ID,
                position: Position::new(0, 1),
                inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::new(10))]),
            },
        );

        let evaluation = evaluate_mission_goal(
            &state,
            &stockpile_goal(10),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );

        assert_eq!(evaluation.status, MissionGoalStatus::Satisfied);
        assert!(!evaluation.should_continue);
        assert_eq!(evaluation.progress.current_quantity, Quantity::new(10));
        assert_eq!(evaluation.progress.remaining_quantity, Quantity::ZERO);
    }

    #[test]
    fn mission_goal_moves_from_pending_to_in_progress_as_stockpile_grows() {
        let mut state = build_mining_bootstrap_world();

        let pending = evaluate_mission_goal(
            &state,
            &stockpile_goal(10),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );
        assert_eq!(pending.status, MissionGoalStatus::Pending);
        assert!(pending.should_continue);

        state
            .storage
            .get_mut(&MINING_BOOTSTRAP_STORAGE_ID)
            .expect("storage exists")
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(4));

        let in_progress = evaluate_mission_goal(
            &state,
            &stockpile_goal(10),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );
        assert_eq!(in_progress.status, MissionGoalStatus::InProgress);
        assert!(in_progress.should_continue);
        assert_eq!(in_progress.progress.current_quantity, Quantity::new(4));
        assert_eq!(in_progress.progress.remaining_quantity, Quantity::new(6));
    }

    #[test]
    fn mission_goal_is_blocked_when_required_workers_cannot_operate() {
        let mut state = build_mining_bootstrap_world();
        state
            .workers
            .get_mut(&WorkerId::new(1))
            .expect("worker exists")
            .status = WorkerStatus::Disabled;

        let evaluation = evaluate_mission_goal(
            &state,
            &stockpile_goal(10),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );

        assert_eq!(evaluation.status, MissionGoalStatus::Blocked);
        assert!(!evaluation.should_continue);
    }

    #[test]
    fn mission_goal_is_blocked_when_remaining_resource_cannot_meet_target() {
        let mut state = build_mining_bootstrap_world();
        state
            .storage
            .get_mut(&MINING_BOOTSTRAP_STORAGE_ID)
            .expect("storage exists")
            .inventory
            .insert(ResourceKind::Iron, Quantity::new(5));
        state
            .resource_nodes
            .get_mut(&ResourceNodeId::new(1))
            .expect("resource node exists")
            .remaining = Quantity::ZERO;

        let evaluation = evaluate_mission_goal(
            &state,
            &stockpile_goal(20),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );

        assert_eq!(evaluation.status, MissionGoalStatus::Blocked);
        assert!(!evaluation.should_continue);
    }

    #[test]
    fn unsafe_status_remains_distinct_from_policy_and_reducer_rejections() {
        let state = build_mining_bootstrap_world();
        let goal = stockpile_goal(10);

        let unsafe_eval = evaluate_mission_goal(
            &state,
            &goal,
            MissionRiskLevel::Blocked,
            MissionExecutionDisposition::RiskBlocked,
        );
        assert_eq!(unsafe_eval.status, MissionGoalStatus::Unsafe);
        assert_eq!(
            unsafe_eval.execution,
            MissionExecutionDisposition::RiskBlocked
        );
        assert!(!unsafe_eval.should_continue);

        let policy_eval = evaluate_mission_goal(
            &state,
            &goal,
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::PolicyRejected,
        );
        assert_eq!(policy_eval.status, MissionGoalStatus::Pending);
        assert_eq!(
            policy_eval.execution,
            MissionExecutionDisposition::PolicyRejected
        );
        assert!(policy_eval.should_continue);

        let reducer_eval = evaluate_mission_goal(
            &state,
            &goal,
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::ReducerRejected,
        );
        assert_eq!(reducer_eval.status, MissionGoalStatus::Pending);
        assert_eq!(
            reducer_eval.execution,
            MissionExecutionDisposition::ReducerRejected
        );
        assert!(reducer_eval.should_continue);
    }

    #[test]
    fn mission_evaluation_summaries_are_deterministically_sorted() {
        let mut state = build_mining_bootstrap_world();
        state.workers.insert(
            WorkerId::new(5),
            Worker {
                id: WorkerId::new(5),
                role: WorkerRole::Miner,
                position: Position::new(5, 0),
                battery: Quantity::new(5),
                carried: None,
                status: WorkerStatus::Disabled,
            },
        );
        state.workers.insert(
            WorkerId::new(2),
            Worker {
                id: WorkerId::new(2),
                role: WorkerRole::Miner,
                position: Position::new(2, 0),
                battery: Quantity::new(5),
                carried: None,
                status: WorkerStatus::Active,
            },
        );
        state.resource_nodes.insert(
            ResourceNodeId::new(7),
            ResourceNode {
                id: ResourceNodeId::new(7),
                kind: ResourceKind::Iron,
                position: Position::new(7, 0),
                remaining: Quantity::new(7),
            },
        );
        state.resource_nodes.insert(
            ResourceNodeId::new(3),
            ResourceNode {
                id: ResourceNodeId::new(3),
                kind: ResourceKind::Iron,
                position: Position::new(3, 0),
                remaining: Quantity::new(3),
            },
        );

        let evaluation = evaluate_mission_goal(
            &state,
            &stockpile_goal(30),
            MissionRiskLevel::Nominal,
            MissionExecutionDisposition::Clear,
        );

        assert_eq!(
            evaluation
                .worker_summary
                .iter()
                .map(|worker| worker.worker_id.value())
                .collect::<Vec<_>>(),
            vec![1, 2, 5]
        );
        assert_eq!(
            evaluation
                .resource_summary
                .iter()
                .map(|node| node.node_id.value())
                .collect::<Vec<_>>(),
            vec![1, 3, 7]
        );
    }
}
