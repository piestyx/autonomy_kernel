use std::error::Error;
use std::fmt;

use autonomy_core::{ObjectiveId, Quantity, Tick};
use autonomy_sim::{
    build_mining_bootstrap_world, objective_satisfied, ActionPolicy, Objective, ObjectiveKind,
    ResourceKind, WorkerAction, WorldState, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
    MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_WORKER_ID,
};

use crate::{
    event_log::{
        record_action_with_policy, record_command_applied, record_command_submitted,
        record_objective_accepted, EventEnvelope, EventLog, ExecutionError,
    },
    run_capsule::{build_run_capsule, RunCapsule},
    verification::verify_replay,
};

const LATENCY_MANUAL_MINING_NAME: &str = "latency-manual-mining";
const LATENCY_MANUAL_MINING_OBJECTIVE_ID: ObjectiveId = ObjectiveId(90);
const LATENCY_MANUAL_MINING_OBJECTIVE_MINIMUM: Quantity = Quantity(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DelayedCommandId(pub u64);

impl DelayedCommandId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandSource {
    Operator,
    ScriptedOperator,
}

impl CommandSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Operator => "operator",
            Self::ScriptedOperator => "scripted_operator",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperatorCommand {
    Action(WorkerAction),
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayedCommand {
    pub id: DelayedCommandId,
    pub submitted_at_tick: Tick,
    pub eligible_at_tick: Tick,
    pub source: CommandSource,
    pub command: OperatorCommand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct QueueEntry {
    command: DelayedCommand,
    applied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayedCommandQueue {
    entries: Vec<QueueEntry>,
    next_id: DelayedCommandId,
}

impl DelayedCommandQueue {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: DelayedCommandId::new(1),
        }
    }

    pub fn submit(
        &mut self,
        submitted_at_tick: Tick,
        latency_ticks: u64,
        source: CommandSource,
        command: OperatorCommand,
    ) -> DelayedCommandId {
        let id = self.next_id;
        self.next_id = DelayedCommandId::new(
            self.next_id
                .value()
                .checked_add(1)
                .expect("delayed command id overflow"),
        );
        let eligible_at_tick = Tick::new(
            submitted_at_tick
                .value()
                .checked_add(latency_ticks)
                .expect("eligible tick overflow"),
        );
        self.entries.push(QueueEntry {
            command: DelayedCommand {
                id,
                submitted_at_tick,
                eligible_at_tick,
                source,
                command,
            },
            applied: false,
        });
        id
    }

    pub fn eligible_at_or_before(&self, current_tick: Tick) -> Vec<DelayedCommand> {
        self.entries
            .iter()
            .filter(|entry| {
                !entry.applied && entry.command.eligible_at_tick.value() <= current_tick.value()
            })
            .map(|entry| entry.command.clone())
            .collect()
    }

    pub fn mark_applied(&mut self, id: DelayedCommandId) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.command.id == id) {
            entry.applied = true;
        }
    }

    pub fn pending_count(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.applied).count()
    }
}

impl Default for DelayedCommandQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyRunConfig {
    pub scenario_name: &'static str,
    pub max_steps: u32,
    pub latency_ticks: u64,
    pub stop_when_objective_satisfied: bool,
}

impl LatencyRunConfig {
    pub const fn latency_manual_mining(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            scenario_name: LATENCY_MANUAL_MINING_NAME,
            max_steps,
            latency_ticks,
            stop_when_objective_satisfied: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyRunResult {
    pub scenario_name: String,
    pub status: LatencyRunStatus,
    pub max_steps: u32,
    pub latency_ticks: u64,
    pub commands_submitted: usize,
    pub commands_applied: usize,
    pub commands_pending: usize,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub stop_reason: LatencyRunStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyRunStatus {
    Passed,
    Failed,
}

impl LatencyRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyRunStopReason {
    ObjectiveSatisfied,
    MaxStepsReached,
    CommandQueueDrained,
    StopCommand,
    PolicyRejected,
    ReducerRejected,
    VerificationFailed,
}

impl LatencyRunStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::CommandQueueDrained => "command_queue_drained",
            Self::StopCommand => "stop_command",
            Self::PolicyRejected => "policy_rejected",
            Self::ReducerRejected => "reducer_rejected",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LatencyRunError {
    UnsupportedLatencyRun(String),
}

impl fmt::Display for LatencyRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedLatencyRun(name) => {
                write!(f, "unsupported latency run '{name}'")
            }
        }
    }
}

