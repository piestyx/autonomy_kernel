use std::error::Error;
use std::fmt;

use autonomy_core::{AssignmentId, DecisionId, ObjectiveId, Quantity, TaskId};
use autonomy_sim::{
    build_mining_bootstrap_world, objective_satisfied, ActionPolicy, Assignment, Decision,
    DecisionKind, Objective, ObjectiveKind, ResourceKind, ScheduleOutcome, Task, TaskKind,
    WorldState, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON, MINING_BOOTSTRAP_NODE_ID,
    MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_WORKER_ID,
};

use crate::{
    event_log::{
        record_action_with_policy, record_decision_emitted, record_objective_accepted,
        record_task_assigned, record_task_created, EventEnvelope, EventKind, EventLog,
        ExecutionError,
    },
    run_capsule::{build_run_capsule, RunCapsule},
    verification::verify_replay,
};

const CONTINUOUS_MINING_NAME: &str = "continuous-mining";
const CONTINUOUS_MINING_OBJECTIVE_ID: ObjectiveId = ObjectiveId(1);
const CONTINUOUS_MINING_DECISION_ID: DecisionId = DecisionId(1);
const CONTINUOUS_MINING_OBJECTIVE_MINIMUM: Quantity = Quantity(30);
const CONTINUOUS_MINING_MAX_MINE_QUANTITY: Quantity = MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuousRunConfig {
    pub scenario_name: &'static str,
    pub max_steps: u32,
    pub stop_when_objective_satisfied: bool,
}

