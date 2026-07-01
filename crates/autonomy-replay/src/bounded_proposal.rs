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
        record_action_with_policy, record_bounded_proposal_accepted,
        record_bounded_proposal_applied, record_bounded_proposal_rejected,
        record_bounded_proposal_suggested, record_objective_accepted, record_risk_assessed,
        record_telemetry_updated, EventEnvelope, EventLog,
    },
    risk::{assess_action_risk, RiskLevel},
    run_capsule::build_run_capsule,
    telemetry::{apply_due_telemetry_updates, TelemetryState, TelemetryUpdate, TerrainStability},
    verification::verify_replay,
};

const BOUNDED_PROPOSAL_RISK_NAME: &str = "bounded-proposal-risk";
const BOUNDED_PROPOSAL_OBJECTIVE_ID: ObjectiveId = ObjectiveId(150);
const BOUNDED_PROPOSAL_OBJECTIVE_MINIMUM: Quantity = Quantity(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalSource {
    ScriptedLocal,
}

impl ProposalSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ScriptedLocal => "scripted_local",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundedProposal {
    Stop,
    Wait,
    Action(WorkerAction),
}

impl BoundedProposal {
    pub const fn kind_label(&self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Wait => "wait",
            Self::Action(_) => "action",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalContext {
    pub tick: Tick,
    pub telemetry_summary: String,
    pub risk_level: RiskLevel,
    pub objective_satisfied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalDecision {
    pub source: ProposalSource,
    pub proposal: BoundedProposal,
    pub reason: &'static str,
}

pub fn risk_aware_scripted_proposer(
    context: &ProposalContext,
    next_action: Option<WorkerAction>,
) -> ProposalDecision {
    if context.objective_satisfied {
        return ProposalDecision {
            source: ProposalSource::ScriptedLocal,
            proposal: BoundedProposal::Stop,
            reason: "objective_satisfied",
        };
    }

    if context.risk_level == RiskLevel::Blocked {
        return ProposalDecision {
            source: ProposalSource::ScriptedLocal,
            proposal: BoundedProposal::Stop,
            reason: "risk_blocked",
        };
    }

    match next_action {
        Some(action) => ProposalDecision {
            source: ProposalSource::ScriptedLocal,
            proposal: BoundedProposal::Action(action),
            reason: "next_bounded_action",
        },
        None => ProposalDecision {
            source: ProposalSource::ScriptedLocal,
            proposal: BoundedProposal::Wait,
            reason: "no_action_available",
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalRunConfig {
    pub name: &'static str,
    pub max_steps: u32,
}

impl ProposalRunConfig {
    pub const fn bounded_proposal_risk(max_steps: u32) -> Self {
        Self {
            name: BOUNDED_PROPOSAL_RISK_NAME,
            max_steps,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalRunResult {
    pub name: String,
    pub status: ProposalRunStatus,
    pub max_steps: u32,
    pub proposals_suggested: usize,
    pub proposals_accepted: usize,
    pub proposals_rejected: usize,
    pub risk_blocks: usize,
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub stop_reason: ProposalRunStopReason,
    pub capsule_fingerprint: String,
    pub initial_state: WorldState,
    pub final_state: WorldState,
    pub events: Vec<EventEnvelope>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalRunStatus {
    Passed,
    Failed,
}

impl ProposalRunStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalRunStopReason {
    ProposalAvoidedRisk,
    ObjectiveSatisfied,
    MaxStepsReached,
    ProposalRejected,
    VerificationFailed,
}

impl ProposalRunStopReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ProposalAvoidedRisk => "proposal_avoided_risk",
            Self::ObjectiveSatisfied => "objective_satisfied",
            Self::MaxStepsReached => "max_steps_reached",
            Self::ProposalRejected => "proposal_rejected",
            Self::VerificationFailed => "verification_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProposalRunError {
    UnsupportedProposalRun(String),
}

impl fmt::Display for ProposalRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedProposalRun(name) => write!(f, "unsupported proposal run '{name}'"),
        }
    }
}

impl Error for ProposalRunError {}

pub fn supported_proposal_run_names() -> &'static [&'static str] {
    &[BOUNDED_PROPOSAL_RISK_NAME]
}

pub fn run_proposal(config: ProposalRunConfig) -> Result<ProposalRunResult, ProposalRunError> {
    match config.name {
        BOUNDED_PROPOSAL_RISK_NAME => Ok(run_bounded_proposal_risk_with_config(config)),
        other => Err(ProposalRunError::UnsupportedProposalRun(other.to_string())),
    }
}

pub fn run_bounded_proposal_risk(max_steps: u32) -> ProposalRunResult {
    run_proposal(ProposalRunConfig::bounded_proposal_risk(max_steps))
        .expect("bounded-proposal-risk is a supported proposal run")
}

pub fn reject_bounded_proposal_without_mutation(
    state: &WorldState,
    log: &mut EventLog,
    proposal: BoundedProposal,
    reason: &'static str,
) -> WorldState {
    record_bounded_proposal_rejected(log, state.tick, proposal, reason);
    state.clone()
}

fn run_bounded_proposal_risk_with_config(config: ProposalRunConfig) -> ProposalRunResult {
    let initial_state = build_mining_bootstrap_world();
    let objective = bounded_proposal_objective();
    let policy = bounded_proposal_policy();
    let mut state = initial_state.clone();
    let mut telemetry = TelemetryState::default();
    let telemetry_updates = bounded_proposal_telemetry_updates();
    let mut applied_updates = vec![false; telemetry_updates.len()];
    let actions = bounded_proposal_actions();
    let mut log = EventLog::new();
    let mut proposals_suggested = 0usize;
    let mut proposals_accepted = 0usize;
    let mut proposals_rejected = 0usize;
    let risk_blocks = 0usize;
    let mut stop_reason = ProposalRunStopReason::MaxStepsReached;

    record_objective_accepted(&mut log, initial_state.tick, objective.clone());

    for step_index in 0..config.max_steps {
        let objective_done = objective_satisfied(&state, &objective, MINING_BOOTSTRAP_STORAGE_ID);
        if objective_done {
            stop_reason = ProposalRunStopReason::ObjectiveSatisfied;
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

        let next_action = actions.get(step_index as usize).cloned();
        let risk_level = next_action
            .as_ref()
            .map(|action| {
                let assessment = assess_action_risk(&telemetry, action);
                record_risk_assessed(&mut log, state.tick, action.clone(), assessment.clone());
                assessment.level
            })
            .unwrap_or(RiskLevel::Nominal);
        let context = ProposalContext {
            tick: state.tick,
            telemetry_summary: telemetry_summary(&telemetry),
            risk_level,
            objective_satisfied: objective_done,
        };
        let decision = risk_aware_scripted_proposer(&context, next_action);
        proposals_suggested += 1;
        record_bounded_proposal_suggested(&mut log, state.tick, decision.clone());

        match decision.proposal {
            BoundedProposal::Stop => {
                record_bounded_proposal_accepted(&mut log, state.tick, BoundedProposal::Stop);
                record_bounded_proposal_applied(&mut log, state.tick, BoundedProposal::Stop);
                proposals_accepted += 1;
                stop_reason = ProposalRunStopReason::ProposalAvoidedRisk;
                break;
            }
            BoundedProposal::Wait => {
                record_bounded_proposal_accepted(&mut log, state.tick, BoundedProposal::Wait);
                proposals_accepted += 1;
                let action = WorkerAction::Wait {
                    worker_id: MINING_BOOTSTRAP_WORKER_ID,
                };
                state = record_action_with_policy(&state, &mut log, action, None, &policy)
                    .expect("proposal wait should pass policy and reducer");
                record_bounded_proposal_applied(&mut log, state.tick, BoundedProposal::Wait);
            }
            BoundedProposal::Action(action) => {
                if risk_level == RiskLevel::Blocked {
                    reject_bounded_proposal_without_mutation(
                        &state,
                        &mut log,
                        BoundedProposal::Action(action),
                        "risk_blocked",
                    );
                    proposals_rejected += 1;
                    stop_reason = ProposalRunStopReason::ProposalRejected;
                    break;
                }

                record_bounded_proposal_accepted(
                    &mut log,
                    state.tick,
                    BoundedProposal::Action(action.clone()),
                );
                proposals_accepted += 1;
                state = record_action_with_policy(&state, &mut log, action.clone(), None, &policy)
                    .expect("accepted bounded proposal action should pass policy and reducer");
                record_bounded_proposal_applied(
                    &mut log,
                    state.tick,
                    BoundedProposal::Action(action),
                );
            }
        }
    }

    finish_proposal_run(ProposalFinishInput {
        config,
        initial_state,
        final_state: state,
        objective,
        log,
        proposals_suggested,
        proposals_accepted,
        proposals_rejected,
        risk_blocks,
        stop_reason,
    })
}

#[derive(Clone)]
struct ProposalFinishInput {
    config: ProposalRunConfig,
    initial_state: WorldState,
    final_state: WorldState,
    objective: Objective,
    log: EventLog,
    proposals_suggested: usize,
    proposals_accepted: usize,
    proposals_rejected: usize,
    risk_blocks: usize,
    stop_reason: ProposalRunStopReason,
}

fn finish_proposal_run(input: ProposalFinishInput) -> ProposalRunResult {
    let events = input.log.events().to_vec();
    let replay_verified = verify_replay(&input.initial_state, &events, &input.final_state).is_ok();
    let mut stop_reason = input.stop_reason;
    if !replay_verified {
        stop_reason = ProposalRunStopReason::VerificationFailed;
    }
    let objective_satisfied = objective_satisfied(
        &input.final_state,
        &input.objective,
        MINING_BOOTSTRAP_STORAGE_ID,
    );
    let capsule = build_run_capsule(
        input.config.name,
        &input.initial_state,
        &input.final_state,
        &events,
        replay_verified,
    );
    let status = if replay_verified {
        ProposalRunStatus::Passed
    } else {
        ProposalRunStatus::Failed
    };

    ProposalRunResult {
        name: input.config.name.to_string(),
        status,
        max_steps: input.config.max_steps,
        proposals_suggested: input.proposals_suggested,
        proposals_accepted: input.proposals_accepted,
        proposals_rejected: input.proposals_rejected,
        risk_blocks: input.risk_blocks,
        replay_verified,
        objective_satisfied,
        event_count: events.len(),
        final_tick: input.final_state.tick.value(),
        stop_reason,
        capsule_fingerprint: capsule.fingerprints.capsule.to_hex_string(),
        initial_state: input.initial_state,
        final_state: input.final_state,
        events,
    }
}

fn bounded_proposal_actions() -> Vec<WorkerAction> {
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

fn bounded_proposal_objective() -> Objective {
    Objective {
        id: BOUNDED_PROPOSAL_OBJECTIVE_ID,
        kind: ObjectiveKind::MaintainStockpile {
            resource: ResourceKind::Iron,
            minimum: BOUNDED_PROPOSAL_OBJECTIVE_MINIMUM,
        },
    }
}

fn bounded_proposal_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ONE),
        allow_disable_worker: false,
        allow_repair_worker: false,
        max_mine_quantity: Some(MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON),
    }
}

fn bounded_proposal_telemetry_updates() -> Vec<TelemetryUpdate> {
    vec![TelemetryUpdate::TerrainStability {
        tick: Tick::new(2),
        value: TerrainStability::Unsafe,
    }]
}

fn telemetry_summary(telemetry: &TelemetryState) -> String {
    format!(
        "terrain={} power={}",
        telemetry.terrain_stability.label(),
        telemetry.power_margin.label()
    )
}

pub fn bounded_proposal_label(proposal: &BoundedProposal) -> String {
    match proposal {
        BoundedProposal::Stop => "Stop".to_string(),
        BoundedProposal::Wait => "Wait".to_string(),
        BoundedProposal::Action(action) => format!("Action {}", action_label(action)),
    }
}

fn action_label(action: &WorkerAction) -> &'static str {
    match action {
        WorkerAction::Move { .. } => "Move",
        WorkerAction::Mine { .. } => "Mine",
        WorkerAction::Deposit { .. } => "Deposit",
        WorkerAction::Recharge { .. } => "Recharge",
        WorkerAction::Wait { .. } => "Wait",
        WorkerAction::DisableWorker { .. } => "DisableWorker",
        WorkerAction::RepairWorker { .. } => "RepairWorker",
        WorkerAction::StartTask { .. } => "StartTask",
        WorkerAction::ProgressTask { .. } => "ProgressTask",
        WorkerAction::ResumeTask { .. } => "ResumeTask",
        WorkerAction::InterruptTask { .. } => "InterruptTask",
        WorkerAction::AbortTask { .. } => "AbortTask",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        reject_bounded_proposal_without_mutation, risk_aware_scripted_proposer,
        run_bounded_proposal_risk, run_proposal, supported_proposal_run_names, BoundedProposal,
        ProposalContext, ProposalRunConfig, ProposalRunError,
    };
    use crate::{
        bounded_proposal::ProposalRunStopReason,
        event_log::{EventKind, EventLog},
        replay::replay_events,
        risk::RiskLevel,
        validate_scenario_against_manifest,
    };
    use autonomy_core::Tick;
    use autonomy_sim::{
        build_mining_bootstrap_world, WorkerAction, MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        MINING_BOOTSTRAP_NODE_ID, MINING_BOOTSTRAP_WORKER_ID,
    };

    #[test]
    fn proposer_is_deterministic_for_identical_context() {
        let context = nominal_context();
        let action = mine_action();

        let first = risk_aware_scripted_proposer(&context, Some(action.clone()));
        let second = risk_aware_scripted_proposer(&context, Some(action));

        assert_eq!(first, second);
    }

    #[test]
    fn unsafe_risk_produces_stop_proposal() {
        let context = ProposalContext {
            tick: Tick::new(2),
            telemetry_summary: "terrain=unsafe power=nominal".to_string(),
            risk_level: RiskLevel::Blocked,
            objective_satisfied: false,
        };

        let decision = risk_aware_scripted_proposer(&context, Some(mine_action()));

        assert!(matches!(decision.proposal, BoundedProposal::Stop));
        assert_eq!(decision.reason, "risk_blocked");
    }

    #[test]
    fn nominal_risk_may_propose_bounded_action() {
        let decision = risk_aware_scripted_proposer(&nominal_context(), Some(mine_action()));

        assert!(matches!(decision.proposal, BoundedProposal::Action(_)));
        assert_eq!(decision.reason, "next_bounded_action");
    }

    #[test]
    fn rejected_proposal_does_not_mutate_state() {
        let state = build_mining_bootstrap_world();
        let mut log = EventLog::new();
        let next_state = reject_bounded_proposal_without_mutation(
            &state,
            &mut log,
            BoundedProposal::Action(mine_action()),
            "test_reject",
        );

        assert_eq!(state, next_state);
        assert_eq!(log.len(), 1);
        assert!(matches!(
            log.events()[0].kind,
            EventKind::BoundedProposalRejected { .. }
        ));
    }

    #[test]
    fn bounded_proposal_risk_runs_and_replay_verifies() {
        let result = run_bounded_proposal_risk(10);

        assert!(result.replay_verified);
        assert_eq!(
            result.stop_reason,
            ProposalRunStopReason::ProposalAvoidedRisk
        );
        assert!(!result.objective_satisfied);
        assert_eq!(
            replay_events(&result.initial_state, &result.events).expect("replay should work"),
            result.final_state
        );
    }

    #[test]
    fn accepted_action_proposals_still_pass_risk_policy_and_reducer() {
        let result = run_bounded_proposal_risk(10);

        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::RiskAssessed { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::PolicyAccepted { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
    }

    #[test]
    fn repeated_same_config_produces_identical_result_and_events() {
        let first = run_bounded_proposal_risk(10);
        let second = run_bounded_proposal_risk(10);

        assert_eq!(first, second);
        assert_eq!(first.events, second.events);
    }

    #[test]
    fn evidence_includes_proposal_suggestion_and_decision() {
        let result = run_bounded_proposal_risk(10);

        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::BoundedProposalSuggested { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::BoundedProposalAccepted { .. })));
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, EventKind::BoundedProposalApplied { .. })));
    }

    #[test]
    fn proposal_run_registry_is_deterministic() {
        assert_eq!(supported_proposal_run_names(), &["bounded-proposal-risk"]);
    }

    #[test]
    fn unsupported_proposal_run_fails_deterministically() {
        assert_eq!(
            run_proposal(ProposalRunConfig {
                name: "missing",
                max_steps: 10,
            }),
            Err(ProposalRunError::UnsupportedProposalRun(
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

    fn nominal_context() -> ProposalContext {
        ProposalContext {
            tick: Tick::new(0),
            telemetry_summary: "terrain=stable power=nominal".to_string(),
            risk_level: RiskLevel::Nominal,
            objective_satisfied: false,
        }
    }

    fn mine_action() -> WorkerAction {
        WorkerAction::Mine {
            worker_id: MINING_BOOTSTRAP_WORKER_ID,
            node_id: MINING_BOOTSTRAP_NODE_ID,
            quantity: MINING_BOOTSTRAP_EXPECTED_STORAGE_IRON,
        }
    }
}
