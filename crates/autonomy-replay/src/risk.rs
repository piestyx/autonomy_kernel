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
        record_action_with_policy, record_objective_accepted, record_risk_assessed,
        record_risk_blocked_action, record_telemetry_updated, EventEnvelope, EventLog,
    },
    run_capsule::{build_run_capsule, RunCapsule},
    telemetry::{
        apply_due_telemetry_updates, PowerMargin, TelemetryState, TelemetryUpdate, TerrainStability,
    },
    verification::verify_replay,
};

const RISK_SHIFT_MINING_NAME: &str = "risk-shift-mining";
const RISK_SHIFT_MINING_OBJECTIVE_ID: ObjectiveId = ObjectiveId(110);
const RISK_SHIFT_MINING_OBJECTIVE_MINIMUM: Quantity = Quantity(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskAssessment {
    pub level: RiskLevel,
    pub reasons: Vec<RiskReason>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskExecutionRiskGate {
    Allowed { assessment: RiskAssessment },
    Blocked { assessment: RiskAssessment },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskLevel {
    Nominal,
    Caution,
    Blocked,
}

impl RiskLevel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nominal => "nominal",
            Self::Caution => "caution",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskReason {
    TerrainUnsafe,
    TerrainDegraded,
    PowerLow,
    PowerCritical,
}

impl RiskReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TerrainUnsafe => "terrain_unsafe",
            Self::TerrainDegraded => "terrain_degraded",
            Self::PowerLow => "power_low",
            Self::PowerCritical => "power_critical",
        }
    }
}

pub fn assess_action_risk(telemetry: &TelemetryState, action: &WorkerAction) -> RiskAssessment {
    let mut reasons = Vec::new();

    match action {
        WorkerAction::Mine { .. } if telemetry.terrain_stability == TerrainStability::Unsafe => {
            reasons.push(RiskReason::TerrainUnsafe);
        }
        WorkerAction::Mine { .. } if telemetry.terrain_stability == TerrainStability::Degraded => {
            reasons.push(RiskReason::TerrainDegraded);
        }
        _ => {}
    }

    match action {
        WorkerAction::Move { .. } | WorkerAction::Mine { .. }
            if telemetry.power_margin == PowerMargin::Critical =>
        {
            reasons.push(RiskReason::PowerCritical);
        }
        WorkerAction::Move { .. } | WorkerAction::Mine { .. }
            if telemetry.power_margin == PowerMargin::Low =>
        {
            reasons.push(RiskReason::PowerLow);
        }
        _ => {}
    }

    let level = if reasons.iter().any(|reason| {
        matches!(
            reason,
            RiskReason::TerrainUnsafe | RiskReason::PowerCritical
        )
    }) {
        RiskLevel::Blocked
    } else if reasons.is_empty() {
        RiskLevel::Nominal
    } else {
        RiskLevel::Caution
    };

    RiskAssessment { level, reasons }
}

