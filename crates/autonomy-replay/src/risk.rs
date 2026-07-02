use std::error::Error;
use std::fmt;

use autonomy_core::{ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, Tick, WorkerId};
use autonomy_sim::{
    build_mining_bootstrap_world, objective_satisfied, ActionPolicy, Objective, ObjectiveKind,
    ResourceKind, WorkerAction, WorldState, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
    MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_STORAGE_ID, MINING_BOOTSTRAP_WORKER_ID,
};

use crate::{
    event_log::{
        record_action_with_policy, record_objective_accepted, record_risk_assessed,
        record_risk_blocked_action, EventEnvelope, EventLog,
    },
    run_capsule::{build_run_capsule, RunCapsule},
    telemetry::{PowerMargin, TelemetryState, TerrainStability},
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
    RiskWindowBlocked,
}

impl RiskReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TerrainUnsafe => "terrain_unsafe",
            Self::TerrainDegraded => "terrain_degraded",
            Self::PowerLow => "power_low",
            Self::PowerCritical => "power_critical",
            Self::RiskWindowBlocked => "risk_window_blocked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RiskWindowId(pub u64);

impl RiskWindowId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskWindowStatus {
    NotYetActive,
    Active,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskWindowActionSelector {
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
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskWindowResourceSelector {
    ResourceNode(ResourceNodeId),
    Storage(StorageId),
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RiskZone {
    pub min: Position,
    pub max: Position,
}

impl RiskZone {
    pub const fn new(min: Position, max: Position) -> Self {
        Self { min, max }
    }

    fn contains(self, position: Position) -> bool {
        self.min.x <= position.x
            && position.x <= self.max.x
            && self.min.y <= position.y
            && position.y <= self.max.y
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskWindowScope {
    pub workers: Vec<WorkerId>,
    pub actions: Vec<RiskWindowActionSelector>,
    pub resources: Vec<RiskWindowResourceSelector>,
    pub zones: Vec<RiskZone>,
}

impl RiskWindowScope {
    pub fn any() -> Self {
        Self {
            workers: Vec::new(),
            actions: Vec::new(),
            resources: Vec::new(),
            zones: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskWindow {
    pub id: RiskWindowId,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub level: RiskLevel,
    pub scope: RiskWindowScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RiskWindowBlockReason {
    WindowActive {
        window_id: RiskWindowId,
        level: RiskLevel,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiskWindowEvaluation {
    pub tick: Tick,
    pub status: RiskWindowStatus,
    pub matching_windows: Vec<RiskWindowId>,
    pub block_reasons: Vec<RiskWindowBlockReason>,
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

pub fn evaluate_risk_windows(
    tick: Tick,
    action: &WorkerAction,
    windows: &[RiskWindow],
) -> RiskWindowEvaluation {
    let mut ordered_windows = windows.to_vec();
    ordered_windows.sort_by_key(|window| (window.start_tick, window.end_tick, window.id));

    let mut has_future = false;
    let mut matching_windows = Vec::new();
    let mut block_reasons = Vec::new();

    for window in ordered_windows {
        match risk_window_status(tick, &window) {
            RiskWindowStatus::NotYetActive => has_future = true,
            RiskWindowStatus::Expired => {}
            RiskWindowStatus::Active => {
                if risk_window_matches_action(&window, action) {
                    matching_windows.push(window.id);
                    if window.level == RiskLevel::Blocked {
                        block_reasons.push(RiskWindowBlockReason::WindowActive {
                            window_id: window.id,
                            level: window.level,
                        });
                    }
                }
            }
        }
    }

    let status = if !matching_windows.is_empty() {
        RiskWindowStatus::Active
    } else if has_future {
        RiskWindowStatus::NotYetActive
    } else {
        RiskWindowStatus::Expired
    };

    RiskWindowEvaluation {
        tick,
        status,
        matching_windows,
        block_reasons,
    }
}

pub fn assess_action_risk_with_windows(
    telemetry: &TelemetryState,
    action: &WorkerAction,
    tick: Tick,
    windows: &[RiskWindow],
) -> RiskAssessment {
    let mut assessment = assess_action_risk(telemetry, action);
    let window_evaluation = evaluate_risk_windows(tick, action, windows);

    if !window_evaluation.block_reasons.is_empty() {
        assessment.reasons.push(RiskReason::RiskWindowBlocked);
        assessment.reasons.sort_by_key(|reason| reason.label());
        assessment.reasons.dedup();
        assessment.level = RiskLevel::Blocked;
    }

    assessment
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

pub fn gate_task_execution_risk_with_windows(
    telemetry: &TelemetryState,
    action: &WorkerAction,
    projected_action: Option<&WorkerAction>,
    tick: Tick,
    windows: &[RiskWindow],
) -> TaskExecutionRiskGate {
    let assessment = match action {
        WorkerAction::StartTask { .. }
        | WorkerAction::ProgressTask { .. }
        | WorkerAction::ResumeTask { .. } => projected_action.map_or_else(
            || assess_action_risk_with_windows(telemetry, action, tick, windows),
            |proxy| assess_action_risk_with_windows(telemetry, proxy, tick, windows),
        ),
        _ => assess_action_risk_with_windows(telemetry, action, tick, windows),
    };

    if assessment.level == RiskLevel::Blocked {
        TaskExecutionRiskGate::Blocked { assessment }
    } else {
        TaskExecutionRiskGate::Allowed { assessment }
    }
}

fn risk_window_status(tick: Tick, window: &RiskWindow) -> RiskWindowStatus {
    if tick < window.start_tick {
        RiskWindowStatus::NotYetActive
    } else if tick >= window.end_tick {
        RiskWindowStatus::Expired
    } else {
        RiskWindowStatus::Active
    }
}

fn risk_window_matches_action(window: &RiskWindow, action: &WorkerAction) -> bool {
    worker_matches(&window.scope.workers, action)
        && action_matches(&window.scope.actions, action)
        && resource_matches(&window.scope.resources, action)
        && zone_matches(&window.scope.zones, action)
}

fn worker_matches(workers: &[WorkerId], action: &WorkerAction) -> bool {
    workers.is_empty()
        || action_worker_id(action).is_some_and(|worker_id| workers.contains(&worker_id))
}

fn action_matches(actions: &[RiskWindowActionSelector], action: &WorkerAction) -> bool {
    actions.is_empty()
        || actions.contains(&RiskWindowActionSelector::Any)
        || actions.contains(&action_selector(action))
}

fn resource_matches(resources: &[RiskWindowResourceSelector], action: &WorkerAction) -> bool {
    resources.is_empty()
        || resources.contains(&RiskWindowResourceSelector::Any)
        || action_resource_selector(action).is_some_and(|resource| resources.contains(&resource))
}

fn zone_matches(zones: &[RiskZone], action: &WorkerAction) -> bool {
    zones.is_empty()
        || match action {
            WorkerAction::Move { to, .. } => zones.iter().any(|zone| zone.contains(*to)),
            _ => false,
        }
}

fn action_worker_id(action: &WorkerAction) -> Option<WorkerId> {
    match action {
        WorkerAction::Move { worker_id, .. }
        | WorkerAction::Mine { worker_id, .. }
        | WorkerAction::Deposit { worker_id, .. }
        | WorkerAction::Recharge { worker_id, .. }
        | WorkerAction::Wait { worker_id }
        | WorkerAction::DisableWorker { worker_id }
        | WorkerAction::RepairWorker { worker_id }
        | WorkerAction::StartTask { worker_id, .. }
        | WorkerAction::ProgressTask { worker_id, .. }
        | WorkerAction::ResumeTask { worker_id, .. }
        | WorkerAction::InterruptTask { worker_id, .. }
        | WorkerAction::AbortTask { worker_id, .. } => Some(*worker_id),
    }
}

fn action_selector(action: &WorkerAction) -> RiskWindowActionSelector {
    match action {
        WorkerAction::Move { .. } => RiskWindowActionSelector::Move,
        WorkerAction::Mine { .. } => RiskWindowActionSelector::Mine,
        WorkerAction::Deposit { .. } => RiskWindowActionSelector::Deposit,
        WorkerAction::Recharge { .. } => RiskWindowActionSelector::Recharge,
        WorkerAction::Wait { .. } => RiskWindowActionSelector::Wait,
        WorkerAction::DisableWorker { .. } => RiskWindowActionSelector::DisableWorker,
        WorkerAction::RepairWorker { .. } => RiskWindowActionSelector::RepairWorker,
        WorkerAction::StartTask { .. } => RiskWindowActionSelector::StartTask,
        WorkerAction::ProgressTask { .. } => RiskWindowActionSelector::ProgressTask,
        WorkerAction::ResumeTask { .. } => RiskWindowActionSelector::ResumeTask,
        WorkerAction::InterruptTask { .. } => RiskWindowActionSelector::InterruptTask,
        WorkerAction::AbortTask { .. } => RiskWindowActionSelector::AbortTask,
    }
}

fn action_resource_selector(action: &WorkerAction) -> Option<RiskWindowResourceSelector> {
    match action {
        WorkerAction::Mine { node_id, .. } => {
            Some(RiskWindowResourceSelector::ResourceNode(*node_id))
        }
        WorkerAction::Deposit { storage_id, .. } => {
            Some(RiskWindowResourceSelector::Storage(*storage_id))
        }
        WorkerAction::Move { .. }
        | WorkerAction::Recharge { .. }
        | WorkerAction::Wait { .. }
        | WorkerAction::DisableWorker { .. }
        | WorkerAction::RepairWorker { .. }
        | WorkerAction::StartTask { .. }
        | WorkerAction::ProgressTask { .. }
        | WorkerAction::ResumeTask { .. }
        | WorkerAction::InterruptTask { .. }
        | WorkerAction::AbortTask { .. } => None,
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
    let telemetry = TelemetryState::default();
    let risk_windows = risk_shift_mining_windows();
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

        let Some(action) = actions.get(step_index as usize).cloned() else {
            break;
        };
        let assessment =
            assess_action_risk_with_windows(&telemetry, &action, state.tick, &risk_windows);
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
        telemetry_updates: 0,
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

fn risk_shift_mining_windows() -> Vec<RiskWindow> {
    vec![RiskWindow {
        id: RiskWindowId::new(1),
        start_tick: Tick::new(2),
        end_tick: Tick::new(4),
        level: RiskLevel::Blocked,
        scope: RiskWindowScope {
            workers: vec![MINING_BOOTSTRAP_WORKER_ID],
            actions: vec![RiskWindowActionSelector::Mine],
            resources: vec![RiskWindowResourceSelector::ResourceNode(
                MINING_BOOTSTRAP_NODE_ID,
            )],
            zones: Vec::new(),
        },
    }]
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
        assess_action_risk, evaluate_risk_windows, gate_task_execution_risk,
        gate_task_execution_risk_with_windows, risk_run_capsule, run_risk, run_risk_shift_mining,
        supported_risk_run_names, RiskLevel, RiskReason, RiskRunConfig, RiskRunError,
        RiskRunStopReason, RiskWindow, RiskWindowActionSelector, RiskWindowBlockReason,
        RiskWindowId, RiskWindowResourceSelector, RiskWindowScope, RiskWindowStatus, RiskZone,
        TaskExecutionRiskGate,
    };
    use crate::{
        event_log::{record_risk_blocked_action, EventKind, EventLog},
        replay::replay_events,
        run_capsule::export_run_capsule_lines,
        telemetry::{PowerMargin, TelemetryState, TerrainStability},
        validate_scenario_against_manifest,
    };
    use autonomy_core::{
        AssignmentId, Position, ResourceNodeId, StorageId, TaskId, Tick, WorkerId,
    };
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

    fn mining_window(start: u64, end: u64) -> RiskWindow {
        RiskWindow {
            id: RiskWindowId::new(1),
            start_tick: Tick::new(start),
            end_tick: Tick::new(end),
            level: RiskLevel::Blocked,
            scope: RiskWindowScope {
                workers: vec![MINING_BOOTSTRAP_WORKER_ID],
                actions: vec![RiskWindowActionSelector::Mine],
                resources: vec![RiskWindowResourceSelector::ResourceNode(
                    MINING_BOOTSTRAP_NODE_ID,
                )],
                zones: Vec::new(),
            },
        }
    }

    fn mining_action() -> WorkerAction {
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }
    }

    #[test]
    fn risk_window_is_inactive_before_start_tick() {
        let evaluation =
            evaluate_risk_windows(Tick::new(1), &mining_action(), &[mining_window(2, 4)]);

        assert_eq!(evaluation.status, RiskWindowStatus::NotYetActive);
        assert_eq!(evaluation.matching_windows, Vec::new());
        assert_eq!(evaluation.block_reasons, Vec::new());
    }

    #[test]
    fn risk_window_is_active_from_start_until_before_end_tick() {
        let start = evaluate_risk_windows(Tick::new(2), &mining_action(), &[mining_window(2, 4)]);
        let before_end =
            evaluate_risk_windows(Tick::new(3), &mining_action(), &[mining_window(2, 4)]);

        assert_eq!(start.status, RiskWindowStatus::Active);
        assert_eq!(before_end.status, RiskWindowStatus::Active);
        assert_eq!(start.matching_windows, vec![RiskWindowId::new(1)]);
    }

    #[test]
    fn risk_window_is_expired_at_end_tick() {
        let evaluation =
            evaluate_risk_windows(Tick::new(4), &mining_action(), &[mining_window(2, 4)]);

        assert_eq!(evaluation.status, RiskWindowStatus::Expired);
        assert_eq!(evaluation.matching_windows, Vec::new());
    }

    #[test]
    fn affected_action_worker_resource_and_zone_matching_blocks_deterministically() {
        let move_action = WorkerAction::Move {
            worker_id: WorkerId::new(7),
            to: Position::new(3, 3),
        };
        let window = RiskWindow {
            id: RiskWindowId::new(9),
            start_tick: Tick::new(1),
            end_tick: Tick::new(5),
            level: RiskLevel::Blocked,
            scope: RiskWindowScope {
                workers: vec![WorkerId::new(7)],
                actions: vec![RiskWindowActionSelector::Move],
                resources: Vec::new(),
                zones: vec![RiskZone::new(Position::new(2, 2), Position::new(4, 4))],
            },
        };

        let evaluation = evaluate_risk_windows(Tick::new(2), &move_action, &[window]);

        assert_eq!(
            evaluation.block_reasons,
            vec![RiskWindowBlockReason::WindowActive {
                window_id: RiskWindowId::new(9),
                level: RiskLevel::Blocked,
            }]
        );
    }

    #[test]
    fn non_matching_action_worker_or_resource_is_allowed() {
        let windows = [mining_window(1, 5)];
        let wrong_worker = WorkerAction::Mine {
            worker_id: WorkerId::new(99),
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };
        let wrong_resource = WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: ResourceNodeId::new(99),
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        };
        let wrong_action = WorkerAction::Deposit {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            storage_id: StorageId::new(99),
        };

        assert_eq!(
            gate_task_execution_risk_with_windows(
                &TelemetryState::default(),
                &wrong_worker,
                None,
                Tick::new(2),
                &windows,
            ),
            TaskExecutionRiskGate::Allowed {
                assessment: super::RiskAssessment {
                    level: RiskLevel::Nominal,
                    reasons: Vec::new(),
                }
            }
        );
        assert!(matches!(
            gate_task_execution_risk_with_windows(
                &TelemetryState::default(),
                &wrong_resource,
                None,
                Tick::new(2),
                &windows,
            ),
            TaskExecutionRiskGate::Allowed { .. }
        ));
        assert!(matches!(
            gate_task_execution_risk_with_windows(
                &TelemetryState::default(),
                &wrong_action,
                None,
                Tick::new(2),
                &windows,
            ),
            TaskExecutionRiskGate::Allowed { .. }
        ));
    }

    #[test]
    fn overlapping_windows_resolve_in_stable_order() {
        let mut first = mining_window(1, 5);
        first.id = RiskWindowId::new(2);
        let mut second = mining_window(1, 5);
        second.id = RiskWindowId::new(1);

        let evaluation = evaluate_risk_windows(Tick::new(2), &mining_action(), &[first, second]);

        assert_eq!(
            evaluation.matching_windows,
            vec![RiskWindowId::new(1), RiskWindowId::new(2)]
        );
    }

    #[test]
    fn risk_window_block_occurs_before_reducer_mutation() {
        let state = build_mining_bootstrap_world();
        let action = WorkerAction::StartTask {
            task_id: TaskId::new(40),
            assignment_id: AssignmentId::new(50),
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            required_duration: TaskDuration::new(2),
        };
        let proxy = mining_action();

        let gate = gate_task_execution_risk_with_windows(
            &TelemetryState::default(),
            &action,
            Some(&proxy),
            Tick::new(2),
            &[mining_window(1, 5)],
        );

        assert!(matches!(gate, TaskExecutionRiskGate::Blocked { .. }));
        assert_eq!(state, build_mining_bootstrap_world());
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
        assert_eq!(result.telemetry_updates, 0);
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
    fn risk_shift_mining_uses_explicit_risk_window_for_block() {
        let result = run_risk_shift_mining(10);

        assert!(result.events.iter().any(|event| matches!(
            &event.kind,
            EventKind::RiskAssessed {
                assessment,
                action: WorkerAction::Mine { .. },
            } if event.tick == Tick::new(2)
                && assessment.reasons == vec![RiskReason::RiskWindowBlocked]
        )));
        assert!(result.events.iter().any(|event| matches!(
            &event.kind,
            EventKind::RiskBlockedAction {
                assessment,
                action: WorkerAction::Mine { .. },
            } if event.tick == Tick::new(2)
                && assessment.reasons == vec![RiskReason::RiskWindowBlocked]
        )));
        assert!(!result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::TelemetryUpdated { .. })));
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
    fn capsule_and_artifact_include_window_risk_events() {
        let result = run_risk_shift_mining(10);
        let capsule = risk_run_capsule(&result);
        let output = export_run_capsule_lines(&capsule);

        assert!(output.contains("RiskAssessed"));
        assert!(output.contains("RiskBlockedAction"));
        assert!(output.contains("risk_window_blocked"));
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
