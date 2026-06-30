use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use autonomy_core::{
    AssignmentId, DecisionId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, TaskId,
    WorkerId,
};
use autonomy_sim::{
    objective_satisfied, ActionPolicy, Assignment, Decision, DecisionKind, Objective,
    ObjectiveKind, ResourceKind, ResourceNode, Storage, Task, TaskKind, Worker, WorkerAction,
    WorkerRole, WorkerStatus, WorldState,
};

use crate::{
    event_log::{
        record_action_with_policy, record_decision_emitted, record_objective_accepted,
        record_task_assigned, record_task_created, EventEnvelope, EventLog, ExecutionError,
    },
    run_capsule::{build_run_capsule, RunCapsule},
    verification::verify_replay,
};

const MULTI_WORKER_MINING_NAME: &str = "multi-worker-mining";
const MULTI_WORKER_OBJECTIVE_ID: ObjectiveId = ObjectiveId(400);
const MULTI_WORKER_DECISION_ONE_ID: DecisionId = DecisionId(401);
const MULTI_WORKER_DECISION_TWO_ID: DecisionId = DecisionId(402);
const MULTI_WORKER_TASK_ONE_ID: TaskId = TaskId(401);
const MULTI_WORKER_TASK_TWO_ID: TaskId = TaskId(402);
const MULTI_WORKER_ASSIGNMENT_ONE_ID: AssignmentId = AssignmentId(401);
const MULTI_WORKER_ASSIGNMENT_TWO_ID: AssignmentId = AssignmentId(402);
const MULTI_WORKER_ONE_ID: WorkerId = WorkerId(1);
const MULTI_WORKER_TWO_ID: WorkerId = WorkerId(2);
const MULTI_WORKER_NODE_ONE_ID: ResourceNodeId = ResourceNodeId(1);
const MULTI_WORKER_NODE_TWO_ID: ResourceNodeId = ResourceNodeId(2);
const MULTI_WORKER_STORAGE_ID: StorageId = StorageId(1);
const MULTI_WORKER_MINE_QUANTITY: Quantity = Quantity(10);
const MULTI_WORKER_OBJECTIVE_MINIMUM: Quantity = Quantity(20);
const MULTI_WORKER_INITIAL_NODE_IRON: Quantity = Quantity(50);
const MULTI_WORKER_BATTERY: Quantity = Quantity(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiAssetRunConfig {
    pub scenario_name: &'static str,
    pub max_steps: u32,
}

impl MultiAssetRunConfig {
    pub const fn multi_worker_mining(max_steps: u32) -> Self {
        Self {
            scenario_name: MULTI_WORKER_MINING_NAME,
            max_steps,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiAssetRunResult {
    pub scenario_name: String,
    pub status: MultiAssetRunStatus,
    pub max_steps: u32,
    pub steps_completed: u32,
    pub worker_count: usize,
    pub resource_node_count: usize,
    pub storage_count: usize,
    pub event_count: usize,
    pub final_tick: u64,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultiAssetRunStatus {
    Passed,
    Failed,
}

impl MultiAssetRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultiAssetRunError {
    UnsupportedMultiAssetRun(String),
}

impl fmt::Display for MultiAssetRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedMultiAssetRun(name) => {
                write!(f, "unsupported multi-asset run '{name}'")
            }
        }
    }
}

impl Error for MultiAssetRunError {}

pub fn supported_multi_asset_run_names() -> &'static [&'static str] {
    &[MULTI_WORKER_MINING_NAME]
}

pub fn run_multi_asset(
    config: MultiAssetRunConfig,
) -> Result<MultiAssetRunResult, MultiAssetRunError> {
    match config.scenario_name {
        MULTI_WORKER_MINING_NAME => Ok(run_multi_worker_mining_with_config(config)),
        other => Err(MultiAssetRunError::UnsupportedMultiAssetRun(
            other.to_string(),
        )),
    }
}

pub fn run_multi_worker_mining(max_steps: u32) -> MultiAssetRunResult {
    run_multi_asset(MultiAssetRunConfig::multi_worker_mining(max_steps))
        .expect("multi-worker-mining is a supported multi-asset run")
}

pub fn multi_asset_run_capsule(result: &MultiAssetRunResult) -> RunCapsule {
    build_run_capsule(
        &result.scenario_name,
        &result.initial_state,
        &result.final_state,
        &result.events,
        result.replay_verified,
    )
}

pub fn build_multi_worker_mining_world() -> WorldState {
    let mut state = WorldState::new();
    state.workers.insert(
        MULTI_WORKER_ONE_ID,
        Worker {
            id: MULTI_WORKER_ONE_ID,
            role: WorkerRole::Miner,
            position: Position::new(1, 0),
            battery: MULTI_WORKER_BATTERY,
            carried: None,
            status: WorkerStatus::Active,
        },
    );
    state.workers.insert(
        MULTI_WORKER_TWO_ID,
        Worker {
            id: MULTI_WORKER_TWO_ID,
            role: WorkerRole::Miner,
            position: Position::new(0, 1),
            battery: MULTI_WORKER_BATTERY,
            carried: None,
            status: WorkerStatus::Active,
        },
    );
    state.resource_nodes.insert(
        MULTI_WORKER_NODE_ONE_ID,
        ResourceNode {
            id: MULTI_WORKER_NODE_ONE_ID,
            kind: ResourceKind::Iron,
            position: Position::new(2, 0),
            remaining: MULTI_WORKER_INITIAL_NODE_IRON,
        },
    );
    state.resource_nodes.insert(
        MULTI_WORKER_NODE_TWO_ID,
        ResourceNode {
            id: MULTI_WORKER_NODE_TWO_ID,
            kind: ResourceKind::Iron,
            position: Position::new(0, 2),
            remaining: MULTI_WORKER_INITIAL_NODE_IRON,
        },
    );

    let mut inventory = BTreeMap::new();
    inventory.insert(ResourceKind::Iron, Quantity::ZERO);
    state.storage.insert(
        MULTI_WORKER_STORAGE_ID,
        Storage {
            id: MULTI_WORKER_STORAGE_ID,
            position: Position::new(0, 0),
            inventory,
        },
    );
    state
}

pub fn multi_worker_mining_assignments() -> Vec<Assignment> {
    vec![
        Assignment {
            id: MULTI_WORKER_ASSIGNMENT_ONE_ID,
            task_id: MULTI_WORKER_TASK_ONE_ID,
            worker_id: MULTI_WORKER_ONE_ID,
        },
        Assignment {
            id: MULTI_WORKER_ASSIGNMENT_TWO_ID,
            task_id: MULTI_WORKER_TASK_TWO_ID,
            worker_id: MULTI_WORKER_TWO_ID,
        },
    ]
}

fn run_multi_worker_mining_with_config(config: MultiAssetRunConfig) -> MultiAssetRunResult {
    let initial_state = build_multi_worker_mining_world();
    let objective = multi_worker_mining_objective();
    let decisions = multi_worker_mining_decisions();
    let tasks = multi_worker_mining_tasks();
    let assignments = multi_worker_mining_assignments();
    let actions = multi_worker_mining_actions();
    let policy = multi_worker_mining_policy();
    let mut state = initial_state.clone();
    let mut log = EventLog::new();
    let mut steps_completed = 0u32;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    for decision in decisions {
        record_decision_emitted(&mut log, initial_state.tick, decision);
    }
    for task in &tasks {
        record_task_created(&mut log, initial_state.tick, task.clone());
    }
    for assignment in &assignments {
        record_task_assigned(&mut log, initial_state.tick, assignment.clone());
    }

    for (assignment_id, action) in actions.into_iter().take(config.max_steps as usize) {
        match record_action_with_policy(&state, &mut log, action, Some(assignment_id), &policy) {
            Ok(next_state) => {
                state = next_state;
                steps_completed += 1;
            }
            Err(ExecutionError::Policy(_)) | Err(ExecutionError::Sim(_)) => break,
        }
    }

    let events = log.events().to_vec();
    let replay_verified = verify_replay(&initial_state, &events, &state).is_ok();
    let objective_satisfied = objective_satisfied(&state, &objective, MULTI_WORKER_STORAGE_ID);
    let capsule = build_run_capsule(
        config.scenario_name,
        &initial_state,
        &state,
        &events,
        replay_verified,
    );
    let status = if replay_verified {
        MultiAssetRunStatus::Passed
    } else {
        MultiAssetRunStatus::Failed
    };

    MultiAssetRunResult {
        scenario_name: config.scenario_name.to_string(),
        status,
        max_steps: config.max_steps,
        steps_completed,
        worker_count: initial_state.workers.len(),
        resource_node_count: initial_state.resource_nodes.len(),
        storage_count: initial_state.storage.len(),
        event_count: events.len(),
        final_tick: state.tick.value(),
        replay_verified,
        objective_satisfied,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state,
        final_state: state,
        events,
    }
}

fn multi_worker_mining_objective() -> Objective {
    Objective {
        id: MULTI_WORKER_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: MULTI_WORKER_OBJECTIVE_MINIMUM,
        },
    }
}

