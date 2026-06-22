use autonomy_core::{EventId, Quantity, Tick};
use autonomy_sim::{ResourceKind, WorkerStatus, WorldState};

use crate::{
    artifact::{build_causal_artifact, export_artifact_lines},
    event_log::{EventEnvelope, EventKind},
    scenario::{
        run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
        run_worker_failure_recovery, ScenarioError, ScenarioRun,
    },
    verification::verify_replay,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunCapsuleStatus {
    Ok,
    Failed,
}

impl RunCapsuleStatus {
    const fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSummary {
    pub tick: Tick,
    pub worker_count: usize,
    pub active_workers: usize,
    pub disabled_workers: usize,
    pub resource_node_count: usize,
    pub storage_count: usize,
    pub total_storage_iron: Quantity,
    pub total_resource_iron_remaining: Quantity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventSummary {
    pub event_count: usize,
    pub first_event_id: Option<EventId>,
    pub last_event_id: Option<EventId>,
    pub action_applied_count: usize,
    pub action_rejected_count: usize,
    pub policy_rejected_count: usize,
    pub proposal_rejected_count: usize,
    pub failure_event_count: usize,
    pub recovery_event_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCapsule {
    pub scenario_name: String,
    pub status: RunCapsuleStatus,
    pub replay_verified: bool,
    pub initial_state: StateSummary,
    pub final_state: StateSummary,
    pub event_summary: EventSummary,
    pub causal_artifact_lines: String,
    pub notes: Vec<String>,
}

pub fn summarize_state(state: &WorldState) -> StateSummary {
    let active_workers = state
        .workers
        .values()
        .filter(|worker| worker.status == WorkerStatus::Active)
        .count();
    let disabled_workers = state
        .workers
        .values()
        .filter(|worker| worker.status == WorkerStatus::Disabled)
        .count();
    let total_storage_iron = state
        .storage
        .values()
        .filter_map(|storage| storage.inventory.get(&ResourceKind::Iron))
        .copied()
        .fold(Quantity::ZERO, checked_quantity_sum);
    let total_resource_iron_remaining = state
        .resource_nodes
        .values()
        .filter(|node| node.kind == ResourceKind::Iron)
        .map(|node| node.remaining)
        .fold(Quantity::ZERO, checked_quantity_sum);

    StateSummary {
        tick: state.tick,
        worker_count: state.workers.len(),
        active_workers,
        disabled_workers,
        resource_node_count: state.resource_nodes.len(),
        storage_count: state.storage.len(),
        total_storage_iron,
        total_resource_iron_remaining,
    }
}

pub fn summarize_events(events: &[EventEnvelope]) -> EventSummary {
    EventSummary {
        event_count: events.len(),
        first_event_id: events.first().map(|event| event.id),
        last_event_id: events.last().map(|event| event.id),
        action_applied_count: count_events(events, |kind| {
            matches!(kind, EventKind::ActionApplied { .. })
        }),
        action_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::ActionRejected { .. })
        }),
        policy_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::PolicyRejected { .. })
        }),
        proposal_rejected_count: count_events(events, |kind| {
            matches!(kind, EventKind::ProposalRejected { .. })
        }),
        failure_event_count: count_events(events, |kind| {
            matches!(kind, EventKind::FailureInjected { .. })
        }),
        recovery_event_count: count_events(events, |kind| {
            matches!(kind, EventKind::RecoveryEmitted { .. })
        }),
    }
}

pub fn build_run_capsule(
    scenario_name: &str,
    initial_state: &WorldState,
    final_state: &WorldState,
    events: &[EventEnvelope],
    replay_verified: bool,
) -> RunCapsule {
    let artifact = build_causal_artifact(scenario_name, events, replay_verified);

    RunCapsule {
        scenario_name: scenario_name.to_string(),
        status: if replay_verified {
            RunCapsuleStatus::Ok
        } else {
            RunCapsuleStatus::Failed
        },
        replay_verified,
        initial_state: summarize_state(initial_state),
        final_state: summarize_state(final_state),
        event_summary: summarize_events(events),
        causal_artifact_lines: export_artifact_lines(&artifact),
        notes: vec![
            "generated_from_known_scenario".to_string(),
            "no_files_written".to_string(),
        ],
    }
}

