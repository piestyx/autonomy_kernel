use std::error::Error;
use std::fmt;

use autonomy_core::{ObjectiveId, Quantity, Tick};
use autonomy_sim::{
    build_mining_bootstrap_world, objective_satisfied, ActionPolicy, Objective, ObjectiveKind,
    ResourceKind, WorkerAction, WorldState, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
    MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_WORKER_ID,
};

use crate::{
    command_latency::{CommandSource, DelayedCommand, DelayedCommandQueue, OperatorCommand},
    event_log::{
        record_action_with_policy, record_command_applied, record_command_submitted,
        record_objective_accepted, record_risk_assessed, record_risk_blocked_action,
        record_telemetry_updated, EventEnvelope, EventLog,
    },
    risk::{assess_action_risk, RiskLevel},
    run_capsule::build_run_capsule,
    telemetry::{apply_due_telemetry_updates, TelemetryState, TelemetryUpdate, TerrainStability},
    verification::verify_replay,
};

const MANUAL_VS_AUTONOMY_RISK_NAME: &str = "manual-vs-autonomy-risk";
const COMPARATIVE_OBJECTIVE_ID: ObjectiveId = ObjectiveId(130);
const COMPARATIVE_OBJECTIVE_MINIMUM: Quantity = Quantity(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    ManualDelayed,
    LocalAutonomy,
}

impl ControlMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ManualDelayed => "manual_delayed",
            Self::LocalAutonomy => "local_autonomy",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeRunConfig {
    pub name: &'static str,
    pub max_steps: u32,
    pub latency_ticks: u64,
}

impl ComparativeRunConfig {
    pub const fn manual_vs_autonomy_risk(max_steps: u32, latency_ticks: u64) -> Self {
        Self {
            name: MANUAL_VS_AUTONOMY_RISK_NAME,
            max_steps,
            latency_ticks,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeBranchResult {
    pub control_mode: ControlMode,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub telemetry_updates: usize,
    pub risk_assessments: usize,
    pub risk_blocks: usize,
    pub commands_submitted: usize,
    pub commands_applied: usize,
    pub stop_reason: ComparativeBranchStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeBranchStopReason {
    RiskBlocked,
    LocalAutonomyAvoidedRisk,
    ObjectiveSatisfied,
    MaxStepsReached,
    VerificationFailed,
}

impl ComparativeBranchStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RiskBlocked => "risk_blocked",
            Self::LocalAutonomyAvoidedRisk => "local_autonomy_avoided_risk",
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparativeRunResult {
    pub name: String,
    pub status: ComparativeRunStatus,
    pub max_steps: u32,
    pub latency_ticks: u64,
    pub manual: ComparativeBranchResult,
    pub autonomy: ComparativeBranchResult,
    pub outcome: ComparativeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeRunStatus {
    Passed,
    Failed,
}

impl ComparativeRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparativeOutcome {
    AutonomyAvoidedRisk,
    NoDifference,
    ManualPerformedBetter,
    Failed,
}

impl ComparativeOutcome {
    pub const fn label(self) -> &'static str {
        match self {
            Self::AutonomyAvoidedRisk => "autonomy_avoided_risk",
            Self::NoDifference => "no_difference",
            Self::ManualPerformedBetter => "manual_performed_better",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComparativeRunError {
    UnsupportedComparativeRun(String),
}

impl fmt::Display for ComparativeRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedComparativeRun(name) => {
                write!(f, "unsupported comparative run '{name}'")
            }
        }
    }
}

impl Error for ComparativeRunError {}

pub fn supported_comparative_run_names() -> &'static [&'static str] {
    &[MANUAL_VS_AUTONOMY_RISK_NAME]
}

pub fn run_comparative(
    config: ComparativeRunConfig,
) -> Result<ComparativeRunResult, ComparativeRunError> {
    match config.name {
        MANUAL_VS_AUTONOMY_RISK_NAME => Ok(run_manual_vs_autonomy_risk_with_config(config)),
        other => Err(ComparativeRunError::UnsupportedComparativeRun(
            other.to_string(),
        )),
    }
}

pub fn run_manual_vs_autonomy_risk(max_steps: u32, latency_ticks: u64) -> ComparativeRunResult {
    run_comparative(ComparativeRunConfig::manual_vs_autonomy_risk(
        max_steps,
        latency_ticks,
    ))
    .expect("manual-vs-autonomy-risk is a supported comparative run")
}

fn run_manual_vs_autonomy_risk_with_config(config: ComparativeRunConfig) -> ComparativeRunResult {
    let manual = run_manual_branch(config.max_steps, config.latency_ticks);
    let autonomy = run_autonomy_branch(config.max_steps);
    let outcome = comparative_outcome(&manual, &autonomy);
    let status = if manual.replay_verified && autonomy.replay_verified {
        ComparativeRunStatus::Passed
    } else {
        ComparativeRunStatus::Failed
    };

    ComparativeRunResult {
        name: config.name.to_string(),
        status,
        max_steps: config.max_steps,
        latency_ticks: config.latency_ticks,
        manual,
        autonomy,
        outcome,
    }
}

fn run_manual_branch(max_steps: u32, latency_ticks: u64) -> ComparativeBranchResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = comparative_objective();
    let policy = comparative_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = comparative_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut queue = DelayedCommandQueue::new();
    let mut commands_submitted = 0usize;
    let mut commands_applied = 0usize;
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    for command in manual_operator_commands() {
        let id = queue.submit(
            initial_state.tick,
            latency_ticks,
            CommandSource::ScriptedOperator,
            command.clone(),
        );
        commands_submitted += 1;
        record_command_submitted(
            &mut log,
            initial_state.tick,
            DelayedCommand {
                id,
                submitted_at_tick: initial_state.tick,
                eligible_at_tick: Tick::new(
                    initial_state
                        .tick
                        .value()
                        .checked_add(latency_ticks)
                        .expect("comparative eligible tick overflow"),
                ),
                source: CommandSource::ScriptedOperator,
                command,
            },
        );
    }

    for _step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        let eligible = queue.eligible_at_or_before(state.tick);
        if let Some(command) = eligible.into_iter().next() {
            record_command_applied(&mut log, state.tick, command.clone());
            queue.mark_applied(command.id);
            commands_applied += 1;

            match command.command {
                OperatorCommand::Action(action) => {
                    let assessment = assess_action_risk(&telemetry, &action);
                    risk_assessments += 1;
                    record_risk_assessed(&mut log, state.tick, action.clone(), assessment.clone());
                    if assessment.level == RiskLevel::Blocked {
                        risk_blocks += 1;
                        record_risk_blocked_action(&mut log, state.tick, action, assessment);
                        stop_reason = ComparativeBranchStopReason::RiskBlocked;
                        break;
                    }
                    state = record_action_with_policy(&state, &mut log, action, None, &policy)
                        .expect("manual comparative action should be valid if risk allows it");
                }
                OperatorCommand::Stop => {
                    break;
                }
            }
            continue;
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
        .expect("manual wait should be valid");
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::ManualDelayed,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted,
        commands_applied,
        stop_reason,
    })
}

fn run_autonomy_branch(max_steps: u32) -> ComparativeBranchResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = comparative_objective();
    let policy = comparative_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = comparative_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let risk_blocks = 0usize;
    let mut stop_reason = ComparativeBranchStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    let actions = autonomy_actions();