fn multi_worker_mining_decisions() -> Vec<Decision> {
    vec![
        Decision {
            id: MULTI_WORKER_DECISION_ONE_ID,
            objective_id: MULTI_WORKER_OBJECTIVE_ID,
            kind: DecisionKind::CreateTask {
                task_id: MULTI_WORKER_TASK_ONE_ID,
            },
        },
        Decision {
            id: MULTI_WORKER_DECISION_TWO_ID,
            objective_id: MULTI_WORKER_OBJECTIVE_ID,
            kind: DecisionKind::CreateTask {
                task_id: MULTI_WORKER_TASK_TWO_ID,
            },
        },
    ]
}

fn multi_worker_mining_tasks() -> Vec<Task> {
    vec![
        Task {
            id: MULTI_WORKER_TASK_ONE_ID,
            objective_id: MULTI_WORKER_OBJECTIVE_ID,
            decision_id: Some(MULTI_WORKER_DECISION_ONE_ID),
            kind: TaskKind::MineResource {
                resource: ResourceKind::Iron,
                quantity: MULTI_WORKER_MINE_QUANTITY,
                node_id: MULTI_WORKER_NODE_ONE_ID,
            },
        },
        Task {
            id: MULTI_WORKER_TASK_TWO_ID,
            objective_id: MULTI_WORKER_OBJECTIVE_ID,
            decision_id: Some(MULTI_WORKER_DECISION_TWO_ID),
            kind: TaskKind::MineResource {
                resource: ResourceKind::Iron,
                quantity: MULTI_WORKER_MINE_QUANTITY,
                node_id: MULTI_WORKER_NODE_TWO_ID,
            },
        },
    ]
}