pub fn run_capsule_for_scenario(scenario_name: &str) -> Result<RunCapsule, ScenarioError> {
    let run = run_known_scenario(scenario_name)?;
    verify_replay(&run.initial_state, &run.events, &run.final_state)
        .map_err(ScenarioError::ReplayFailed)?;

    Ok(build_run_capsule(
        scenario_name,
        &run.initial_state,
        &run.final_state,
        &run.events,
        true,
    ))
}

pub fn export_run_capsule_text(capsule: &RunCapsule) -> String {
    let mut output = String::new();
    output.push_str("# Run Capsule\n\n");
    output.push_str("scenario: ");
    output.push_str(&capsule.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(capsule.status.label());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(capsule.replay_verified));
    output.push_str("\n\n");

    output.push_str("initial_state:\n");
    push_state_summary_text(&mut output, &capsule.initial_state);
    output.push('\n');

    output.push_str("final_state:\n");
    push_state_summary_text(&mut output, &capsule.final_state);
    output.push('\n');

    output.push_str("events:\n");
    push_event_summary_text(&mut output, &capsule.event_summary);
    output.push('\n');

    output.push_str("notes:\n");
    for note in &capsule.notes {
        output.push_str("- ");
        output.push_str(note);
        output.push('\n');
    }
    output.push('\n');

    output.push_str("causal_artifact:\n");
    output.push_str(&capsule.causal_artifact_lines);
    output
}

pub fn export_run_capsule_lines(capsule: &RunCapsule) -> String {
    let mut output = String::new();
    output.push_str("capsule|scenario|");
    output.push_str(&escape_line_field(&capsule.scenario_name));
    output.push('\n');
    output.push_str("capsule|status|");
    output.push_str(capsule.status.label());
    output.push('\n');
    output.push_str("capsule|replay_verified|");
    output.push_str(bool_label(capsule.replay_verified));
    output.push('\n');

    push_state_summary_lines(&mut output, "initial", &capsule.initial_state);
    push_state_summary_lines(&mut output, "final", &capsule.final_state);
    push_event_summary_lines(&mut output, &capsule.event_summary);

    for note in &capsule.notes {
        output.push_str("note|");
        output.push_str(&escape_line_field(note));
        output.push('\n');
    }

    output.push_str("causal_artifact_begin\n");
    output.push_str(&capsule.causal_artifact_lines);
    if !capsule.causal_artifact_lines.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("causal_artifact_end\n");
    output
}

fn run_known_scenario(scenario_name: &str) -> Result<ScenarioRun, ScenarioError> {
    match scenario_name {
        "mining-bootstrap" => run_mining_bootstrap(),
        "worker-failure" => run_worker_failure_recovery(),
        "policy-gate" => run_policy_gate(),
        "scheduled-mining" => run_scheduled_mining(),
        "proposal-adapter" => run_proposal_adapter(),
        _ => Err(ScenarioError::ObjectiveNotSatisfied),
    }
}

fn push_state_summary_text(output: &mut String, summary: &StateSummary) {
    output.push_str("tick: ");
    output.push_str(&summary.tick.value().to_string());
    output.push('\n');
    output.push_str("worker_count: ");
    output.push_str(&summary.worker_count.to_string());
    output.push('\n');
    output.push_str("active_workers: ");
    output.push_str(&summary.active_workers.to_string());
    output.push('\n');
    output.push_str("disabled_workers: ");
    output.push_str(&summary.disabled_workers.to_string());
    output.push('\n');
    output.push_str("resource_node_count: ");
    output.push_str(&summary.resource_node_count.to_string());
    output.push('\n');
    output.push_str("storage_count: ");
    output.push_str(&summary.storage_count.to_string());
    output.push('\n');
    output.push_str("total_storage_iron: ");
    output.push_str(&summary.total_storage_iron.value().to_string());
    output.push('\n');
    output.push_str("total_resource_iron_remaining: ");
    output.push_str(&summary.total_resource_iron_remaining.value().to_string());
    output.push('\n');
}