impl ContinuousRunConfig {
    pub const fn continuous_mining(max_steps: u32) -> Self {
        Self {
            scenario_name: CONTINUOUS_MINING_NAME,
            max_steps,
            stop_when_objective_satisfied: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuousRunResult {
    pub scenario_name: String,
    pub status: ContinuousRunStatus,
    pub steps_attempted: u32,
    pub steps_completed: u32,
    pub final_tick: u64,
    pub event_count: usize,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub stop_reason: ContinuousRunStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinuousRunStatus {
    Passed,
    Failed,
}

impl ContinuousRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinuousRunStopReason {
    ObjectiveSatisfied,
    MaxStepsReached,
    DriverBlocked,
    PolicyRejected,
    ReducerRejected,
    VerificationFailed,
}

impl ContinuousRunStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::DriverBlocked => "driver_blocked",
            Self::PolicyRejected => "policy_rejected",
            Self::ReducerRejected => "reducer_rejected",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriverStep {
    ScheduledAssignment { task: Task, assignment: Assignment },
    Stop(&'static str),
}

pub trait ContinuousRunDriver {
    fn name(&self) -> &'static str;
    fn next_step(&self, state: &WorldState, step_index: u32) -> DriverStep;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContinuousMiningDriver;

impl ContinuousRunDriver for ContinuousMiningDriver {
    fn name(&self) -> &'static str {
        CONTINUOUS_MINING_NAME
    }

    fn next_step(&self, state: &WorldState, step_index: u32) -> DriverStep {
        let task_id = TaskId::new(u64::from(step_index) + 1);
        let assignment_id = AssignmentId::new(u64::from(step_index) + 1);
        let assignment = Assignment {
            id: assignment_id,
            task_id,
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };

        let Some(worker) = state.workers.get(&MINING_BOOTSTRAP_WORKER_ID) else {
            return DriverStep::Stop("worker_missing");
        };

        let kind = if worker.carried.is_some() {
            TaskKind::DepositResource {
                storage_id: MINING_BOOTSTRAP_STORAGE_ID,
            }
        } else {
            TaskKind::MineResource {
                resource: ResourceKind::Iron,
                quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
                node_id: MINING_BOOTSTRAP_NODE_ID,
            }
        };

        DriverStep::ScheduledAssignment {
            task: Task {
                id: task_id,
                objective_id: CONTINUOUS_MINING_OBJECTIVE_ID,
                decision_id: if step_index == 0 {
                    Some(CONTINUOUS_MINING_DECISION_ID)
                } else {
                    None
                },
                kind,
            },
            assignment,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContinuousRunError {
    UnsupportedContinuousRun(String),
}

impl fmt::Display for ContinuousRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedContinuousRun(name) => {
                write!(f, "unsupported continuous run '{name}'")
            }
        }
    }
}

impl Error for ContinuousRunError {}

pub fn supported_continuous_run_names() -> &'static [&'static str] {
    &[CONTINUOUS_MINING_NAME]
}

pub fn run_continuous(
    config: ContinuousRunConfig,
) -> Result<ContinuousRunResult, ContinuousRunError> {
    match config.scenario_name {
        CONTINUOUS_MINING_NAME => Ok(run_continuous_with_driver(
            config,
            ContinuousMiningDriver,
            build_mining_bootstrap_world(),
            continuous_mining_objective(),
            continuous_mining_decision(),
            continuous_mining_policy(),
        )),
        other => Err(ContinuousRunError::UnsupportedContinuousRun(
            other.to_string(),
        )),
    }
}

pub fn run_continuous_mining(max_steps: u32) -> ContinuousRunResult {
    run_continuous(ContinuousRunConfig::continuous_mining(max_steps))
        .expect("continuous-mining is a supported continuous run")
}

pub fn continuous_run_capsule(result: &ContinuousRunResult) -> RunCapsule {
    build_run_capsule(
        &result.scenario_name,
        &result.initial_state,
        &result.final_state,
        &result.events,
        result.replay_verified,
    )
}

fn run_continuous_with_driver(
    config: ContinuousRunConfig,
    driver: impl ContinuousRunDriver,
    initial_state: WorldState,
    objective: Objective,
    decision: Decision,
    policy: ActionPolicy,
) -> ContinuousRunResult {
    let mut state = initial_state.clone();
    let mut log = EventLog::new();
    let mut steps_completed = 0;
    let mut stop_reason = ContinuousRunStopReason::MaxStepsReached;

    debug_assert_eq!(driver.name(), config.scenario_name);

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    record_decision_emitted(&mut log, initial_state.tick, decision);

    for step_index in 0..config.max_steps {
        if config.stop_when_objective_satisfied
            && objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID)
        {
            stop_reason = ContinuousRunStopReason::ObjectiveSatisfied;
            break;
        }

        let before_driver = state.clone();
        match driver.next_step(&state, step_index) {
            DriverStep::ScheduledAssignment { task, assignment } => {
                debug_assert_eq!(before_driver, state);
                record_task_created(&mut log, state.tick, task.clone());
                record_task_assigned(&mut log, state.tick, assignment.clone());

                match record_continuous_scheduled_step(
                    &state,
                    &mut log,
                    &task,
                    &assignment,
                    &policy,
                ) {
                    StepRecord::Advanced(next_state) => {
                        state = next_state;
                        steps_completed += 1;
                    }
                    StepRecord::Blocked => {
                        stop_reason = ContinuousRunStopReason::DriverBlocked;
                        break;
                    }
                    StepRecord::PolicyRejected => {
                        stop_reason = ContinuousRunStopReason::PolicyRejected;
                        break;
                    }
                    StepRecord::ReducerRejected => {
                        stop_reason = ContinuousRunStopReason::ReducerRejected;
                        break;
                    }
                }
            }
            DriverStep::Stop(_) => {
                debug_assert_eq!(before_driver, state);
                stop_reason = ContinuousRunStopReason::DriverBlocked;
                break;
            }
        }
    }

    if stop_reason == ContinuousRunStopReason::MaxStepsReached
        && config.stop_when_objective_satisfied
        && objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID)
    {
        stop_reason = ContinuousRunStopReason::ObjectiveSatisfied;
    }

    let events = log.events().to_vec();
    let replay_verified = verify_replay(&initial_state, &events, &state).is_ok();
    if !replay_verified {
        stop_reason = ContinuousRunStopReason::VerificationFailed;
    }
    let objective_satisfied = objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID);
    let capsule = build_run_capsule(
        config.scenario_name,
        &initial_state,
        &state,
        &events,
        replay_verified,
    );
    let status = if replay_verified {
        ContinuousRunStatus::Passed
    } else {
        ContinuousRunStatus::Failed
    };

    ContinuousRunResult {
        scenario_name: config.scenario_name.to_string(),
        status,
        steps_attempted: config.max_steps,
        steps_completed,
        final_tick: state.tick.value(),
        event_count: events.len(),
        replay_verified,
        objective_satisfied,
        stop_reason,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state,
        final_state: state,
        events,
    }
}

enum StepRecord {
    Advanced(WorldState),
    Blocked,
    PolicyRejected,
    ReducerRejected,
}

fn record_continuous_scheduled_step(
    state: &WorldState,
    log: &mut EventLog,
    task: &Task,
    assignment: &Assignment,
    policy: &ActionPolicy,
) -> StepRecord {
    let outcome = autonomy_sim::schedule_next_action(state, task, assignment);
    log.append(
        state.tick,
        EventKind::SchedulerEmitted {
            assignment_id: assignment.id,
            outcome: outcome.clone(),
        },
    );

    match outcome {
        ScheduleOutcome::Action {
            assignment_id,
            action,
        } => match record_action_with_policy(state, log, action, Some(assignment_id), policy) {
            Ok(next_state) => StepRecord::Advanced(next_state),
            Err(ExecutionError::Policy(_)) => StepRecord::PolicyRejected,
            Err(ExecutionError::Sim(_)) => StepRecord::ReducerRejected,
        },
        ScheduleOutcome::Complete { .. } | ScheduleOutcome::Blocked { .. } => StepRecord::Blocked,
    }
}

fn continuous_mining_objective() -> Objective {
    Objective {
        id: CONTINUOUS_MINING_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: CONTINUOUS_MINING_OBJECTIVE_MINIMUM,
        },
    }
}

fn continuous_mining_decision() -> Decision {
    Decision {
        id: CONTINUOUS_MINING_DECISION_ID,
        objective_id: CONTINUOUS_MINING_OBJECTIVE_ID,
        kind: DecisionKind::CreateTask {
            task_id: TaskId::new(1),
        },
    }
}