fn multi_worker_mining_actions() -> Vec<(AssignmentId, WorkerAction)> {
    vec![
        (
            MULTI_WORKER_ASSIGNMENT_ONE_ID,
            WorkerAction::Mine {
                worker_id: MULTI_WORKER_ONE_ID,
                node_id: MULTI_WORKER_NODE_ONE_ID,
                quantity: MULTI_WORKER_MINE_QUANTITY,
            },
        ),
        (
            MULTI_WORKER_ASSIGNMENT_TWO_ID,
            WorkerAction::Mine {
                worker_id: MULTI_WORKER_TWO_ID,
                node_id: MULTI_WORKER_NODE_TWO_ID,
                quantity: MULTI_WORKER_MINE_QUANTITY,
            },
        ),
        (
            MULTI_WORKER_ASSIGNMENT_ONE_ID,
            WorkerAction::Deposit {
                worker_id: MULTI_WORKER_ONE_ID,
                storage_id: MULTI_WORKER_STORAGE_ID,
            },
        ),
        (
            MULTI_WORKER_ASSIGNMENT_TWO_ID,
            WorkerAction::Deposit {
                worker_id: MULTI_WORKER_TWO_ID,
                storage_id: MULTI_WORKER_STORAGE_ID,
            },
        ),
    ]
}

fn multi_worker_mining_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: None,
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MULTI_WORKER_MINE_QUANTITY),
    }
}

#[cfg(test)]
mod tests {
    use autonomy_core::{EventId, ResourceNodeId, StorageId, WorkerId};

    use super::{
        build_multi_worker_mining_world, multi_asset_run_capsule, multi_worker_mining_assignments,
        run_multi_asset, run_multi_worker_mining, supported_multi_asset_run_names,
        MultiAssetRunConfig, MultiAssetRunError, MULTI_WORKER_MINE_QUANTITY,
        MULTI_WORKER_NODE_ONE_ID, MULTI_WORKER_NODE_TWO_ID, MULTI_WORKER_STORAGE_ID,
    };
    use crate::event_log::EventKind;
    use crate::scenario_registry::validate_scenario_against_manifest;
    use autonomy_sim::{stockpile_quantity, ResourceKind};

    #[test]
    fn multi_worker_initial_state_is_deterministic() {
        let first = build_multi_worker_mining_world();
        let second = build_multi_worker_mining_world();

        assert_eq!(first, second);
        assert_eq!(first.workers.len(), 2);
        assert_eq!(first.resource_nodes.len(), 2);
        assert_eq!(first.storage.len(), 1);
    }

    #[test]
    fn workers_and_assets_have_stable_ids_and_order() {
        let state = build_multi_worker_mining_world();

        assert_eq!(
            state.workers.keys().copied().collect::<Vec<_>>(),
            vec![WorkerId::new(1), WorkerId::new(2)]
        );
        assert_eq!(
            state.resource_nodes.keys().copied().collect::<Vec<_>>(),
            vec![ResourceNodeId::new(1), ResourceNodeId::new(2)]
        );
        assert_eq!(
            state.storage.keys().copied().collect::<Vec<_>>(),
            vec![StorageId::new(1)]
        );
    }