fn push_event_summary_text(output: &mut String, summary: &EventSummary) {
    output.push_str("event_count: ");
    output.push_str(&summary.event_count.to_string());
    output.push('\n');
    output.push_str("first_event_id: ");
    output.push_str(&optional_event_id_label(summary.first_event_id));
    output.push('\n');
    output.push_str("last_event_id: ");
    output.push_str(&optional_event_id_label(summary.last_event_id));
    output.push('\n');
    output.push_str("action_applied_count: ");
    output.push_str(&summary.action_applied_count.to_string());
    output.push('\n');
    output.push_str("action_rejected_count: ");
    output.push_str(&summary.action_rejected_count.to_string());
    output.push('\n');
    output.push_str("policy_rejected_count: ");
    output.push_str(&summary.policy_rejected_count.to_string());
    output.push('\n');
    output.push_str("proposal_rejected_count: ");
    output.push_str(&summary.proposal_rejected_count.to_string());
    output.push('\n');
    output.push_str("failure_event_count: ");
    output.push_str(&summary.failure_event_count.to_string());
    output.push('\n');
    output.push_str("recovery_event_count: ");
    output.push_str(&summary.recovery_event_count.to_string());
    output.push('\n');
}

fn push_state_summary_lines(output: &mut String, prefix: &str, summary: &StateSummary) {
    push_line(output, prefix, "tick", summary.tick.value());
    push_line(output, prefix, "worker_count", summary.worker_count);
    push_line(output, prefix, "active_workers", summary.active_workers);
    push_line(output, prefix, "disabled_workers", summary.disabled_workers);
    push_line(
        output,
        prefix,
        "resource_node_count",
        summary.resource_node_count,
    );
    push_line(output, prefix, "storage_count", summary.storage_count);
    push_line(
        output,
        prefix,
        "total_storage_iron",
        summary.total_storage_iron.value(),
    );
    push_line(
        output,
        prefix,
        "total_resource_iron_remaining",
        summary.total_resource_iron_remaining.value(),
    );
}

fn push_event_summary_lines(output: &mut String, summary: &EventSummary) {
    push_line(output, "events", "event_count", summary.event_count);
    push_optional_event_id_line(output, "events", "first_event_id", summary.first_event_id);
    push_optional_event_id_line(output, "events", "last_event_id", summary.last_event_id);
    push_line(
        output,
        "events",
        "action_applied_count",
        summary.action_applied_count,
    );
    push_line(
        output,
        "events",
        "action_rejected_count",
        summary.action_rejected_count,
    );
    push_line(
        output,
        "events",
        "policy_rejected_count",
        summary.policy_rejected_count,
    );
    push_line(
        output,
        "events",
        "proposal_rejected_count",
        summary.proposal_rejected_count,
    );
    push_line(
        output,
        "events",
        "failure_event_count",
        summary.failure_event_count,
    );
    push_line(
        output,
        "events",
        "recovery_event_count",
        summary.recovery_event_count,
    );
}

fn push_line(output: &mut String, section: &str, key: &str, value: impl ToString) {
    output.push_str(section);
    output.push('|');
    output.push_str(key);
    output.push('|');
    output.push_str(&value.to_string());
    output.push('\n');
}

fn push_optional_event_id_line(
    output: &mut String,
    section: &str,
    key: &str,
    value: Option<EventId>,
) {
    output.push_str(section);
    output.push('|');
    output.push_str(key);
    output.push('|');
    output.push_str(&optional_event_id_label(value));
    output.push('\n');
}

