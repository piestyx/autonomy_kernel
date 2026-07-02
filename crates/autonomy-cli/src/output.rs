use autonomy_replay::{
    export_manifest_validation_text, export_scenario_manifest_text,
    export_verification_report_text, ComparativeRunResult, ContinuousRunResult, ControlMode,
    LatencyRunResult, MultiAssetRunResult, ProposalRunResult, RiskRunResult, RunCatalogEntry,
    ScenarioManifest, ScenarioManifestValidation, VerificationReport,
};

use crate::cli::{CliError, CliScenarioSummary};

pub fn render_scenario_list(scenarios: &[&str]) -> String {
    let mut output = String::from("supported_scenarios:\n");
    for scenario in scenarios {
        output.push_str("- ");
        output.push_str(scenario);
        output.push('\n');
    }
    output
}

pub fn render_continuous_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_continuous_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_latency_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_latency_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_risk_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_risk_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_comparative_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_comparative_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_proposal_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_proposal_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_demo_report_list(reports: &[&str]) -> String {
    let mut output = String::from("supported_demo_reports:\n");
    for report in reports {
        output.push_str("- ");
        output.push_str(report);
        output.push('\n');
    }
    output
}

pub fn render_multi_asset_run_list(runs: &[&str]) -> String {
    let mut output = String::from("supported_multi_asset_runs:\n");
    for run in runs {
        output.push_str("- ");
        output.push_str(run);
        output.push('\n');
    }
    output
}

pub fn render_run_catalog(entries: &[RunCatalogEntry]) -> String {
    let mut output = String::from("supported_runs:\n");
    for entry in entries {
        output.push_str("- ");
        output.push_str(entry.kind.label());
        output.push(' ');
        output.push_str(entry.name);
        output.push('\n');
    }
    output
}

pub fn render_run_catalog_entry(entry: &RunCatalogEntry) -> String {
    let mut output = String::new();
    output.push_str("run: ");
    output.push_str(entry.name);
    output.push('\n');
    output.push_str("kind: ");
    output.push_str(entry.kind.label());
    output.push('\n');
    output.push_str("purpose: ");
    output.push_str(entry.purpose);
    output.push('\n');
    output.push_str("primary_command: ");
    output.push_str(entry.primary_command);
    output.push('\n');
    output
}

pub fn render_continuous_run_result(result: &ContinuousRunResult) -> String {
    let mut output = String::new();
    output.push_str("continuous_run: ");
    output.push_str(&result.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("steps_attempted: ");
    output.push_str(&result.steps_attempted.to_string());
    output.push('\n');
    output.push_str("steps_completed: ");
    output.push_str(&result.steps_completed.to_string());
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(result.stop_reason.label());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(result.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(result.objective_satisfied));
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&result.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&result.final_tick.to_string());
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&result.capsule_fingerprint);
    output.push('\n');
    output
}

pub fn render_latency_run_result(result: &LatencyRunResult) -> String {
    let mut output = String::new();
    output.push_str("latency_run: ");
    output.push_str(&result.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&result.max_steps.to_string());
    output.push('\n');
    output.push_str("latency_ticks: ");
    output.push_str(&result.latency_ticks.to_string());
    output.push('\n');
    output.push_str("commands_submitted: ");
    output.push_str(&result.commands_submitted.to_string());
    output.push('\n');
    output.push_str("commands_applied: ");
    output.push_str(&result.commands_applied.to_string());
    output.push('\n');
    output.push_str("commands_pending: ");
    output.push_str(&result.commands_pending.to_string());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(result.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(result.objective_satisfied));
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&result.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&result.final_tick.to_string());
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(result.stop_reason.label());
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&result.capsule_fingerprint);
    output.push('\n');
    output
}