    #[test]
    fn assignments_are_deterministic() {
        let first = multi_worker_mining_assignments();
        let second = multi_worker_mining_assignments();

        assert_eq!(first, second);
        assert_eq!(first[0].worker_id, WorkerId::new(1));
        assert_eq!(first[1].worker_id, WorkerId::new(2));
    }

    #[test]
    fn multi_worker_mining_runs_and_replay_verifies() {
        let result = run_multi_worker_mining(10);

        assert!(result.replay_verified);
        assert!(result.objective_satisfied);
        assert_eq!(result.worker_count, 2);
        assert_eq!(result.resource_node_count, 2);
        assert_eq!(result.storage_count, 1);
        assert_eq!(result.final_tick, 4);
    }

    #[test]
    fn both_workers_contribute_to_final_objective() {
        let result = run_multi_worker_mining(10);

        assert_eq!(
            stockpile_quantity(
                &result.final_state,
                MULTI_WORKER_STORAGE_ID,
                ResourceKind::Iron
            ),
            MULTI_WORKER_MINE_QUANTITY
                .checked_add(MULTI_WORKER_MINE_QUANTITY)
                .expect("test quantity should fit")
        );
        assert_eq!(
            result
                .final_state
                .resource_nodes
                .get(&MULTI_WORKER_NODE_ONE_ID)
                .expect("node one exists")
                .remaining
                .value(),
            40
        );
        assert_eq!(
            result
                .final_state
                .resource_nodes
                .get(&MULTI_WORKER_NODE_TWO_ID)
                .expect("node two exists")
                .remaining
                .value(),
            40
        );
    }

    #[test]
    fn event_ids_strictly_increase() {
        let result = run_multi_worker_mining(10);

        let ids: Vec<EventId> = result.events.iter().map(|event| event.id).collect();
        assert!(ids.windows(2).all(|window| window[0] < window[1]));
    }

    #[test]
    fn assignment_context_is_preserved_per_worker_action() {
        let result = run_multi_worker_mining(10);
        let applied_contexts: Vec<_> = result
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::ActionApplied {
                    action, context, ..
                } => Some((action.clone(), context.assignment_id)),
                _ => None,
            })
            .collect();

        assert_eq!(applied_contexts.len(), 4);
        assert_eq!(
            applied_contexts[0].1.expect("assignment exists").value(),
            401
        );
        assert_eq!(
            applied_contexts[1].1.expect("assignment exists").value(),
            402
        );
        assert_eq!(
            applied_contexts[2].1.expect("assignment exists").value(),
            401
        );
        assert_eq!(
            applied_contexts[3].1.expect("assignment exists").value(),
            402
        );
    }

    #[test]
    fn repeated_same_config_produces_identical_result_and_events() {
        let first = run_multi_worker_mining(10);
        let second = run_multi_worker_mining(10);

        assert_eq!(first, second);
        assert_eq!(first.events, second.events);
    }

    #[test]
    fn capsule_fingerprint_is_deterministic() {
        let first = multi_asset_run_capsule(&run_multi_worker_mining(10));
        let second = multi_asset_run_capsule(&run_multi_worker_mining(10));

        assert_eq!(first.fingerprints.capsule, second.fingerprints.capsule);
        assert!(first
            .fingerprints
            .capsule
            .to_hex_string()
            .starts_with("fp:"));
    }

    #[test]
    fn too_few_steps_leave_objective_unsatisfied_deterministically() {
        let result = run_multi_worker_mining(2);

        assert!(result.replay_verified);
        assert!(!result.objective_satisfied);
        assert_eq!(result.steps_completed, 2);
        assert_eq!(result.final_tick, 2);
    }

    #[test]
    fn unsupported_multi_asset_run_fails_deterministically() {
        assert_eq!(
            run_multi_asset(MultiAssetRunConfig {
                scenario_name: "unknown",
                max_steps: 10,
            }),
            Err(MultiAssetRunError::UnsupportedMultiAssetRun(
                "unknown".to_string()
            ))
        );
    }

    #[test]
    fn supported_multi_asset_run_names_are_deterministic() {
        assert_eq!(supported_multi_asset_run_names(), &["multi-worker-mining"]);
    }

    #[test]
    fn existing_fixed_fingerprints_remain_valid() {
        let validation = validate_scenario_against_manifest("scheduled-mining")
            .expect("manifest validation should run");

        assert!(validation.passed);
        assert!(validation.failures.is_empty());
    }
}