    for step_index in 0..max_steps {
        if objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID) {
            stop_reason = ComparativeBranchStopReason::ObjectiveSatisfied;
            break;
        }

        for update in apply_due_telemetry_updates(
            &mut telemetry,
            state.tick,
            &telemetry_updates,
            &mut applied_updates,
        ) {
            record_telemetry_updated(&mut log, state.tick, update);
        }

        let Some(action) = actions.get(step_index as usize).cloned() else {
            break;
        };
        let assessment = assess_action_risk(&telemetry, &action);
        risk_assessments += 1;
        record_risk_assessed(&mut log, state.tick, action.clone(), assessment.clone());

        if assessment.level == RiskLevel::Blocked {
            stop_reason = ComparativeBranchStopReason::LocalAutonomyAvoidedRisk;
            break;
        }

        state = record_action_with_policy(&state, &mut log, action, None, &policy)
            .expect("autonomy comparative action should be valid if risk allows it");
    }

    finish_branch(BranchFinishInput {
        control_mode: ControlMode::LocalAutonomy,
        initial_state,
        final_state: state,
        objective,
        log,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
        commands_submitted: 0,
        commands_applied: 0,
        stop_reason,
    })
}

struct BranchFinishInput {
    control_mode: ControlMode,
    initial_state: WorldState,
    final_state: WorldState,
    objective: Objective,
    log: EventLog,
    telemetry_updates: usize,
    risk_assessments: usize,
    risk_blocks: usize,
    commands_submitted: usize,
    commands_applied: usize,
    stop_reason: ComparativeBranchStopReason,
}

fn finish_branch(input: BranchFinishInput) -> ComparativeBranchResult {
    let events = input.log.events().to_vec();
    let replay_verified = verify_replay(&input.initial_state, &events, &input.final_state).is_ok();
    let mut stop_reason = input.stop_reason;
    if !replay_verified {
        stop_reason = ComparativeBranchStopReason::VerificationFailed;
    }
    let objective_satisfied = objective_satisfied(
        &input.final_state,
        &input.objective,
        MINING_BOOTSTRAP_STORAGE_ID,
    );
    let capsule = build_run_capsule(
        input.control_mode.label(),
        &input.initial_state,
        &input.final_state,
        &events,
        replay_verified,
    );

    ComparativeBranchResult {
        control_mode: input.control_mode,
        replay_verified,
        objective_satisfied,
        event_count: events.len(),
        final_tick: input.final_state.tick.value(),
        telemetry_updates: input.telemetry_updates,
        risk_assessments: input.risk_assessments,
        risk_blocks: input.risk_blocks,
        commands_submitted: input.commands_submitted,
        commands_applied: input.commands_applied,
        stop_reason,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state: input.initial_state,
        final_state: input.final_state,
        events,
    }
}