pub fn gate_task_execution_risk(
    telemetry: &TelemetryState,
    action: &WorkerAction,
    projected_action: Option<&WorkerAction>,
) -> TaskExecutionRiskGate {
    let assessment = match action {
        WorkerAction::StartTask { .. }
        | WorkerAction::ProgressTask { .. }
        | WorkerAction::ResumeTask { .. } => projected_action.map_or_else(
            || assess_action_risk(telemetry, action),
            |proxy| assess_action_risk(telemetry, proxy),
        ),
        _ => assess_action_risk(telemetry, action),
    };

    if assessment.level == RiskLevel::Blocked {
        TaskExecutionRiskGate::Blocked { assessment }
    } else {
        TaskExecutionRiskGate::Allowed { assessment }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskRunConfig {
    pub scenario_name: &'static str,
    pub max_steps: u32,
}

impl RiskRunConfig {
    pub const fn risk_shift_mining(max_steps: u32) -> Self {
        Self {
            scenario_name: RISK_SHIFT_MINING_NAME,
            max_steps,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskRunResult {
    pub scenario_name: String,
    pub status: RiskRunStatus,
    pub max_steps: u32,
    pub telemetry_updates: usize,
    pub risk_assessments: usize,
    pub risk_blocks: usize,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub stop_reason: RiskRunStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskRunStatus {
    Passed,
    Failed,
}

impl RiskRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskRunStopReason {
    RiskBlocked,
    ObjectiveSatisfied,
    MaxStepsReached,
    VerificationFailed,
}

impl RiskRunStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RiskBlocked => "risk_blocked",
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RiskRunError {
    UnsupportedRiskRun(String),
}

impl fmt::Display for RiskRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedRiskRun(name) => write!(f, "unsupported risk run '{name}'"),
        }
    }
}

impl Error for RiskRunError {}

pub fn supported_risk_run_names() -> &'static [&'static str] {
    &[RISK_SHIFT_MINING_NAME]
}

pub fn run_risk(config: RiskRunConfig) -> Result<RiskRunResult, RiskRunError> {
    match config.scenario_name {
        RISK_SHIFT_MINING_NAME => Ok(run_risk_shift_mining_with_config(config)),
        other => Err(RiskRunError::UnsupportedRiskRun(other.to_string())),
    }
}

pub fn run_risk_shift_mining(max_steps: u32) -> RiskRunResult {
    run_risk(RiskRunConfig::risk_shift_mining(max_steps))
        .expect("risk-shift-mining is a supported risk run")
}

pub fn risk_run_capsule(result: &RiskRunResult) -> RunCapsule {
    build_run_capsule(
        &result.scenario_name,
        &result.initial_state,
        &result.final_state,
        &result.events,
        result.replay_verified,
    )
}

fn run_risk_shift_mining_with_config(config: RiskRunConfig) -> RiskRunResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = risk_shift_mining_objective();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = [TelemetryUpdate::TerrainStability {
        tick: Tick::new(2),
        value: TerrainStability::Unsafe,
    }];
    let mut applied_updates = [false];
    let policy = risk_shift_mining_policy();
    let mut log = EventLog::new();
    let mut risk_assessments = 0usize;
    let mut risk_blocks = 0usize;
    let mut stop_reason = RiskRunStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());
    let actions = scripted_risk_actions();

    for step_index in 0..config.max_steps {
        if objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID) {
            stop_reason = RiskRunStopReason::ObjectiveSatisfied;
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
            risk_blocks += 1;
            record_risk_blocked_action(&mut log, state.tick, action, assessment);
            stop_reason = RiskRunStopReason::RiskBlocked;
            break;
        }

        state = record_action_with_policy(&state, &mut log, action, None, &policy)
            .expect("scripted risk-shift action should pass policy and reducer before risk block");
    }

    let events = log.events().to_vec();
    let replay_verified = verify_replay(&initial_state, &events, &state).is_ok();
    if !replay_verified {
        stop_reason = RiskRunStopReason::VerificationFailed;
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
        RiskRunStatus::Passed
    } else {
        RiskRunStatus::Failed
    };

    RiskRunResult {
        scenario_name: config.scenario_name.to_string(),
        status,
        max_steps: config.max_steps,
        telemetry_updates: telemetry_updates.len(),
        risk_assessments,
        risk_blocks,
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

fn scripted_risk_actions() -> Vec<WorkerAction> {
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

fn risk_shift_mining_objective() -> Objective {
    Objective {
        id: RISK_SHIFT_MINING_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: RISK_SHIFT_MINING_OBJECTIVE_MINIMUM,
        },
    }
}

fn risk_shift_mining_policy() -> ActionPolicy {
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
        assess_action_risk, gate_task_execution_risk, risk_run_capsule, run_risk,
        run_risk_shift_mining, supported_risk_run_names, RiskLevel, RiskReason, RiskRunConfig,
        RiskRunError, RiskRunStopReason, TaskExecutionRiskGate,
    };
    use crate::{
        event_log::{record_risk_blocked_action, EventKind, EventLog},
        replay::replay_events,
        run_capsule::export_run_capsule_lines,
        telemetry::{PowerMargin, TelemetryState, TerrainStability},
        validate_scenario_against_manifest,
    };
    use autonomy_core::{AssignmentId, Position, TaskId};
    use autonomy_sim::{
        apply_action, build_mining_bootstrap_world, validate_action_policy, ActionPolicy,
        TaskDuration, WorkerAction, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_WORKER_ID,
    };

    #[test]
    fn risk_assessment_is_deterministic() {
        let telemetry = TelemetryState::default();
        let action = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert_eq!(
            assess_action_risk(&telemetry, &action),
            assess_action_risk(&telemetry, &action)
        );
    }

    #[test]
    fn unsafe_terrain_blocks_mining() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let assessment = assess_action_risk(
            &telemetry,
            &WorkerAction::Mine {
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
                node_id: MINING_BOOTSTRAP_NODE_ID,
                quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
            },
        );

        assert_eq!(assessment.level, RiskLevel::Blocked);
        assert_eq!(assessment.reasons, vec![RiskReason::TerrainUnsafe]);
    }

    #[test]
    fn critical_power_blocks_movement_and_mining() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Stable,
            power_margin: PowerMargin::Critical,
        };

        assert_eq!(
            assess_action_risk(
                &telemetry,
                &WorkerAction::Move {
                    worker_id: MINING_BOOTSTRAP_WORKER_ID,
                    to: Position::new(1, 0),
                },
            )
            .level,
            RiskLevel::Blocked
        );
        assert_eq!(
            assess_action_risk(
                &telemetry,
                &WorkerAction::Mine {
                    worker_id: MINING_BOOTSTRAP_WORKER_ID,
                    node_id: MINING_BOOTSTRAP_NODE_ID,
                    quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
                },
            )
            .level,
            RiskLevel::Blocked
        );
    }

    #[test]
    fn risk_blocked_interrupt_action_does_not_mutate_task_execution_state() {
        let state = apply_action(
            &build_mining_bootstrap_world(),
            &WorkerAction::StartTask {
                task_id: TaskId::new(40),
                assignment_id: AssignmentId::new(50),
                worker_id: MINING_BOOTSTRAP_WORKER_ID,
                required_duration: TaskDuration::new(2),
            },
        )
        .expect("task start should succeed");
        let mut log = EventLog::new();
        let action = WorkerAction::InterruptTask {
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };
        let assessment = super::RiskAssessment {
            level: RiskLevel::Blocked,
            reasons: vec![RiskReason::PowerCritical],
        };

        record_risk_blocked_action(&mut log, state.tick, action, assessment);

        let replayed = replay_events(&state, log.events()).expect("risk block should replay");
        assert_eq!(replayed, state);
        assert!(matches!(
            log.events().last().expect("risk block event").kind,
            EventKind::RiskBlockedAction { .. }
        ));
    }

    #[test]
    fn start_task_is_allowed_when_risk_is_safe() {
        let telemetry = TelemetryState::default();
        let action = WorkerAction::StartTask {
            task_id: TaskId::new(40),
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Allowed { .. }
        ));
    }

    #[test]
    fn progress_task_is_allowed_when_risk_is_safe() {
        let telemetry = TelemetryState::default();
        let action = WorkerAction::ProgressTask {
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Allowed { .. }
        ));
    }

    #[test]
    fn start_task_is_blocked_when_risk_is_unsafe() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let action = WorkerAction::StartTask {
            task_id: TaskId::new(40),
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Blocked { .. }
        ));
    }

    #[test]
    fn progress_task_is_blocked_when_risk_is_unsafe() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let action = WorkerAction::ProgressTask {
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Blocked { .. }
        ));
    }

    #[test]
    fn resume_task_is_blocked_before_reducer_mutation_and_distinct_from_policy() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let action = WorkerAction::ResumeTask {
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };
        let state = build_mining_bootstrap_world();

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Blocked { .. }
        ));
        assert_eq!(
            validate_action_policy(&state, &action, &ActionPolicy::default()),
            Ok(())
        );
        assert_eq!(state, build_mining_bootstrap_world());
    }

    #[test]
    fn task_execution_risk_block_occurs_before_reducer_mutation() {
        let state = build_mining_bootstrap_world();
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let action = WorkerAction::StartTask {
            task_id: TaskId::new(40),
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        let gate = gate_task_execution_risk(&telemetry, &action, Some(&proxy));

        assert!(matches!(gate, TaskExecutionRiskGate::Blocked { .. }));
        assert_eq!(state, build_mining_bootstrap_world());
    }

    #[test]
    fn task_execution_risk_block_remains_distinct_from_policy_rejection() {
        let telemetry = TelemetryState {
            terrain_stability: TerrainStability::Unsafe,
            power_margin: PowerMargin::Nominal,
        };
        let action = WorkerAction::StartTask {
            task_id: TaskId::new(40),
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&telemetry, &action, Some(&proxy)),
            TaskExecutionRiskGate::Blocked { .. }
        ));
        assert_eq!(
            validate_action_policy(
                &build_mining_bootstrap_world(),
                &action,
                &ActionPolicy {
                    min_battery_reserve: None,
                    allow_disable_worker: false,
                    allow_repair_worker: false,
                    max_mine_quantity: None,
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn task_execution_risk_block_remains_distinct_from_reducer_invalidity() {
        let safe_telemetry = TelemetryState::default();
        let invalid_action = WorkerAction::ProgressTask {
            assignment_id: AssignmentId::new(999),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
        };
        let proxy = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };

        assert!(matches!(
            gate_task_execution_risk(&safe_telemetry, &invalid_action, Some(&proxy)),
            TaskExecutionRiskGate::Allowed { .. }
        ));
        assert!(apply_action(&build_mining_bootstrap_world(), &invalid_action).is_err());
    }

    #[test]
    fn risk_shift_mining_runs_and_replay_verifies() {
        let result = run_risk_shift_mining(10);

        assert_eq!(result.scenario_name, "risk-shift-mining");
        assert_eq!(result.max_steps, 10);
        assert_eq!(result.telemetry_updates, 1);
        assert_eq!(result.risk_assessments, 3);
        assert_eq!(result.risk_blocks, 1);
        assert!(result.replay_verified);
        assert!(!result.objective_satisfied);
        assert_eq!(result.final_tick, 2);
        assert_eq!(result.stop_reason, RiskRunStopReason::RiskBlocked);

        let replayed = replay_events(&result.initial_state, &result.events).expect("replay works");
        assert_eq!(replayed, result.final_state);
    }

    #[test]
    fn same_risk_run_config_produces_identical_result_and_events() {
        let first = run_risk_shift_mining(10);
        let second = run_risk_shift_mining(10);

        assert_eq!(first, second);
        assert_eq!(first.events, second.events);
    }

    #[test]
    fn risk_block_does_not_mutate_state() {
        let result = run_risk_shift_mining(10);
        let replayed = replay_events(&result.initial_state, &result.events).expect("replay works");

        assert_eq!(replayed, result.final_state);
        assert_eq!(result.final_state.tick.value(), 2);
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
        assert!(!result.events.iter().any(|event| matches!(
            event.kind,
            EventKind::PolicyRejected { .. } | EventKind::ActionRejected { .. }
        )));
    }

    #[test]
    fn event_ids_remain_deterministic() {
        let result = run_risk_shift_mining(10);

        for pair in result.events.windows(2) {
            assert!(pair[0].id < pair[1].id);
        }
        assert_eq!(result.events.first().expect("event exists").id.value(), 1);
    }

    #[test]
    fn capsule_and_artifact_include_telemetry_and_risk_events() {
        let result = run_risk_shift_mining(10);
        let capsule = risk_run_capsule(&result);
        let output = export_run_capsule_lines(&capsule);

        assert!(output.contains("TelemetryUpdated"));
        assert!(output.contains("RiskAssessed"));
        assert!(output.contains("RiskBlockedAction"));
        assert!(!output.contains("/home/"));
        assert!(!output.contains("timestamp"));
    }

    #[test]
    fn supported_risk_runs_are_deterministic() {
        assert_eq!(supported_risk_run_names(), &["risk-shift-mining"]);
    }

    #[test]
    fn unsupported_risk_run_fails_deterministically() {
        assert_eq!(
            run_risk(RiskRunConfig {
                scenario_name: "missing",
                max_steps: 10,
            }),
            Err(RiskRunError::UnsupportedRiskRun("missing".to_string()))
        );
    }

    #[test]
    fn existing_fixed_fingerprints_remain_valid() {
        let validation =
            validate_scenario_against_manifest("scheduled-mining").expect("manifest validates");

        assert!(validation.passed);
        assert!(validation.failures.is_empty());
    }
}