pub fn render_comparative_run_result(result: &ComparativeRunResult) -> String {
    let mut output = String::new();
    output.push_str("comparative_run: ");
    output.push_str(&result.name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&result.max_steps.to_string());
    output.push('\n');
    output.push_str("latency_ticks: ");
    output.push_str(&result.latency_ticks.to_string());
    output.push('\n');
    output.push_str("outcome: ");
    output.push_str(result.outcome.label());
    output.push('\n');
    output.push_str("comparison: delayed_manual_control_vs_local_bounded_autonomy\n");
    output.push_str("execution_authority: kernel");
    output.push_str("\n\n");

    push_branch_result(&mut output, "manual", &result.manual);
    output.push('\n');
    push_branch_result(&mut output, "autonomy", &result.autonomy);
    output
}

pub fn render_risk_run_result(result: &RiskRunResult) -> String {
    let mut output = String::new();
    output.push_str("risk_run: ");
    output.push_str(&result.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&result.max_steps.to_string());
    output.push('\n');
    output.push_str("telemetry_updates: ");
    output.push_str(&result.telemetry_updates.to_string());
    output.push('\n');
    output.push_str("risk_assessments: ");
    output.push_str(&result.risk_assessments.to_string());
    output.push('\n');
    output.push_str("risk_blocks: ");
    output.push_str(&result.risk_blocks.to_string());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(result.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(result.objective_satisfied));
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&result.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&result.final_tick.to_string());
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(result.stop_reason.label());
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&result.capsule_fingerprint);
    output.push('\n');
    output
}

pub fn render_proposal_run_result(result: &ProposalRunResult) -> String {
    let mut output = String::new();
    output.push_str("proposal_run: ");
    output.push_str(&result.name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&result.max_steps.to_string());
    output.push('\n');
    output.push_str("proposal_boundary: advisory_only\n");
    output.push_str("execution_authority: kernel\n");
    output.push_str("proposals_suggested: ");
    output.push_str(&result.proposals_suggested.to_string());
    output.push('\n');
    output.push_str("proposals_accepted: ");
    output.push_str(&result.proposals_accepted.to_string());
    output.push('\n');
    output.push_str("proposals_rejected: ");
    output.push_str(&result.proposals_rejected.to_string());
    output.push('\n');
    output.push_str("risk_blocks: ");
    output.push_str(&result.risk_blocks.to_string());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(result.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(result.objective_satisfied));
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&result.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&result.final_tick.to_string());
    output.push('\n');
    output.push_str("stop_reason: ");
    output.push_str(result.stop_reason.label());
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&result.capsule_fingerprint);
    output.push('\n');
    output
}

pub fn render_multi_asset_run_result(result: &MultiAssetRunResult) -> String {
    let mut output = String::new();
    output.push_str("multi_asset_run: ");
    output.push_str(&result.scenario_name);
    output.push('\n');
    output.push_str("status: ");
    output.push_str(result.status.label());
    output.push('\n');
    output.push_str("max_steps: ");
    output.push_str(&result.max_steps.to_string());
    output.push('\n');
    output.push_str("workers: ");
    output.push_str(&result.worker_count.to_string());
    output.push('\n');
    output.push_str("resource_nodes: ");
    output.push_str(&result.resource_node_count.to_string());
    output.push('\n');
    output.push_str("storages: ");
    output.push_str(&result.storage_count.to_string());
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&result.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&result.final_tick.to_string());
    output.push('\n');
    output.push_str("replay_verified: ");
    output.push_str(bool_label(result.replay_verified));
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(result.objective_satisfied));
    output.push('\n');
    output.push_str("capsule_fingerprint: ");
    output.push_str(&result.capsule_fingerprint);
    output.push('\n');
    output
}