impl Error for LatencyRunError {}

pub fn supported_latency_run_names() -> &'static [&'static str] {
    &[LATENCY_MANUAL_MINING_NAME]
}

pub fn run_latency(config: LatencyRunConfig) -> Result<LatencyRunResult, LatencyRunError> {
    match config.scenario_name {
        LATENCY_MANUAL_MINING_NAME => Ok(run_latency_manual_mining_with_config(config)),
        other => Err(LatencyRunError::UnsupportedLatencyRun(other.to_string())),
    }
}

pub fn run_latency_manual_mining(max_steps: u32, latency_ticks: u64) -> LatencyRunResult {
    run_latency(LatencyRunConfig::latency_manual_mining(
        max_steps,
        latency_ticks,
    ))
    .expect("latency-manual-mining is a supported latency run")
}

pub fn latency_run_capsule(result: &LatencyRunResult) -> RunCapsule {
    build_run_capsule(
        &result.scenario_name,
        &result.initial_state,
        &result.final_state,
        &result.events,
        result.replay_verified,
    )
}

fn run_latency_manual_mining_with_config(config: LatencyRunConfig) -> LatencyRunResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = latency_manual_mining_objective();
    let mut state = initial_state.clone();
    let mut log = EventLog::new();
    let mut queue = DelayedCommandQueue::new();
    let policy = latency_manual_mining_policy();
    let mut commands_applied = 0usize;
    let mut stop_reason = LatencyRunStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    for command in scripted_operator_commands() {
        let id = queue.submit(
            initial_state.tick,
            config.latency_ticks,
            CommandSource::ScriptedOperator,
            command,
        );
        let submitted = queue
            .entries
            .iter()
            .find(|entry| entry.command.id == id)
            .expect("submitted command exists")
            .command
            .clone();
        record_command_submitted(&mut log, initial_state.tick, submitted);
    }

    for _step_index in 0..config.max_steps {
        if config.stop_when_objective_satisfied
            && objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID)
        {
            stop_reason = LatencyRunStopReason::ObjectiveSatisfied;
            break;
        }

        let eligible = queue.eligible_at_or_before(state.tick);
        if let Some(command) = eligible.into_iter().next() {
            record_command_applied(&mut log, state.tick, command.clone());
            queue.mark_applied(command.id);

            match command.command {
                OperatorCommand::Action(action) => {
                    match record_action_with_policy(&state, &mut log, action, None, &policy) {
                        Ok(next_state) => {
                            state = next_state;
                            commands_applied += 1;
                        }
                        Err(ExecutionError::Policy(_)) => {
                            stop_reason = LatencyRunStopReason::PolicyRejected;
                            break;
                        }
                        Err(ExecutionError::Sim(_)) => {
                            stop_reason = LatencyRunStopReason::ReducerRejected;
                            break;
                        }
                    }
                }
                OperatorCommand::Stop => {
                    stop_reason = LatencyRunStopReason::StopCommand;
                    break;
                }
            }
            continue;
        }

        if queue.pending_count() == 0 {
            stop_reason = LatencyRunStopReason::CommandQueueDrained;
            break;
        }

        state = record_action_with_policy(
            &state,
            &mut log,
            WorkerAction::Wait {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
            },
            None,
            &policy,
        )
        .expect("wait action should be policy-accepted and reducer-valid");
    }

    if stop_reason == LatencyRunStopReason::MaxStepsReached
        && config.stop_when_objective_satisfied
        && objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID)
    {
        stop_reason = LatencyRunStopReason::ObjectiveSatisfied;
    }

    let events = log.events().to_vec();
    let replay_verified = verify_replay(&initial_state, &events, &state).is_ok();
    if !replay_verified {
        stop_reason = LatencyRunStopReason::VerificationFailed;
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
        LatencyRunStatus::Passed
    } else {
        LatencyRunStatus::Failed
    };

    LatencyRunResult {
        scenario_name: config.scenario_name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        commands_submitted: scripted_operator_commands().len(),
        commands_applied,
        commands_pending: queue.pending_count(),
        replay_verified,
        objective_satisfied,
        event_count: events.len(),
        final_tick: state.tick.value(),
        stop_reason,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state,
        final_state: state,
        events,
    }
}