fn optional_event_id_label(value: Option<EventId>) -> String {
    value
        .map(|event_id| event_id.value().to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn count_events(events: &[EventEnvelope], predicate: impl Fn(&EventKind) -> bool) -> usize {
    events.iter().filter(|event| predicate(&event.kind)).count()
}

fn checked_quantity_sum(accumulator: Quantity, quantity: Quantity) -> Quantity {
    accumulator
        .checked_add(quantity)
        .expect("quantity overflow while summarizing run capsule")
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn escape_line_field(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use autonomy_core::{EventId, Quantity};
    use autonomy_sim::{
        build_mining_bootstrap_world, WorkerStatus, MINING_BOOTSTRAP_INITIAL_NODE_IRON,
        MINING_BOOTSTRAP_WORKER_ID,
    };

    use crate::{
        run_capsule::{
            export_run_capsule_lines, export_run_capsule_text, run_capsule_for_scenario,
            summarize_events, summarize_state,
        },
        scenario::{
            run_mining_bootstrap, run_policy_gate, run_proposal_adapter,
            run_worker_failure_recovery,
        },
    };

    #[test]
    fn state_summary_for_initial_mining_bootstrap_world_is_deterministic() {
        let state = build_mining_bootstrap_world();
        let summary = summarize_state(&state);

        assert_eq!(summary.tick.value(), 0);
        assert_eq!(summary.worker_count, 1);
        assert_eq!(summary.active_workers, 1);
        assert_eq!(summary.disabled_workers, 0);
        assert_eq!(summary.resource_node_count, 1);
        assert_eq!(summary.storage_count, 1);
        assert_eq!(summary.total_storage_iron, Quantity::ZERO);
        assert_eq!(
            summary.total_resource_iron_remaining,
            MINING_BOOTSTRAP_INITIAL_NODE_IRON
        );
    }

    #[test]
    fn state_summary_counts_active_and_disabled_workers_correctly() {
        let mut state = build_mining_bootstrap_world();
        state
            .workers
            .get_mut(&MINING_BOOTSTRAP_WORKER_ID)
            .expect("worker should exist")
            .status = WorkerStatus::Disabled;

        let summary = summarize_state(&state);

        assert_eq!(summary.worker_count, 1);
        assert_eq!(summary.active_workers, 0);
        assert_eq!(summary.disabled_workers, 1);
    }

    #[test]
    fn event_summary_counts_mining_bootstrap_events() {
        let run = run_mining_bootstrap().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 12);
        assert_eq!(summary.first_event_id, Some(EventId(1)));
        assert_eq!(summary.last_event_id, Some(EventId(12)));
        assert_eq!(summary.action_applied_count, 4);
        assert_eq!(summary.action_rejected_count, 0);
        assert_eq!(summary.policy_rejected_count, 0);
        assert_eq!(summary.proposal_rejected_count, 0);
        assert_eq!(summary.failure_event_count, 0);
        assert_eq!(summary.recovery_event_count, 0);
    }

    #[test]
    fn event_summary_counts_reducer_rejections_failures_and_recoveries() {
        let run = run_worker_failure_recovery().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 20);
        assert_eq!(summary.action_rejected_count, 1);
        assert_eq!(summary.failure_event_count, 1);
        assert_eq!(summary.recovery_event_count, 1);
    }

    #[test]
    fn event_summary_counts_policy_rejections() {
        let run = run_policy_gate().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 11);
        assert_eq!(summary.policy_rejected_count, 1);
    }

    #[test]
    fn event_summary_counts_proposal_rejections() {
        let run = run_proposal_adapter().expect("scenario should run");
        let summary = summarize_events(&run.events);

        assert_eq!(summary.event_count, 19);
        assert_eq!(summary.proposal_rejected_count, 1);
    }

    #[test]
    fn run_capsule_generation_works_for_all_known_scenarios() {
        for scenario in [
            "mining-bootstrap",
            "worker-failure",
            "policy-gate",
            "scheduled-mining",
            "proposal-adapter",
        ] {
            let capsule = run_capsule_for_scenario(scenario).expect("capsule should build");

            assert_eq!(capsule.scenario_name, scenario);
            assert!(capsule.replay_verified);
            assert!(capsule.event_summary.event_count > 0);
            assert!(capsule.causal_artifact_lines.contains("artifact|scenario|"));
        }
    }

    #[test]
    fn human_readable_capsule_export_is_deterministic() {
        let first = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let second = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");

        assert_eq!(
            export_run_capsule_text(&first),
            export_run_capsule_text(&second)
        );
        assert!(export_run_capsule_text(&first).contains("# Run Capsule"));
        assert!(export_run_capsule_text(&first).contains("scenario: scheduled-mining"));
    }

    #[test]
    fn line_based_capsule_export_is_deterministic() {
        let first = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");
        let second = run_capsule_for_scenario("scheduled-mining").expect("capsule should build");

        assert_eq!(
            export_run_capsule_lines(&first),
            export_run_capsule_lines(&second)
        );
        assert!(export_run_capsule_lines(&first).contains("capsule|scenario|scheduled-mining\n"));
    }

    #[test]
    fn capsule_export_omits_paths_and_timestamps() {
        let capsule = run_capsule_for_scenario("proposal-adapter").expect("capsule should build");
        let output = export_run_capsule_text(&capsule);

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn capsule_generation_does_not_mutate_scenario_state() {
        let before = run_mining_bootstrap().expect("scenario should run");
        let _capsule = run_capsule_for_scenario("mining-bootstrap").expect("capsule should build");
        let after = run_mining_bootstrap().expect("scenario should run");

        assert_eq!(before, after);
    }
}