fn push_branch_result(
    output: &mut String,
    prefix: &str,
    branch: &autonomy_replay::ComparativeBranchResult,
) {
    output.push_str(prefix);
    output.push_str("_control_mode: ");
    output.push_str(branch.control_mode.label());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_control_boundary: ");
    output.push_str(control_boundary_label(branch.control_mode));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_replay_verified: ");
    output.push_str(bool_label(branch.replay_verified));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_objective_satisfied: ");
    output.push_str(bool_label(branch.objective_satisfied));
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_risk_blocks: ");
    output.push_str(&branch.risk_blocks.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_commands_submitted: ");
    output.push_str(&branch.commands_submitted.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_commands_applied: ");
    output.push_str(&branch.commands_applied.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_events: ");
    output.push_str(&branch.event_count.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_final_tick: ");
    output.push_str(&branch.final_tick.to_string());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_stop_reason: ");
    output.push_str(branch.stop_reason.label());
    output.push('\n');
    output.push_str(prefix);
    output.push_str("_capsule_fingerprint: ");
    output.push_str(&branch.capsule_fingerprint);
    output.push('\n');
}

pub fn render_scenario_summary(summary: &CliScenarioSummary) -> String {
    let mut output = String::new();
    output.push_str("scenario: ");
    output.push_str(summary.scenario_name);
    output.push('\n');
    output.push_str("status: ok\n");
    output.push_str("replay_verified: ");
    output.push_str(bool_label(summary.replay_verified));
    output.push('\n');
    output.push_str("events: ");
    output.push_str(&summary.event_count.to_string());
    output.push('\n');
    output.push_str("final_tick: ");
    output.push_str(&summary.final_tick.value().to_string());
    output.push('\n');
    output.push_str("objective_satisfied: ");
    output.push_str(bool_label(summary.objective_satisfied));
    output.push('\n');
    output
}

pub fn render_artifact_export(artifact: &str) -> String {
    artifact.to_string()
}

pub fn render_verification_report(report: &VerificationReport) -> String {
    export_verification_report_text(report)
}

pub fn render_scenario_manifest(manifest: &ScenarioManifest) -> String {
    export_scenario_manifest_text(manifest)
}

pub fn render_scenario_manifest_validation(validation: &ScenarioManifestValidation) -> String {
    export_manifest_validation_text(validation)
}

pub fn render_error(error: &CliError) -> String {
    let mut output = String::from("error: ");
    output.push_str(&error.to_string());
    output
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn control_boundary_label(control_mode: ControlMode) -> &'static str {
    match control_mode {
        ControlMode::ManualDelayed => "delayed_operator_commands",
        ControlMode::LocalAutonomy => "local_bounded_autonomy",
    }
}

#[cfg(test)]
mod tests {
    use autonomy_core::Tick;

    use crate::{
        cli::{CliError, CliScenarioSummary},
        output::{
            render_comparative_run_list, render_continuous_run_list, render_demo_report_list,
            render_error, render_latency_run_list, render_multi_asset_run_list,
            render_multi_asset_run_result, render_proposal_run_list, render_risk_run_list,
            render_run_catalog, render_run_catalog_entry, render_scenario_summary,
        },
    };

    #[test]
    fn error_output_is_stable() {
        assert_eq!(
            render_error(&CliError::UnsupportedScenario("missing".to_string())),
            "error: unsupported scenario 'missing'"
        );
    }

    #[test]
    fn summary_output_is_stable() {
        let summary = CliScenarioSummary {
            scenario_name: "scheduled-mining",
            replay_verified: true,
            event_count: 14,
            final_tick: Tick::new(2),
            objective_satisfied: true,
        };

        assert_eq!(
            render_scenario_summary(&summary),
            "scenario: scheduled-mining\nstatus: ok\nreplay_verified: true\nevents: 14\nfinal_tick: 2\nobjective_satisfied: true\n"
        );
    }

    #[test]
    fn continuous_run_list_output_is_stable() {
        assert_eq!(
            render_continuous_run_list(&["continuous-mining"]),
            "supported_continuous_runs:\n- continuous-mining\n"
        );
    }

    #[test]
    fn latency_run_list_output_is_stable() {
        assert_eq!(
            render_latency_run_list(&["latency-manual-mining"]),
            "supported_latency_runs:\n- latency-manual-mining\n"
        );
    }

    #[test]
    fn risk_run_list_output_is_stable() {
        assert_eq!(
            render_risk_run_list(&["risk-shift-mining"]),
            "supported_risk_runs:\n- risk-shift-mining\n"
        );
    }

    #[test]
    fn comparative_run_list_output_is_stable() {
        assert_eq!(
            render_comparative_run_list(&[
                "manual-vs-autonomy-risk",
                "latency-critical-mission",
                "multi-risk-mission",
                "capability-reassignment-mission",
                "sequential-recovery-mission",
                "phase-transition-mission",
                "terminal-blocked-mission",
                "failed-objective-mission",
                "timed-degraded-mission",
            ]),
            "supported_comparative_runs:\n- manual-vs-autonomy-risk\n- latency-critical-mission\n- multi-risk-mission\n- capability-reassignment-mission\n- sequential-recovery-mission\n- phase-transition-mission\n- terminal-blocked-mission\n- failed-objective-mission\n- timed-degraded-mission\n"
        );
    }

    #[test]
    fn proposal_run_list_output_is_stable() {
        assert_eq!(
            render_proposal_run_list(&["bounded-proposal-risk"]),
            "supported_proposal_runs:\n- bounded-proposal-risk\n"
        );
    }

    #[test]
    fn demo_report_list_output_is_stable() {
        assert_eq!(
            render_demo_report_list(&["latency-risk-demo", "latency-critical-mission-evidence",]),
            "supported_demo_reports:\n- latency-risk-demo\n- latency-critical-mission-evidence\n"
        );
    }

    #[test]
    fn multi_asset_run_list_output_is_stable() {
        assert_eq!(
            render_multi_asset_run_list(&["multi-worker-mining"]),
            "supported_multi_asset_runs:\n- multi-worker-mining\n"
        );
    }

    #[test]
    fn multi_asset_run_result_output_is_stable() {
        let result = autonomy_replay::run_multi_worker_mining(10);
        let output = render_multi_asset_run_result(&result);

        assert!(output.contains("multi_asset_run: multi-worker-mining\n"));
        assert!(output.contains("workers: 2\n"));
        assert!(output.contains("resource_nodes: 2\n"));
        assert!(output.contains("storages: 1\n"));
        assert!(output.contains("replay_verified: true\n"));
    }

    #[test]
    fn run_catalog_output_is_stable() {
        assert_eq!(
            render_run_catalog(&[
                autonomy_replay::RunCatalogEntry {
                    name: "mining-bootstrap",
                    kind: autonomy_replay::RunKind::FixedScenario,
                    purpose: "ignored",
                    primary_command: "ignored",
                },
                autonomy_replay::RunCatalogEntry {
                    name: "multi-worker-mining",
                    kind: autonomy_replay::RunKind::MultiAsset,
                    purpose: "ignored",
                    primary_command: "ignored",
                },
                autonomy_replay::RunCatalogEntry {
                    name: "latency-critical-mission",
                    kind: autonomy_replay::RunKind::Comparative,
                    purpose: "ignored",
                    primary_command: "ignored",
                },
                autonomy_replay::RunCatalogEntry {
                    name: "latency-risk-demo",
                    kind: autonomy_replay::RunKind::DemoReport,
                    purpose: "ignored",
                    primary_command: "ignored",
                },
                autonomy_replay::RunCatalogEntry {
                    name: "latency-critical-mission-evidence",
                    kind: autonomy_replay::RunKind::DemoReport,
                    purpose: "ignored",
                    primary_command: "ignored",
                },
            ]),
            "supported_runs:\n- fixed-scenario mining-bootstrap\n- multi-asset multi-worker-mining\n- comparative latency-critical-mission\n- demo-report latency-risk-demo\n- demo-report latency-critical-mission-evidence\n"
        );
    }

    #[test]
    fn run_catalog_entry_output_is_stable() {
        assert_eq!(
            render_run_catalog_entry(&autonomy_replay::RunCatalogEntry {
                name: "latency-risk-demo",
                kind: autonomy_replay::RunKind::DemoReport,
                purpose: "Side-by-side latency/risk demonstration report.",
                primary_command:
                    "cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown",
            }),
            "run: latency-risk-demo\nkind: demo-report\npurpose: Side-by-side latency/risk demonstration report.\nprimary_command: cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown\n"
        );
    }
}