fn scripted_operator_commands() -> Vec<OperatorCommand> {
    vec![
        OperatorCommand::Action(WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }),
        OperatorCommand::Action(WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        }),
        OperatorCommand::Action(WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }),
        OperatorCommand::Action(WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        }),
        OperatorCommand::Action(WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }),
        OperatorCommand::Action(WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        }),
    ]
}

fn latency_manual_mining_objective() -> Objective {
    Objective {
        id: LATENCY_MANUAL_MINING_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: LATENCY_MANUAL_MINING_OBJECTIVE_MINIMUM,
        },
    }
}

fn latency_manual_mining_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        latency_run_capsule, run_latency, run_latency_manual_mining, supported_latency_run_names,
        CommandSource, DelayedCommandQueue, LatencyRunConfig, LatencyRunError,
        LatencyRunStopReason, OperatorCommand,
    };
    use crate::{
        replay::replay_events, run_capsule::export_run_capsule_lines,
        validate_scenario_against_manifest,
    };
    use autonomy_core::Tick;
    use autonomy_sim::{build_mining_bootstrap_world, WorkerAction, MINING_BOOTSTRAP_WORKER_ID};

    #[test]
    fn delayed_command_ids_are_deterministic() {
        let mut queue = DelayedCommandQueue::new();
        let first = queue.submit(
            Tick::ZERO,
            3,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );
        let second = queue.submit(
            Tick::ZERO,
            3,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        assert_eq!(first.value(), 1);
        assert_eq!(second.value(), 2);
    }

    #[test]
    fn submitted_command_eligible_tick_equals_submitted_tick_plus_latency() {
        let mut queue = DelayedCommandQueue::new();
        queue.submit(
            Tick::new(3),
            4,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        let eligible = queue.eligible_at_or_before(Tick::new(7));
        assert_eq!(eligible[0].submitted_at_tick, Tick::new(3));
        assert_eq!(eligible[0].eligible_at_tick, Tick::new(7));
    }

    #[test]
    fn command_is_not_eligible_before_eligible_tick() {
        let mut queue = DelayedCommandQueue::new();
        queue.submit(
            Tick::new(3),
            4,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        assert!(queue.eligible_at_or_before(Tick::new(6)).is_empty());
    }

    #[test]
    fn command_is_eligible_at_eligible_tick() {
        let mut queue = DelayedCommandQueue::new();
        queue.submit(
            Tick::new(3),
            4,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        assert_eq!(queue.eligible_at_or_before(Tick::new(7)).len(), 1);
    }

    #[test]
    fn same_tick_eligible_commands_are_returned_in_id_order() {
        let mut queue = DelayedCommandQueue::new();
        queue.submit(
            Tick::ZERO,
            3,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );
        queue.submit(
            Tick::ZERO,
            3,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        let eligible = queue.eligible_at_or_before(Tick::new(3));
        assert_eq!(eligible[0].id.value(), 1);
        assert_eq!(eligible[1].id.value(), 2);
    }

    #[test]
    fn marking_command_applied_removes_it_from_pending_queue() {
        let mut queue = DelayedCommandQueue::new();
        let id = queue.submit(
            Tick::ZERO,
            0,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );
        queue.mark_applied(id);

        assert!(queue.eligible_at_or_before(Tick::ZERO).is_empty());
        assert_eq!(queue.pending_count(), 0);
    }

    #[test]
    fn pending_count_is_deterministic() {
        let mut queue = DelayedCommandQueue::new();
        let first = queue.submit(
            Tick::ZERO,
            0,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );
        queue.submit(
            Tick::ZERO,
            0,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );
        queue.mark_applied(first);

        assert_eq!(queue.pending_count(), 1);
    }

    #[test]
    fn zero_latency_is_handled_deterministically() {
        let mut queue = DelayedCommandQueue::new();
        queue.submit(
            Tick::ZERO,
            0,
            CommandSource::Operator,
            OperatorCommand::Stop,
        );

        assert_eq!(queue.eligible_at_or_before(Tick::ZERO).len(), 1);
    }

    #[test]
    fn latency_run_registry_contains_latency_manual_mining() {
        assert_eq!(supported_latency_run_names(), &["latency-manual-mining"]);
    }

    #[test]
    fn latency_manual_mining_runs_successfully() {
        let result = run_latency_manual_mining(10, 3);

        assert_eq!(result.scenario_name, "latency-manual-mining");
        assert_eq!(result.max_steps, 10);
        assert_eq!(result.latency_ticks, 3);
        assert_eq!(result.commands_submitted, 6);
        assert_eq!(result.commands_applied, 6);
        assert_eq!(result.commands_pending, 0);
        assert_eq!(result.stop_reason, LatencyRunStopReason::ObjectiveSatisfied);
        assert!(result.replay_verified);
        assert!(result.objective_satisfied);
        assert_eq!(result.final_tick, 9);
    }

    #[test]
    fn latency_manual_mining_replay_verifies() {
        let result = run_latency_manual_mining(10, 3);
        let replayed = replay_events(&result.initial_state, &result.events).expect("replay works");

        assert_eq!(replayed, result.final_state);
    }

    #[test]
    fn same_latency_run_config_produces_identical_result() {
        let first = run_latency_manual_mining(10, 3);
        let second = run_latency_manual_mining(10, 3);

        assert_eq!(first, second);
    }

    #[test]
    fn same_latency_run_config_produces_identical_event_stream() {
        let first = run_latency_manual_mining(10, 3);
        let second = run_latency_manual_mining(10, 3);

        assert_eq!(first.events, second.events);
    }

    #[test]
    fn different_latency_ticks_produce_different_outcomes_and_fingerprints() {
        let immediate = run_latency_manual_mining(10, 0);
        let delayed = run_latency_manual_mining(10, 3);

        assert_ne!(immediate.final_tick, delayed.final_tick);
        assert_ne!(immediate.capsule_fingerprint, delayed.capsule_fingerprint);
    }

    #[test]
    fn delayed_commands_do_not_mutate_world_state_before_eligibility() {
        let result = run_latency_manual_mining(2, 3);
        let mut expected = build_mining_bootstrap_world();
        expected.tick = Tick::new(2);

        assert_eq!(result.final_state, expected);
    }

    #[test]
    fn event_ids_remain_deterministic_and_strictly_increasing() {
        let result = run_latency_manual_mining(10, 3);

        for pair in result.events.windows(2) {
            assert!(pair[0].id < pair[1].id);
        }
        assert_eq!(result.events.first().expect("event exists").id.value(), 1);
    }

    #[test]
    fn output_sources_contain_no_timestamps_or_absolute_paths() {
        let result = run_latency_manual_mining(10, 3);
        let capsule = latency_run_capsule(&result);
        let output = export_run_capsule_lines(&capsule);

        assert!(!output.contains("/home/"));
        assert!(!output.contains("timestamp"));
        assert!(!output.contains("wall_clock"));
    }

    #[test]
    fn unsupported_latency_run_fails_deterministically() {
        assert_eq!(
            run_latency(LatencyRunConfig {
                scenario_name: "missing",
                max_steps: 1,
                latency_ticks: 3,
                stop_when_objective_satisfied: true,
            }),
            Err(LatencyRunError::UnsupportedLatencyRun(
                "missing".to_string()
            ))
        );
    }

    #[test]
    fn fixed_scenario_manifest_fingerprints_remain_valid() {
        let validation =
            validate_scenario_against_manifest("scheduled-mining").expect("manifest validates");

        assert!(validation.passed);
        assert!(validation.failures.is_empty());
    }

    #[test]
    fn queue_driver_does_not_mutate_state_directly() {
        let state = build_mining_bootstrap_world();
        let original = state.clone();
        let mut queue = DelayedCommandQueue::new();
        let _ = queue.submit(
            Tick::ZERO,
            3,
            CommandSource::Operator,
            OperatorCommand::Action(WorkerAction::Wait {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
            }),
        );

        assert_eq!(state, original);
    }
}