fn continuous_mining_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(CONTINUOUS_MINING_MAX_MINE_QUANTITY),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        run_continuous, run_continuous_mining, supported_continuous_run_names,
        ContinuousMiningDriver, ContinuousRunConfig, ContinuousRunDriver, ContinuousRunError,
        ContinuousRunStopReason,
    };
    use crate::{
        event_log::EventKind, replay::replay_events, run_capsule::export_run_capsule_lines,
    };
    use autonomy_sim::build_mining_bootstrap_world;

    #[test]
    fn continuous_run_registry_contains_continuous_mining() {
        assert_eq!(supported_continuous_run_names(), &["continuous-mining"]);
    }

    #[test]
    fn continuous_mining_with_enough_steps_reaches_objective() {
        let result = run_continuous_mining(10);

        assert_eq!(result.scenario_name, "continuous-mining");
        assert_eq!(result.steps_attempted, 10);
        assert_eq!(result.steps_completed, 6);
        assert_eq!(
            result.stop_reason,
            ContinuousRunStopReason::ObjectiveSatisfied
        );
        assert!(result.replay_verified);
        assert!(result.objective_satisfied);
        assert_eq!(result.final_tick, 6);
    }

    #[test]
    fn continuous_mining_with_too_few_steps_stops_at_max_steps() {
        let result = run_continuous_mining(3);

        assert_eq!(result.steps_attempted, 3);
        assert_eq!(result.steps_completed, 3);
        assert_eq!(result.stop_reason, ContinuousRunStopReason::MaxStepsReached);
        assert!(result.replay_verified);
        assert!(!result.objective_satisfied);
    }

    #[test]
    fn same_continuous_config_produces_identical_result() {
        let first = run_continuous_mining(10);
        let second = run_continuous_mining(10);

        assert_eq!(first, second);
    }

    #[test]
    fn same_continuous_config_produces_identical_events() {
        let first = run_continuous_mining(10);
        let second = run_continuous_mining(10);

        assert_eq!(first.events, second.events);
    }

    #[test]
    fn replay_verifies_continuous_run_final_state() {
        let result = run_continuous_mining(10);
        let replayed = replay_events(&result.initial_state, &result.events).expect("replay works");

        assert_eq!(replayed, result.final_state);
    }

    #[test]
    fn event_ids_remain_strictly_increasing() {
        let result = run_continuous_mining(10);

        for pair in result.events.windows(2) {
            assert!(pair[0].id < pair[1].id);
        }
        assert_eq!(result.events.first().expect("event exists").id.value(), 1);
    }

    #[test]
    fn final_tick_and_event_count_are_deterministic() {
        let result = run_continuous_mining(10);

        assert_eq!(result.final_tick, 6);
        assert_eq!(result.event_count, result.events.len());
        assert_eq!(result.event_count, 38);
    }

    #[test]
    fn capsule_fingerprint_is_deterministic() {
        let first = run_continuous_mining(10);
        let second = run_continuous_mining(10);

        assert_eq!(first.capsule_fingerprint, second.capsule_fingerprint);
        assert!(first.capsule_fingerprint.starts_with("fp:"));
    }

    #[test]
    fn different_max_steps_produce_different_outcomes_and_fingerprints() {
        let short = run_continuous_mining(3);
        let long = run_continuous_mining(10);

        assert_ne!(short.objective_satisfied, long.objective_satisfied);
        assert_ne!(short.capsule_fingerprint, long.capsule_fingerprint);
    }

    #[test]
    fn driver_does_not_mutate_state_directly() {
        let state = build_mining_bootstrap_world();
        let original = state.clone();
        let driver = ContinuousMiningDriver;

        let _ = driver.next_step(&state, 0);

        assert_eq!(state, original);
    }

    #[test]
    fn stop_reason_is_deterministic() {
        assert_eq!(
            run_continuous_mining(10).stop_reason,
            ContinuousRunStopReason::ObjectiveSatisfied
        );
        assert_eq!(
            run_continuous_mining(1).stop_reason,
            ContinuousRunStopReason::MaxStepsReached
        );
    }

    #[test]
    fn output_sources_contain_no_timestamps_or_absolute_paths() {
        let result = run_continuous_mining(10);
        let capsule = super::continuous_run_capsule(&result);
        let output = export_run_capsule_lines(&capsule);

        assert!(!output.contains("/home/"));
        assert!(!output.contains("timestamp"));
        assert!(!output.contains("wall_clock"));
    }

    #[test]
    fn unsupported_continuous_run_fails_deterministically() {
        assert_eq!(
            run_continuous(ContinuousRunConfig {
                scenario_name: "missing",
                max_steps: 1,
                stop_when_objective_satisfied: true,
            }),
            Err(ContinuousRunError::UnsupportedContinuousRun(
                "missing".to_string()
            ))
        );
    }

    #[test]
    fn continuous_run_records_scheduler_policy_and_action_events() {
        let result = run_continuous_mining(1);

        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::SchedulerEmitted { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::PolicyAccepted { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
    }
}