fn comparative_outcome(
    manual: &ComparativeBranchResult,
    autonomy: &ComparativeBranchResult,
) -> ComparativeOutcome {
    if !manual.replay_verified || !autonomy.replay_verified {
        ComparativeOutcome::Failed
    } else if manual.risk_blocks > 0
        && autonomy.risk_blocks == 0
        && autonomy.stop_reason == ComparativeBranchStopReason::LocalAutonomyAvoidedRisk
    {
        ComparativeOutcome::AutonomyAvoidedRisk
    } else if manual.objective_satisfied && !autonomy.objective_satisfied {
        ComparativeOutcome::ManualPerformedBetter
    } else {
        ComparativeOutcome::NoDifference
    }
}

fn comparative_objective() -> Objective {
    Objective {
        id: COMPARATIVE_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: COMPARATIVE_OBJECTIVE_MINIMUM,
        },
    }
}

fn comparative_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON),
    }
}

fn comparative_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![TelemetryUpdate::TerrainStability {
        tick: Tick::new(2),
        value: TerrainStability::Unsafe,
    }]
}

fn manual_operator_commands() -> Vec<OperatorCommand> {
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
    ]
}

fn autonomy_actions() -> Vec<WorkerAction> {
    vec![
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        },
        WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: MINING_BOOTSTRAP_STORAGE_ID,
        },
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        run_comparative, run_manual_vs_autonomy_risk, supported_comparative_run_names,
        ComparativeBranchStopReason, ComparativeOutcome, ComparativeRunConfig, ComparativeRunError,
    };
    use crate::{event_log::EventKind, replay::replay_events, validate_scenario_against_manifest};

    #[test]
    fn comparative_registry_contains_manual_vs_autonomy_risk() {
        assert_eq!(
            supported_comparative_run_names(),
            &["manual-vs-autonomy-risk"]
        );
    }

    #[test]
    fn same_config_produces_identical_comparative_result() {
        let first = run_manual_vs_autonomy_risk(10, 3);
        let second = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(first, second);
        assert_eq!(first.manual.events, second.manual.events);
        assert_eq!(first.autonomy.events, second.autonomy.events);
    }

    #[test]
    fn both_branches_replay_verify() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert!(result.manual.replay_verified);
        assert!(result.autonomy.replay_verified);
        assert_eq!(
            replay_events(&result.manual.initial_state, &result.manual.events)
                .expect("manual replay should work"),
            result.manual.final_state
        );
        assert_eq!(
            replay_events(&result.autonomy.initial_state, &result.autonomy.events)
                .expect("autonomy replay should work"),
            result.autonomy.final_state
        );
    }

    #[test]
    fn branches_share_same_initial_state_assumptions_and_telemetry_schedule() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.manual.initial_state, result.autonomy.initial_state);
        assert_eq!(result.manual.telemetry_updates, 1);
        assert_eq!(result.autonomy.telemetry_updates, 1);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
        assert!(result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
    }

    #[test]
    fn manual_branch_uses_delayed_commands_and_autonomy_does_not() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.manual.commands_submitted, 2);
        assert_eq!(result.manual.commands_applied, 1);
        assert_eq!(result.autonomy.commands_submitted, 0);
        assert_eq!(result.autonomy.commands_applied, 0);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::CommandSubmitted { .. })));
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::CommandSubmitted { .. })));
    }

    #[test]
    fn risk_blocked_action_does_not_mutate_reducer_state() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(
            result.manual.stop_reason,
            ComparativeBranchStopReason::RiskBlocked
        );
        assert_eq!(result.manual.risk_blocks, 1);
        assert_eq!(result.manual.final_tick, 3);
        assert!(result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
        assert!(!result
            .manual
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionRejected { .. })));
    }

    #[test]
    fn autonomy_branch_avoids_risk_without_delayed_command_or_risk_block_event() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(
            result.autonomy.stop_reason,
            ComparativeBranchStopReason::LocalAutonomyAvoidedRisk
        );
        assert_eq!(result.autonomy.risk_blocks, 0);
        assert_eq!(result.autonomy.final_tick, 2);
        assert!(!result
            .autonomy
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
    }

    #[test]
    fn outcome_is_autonomy_avoided_risk() {
        let result = run_manual_vs_autonomy_risk(10, 3);

        assert_eq!(result.outcome, ComparativeOutcome::AutonomyAvoidedRisk);
        assert!(!result.manual.objective_satisfied);
        assert!(!result.autonomy.objective_satisfied);
    }

    #[test]
    fn unsupported_comparative_run_fails_deterministically() {
        assert_eq!(
            run_comparative(ComparativeRunConfig {
                name: "missing",
                max_steps: 10,
                latency_ticks: 3,
            }),
            Err(ComparativeRunError::UnsupportedComparativeRun(
                "missing".to_string()
            ))
        );
    }

    #[test]
    fn fixed_scenario_manifest_fingerprints_remain_valid() {
        let validation = validate_scenario_against_manifest("scheduled-mining")
            .expect("scheduled-mining manifest validates");

        assert!(validation.passed);
    }
}
