use std::error::Error;
use std::fmt;

use autonomy_core::Tick;
use autonomy_replay::{
    build_causal_artifact, build_demo_report, build_operator_report, export_artifact_lines,
    export_artifact_text, export_demo_report_lines, export_demo_report_markdown,
    export_operator_report_lines, export_operator_report_markdown, export_run_capsule_lines,
    export_run_capsule_text, run_capsule_for_scenario, run_catalog, run_catalog_entry,
    run_comparative, run_continuous, run_latency, run_mining_bootstrap, run_multi_asset,
    run_policy_gate, run_proposal, run_proposal_adapter, run_risk, run_scheduled_mining,
    run_worker_failure_recovery, scenario_manifest, supported_comparative_run_names,
    supported_continuous_run_names, supported_demo_report_names, supported_latency_run_names,
    supported_multi_asset_run_names, supported_proposal_run_names, supported_risk_run_names,
    supported_scenario_names, validate_scenario_against_manifest, verify_scenario_evidence,
    ComparativeRunConfig, ComparativeRunError, ComparativeRunResult, ContinuousRunConfig,
    ContinuousRunError, ContinuousRunResult, DemoReport, DemoReportError, LatencyRunConfig,
    LatencyRunError, LatencyRunResult, MultiAssetRunConfig, MultiAssetRunError,
    MultiAssetRunResult, OperatorReport, OperatorReportError, ProposalRunConfig, ProposalRunError,
    ProposalRunResult, RiskRunConfig, RiskRunError, RiskRunResult, RunCatalogEntry, ScenarioError,
    ScenarioManifest, ScenarioManifestValidation, ScenarioRegistryError, ScenarioRun,
    VerificationError, VerificationReport,
};
use autonomy_sim::{mining_bootstrap_objective, objective_satisfied, MINING_BOOTSTRAP_STORAGE_ID};

use crate::output::{
    render_artifact_export, render_comparative_run_list, render_comparative_run_result,
    render_continuous_run_list, render_continuous_run_result, render_demo_report_list,
    render_latency_run_list, render_latency_run_result, render_multi_asset_run_list,
    render_multi_asset_run_result, render_proposal_run_list, render_proposal_run_result,
    render_risk_run_list, render_risk_run_result, render_run_catalog, render_run_catalog_entry,
    render_scenario_list, render_scenario_manifest, render_scenario_manifest_validation,
    render_scenario_summary, render_verification_report,
};

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_INVALID_USAGE: i32 = 1;
pub const EXIT_UNSUPPORTED_SCENARIO: i32 = 2;
pub const EXIT_SCENARIO_FAILED: i32 = 3;
pub const EXIT_ARTIFACT_FAILED: i32 = 4;
pub const EXIT_CAPSULE_FAILED: i32 = 5;
pub const EXIT_VERIFICATION_FAILED: i32 = 6;
pub const EXIT_MANIFEST_VALIDATION_FAILED: i32 = 7;
pub const EXIT_OPERATOR_REPORT_FAILED: i32 = 8;
pub const EXIT_CONTINUOUS_RUN_FAILED: i32 = 9;
pub const EXIT_LATENCY_RUN_FAILED: i32 = 10;
pub const EXIT_RISK_RUN_FAILED: i32 = 11;
pub const EXIT_COMPARATIVE_RUN_FAILED: i32 = 12;
pub const EXIT_PROPOSAL_RUN_FAILED: i32 = 13;
pub const EXIT_DEMO_REPORT_FAILED: i32 = 14;
pub const EXIT_RUN_CATALOG_FAILED: i32 = 15;
pub const EXIT_MULTI_ASSET_RUN_FAILED: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliScenario {
    MiningBootstrap,
    WorkerFailure,
    PolicyGate,
    ScheduledMining,
    ProposalAdapter,
}

impl CliScenario {
    pub fn parse(name: &str) -> Result<Self, CliError> {
        match name {
            "mining-bootstrap" => Ok(Self::MiningBootstrap),
            "worker-failure" => Ok(Self::WorkerFailure),
            "policy-gate" => Ok(Self::PolicyGate),
            "scheduled-mining" => Ok(Self::ScheduledMining),
            "proposal-adapter" => Ok(Self::ProposalAdapter),
            _ => Err(CliError::UnsupportedScenario(name.to_string())),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::MiningBootstrap => "mining-bootstrap",
            Self::WorkerFailure => "worker-failure",
            Self::PolicyGate => "policy-gate",
            Self::ScheduledMining => "scheduled-mining",
            Self::ProposalAdapter => "proposal-adapter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactFormat {
    Text,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorReportFormat {
    Markdown,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoReportFormat {
    Markdown,
    Lines,
}

impl OperatorReportFormat {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "markdown" => Ok(Self::Markdown),
            "lines" => Ok(Self::Lines),
            _ => Err(CliError::UnsupportedOperatorReportFormat(value.to_string())),
        }
    }
}

impl DemoReportFormat {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "markdown" => Ok(Self::Markdown),
            "lines" => Ok(Self::Lines),
            _ => Err(CliError::UnsupportedDemoReportFormat(value.to_string())),
        }
    }
}

impl ArtifactFormat {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "text" => Ok(Self::Text),
            "lines" => Ok(Self::Lines),
            _ => Err(CliError::UnsupportedArtifactFormat(value.to_string())),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliScenarioSummary {
    pub scenario_name: &'static str,
    pub replay_verified: bool,
    pub event_count: usize,
    pub final_tick: Tick,
    pub objective_satisfied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliError {
    InvalidUsage(&'static str),
    UnsupportedScenario(String),
    UnsupportedArtifactFormat(String),
    ScenarioFailed { scenario: String, reason: String },
    ArtifactExportFailed { scenario: String, reason: String },
    CapsuleExportFailed { scenario: String, reason: String },
    VerificationFailed { scenario: String, reason: String },
    ManifestValidationFailed { scenario: String, reason: String },
    UnsupportedOperatorReportFormat(String),
    OperatorReportFailed { scenario: String, reason: String },
    UnsupportedContinuousRun(String),
    InvalidMaxSteps(String),
    UnsupportedLatencyRun(String),
    InvalidLatencyTicks(String),
    UnsupportedRiskRun(String),
    InvalidRiskMaxSteps(String),
    UnsupportedComparativeRun(String),
    InvalidComparativeMaxSteps(String),
    InvalidComparativeLatencyTicks(String),
    UnsupportedProposalRun(String),
    InvalidProposalMaxSteps(String),
    UnsupportedDemoReport(String),
    UnsupportedDemoReportFormat(String),
    UnsupportedRun(String),
    UnsupportedMultiAssetRun(String),
    InvalidMultiAssetMaxSteps(String),
}

impl CliError {
    pub const fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidUsage(_) => EXIT_INVALID_USAGE,
            Self::UnsupportedScenario(_) => EXIT_UNSUPPORTED_SCENARIO,
            Self::ScenarioFailed { .. } => EXIT_SCENARIO_FAILED,
            Self::UnsupportedArtifactFormat(_) | Self::ArtifactExportFailed { .. } => {
                EXIT_ARTIFACT_FAILED
            }
            Self::CapsuleExportFailed { .. } => EXIT_CAPSULE_FAILED,
            Self::VerificationFailed { .. } => EXIT_VERIFICATION_FAILED,
            Self::ManifestValidationFailed { .. } => EXIT_MANIFEST_VALIDATION_FAILED,
            Self::UnsupportedOperatorReportFormat(_) | Self::OperatorReportFailed { .. } => {
                EXIT_OPERATOR_REPORT_FAILED
            }
            Self::UnsupportedContinuousRun(_) | Self::InvalidMaxSteps(_) => {
                EXIT_CONTINUOUS_RUN_FAILED
            }
            Self::UnsupportedLatencyRun(_) | Self::InvalidLatencyTicks(_) => {
                EXIT_LATENCY_RUN_FAILED
            }
            Self::UnsupportedRiskRun(_) | Self::InvalidRiskMaxSteps(_) => EXIT_RISK_RUN_FAILED,
            Self::UnsupportedComparativeRun(_)
            | Self::InvalidComparativeMaxSteps(_)
            | Self::InvalidComparativeLatencyTicks(_) => EXIT_COMPARATIVE_RUN_FAILED,
            Self::UnsupportedProposalRun(_) | Self::InvalidProposalMaxSteps(_) => {
                EXIT_PROPOSAL_RUN_FAILED
            }
            Self::UnsupportedDemoReport(_) | Self::UnsupportedDemoReportFormat(_) => {
                EXIT_DEMO_REPORT_FAILED
            }
            Self::UnsupportedRun(_) => EXIT_RUN_CATALOG_FAILED,
            Self::UnsupportedMultiAssetRun(_) | Self::InvalidMultiAssetMaxSteps(_) => {
                EXIT_MULTI_ASSET_RUN_FAILED
            }
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUsage(message) => write!(f, "invalid usage: {message}"),
            Self::UnsupportedScenario(name) => write!(f, "unsupported scenario '{name}'"),
            Self::UnsupportedArtifactFormat(format) => {
                write!(f, "unsupported artifact format '{format}'")
            }
            Self::ScenarioFailed { scenario, reason } => {
                write!(f, "scenario '{scenario}' failed: {reason}")
            }
            Self::ArtifactExportFailed { scenario, reason } => {
                write!(
                    f,
                    "artifact export for scenario '{scenario}' failed: {reason}"
                )
            }
            Self::CapsuleExportFailed { scenario, reason } => {
                write!(
                    f,
                    "capsule export for scenario '{scenario}' failed: {reason}"
                )
            }
            Self::VerificationFailed { scenario, reason } => {
                write!(f, "verification for scenario '{scenario}' failed: {reason}")
            }
            Self::ManifestValidationFailed { scenario, reason } => {
                write!(
                    f,
                    "manifest validation for scenario '{scenario}' failed: {reason}"
                )
            }
            Self::UnsupportedOperatorReportFormat(format) => {
                write!(f, "unsupported operator report format '{format}'")
            }
            Self::OperatorReportFailed { scenario, reason } => {
                write!(
                    f,
                    "operator report for scenario '{scenario}' failed: {reason}"
                )
            }
            Self::UnsupportedContinuousRun(name) => {
                write!(f, "unsupported continuous run '{name}'")
            }
            Self::InvalidMaxSteps(value) => write!(f, "invalid max steps '{value}'"),
            Self::UnsupportedLatencyRun(name) => write!(f, "unsupported latency run '{name}'"),
            Self::InvalidLatencyTicks(value) => write!(f, "invalid latency ticks '{value}'"),
            Self::UnsupportedRiskRun(name) => write!(f, "unsupported risk run '{name}'"),
            Self::InvalidRiskMaxSteps(value) => write!(f, "invalid risk max steps '{value}'"),
            Self::UnsupportedComparativeRun(name) => {
                write!(f, "unsupported comparative run '{name}'")
            }
            Self::InvalidComparativeMaxSteps(value) => {
                write!(f, "invalid comparative max steps '{value}'")
            }
            Self::InvalidComparativeLatencyTicks(value) => {
                write!(f, "invalid comparative latency ticks '{value}'")
            }
            Self::UnsupportedProposalRun(name) => write!(f, "unsupported proposal run '{name}'"),
            Self::InvalidProposalMaxSteps(value) => {
                write!(f, "invalid proposal max steps '{value}'")
            }
            Self::UnsupportedDemoReport(name) => write!(f, "unsupported demo report '{name}'"),
            Self::UnsupportedDemoReportFormat(format) => {
                write!(f, "unsupported demo report format '{format}'")
            }
            Self::UnsupportedRun(name) => write!(f, "unsupported run '{name}'"),
            Self::UnsupportedMultiAssetRun(name) => {
                write!(f, "unsupported multi-asset run '{name}'")
            }
            Self::InvalidMultiAssetMaxSteps(value) => {
                write!(f, "invalid multi-asset max steps '{value}'")
            }
        }
    }
}

impl Error for CliError {}

pub fn list_scenarios() -> &'static [&'static str] {
    supported_scenario_names()
}

pub fn list_continuous_runs() -> &'static [&'static str] {
    supported_continuous_run_names()
}

pub fn list_latency_runs() -> &'static [&'static str] {
    supported_latency_run_names()
}

pub fn list_risk_runs() -> &'static [&'static str] {
    supported_risk_run_names()
}

pub fn list_comparative_runs() -> &'static [&'static str] {
    supported_comparative_run_names()
}

pub fn list_proposal_runs() -> &'static [&'static str] {
    supported_proposal_run_names()
}

pub fn list_demo_reports() -> &'static [&'static str] {
    supported_demo_report_names()
}

pub fn list_multi_asset_runs() -> &'static [&'static str] {
    supported_multi_asset_run_names()
}

pub fn list_runs() -> &'static [RunCatalogEntry] {
    run_catalog()
}

pub fn run_cli<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<String, CliError> {
    let args: Vec<&str> = args.into_iter().collect();
    match args.as_slice() {
        ["list-runs"] => Ok(render_run_catalog(list_runs())),
        ["list-scenarios"] => Ok(render_scenario_list(list_scenarios())),
        ["list-continuous-runs"] => Ok(render_continuous_run_list(list_continuous_runs())),
        ["list-latency-runs"] => Ok(render_latency_run_list(list_latency_runs())),
        ["list-risk-runs"] => Ok(render_risk_run_list(list_risk_runs())),
        ["list-comparative-runs"] => Ok(render_comparative_run_list(list_comparative_runs())),
        ["list-proposal-runs"] => Ok(render_proposal_run_list(list_proposal_runs())),
        ["list-demo-reports"] => Ok(render_demo_report_list(list_demo_reports())),
        ["list-multi-asset-runs"] => Ok(render_multi_asset_run_list(list_multi_asset_runs())),
        ["run-continuous", name, max_steps] => {
            let result = run_cli_continuous(name, max_steps)?;
            Ok(render_continuous_run_result(&result))
        }
        ["run-latency", name, max_steps, latency_ticks] => {
            let result = run_cli_latency(name, max_steps, latency_ticks)?;
            Ok(render_latency_run_result(&result))
        }
        ["run-risk", name, max_steps] => {
            let result = run_cli_risk(name, max_steps)?;
            Ok(render_risk_run_result(&result))
        }
        ["run-comparative", name, max_steps, latency_ticks] => {
            let result = run_cli_comparative(name, max_steps, latency_ticks)?;
            Ok(render_comparative_run_result(&result))
        }
        ["run-proposal", name, max_steps] => {
            let result = run_cli_proposal(name, max_steps)?;
            Ok(render_proposal_run_result(&result))
        }
        ["run-multi-asset", name, max_steps] => {
            let result = run_cli_multi_asset(name, max_steps)?;
            Ok(render_multi_asset_run_result(&result))
        }
        ["demo-report", name, format] => {
            let format = DemoReportFormat::parse(format)?;
            export_cli_demo_report(name, format)
        }
        ["run-scenario", name] => {
            let summary = run_cli_scenario(name)?;
            Ok(render_scenario_summary(&summary))
        }
        ["export-artifact", name, format] => {
            let format = ArtifactFormat::parse(format)?;
            let output = export_cli_artifact(name, format)?;
            Ok(render_artifact_export(&output))
        }
        ["export-capsule", name, format] => {
            let format = ArtifactFormat::parse(format)?;
            export_cli_capsule(name, format)
        }
        ["verify-scenario", name] => {
            let report = verify_cli_scenario(name)?;
            Ok(render_verification_report(&report))
        }
        ["show-scenario", name] => {
            let manifest = show_cli_scenario(name)?;
            Ok(render_scenario_manifest(manifest))
        }
        ["show-run", name] => {
            let entry = show_cli_run(name)?;
            Ok(render_run_catalog_entry(entry))
        }
        ["validate-scenario-manifest", name] => {
            let validation = validate_cli_scenario_manifest(name)?;
            Ok(render_scenario_manifest_validation(&validation))
        }
        ["operator-report", name] => export_cli_operator_report(name, OperatorReportFormat::Markdown),
        ["operator-report", name, format] => {
            let format = OperatorReportFormat::parse(format)?;
            export_cli_operator_report(name, format)
        }
        [] => Err(CliError::InvalidUsage("missing command")),
        _ => Err(CliError::InvalidUsage(
            "expected list-runs, list-scenarios, list-continuous-runs, list-latency-runs, list-risk-runs, list-comparative-runs, list-proposal-runs, list-demo-reports, list-multi-asset-runs, run-continuous <continuous-run-name> <max-steps>, run-latency <latency-run-name> <max-steps> <latency-ticks>, run-risk <risk-run-name> <max-steps>, run-comparative <comparative-run-name> <max-steps> <latency-ticks>, run-proposal <proposal-run-name> <max-steps>, run-multi-asset <multi-asset-run-name> <max-steps>, demo-report <demo-report-name> <markdown|lines>, run-scenario <scenario-name>, export-artifact <scenario-name> <format>, export-capsule <scenario-name> <format>, verify-scenario <scenario-name>, show-scenario <scenario-name>, show-run <run-name>, validate-scenario-manifest <scenario-name>, or operator-report <scenario-name> [markdown|lines]",
        )),
    }
}

pub fn run_cli_scenario(name: &str) -> Result<CliScenarioSummary, CliError> {
    let scenario = CliScenario::parse(name)?;
    let run = run_scenario(scenario).map_err(|error| CliError::ScenarioFailed {
        scenario: scenario.name().to_string(),
        reason: error.to_string(),
    })?;

    Ok(summary_from_run(scenario, &run))
}

pub fn run_cli_continuous(name: &str, max_steps: &str) -> Result<ContinuousRunResult, CliError> {
    if !list_continuous_runs().contains(&name) {
        return Err(CliError::UnsupportedContinuousRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidMaxSteps(max_steps.to_string()))?;

    run_continuous(ContinuousRunConfig {
        scenario_name: "continuous-mining",
        max_steps,
        stop_when_objective_satisfied: true,
    })
    .map_err(|error| match error {
        ContinuousRunError::UnsupportedContinuousRun(name) => {
            CliError::UnsupportedContinuousRun(name)
        }
    })
}

pub fn run_cli_latency(
    name: &str,
    max_steps: &str,
    latency_ticks: &str,
) -> Result<LatencyRunResult, CliError> {
    if !list_latency_runs().contains(&name) {
        return Err(CliError::UnsupportedLatencyRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidMaxSteps(max_steps.to_string()))?;
    let latency_ticks = latency_ticks
        .parse::<u64>()
        .map_err(|_| CliError::InvalidLatencyTicks(latency_ticks.to_string()))?;

    run_latency(LatencyRunConfig {
        scenario_name: "latency-manual-mining",
        max_steps,
        latency_ticks,
        stop_when_objective_satisfied: true,
    })
    .map_err(|error| match error {
        LatencyRunError::UnsupportedLatencyRun(name) => CliError::UnsupportedLatencyRun(name),
    })
}

pub fn run_cli_risk(name: &str, max_steps: &str) -> Result<RiskRunResult, CliError> {
    if !list_risk_runs().contains(&name) {
        return Err(CliError::UnsupportedRiskRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidRiskMaxSteps(max_steps.to_string()))?;

    run_risk(RiskRunConfig {
        scenario_name: "risk-shift-mining",
        max_steps,
    })
    .map_err(|error| match error {
        RiskRunError::UnsupportedRiskRun(name) => CliError::UnsupportedRiskRun(name),
    })
}

pub fn run_cli_comparative(
    name: &str,
    max_steps: &str,
    latency_ticks: &str,
) -> Result<ComparativeRunResult, CliError> {
    if !list_comparative_runs().contains(&name) {
        return Err(CliError::UnsupportedComparativeRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidComparativeMaxSteps(max_steps.to_string()))?;
    let latency_ticks = latency_ticks
        .parse::<u64>()
        .map_err(|_| CliError::InvalidComparativeLatencyTicks(latency_ticks.to_string()))?;
    let scenario_name = match name {
        "manual-vs-autonomy-risk" => "manual-vs-autonomy-risk",
        "latency-critical-mission" => "latency-critical-mission",
        "multi-risk-mission" => "multi-risk-mission",
        "capability-reassignment-mission" => "capability-reassignment-mission",
        "sequential-recovery-mission" => "sequential-recovery-mission",
        "phase-transition-mission" => "phase-transition-mission",
        "terminal-blocked-mission" => "terminal-blocked-mission",
        "failed-objective-mission" => "failed-objective-mission",
        "timed-degraded-mission" => "timed-degraded-mission",
        other => return Err(CliError::UnsupportedComparativeRun(other.to_string())),
    };

    run_comparative(ComparativeRunConfig {
        name: scenario_name,
        max_steps,
        latency_ticks,
    })
    .map_err(|error| match error {
        ComparativeRunError::UnsupportedComparativeRun(name) => {
            CliError::UnsupportedComparativeRun(name)
        }
    })
}

pub fn run_cli_proposal(name: &str, max_steps: &str) -> Result<ProposalRunResult, CliError> {
    if !list_proposal_runs().contains(&name) {
        return Err(CliError::UnsupportedProposalRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidProposalMaxSteps(max_steps.to_string()))?;

    run_proposal(ProposalRunConfig {
        name: "bounded-proposal-risk",
        max_steps,
    })
    .map_err(|error| match error {
        ProposalRunError::UnsupportedProposalRun(name) => CliError::UnsupportedProposalRun(name),
    })
}

pub fn run_cli_multi_asset(name: &str, max_steps: &str) -> Result<MultiAssetRunResult, CliError> {
    if !list_multi_asset_runs().contains(&name) {
        return Err(CliError::UnsupportedMultiAssetRun(name.to_string()));
    }

    let max_steps = max_steps
        .parse::<u32>()
        .map_err(|_| CliError::InvalidMultiAssetMaxSteps(max_steps.to_string()))?;

    run_multi_asset(MultiAssetRunConfig {
        scenario_name: "multi-worker-mining",
        max_steps,
    })
    .map_err(|error| match error {
        MultiAssetRunError::UnsupportedMultiAssetRun(name) => {
            CliError::UnsupportedMultiAssetRun(name)
        }
    })
}

pub fn build_cli_demo_report(name: &str) -> Result<DemoReport, CliError> {
    if !list_demo_reports().contains(&name) {
        return Err(CliError::UnsupportedDemoReport(name.to_string()));
    }

    build_demo_report(name).map_err(|error| match error {
        DemoReportError::UnsupportedDemoReport(name) => CliError::UnsupportedDemoReport(name),
    })
}

pub fn export_cli_demo_report(name: &str, format: DemoReportFormat) -> Result<String, CliError> {
    let report = build_cli_demo_report(name)?;

    Ok(match format {
        DemoReportFormat::Markdown => export_demo_report_markdown(&report),
        DemoReportFormat::Lines => export_demo_report_lines(&report),
    })
}

pub fn export_cli_artifact(name: &str, format: ArtifactFormat) -> Result<String, CliError> {
    let scenario = CliScenario::parse(name)?;
    let run = run_scenario(scenario).map_err(|error| CliError::ArtifactExportFailed {
        scenario: scenario.name().to_string(),
        reason: error.to_string(),
    })?;
    let artifact = build_causal_artifact(scenario.name(), &run.events, true);

    Ok(match format {
        ArtifactFormat::Text => export_artifact_text(&artifact),
        ArtifactFormat::Lines => export_artifact_lines(&artifact),
    })
}

pub fn export_cli_capsule(name: &str, format: ArtifactFormat) -> Result<String, CliError> {
    let scenario = CliScenario::parse(name)?;
    let capsule = run_capsule_for_scenario(scenario.name()).map_err(|error| {
        CliError::CapsuleExportFailed {
            scenario: scenario.name().to_string(),
            reason: error.to_string(),
        }
    })?;

    Ok(match format {
        ArtifactFormat::Text => export_run_capsule_text(&capsule),
        ArtifactFormat::Lines => export_run_capsule_lines(&capsule),
    })
}

pub fn verify_cli_scenario(name: &str) -> Result<VerificationReport, CliError> {
    let scenario = CliScenario::parse(name)?;
    verify_scenario_evidence(scenario.name()).map_err(|error| match error {
        VerificationError::UnsupportedScenario(name) => CliError::UnsupportedScenario(name),
        VerificationError::ScenarioFailed(reason) => CliError::VerificationFailed {
            scenario: scenario.name().to_string(),
            reason: reason.to_string(),
        },
    })
}

pub fn show_cli_scenario(name: &str) -> Result<&'static ScenarioManifest, CliError> {
    scenario_manifest(name).ok_or_else(|| CliError::UnsupportedScenario(name.to_string()))
}

pub fn show_cli_run(name: &str) -> Result<&'static RunCatalogEntry, CliError> {
    run_catalog_entry(name).ok_or_else(|| CliError::UnsupportedRun(name.to_string()))
}

pub fn validate_cli_scenario_manifest(name: &str) -> Result<ScenarioManifestValidation, CliError> {
    let scenario = CliScenario::parse(name)?;
    validate_scenario_against_manifest(scenario.name()).map_err(|error| match error {
        ScenarioRegistryError::UnsupportedScenario(name) => CliError::UnsupportedScenario(name),
        ScenarioRegistryError::ScenarioFailed(reason) => CliError::ManifestValidationFailed {
            scenario: scenario.name().to_string(),
            reason: reason.to_string(),
        },
        ScenarioRegistryError::VerificationFailed(reason) => CliError::ManifestValidationFailed {
            scenario: scenario.name().to_string(),
            reason: reason.to_string(),
        },
    })
}

pub fn build_cli_operator_report(name: &str) -> Result<OperatorReport, CliError> {
    let scenario = CliScenario::parse(name)?;
    build_operator_report(scenario.name()).map_err(|error| match error {
        OperatorReportError::UnsupportedScenario(name) => CliError::UnsupportedScenario(name),
        OperatorReportError::ScenarioFailed(reason) => CliError::OperatorReportFailed {
            scenario: scenario.name().to_string(),
            reason,
        },
        OperatorReportError::ManifestValidationFailed(reason) => CliError::OperatorReportFailed {
            scenario: scenario.name().to_string(),
            reason: reason.to_string(),
        },
        OperatorReportError::EvidenceVerificationFailed(reason) => CliError::OperatorReportFailed {
            scenario: scenario.name().to_string(),
            reason: reason.to_string(),
        },
    })
}

pub fn export_cli_operator_report(
    name: &str,
    format: OperatorReportFormat,
) -> Result<String, CliError> {
    let report = build_cli_operator_report(name)?;

    Ok(match format {
        OperatorReportFormat::Markdown => export_operator_report_markdown(&report),
        OperatorReportFormat::Lines => export_operator_report_lines(&report),
    })
}

fn run_scenario(scenario: CliScenario) -> Result<ScenarioRun, ScenarioError> {
    match scenario {
        CliScenario::MiningBootstrap => run_mining_bootstrap(),
        CliScenario::WorkerFailure => run_worker_failure_recovery(),
        CliScenario::PolicyGate => run_policy_gate(),
        CliScenario::ScheduledMining => run_scheduled_mining(),
        CliScenario::ProposalAdapter => run_proposal_adapter(),
    }
}

fn summary_from_run(scenario: CliScenario, run: &ScenarioRun) -> CliScenarioSummary {
    let objective = mining_bootstrap_objective();
    CliScenarioSummary {
        scenario_name: scenario.name(),
        replay_verified: true,
        event_count: run.events.len(),
        final_tick: run.final_state.tick,
        objective_satisfied: objective_satisfied(
            &run.final_state,
            &objective,
            MINING_BOOTSTRAP_STORAGE_ID,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_cli_demo_report, build_cli_operator_report, export_cli_artifact, export_cli_capsule,
        export_cli_operator_report, list_scenarios, run_cli, run_cli_scenario, show_cli_run,
        show_cli_scenario, validate_cli_scenario_manifest, verify_cli_scenario, ArtifactFormat,
        CliError, CliScenario, DemoReportFormat, OperatorReportFormat, EXIT_ARTIFACT_FAILED,
        EXIT_CAPSULE_FAILED, EXIT_COMPARATIVE_RUN_FAILED, EXIT_CONTINUOUS_RUN_FAILED,
        EXIT_DEMO_REPORT_FAILED, EXIT_INVALID_USAGE, EXIT_MANIFEST_VALIDATION_FAILED,
        EXIT_MULTI_ASSET_RUN_FAILED, EXIT_OPERATOR_REPORT_FAILED, EXIT_PROPOSAL_RUN_FAILED,
        EXIT_RISK_RUN_FAILED, EXIT_RUN_CATALOG_FAILED, EXIT_SCENARIO_FAILED, EXIT_SUCCESS,
        EXIT_UNSUPPORTED_SCENARIO, EXIT_VERIFICATION_FAILED,
    };

    #[test]
    fn scenario_list_order_is_deterministic() {
        assert_eq!(
            list_scenarios(),
            &[
                "mining-bootstrap",
                "worker-failure",
                "policy-gate",
                "scheduled-mining",
                "proposal-adapter",
            ]
        );
    }

    #[test]
    fn known_scenario_names_parse_successfully() {
        assert_eq!(
            CliScenario::parse("mining-bootstrap"),
            Ok(CliScenario::MiningBootstrap)
        );
        assert_eq!(
            CliScenario::parse("worker-failure"),
            Ok(CliScenario::WorkerFailure)
        );
        assert_eq!(
            CliScenario::parse("policy-gate"),
            Ok(CliScenario::PolicyGate)
        );
        assert_eq!(
            CliScenario::parse("scheduled-mining"),
            Ok(CliScenario::ScheduledMining)
        );
        assert_eq!(
            CliScenario::parse("proposal-adapter"),
            Ok(CliScenario::ProposalAdapter)
        );
    }

    #[test]
    fn unknown_scenario_name_fails_deterministically() {
        assert_eq!(
            CliScenario::parse("unknown"),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
    }

    #[test]
    fn run_scenario_mining_bootstrap_summary_is_deterministic() {
        let summary = run_cli_scenario("mining-bootstrap").expect("scenario should run");

        assert_eq!(summary.scenario_name, "mining-bootstrap");
        assert!(summary.replay_verified);
        assert_eq!(summary.event_count, 12);
        assert_eq!(summary.final_tick.value(), 4);
        assert!(summary.objective_satisfied);
    }

    #[test]
    fn run_scenario_worker_failure_summary_is_deterministic() {
        let summary = run_cli_scenario("worker-failure").expect("scenario should run");

        assert_eq!(summary.scenario_name, "worker-failure");
        assert!(summary.replay_verified);
        assert_eq!(summary.event_count, 20);
        assert_eq!(summary.final_tick.value(), 6);
        assert!(summary.objective_satisfied);
    }

    #[test]
    fn run_scenario_policy_gate_summary_is_deterministic() {
        let summary = run_cli_scenario("policy-gate").expect("scenario should run");

        assert_eq!(summary.scenario_name, "policy-gate");
        assert!(summary.replay_verified);
        assert_eq!(summary.event_count, 11);
        assert_eq!(summary.final_tick.value(), 2);
        assert!(summary.objective_satisfied);
    }

    #[test]
    fn run_scenario_scheduled_mining_summary_is_deterministic() {
        let summary = run_cli_scenario("scheduled-mining").expect("scenario should run");

        assert_eq!(summary.scenario_name, "scheduled-mining");
        assert!(summary.replay_verified);
        assert_eq!(summary.event_count, 14);
        assert_eq!(summary.final_tick.value(), 2);
        assert!(summary.objective_satisfied);
    }

    #[test]
    fn run_scenario_proposal_adapter_summary_is_deterministic() {
        let summary = run_cli_scenario("proposal-adapter").expect("scenario should run");

        assert_eq!(summary.scenario_name, "proposal-adapter");
        assert!(summary.replay_verified);
        assert_eq!(summary.event_count, 19);
        assert_eq!(summary.final_tick.value(), 2);
        assert!(summary.objective_satisfied);
    }

    #[test]
    fn running_same_scenario_twice_through_dispatch_produces_identical_summary() {
        let first = run_cli_scenario("proposal-adapter").expect("scenario should run");
        let second = run_cli_scenario("proposal-adapter").expect("scenario should run");

        assert_eq!(first, second);
    }

    #[test]
    fn list_scenarios_output_is_stable() {
        let output = run_cli(["list-scenarios"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_scenarios:\n- mining-bootstrap\n- worker-failure\n- policy-gate\n- scheduled-mining\n- proposal-adapter\n"
        );
    }

    #[test]
    fn list_continuous_runs_output_is_stable() {
        let output = run_cli(["list-continuous-runs"]).expect("list should succeed");

        assert_eq!(output, "supported_continuous_runs:\n- continuous-mining\n");
    }

    #[test]
    fn list_latency_runs_output_is_stable() {
        let output = run_cli(["list-latency-runs"]).expect("list should succeed");

        assert_eq!(output, "supported_latency_runs:\n- latency-manual-mining\n");
    }

    #[test]
    fn list_risk_runs_output_is_stable() {
        let output = run_cli(["list-risk-runs"]).expect("list should succeed");

        assert_eq!(output, "supported_risk_runs:\n- risk-shift-mining\n");
    }

    #[test]
    fn list_comparative_runs_output_is_stable() {
        let output = run_cli(["list-comparative-runs"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_comparative_runs:\n- manual-vs-autonomy-risk\n- latency-critical-mission\n- multi-risk-mission\n- capability-reassignment-mission\n- sequential-recovery-mission\n- phase-transition-mission\n- terminal-blocked-mission\n- failed-objective-mission\n- timed-degraded-mission\n"
        );
    }

    #[test]
    fn list_proposal_runs_output_is_stable() {
        let output = run_cli(["list-proposal-runs"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_proposal_runs:\n- bounded-proposal-risk\n"
        );
    }

    #[test]
    fn list_demo_reports_output_is_stable() {
        let output = run_cli(["list-demo-reports"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_demo_reports:\n- latency-risk-demo\n- latency-critical-mission-evidence\n"
        );
    }

    #[test]
    fn list_multi_asset_runs_output_is_stable() {
        let output = run_cli(["list-multi-asset-runs"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_multi_asset_runs:\n- multi-worker-mining\n"
        );
    }

    #[test]
    fn list_runs_output_is_stable() {
        let output = run_cli(["list-runs"]).expect("list should succeed");

        assert_eq!(
            output,
            "supported_runs:\n- fixed-scenario mining-bootstrap\n- fixed-scenario worker-failure\n- fixed-scenario policy-gate\n- fixed-scenario scheduled-mining\n- fixed-scenario proposal-adapter\n- continuous continuous-mining\n- latency latency-manual-mining\n- risk risk-shift-mining\n- comparative manual-vs-autonomy-risk\n- comparative latency-critical-mission\n- comparative multi-risk-mission\n- comparative capability-reassignment-mission\n- comparative sequential-recovery-mission\n- comparative phase-transition-mission\n- comparative terminal-blocked-mission\n- comparative failed-objective-mission\n- comparative timed-degraded-mission\n- proposal bounded-proposal-risk\n- multi-asset multi-worker-mining\n- demo-report latency-risk-demo\n- demo-report latency-critical-mission-evidence\n"
        );
    }

    #[test]
    fn run_continuous_output_is_deterministic() {
        let first = run_cli(["run-continuous", "continuous-mining", "10"])
            .expect("continuous run should succeed");
        let second = run_cli(["run-continuous", "continuous-mining", "10"])
            .expect("continuous run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("continuous_run: continuous-mining\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("steps_attempted: 10\n"));
        assert!(first.contains("steps_completed: 6\n"));
        assert!(first.contains("stop_reason: objective_satisfied\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("objective_satisfied: true\n"));
        assert!(first.contains("events: 38\n"));
        assert!(first.contains("final_tick: 6\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn unsupported_continuous_run_fails_deterministically() {
        assert_eq!(
            run_cli(["run-continuous", "missing", "10"]),
            Err(CliError::UnsupportedContinuousRun("missing".to_string()))
        );
    }

    #[test]
    fn invalid_max_steps_fails_deterministically() {
        assert_eq!(
            run_cli(["run-continuous", "continuous-mining", "ten"]),
            Err(CliError::InvalidMaxSteps("ten".to_string()))
        );
    }

    #[test]
    fn run_latency_output_is_deterministic() {
        let first = run_cli(["run-latency", "latency-manual-mining", "10", "3"])
            .expect("latency run should succeed");
        let second = run_cli(["run-latency", "latency-manual-mining", "10", "3"])
            .expect("latency run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("latency_run: latency-manual-mining\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("max_steps: 10\n"));
        assert!(first.contains("latency_ticks: 3\n"));
        assert!(first.contains("commands_submitted: 6\n"));
        assert!(first.contains("commands_applied: 6\n"));
        assert!(first.contains("commands_pending: 0\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("objective_satisfied: true\n"));
        assert!(first.contains("events: 40\n"));
        assert!(first.contains("final_tick: 9\n"));
        assert!(first.contains("stop_reason: objective_satisfied\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn unsupported_latency_run_fails_deterministically() {
        assert_eq!(
            run_cli(["run-latency", "missing", "10", "3"]),
            Err(CliError::UnsupportedLatencyRun("missing".to_string()))
        );
    }

    #[test]
    fn invalid_latency_ticks_fails_deterministically() {
        assert_eq!(
            run_cli(["run-latency", "latency-manual-mining", "10", "three"]),
            Err(CliError::InvalidLatencyTicks("three".to_string()))
        );
    }

    #[test]
    fn run_risk_output_is_deterministic() {
        let first =
            run_cli(["run-risk", "risk-shift-mining", "10"]).expect("risk run should succeed");
        let second =
            run_cli(["run-risk", "risk-shift-mining", "10"]).expect("risk run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("risk_run: risk-shift-mining\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("max_steps: 10\n"));
        assert!(first.contains("telemetry_updates: 0\n"));
        assert!(first.contains("risk_assessments: 3\n"));
        assert!(first.contains("risk_blocks: 1\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("objective_satisfied: false\n"));
        assert!(first.contains("events: 11\n"));
        assert!(first.contains("final_tick: 2\n"));
        assert!(first.contains("stop_reason: risk_blocked\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn unsupported_risk_run_fails_deterministically() {
        assert_eq!(
            run_cli(["run-risk", "missing", "10"]),
            Err(CliError::UnsupportedRiskRun("missing".to_string()))
        );
    }

    #[test]
    fn invalid_risk_max_steps_fails_deterministically() {
        assert_eq!(
            run_cli(["run-risk", "risk-shift-mining", "ten"]),
            Err(CliError::InvalidRiskMaxSteps("ten".to_string()))
        );
    }

    #[test]
    fn run_comparative_output_is_deterministic() {
        let first = run_cli(["run-comparative", "manual-vs-autonomy-risk", "10", "3"])
            .expect("comparative run should succeed");
        let second = run_cli(["run-comparative", "manual-vs-autonomy-risk", "10", "3"])
            .expect("comparative run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("comparative_run: manual-vs-autonomy-risk\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("max_steps: 10\n"));
        assert!(first.contains("latency_ticks: 3\n"));
        assert!(first.contains("outcome: autonomy_avoided_risk\n"));
        assert!(first.contains("comparison: delayed_manual_control_vs_local_bounded_autonomy\n"));
        assert!(first.contains("execution_authority: kernel\n"));
        assert!(first.contains("manual_control_mode: manual_delayed\n"));
        assert!(first.contains("manual_control_boundary: delayed_operator_commands\n"));
        assert!(first.contains("manual_replay_verified: true\n"));
        assert!(first.contains("manual_objective_satisfied: false\n"));
        assert!(first.contains("manual_risk_blocks: 1\n"));
        assert!(first.contains("manual_commands_submitted: 2\n"));
        assert!(first.contains("manual_commands_applied: 1\n"));
        assert!(first.contains("manual_stop_reason: risk_blocked\n"));
        assert!(first.contains("manual_capsule_fingerprint: fp:"));
        assert!(first.contains("autonomy_control_mode: local_autonomy\n"));
        assert!(first.contains("autonomy_control_boundary: local_bounded_autonomy\n"));
        assert!(first.contains("autonomy_replay_verified: true\n"));
        assert!(first.contains("autonomy_objective_satisfied: false\n"));
        assert!(first.contains("autonomy_risk_blocks: 0\n"));
        assert!(first.contains("autonomy_commands_submitted: 0\n"));
        assert!(first.contains("autonomy_commands_applied: 0\n"));
        assert!(first.contains("autonomy_stop_reason: local_autonomy_avoided_risk\n"));
        assert!(first.contains("autonomy_capsule_fingerprint: fp:"));
    }

    #[test]
    fn latency_critical_comparative_output_is_deterministic() {
        let first = run_cli(["run-comparative", "latency-critical-mission", "10", "3"])
            .expect("comparative run should succeed");
        let second = run_cli(["run-comparative", "latency-critical-mission", "10", "3"])
            .expect("comparative run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("comparative_run: latency-critical-mission\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("outcome: autonomy_avoided_risk\n"));
        assert!(first.contains("manual_risk_blocks: 1\n"));
        assert!(first.contains("manual_commands_applied: 0\n"));
        assert!(first.contains("autonomy_objective_satisfied: true\n"));
        assert!(first.contains("autonomy_capsule_fingerprint: fp:"));
    }

    #[test]
    fn multi_risk_comparative_output_is_deterministic() {
        let first = run_cli(["run-comparative", "multi-risk-mission", "14", "3"])
            .expect("comparative run should succeed");
        let second = run_cli(["run-comparative", "multi-risk-mission", "14", "3"])
            .expect("comparative run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("comparative_run: multi-risk-mission\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("outcome: autonomy_avoided_risk\n"));
        assert!(first.contains("manual_risk_blocks: 1\n"));
        assert!(first.contains("autonomy_objective_satisfied: true\n"));
        assert!(first.contains("autonomy_capsule_fingerprint: fp:46853f8a047edb8e\n"));
    }

    #[test]
    fn mission_pack_comparative_outputs_are_deterministic() {
        for name in [
            "capability-reassignment-mission",
            "sequential-recovery-mission",
            "phase-transition-mission",
        ] {
            let first = run_cli(["run-comparative", name, "10", "3"]).expect("run should succeed");
            let second = run_cli(["run-comparative", name, "10", "3"]).expect("run should succeed");

            assert_eq!(first, second);
            assert!(first.contains(&format!("comparative_run: {name}\n")));
            assert!(first.contains("status: passed\n"));
            assert!(first.contains("autonomy_objective_satisfied: true\n"));
            assert!(first.contains("autonomy_replay_verified: true\n"));
        }
    }

    #[test]
    fn negative_mission_comparative_outputs_are_deterministic() {
        for (name, stop_reason) in [
            ("terminal-blocked-mission", "terminal_blocked"),
            ("failed-objective-mission", "failed_objective"),
            ("timed-degraded-mission", "timed_out"),
        ] {
            let first = run_cli(["run-comparative", name, "10", "3"]).expect("run should succeed");
            let second = run_cli(["run-comparative", name, "10", "3"]).expect("run should succeed");

            assert_eq!(first, second);
            assert!(first.contains(&format!("comparative_run: {name}\n")));
            assert!(first.contains("status: passed\n"));
            assert!(first.contains("autonomy_objective_satisfied: false\n"));
            assert!(first.contains("autonomy_replay_verified: true\n"));
            assert!(first.contains(&format!("autonomy_stop_reason: {stop_reason}\n")));
        }
    }

    #[test]
    fn unsupported_comparative_run_fails_deterministically() {
        assert_eq!(
            run_cli(["run-comparative", "missing", "10", "3"]),
            Err(CliError::UnsupportedComparativeRun("missing".to_string()))
        );
    }

    #[test]
    fn invalid_comparative_args_fail_deterministically() {
        assert_eq!(
            run_cli(["run-comparative", "manual-vs-autonomy-risk", "ten", "3"]),
            Err(CliError::InvalidComparativeMaxSteps("ten".to_string()))
        );
        assert_eq!(
            run_cli(["run-comparative", "manual-vs-autonomy-risk", "10", "three"]),
            Err(CliError::InvalidComparativeLatencyTicks(
                "three".to_string()
            ))
        );
    }

    #[test]
    fn run_proposal_output_is_deterministic() {
        let first = run_cli(["run-proposal", "bounded-proposal-risk", "10"])
            .expect("proposal run should succeed");
        let second = run_cli(["run-proposal", "bounded-proposal-risk", "10"])
            .expect("proposal run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("proposal_run: bounded-proposal-risk\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("max_steps: 10\n"));
        assert!(first.contains("proposal_boundary: advisory_only\n"));
        assert!(first.contains("execution_authority: kernel\n"));
        assert!(first.contains("proposals_suggested: 3\n"));
        assert!(first.contains("proposals_accepted: 3\n"));
        assert!(first.contains("proposals_rejected: 0\n"));
        assert!(first.contains("risk_blocks: 0\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("objective_satisfied: false\n"));
        assert!(first.contains("events: 20\n"));
        assert!(first.contains("final_tick: 2\n"));
        assert!(first.contains("stop_reason: proposal_avoided_risk\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn unsupported_proposal_run_fails_deterministically() {
        assert_eq!(
            run_cli(["run-proposal", "missing", "10"]),
            Err(CliError::UnsupportedProposalRun("missing".to_string()))
        );
    }

    #[test]
    fn invalid_proposal_max_steps_fails_deterministically() {
        assert_eq!(
            run_cli(["run-proposal", "bounded-proposal-risk", "ten"]),
            Err(CliError::InvalidProposalMaxSteps("ten".to_string()))
        );
    }

    #[test]
    fn run_multi_asset_output_is_deterministic() {
        let first = run_cli(["run-multi-asset", "multi-worker-mining", "10"])
            .expect("multi-asset run should succeed");
        let second = run_cli(["run-multi-asset", "multi-worker-mining", "10"])
            .expect("multi-asset run should succeed");

        assert_eq!(first, second);
        assert!(first.contains("multi_asset_run: multi-worker-mining\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("max_steps: 10\n"));
        assert!(first.contains("workers: 2\n"));
        assert!(first.contains("resource_nodes: 2\n"));
        assert!(first.contains("storages: 1\n"));
        assert!(first.contains("events: 19\n"));
        assert!(first.contains("final_tick: 4\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("objective_satisfied: true\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn unsupported_multi_asset_inputs_fail_deterministically() {
        assert_eq!(
            run_cli(["run-multi-asset", "missing", "10"]),
            Err(CliError::UnsupportedMultiAssetRun("missing".to_string()))
        );
        assert_eq!(
            run_cli(["run-multi-asset", "multi-worker-mining", "ten"]),
            Err(CliError::InvalidMultiAssetMaxSteps("ten".to_string()))
        );
    }

    #[test]
    fn demo_report_markdown_output_is_deterministic() {
        let first = run_cli(["demo-report", "latency-risk-demo", "markdown"])
            .expect("demo report should render");
        let second = run_cli(["demo-report", "latency-risk-demo", "markdown"])
            .expect("demo report should render");

        assert_eq!(first, second);
        assert!(first.contains("# Demo Report: Latency Risk Demo"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("outcome: autonomy_avoided_risk\n"));
        assert!(first.contains("execution_authority: kernel\n"));
        assert!(first.contains("proposal_boundary: advisory_only\n"));
        assert!(first.contains(
            "| manual_delayed | delayed_operator_commands | true | 1 | 2 | risk_blocked | fp:"
        ));
        assert!(
            first.contains(
                "| local_autonomy | local_bounded_autonomy | true | 0 | 0 | local_autonomy_avoided_risk | fp:"
            )
        );
        assert!(first.contains("proposals_suggested: 3\n"));
        assert!(first.contains("stop_reason: proposal_avoided_risk\n"));
    }

    #[test]
    fn demo_report_lines_output_is_deterministic() {
        let first = run_cli(["demo-report", "latency-risk-demo", "lines"])
            .expect("demo report should render");
        let second = run_cli(["demo-report", "latency-risk-demo", "lines"])
            .expect("demo report should render");

        assert_eq!(first, second);
        assert!(first.contains("demo|name|latency-risk-demo\n"));
        assert!(first.contains("demo|status|passed\n"));
        assert!(first.contains("demo|execution_authority|kernel\n"));
        assert!(first.contains("demo|proposal_boundary|advisory_only\n"));
        assert!(first.contains("manual|delayed_commands|2\n"));
        assert!(first.contains("manual|control_boundary|delayed_operator_commands\n"));
        assert!(first.contains("manual|risk_blocks|1\n"));
        assert!(first.contains("autonomy|delayed_commands|0\n"));
        assert!(first.contains("autonomy|control_boundary|local_bounded_autonomy\n"));
        assert!(first.contains("autonomy|risk_blocks|0\n"));
        assert!(first.contains("proposal|proposals_suggested|3\n"));
        assert!(first.contains("proposal|boundary|advisory_only\n"));
        assert!(first.contains("proposal|replay_verified|true\n"));
    }

    #[test]
    fn latency_critical_mission_evidence_markdown_output_is_deterministic() {
        let first = run_cli([
            "demo-report",
            "latency-critical-mission-evidence",
            "markdown",
        ])
        .expect("evidence bundle should render");
        let second = run_cli([
            "demo-report",
            "latency-critical-mission-evidence",
            "markdown",
        ])
        .expect("evidence bundle should render");

        assert_eq!(first, second);
        assert!(first.contains("# Evidence Bundle: Latency Critical Mission Evidence"));
        assert!(first.contains("bundle_kind: evidence_bundle\n"));
        assert!(first.contains("run_name: latency-critical-mission\n"));
        assert!(first.contains("replay_verified: true\n"));
        assert!(first.contains("manual_mission_outcome: failed_objective\n"));
        assert!(first.contains("autonomy_mission_outcome: complete_degraded\n"));
        assert!(first.contains(
            "objective_comparison: manual_failed_objective_autonomy_satisfied_objective\n"
        ));
        assert!(first.contains("interrupted_unsafe_work: true\n"));
        assert!(first.contains("reassigned_safe_work: true\n"));
    }

    #[test]
    fn latency_critical_mission_evidence_lines_output_is_deterministic() {
        let first = run_cli(["demo-report", "latency-critical-mission-evidence", "lines"])
            .expect("evidence bundle should render");
        let second = run_cli(["demo-report", "latency-critical-mission-evidence", "lines"])
            .expect("evidence bundle should render");

        assert_eq!(first, second);
        assert!(first.contains("bundle|name|latency-critical-mission-evidence\n"));
        assert!(first.contains("bundle|run_name|latency-critical-mission\n"));
        assert!(first.contains("bundle|manual_mission_outcome|failed_objective\n"));
        assert!(first.contains("bundle|autonomy_mission_outcome|complete_degraded\n"));
        assert!(first.contains("manual|stop_reason|risk_blocked\n"));
        assert!(first.contains("autonomy|stop_reason|objective_satisfied\n"));
        assert!(first.contains("mitigation|objective_satisfied_after_mitigation|true\n"));
    }

    #[test]
    fn run_scenario_output_is_stable() {
        let output = run_cli(["run-scenario", "scheduled-mining"]).expect("scenario should run");

        assert_eq!(
            output,
            "scenario: scheduled-mining\nstatus: ok\nreplay_verified: true\nevents: 14\nfinal_tick: 2\nobjective_satisfied: true\n"
        );
    }

    #[test]
    fn export_artifact_scheduled_mining_text_is_deterministic() {
        let first = export_cli_artifact("scheduled-mining", ArtifactFormat::Text)
            .expect("artifact should export");
        let second = export_cli_artifact("scheduled-mining", ArtifactFormat::Text)
            .expect("artifact should export");

        assert_eq!(first, second);
        assert!(first.contains("Scenario: scheduled-mining"));
        assert!(first.contains("# Causal Graph"));
    }

    #[test]
    fn export_artifact_scheduled_mining_lines_is_deterministic() {
        let first = export_cli_artifact("scheduled-mining", ArtifactFormat::Lines)
            .expect("artifact should export");
        let second = export_cli_artifact("scheduled-mining", ArtifactFormat::Lines)
            .expect("artifact should export");

        assert_eq!(first, second);
        assert!(first.contains("artifact|scenario|scheduled-mining\n"));
        assert!(first.contains("node|"));
    }

    #[test]
    fn export_artifact_proposal_adapter_text_is_deterministic() {
        let first = export_cli_artifact("proposal-adapter", ArtifactFormat::Text)
            .expect("artifact should export");
        let second = export_cli_artifact("proposal-adapter", ArtifactFormat::Text)
            .expect("artifact should export");

        assert_eq!(first, second);
        assert!(first.contains("Scenario: proposal-adapter"));
        assert!(first.contains("ProposalRejected"));
        assert!(first.contains("ProposalAccepted"));
    }

    #[test]
    fn export_capsule_scheduled_mining_lines_is_deterministic() {
        let first = export_cli_capsule("scheduled-mining", ArtifactFormat::Lines)
            .expect("capsule should export");
        let second = export_cli_capsule("scheduled-mining", ArtifactFormat::Lines)
            .expect("capsule should export");

        assert_eq!(first, second);
        assert!(first.contains("capsule|scenario|scheduled-mining\n"));
        assert!(first.contains("capsule|replay_verified|true\n"));
        assert!(first.contains("fingerprint|capsule|fp:"));
        assert!(first.contains("causal_artifact_begin\n"));
    }

    #[test]
    fn export_capsule_proposal_adapter_text_is_deterministic() {
        let first = export_cli_capsule("proposal-adapter", ArtifactFormat::Text)
            .expect("capsule should export");
        let second = export_cli_capsule("proposal-adapter", ArtifactFormat::Text)
            .expect("capsule should export");

        assert_eq!(first, second);
        assert!(first.contains("# Run Capsule"));
        assert!(first.contains("scenario: proposal-adapter"));
        assert!(first.contains("fingerprints:\n"));
        assert!(first.contains("proposal_rejected_count: 1"));
    }

    #[test]
    fn run_cli_export_capsule_output_is_stable() {
        let output = run_cli(["export-capsule", "scheduled-mining", "lines"])
            .expect("capsule should export");

        assert!(output.starts_with("capsule|scenario|scheduled-mining\n"));
        assert!(output.contains("events|event_count|14\n"));
        assert!(output.contains("fingerprint|capsule|fp:"));
        assert!(output.contains("artifact|scenario|scheduled-mining\n"));
    }

    #[test]
    fn cli_capsule_fingerprint_is_deterministic_across_repeated_runs() {
        let first = run_cli(["export-capsule", "scheduled-mining", "lines"])
            .expect("capsule should export");
        let second = run_cli(["export-capsule", "scheduled-mining", "lines"])
            .expect("capsule should export");

        assert_eq!(
            capsule_fingerprint_line(&first),
            capsule_fingerprint_line(&second)
        );
    }

    #[test]
    fn verify_scenario_scheduled_mining_succeeds_deterministically() {
        let first =
            run_cli(["verify-scenario", "scheduled-mining"]).expect("verification should succeed");
        let second =
            run_cli(["verify-scenario", "scheduled-mining"]).expect("verification should succeed");

        assert_eq!(first, second);
        assert!(first.contains("scenario: scheduled-mining\n"));
        assert!(first.contains("verification: passed\n"));
        assert!(first.contains("checks: 11\n"));
        assert!(first.contains("failures: 0\n"));
        assert!(first.contains("capsule_fingerprint: fp:"));
    }

    #[test]
    fn verify_scenario_proposal_adapter_succeeds_deterministically() {
        let output =
            run_cli(["verify-scenario", "proposal-adapter"]).expect("verification should succeed");

        assert!(output.contains("scenario: proposal-adapter\n"));
        assert!(output.contains("verification: passed\n"));
        assert!(output.contains("check: ReplayVerified passed\n"));
    }

    #[test]
    fn verify_cli_scenario_returns_structured_report() {
        let report = verify_cli_scenario("scheduled-mining").expect("verification should succeed");

        assert_eq!(report.scenario_name, "scheduled-mining");
        assert!(report.replay_verified);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn show_scenario_scheduled_mining_is_deterministic() {
        let first = run_cli(["show-scenario", "scheduled-mining"])
            .expect("scenario manifest should render");
        let second = run_cli(["show-scenario", "scheduled-mining"])
            .expect("scenario manifest should render");

        assert_eq!(first, second);
        assert!(first.contains("scenario: scheduled-mining\n"));
        assert!(first.contains("title: Scheduled Mining\n"));
        assert!(first.contains("category: scheduler\n"));
        assert!(first.contains("expected_events: 14\n"));
        assert!(first.contains("expected_capsule_fingerprint: fp:2561cf6285eb36bc\n"));
        assert!(first.contains("- verify-scenario\n"));
    }

    #[test]
    fn show_run_latency_risk_demo_is_deterministic() {
        let first = run_cli(["show-run", "latency-risk-demo"]).expect("run catalog should render");
        let second = run_cli(["show-run", "latency-risk-demo"]).expect("run catalog should render");

        assert_eq!(first, second);
        assert!(first.contains("run: latency-risk-demo\n"));
        assert!(first.contains("kind: demo-report\n"));
        assert!(first.contains("purpose: Side-by-side latency/risk demonstration report.\n"));
        assert!(first.contains(
            "primary_command: cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown\n"
        ));
    }

    #[test]
    fn show_run_latency_critical_mission_evidence_is_deterministic() {
        let first = run_cli(["show-run", "latency-critical-mission-evidence"])
            .expect("run catalog should render");
        let second = run_cli(["show-run", "latency-critical-mission-evidence"])
            .expect("run catalog should render");

        assert_eq!(first, second);
        assert!(first.contains("run: latency-critical-mission-evidence\n"));
        assert!(first.contains("kind: demo-report\n"));
        assert!(first.contains(
            "purpose: Deterministic evidence bundle for the latency-critical mission comparison.\n"
        ));
    }

    #[test]
    fn validate_scenario_manifest_scheduled_mining_passes_deterministically() {
        let first = run_cli(["validate-scenario-manifest", "scheduled-mining"])
            .expect("manifest validation should pass");
        let second = run_cli(["validate-scenario-manifest", "scheduled-mining"])
            .expect("manifest validation should pass");

        assert_eq!(first, second);
        assert!(first.contains("scenario: scheduled-mining\n"));
        assert!(first.contains("manifest_validation: passed\n"));
        assert!(first.contains("checks: 7\n"));
        assert!(first.contains("failures: 0\n"));
    }

    #[test]
    fn show_cli_scenario_returns_manifest() {
        let manifest = show_cli_scenario("policy-gate").expect("manifest should exist");

        assert_eq!(manifest.title, "Policy Gate");
        assert_eq!(manifest.expected.event_count, 11);
    }

    #[test]
    fn show_cli_run_returns_catalog_entry() {
        let entry = show_cli_run("continuous-mining").expect("entry should exist");

        assert_eq!(entry.name, "continuous-mining");
        assert_eq!(entry.kind.label(), "continuous");
    }

    #[test]
    fn validate_cli_scenario_manifest_returns_structured_result() {
        let validation =
            validate_cli_scenario_manifest("scheduled-mining").expect("validation should run");

        assert_eq!(validation.scenario_name, "scheduled-mining");
        assert!(validation.passed);
        assert!(validation.failures.is_empty());
    }

    #[test]
    fn operator_report_scheduled_mining_markdown_is_deterministic() {
        let first = run_cli(["operator-report", "scheduled-mining", "markdown"])
            .expect("operator report should render");
        let second = run_cli(["operator-report", "scheduled-mining", "markdown"])
            .expect("operator report should render");

        assert_eq!(first, second);
        assert!(first.starts_with("# Operator Report: Scheduled Mining\n"));
        assert!(first.contains("scenario: scheduled-mining\n"));
        assert!(first.contains("status: passed\n"));
        assert!(first.contains("capsule_fingerprint: fp:2561cf6285eb36bc\n"));
        assert!(first.contains("## Notable Events\n"));
    }

    #[test]
    fn operator_report_proposal_adapter_markdown_is_deterministic() {
        let first = run_cli(["operator-report", "proposal-adapter", "markdown"])
            .expect("operator report should render");
        let second = run_cli(["operator-report", "proposal-adapter", "markdown"])
            .expect("operator report should render");

        assert_eq!(first, second);
        assert!(first.contains("# Operator Report: Proposal Adapter\n"));
        assert!(first.contains("ProposalRejected"));
        assert!(first.contains("ProposalAccepted"));
    }

    #[test]
    fn operator_report_default_format_is_markdown() {
        let default_output = run_cli(["operator-report", "scheduled-mining"])
            .expect("operator report should render");
        let explicit_output = run_cli(["operator-report", "scheduled-mining", "markdown"])
            .expect("operator report should render");

        assert_eq!(default_output, explicit_output);
    }

    #[test]
    fn operator_report_lines_are_deterministic() {
        let first = export_cli_operator_report("scheduled-mining", OperatorReportFormat::Lines)
            .expect("operator report should render");
        let second = export_cli_operator_report("scheduled-mining", OperatorReportFormat::Lines)
            .expect("operator report should render");

        assert_eq!(first, second);
        assert!(first.contains("operator_report|scenario|scheduled-mining\n"));
        assert!(first.contains("operator_report|status|passed\n"));
        assert!(first.contains("notable|"));
    }

    #[test]
    fn build_cli_operator_report_returns_structured_report() {
        let report =
            build_cli_operator_report("policy-gate").expect("operator report should build");

        assert_eq!(report.scenario_name, "policy-gate");
        assert!(report.manifest_validation_passed);
        assert!(report.evidence_verification_passed);
        assert!(report
            .notable_events
            .iter()
            .any(|event| event.description.contains("PolicyRejected")));
    }

    #[test]
    fn unsupported_operator_report_inputs_fail_deterministically() {
        assert_eq!(
            run_cli(["operator-report", "unknown", "markdown"]),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
        assert_eq!(
            OperatorReportFormat::parse("html"),
            Err(CliError::UnsupportedOperatorReportFormat(
                "html".to_string()
            ))
        );
        assert_eq!(
            run_cli(["operator-report", "scheduled-mining", "html"]),
            Err(CliError::UnsupportedOperatorReportFormat(
                "html".to_string()
            ))
        );
    }

    #[test]
    fn unsupported_demo_report_inputs_fail_deterministically() {
        assert_eq!(
            build_cli_demo_report("unknown"),
            Err(CliError::UnsupportedDemoReport("unknown".to_string()))
        );
        assert_eq!(
            DemoReportFormat::parse("html"),
            Err(CliError::UnsupportedDemoReportFormat("html".to_string()))
        );
        assert_eq!(
            run_cli(["demo-report", "latency-risk-demo", "html"]),
            Err(CliError::UnsupportedDemoReportFormat("html".to_string()))
        );
    }

    #[test]
    fn unsupported_artifact_format_fails_with_stable_error() {
        assert_eq!(
            ArtifactFormat::parse("json"),
            Err(CliError::UnsupportedArtifactFormat("json".to_string()))
        );
    }

    #[test]
    fn unsupported_capsule_inputs_fail_deterministically() {
        assert_eq!(
            export_cli_capsule("unknown", ArtifactFormat::Lines),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
        assert_eq!(
            run_cli(["export-capsule", "scheduled-mining", "json"]),
            Err(CliError::UnsupportedArtifactFormat("json".to_string()))
        );
    }

    #[test]
    fn unsupported_verification_scenario_fails_deterministically() {
        assert_eq!(
            run_cli(["verify-scenario", "unknown"]),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
    }

    #[test]
    fn unsupported_show_scenario_fails_deterministically() {
        assert_eq!(
            run_cli(["show-scenario", "unknown"]),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
    }

    #[test]
    fn unsupported_show_run_fails_deterministically() {
        assert_eq!(
            run_cli(["show-run", "unknown"]),
            Err(CliError::UnsupportedRun("unknown".to_string()))
        );
    }

    #[test]
    fn unsupported_validate_scenario_manifest_fails_deterministically() {
        assert_eq!(
            run_cli(["validate-scenario-manifest", "unknown"]),
            Err(CliError::UnsupportedScenario("unknown".to_string()))
        );
    }

    #[test]
    fn invalid_usage_returns_invalid_usage_error() {
        assert!(matches!(run_cli([]), Err(CliError::InvalidUsage(_))));
        assert!(matches!(
            run_cli(["run-scenario"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["verify-scenario"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["show-scenario"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["show-run"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["validate-scenario-manifest"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["operator-report"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["run-continuous", "continuous-mining"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["run-risk", "risk-shift-mining"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["run-comparative", "manual-vs-autonomy-risk", "10"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["run-proposal", "bounded-proposal-risk"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["run-multi-asset", "multi-worker-mining"]),
            Err(CliError::InvalidUsage(_))
        ));
        assert!(matches!(
            run_cli(["demo-report", "latency-risk-demo"]),
            Err(CliError::InvalidUsage(_))
        ));
    }

    #[test]
    fn cli_output_does_not_include_absolute_project_paths() {
        let output = run_cli(["run-scenario", "proposal-adapter"]).expect("scenario should run");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
    }

    #[test]
    fn cli_output_does_not_include_wall_clock_timestamps() {
        let output = run_cli(["run-scenario", "scheduled-mining"]).expect("scenario should run");

        assert!(!output.contains("2026-"));
        assert!(!output.contains("T00:"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn capsule_output_does_not_include_absolute_paths_or_timestamps() {
        let output =
            run_cli(["export-capsule", "proposal-adapter", "text"]).expect("capsule should export");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn verification_output_does_not_include_absolute_paths_or_timestamps() {
        let output =
            run_cli(["verify-scenario", "scheduled-mining"]).expect("verification should succeed");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn manifest_output_does_not_include_absolute_paths_or_timestamps() {
        for output in [
            run_cli(["show-scenario", "proposal-adapter"]).expect("manifest should render"),
            run_cli(["validate-scenario-manifest", "scheduled-mining"])
                .expect("manifest validation should render"),
            run_cli(["show-run", "latency-risk-demo"]).expect("run catalog should render"),
            run_cli(["show-run", "latency-critical-mission-evidence"])
                .expect("run catalog should render"),
        ] {
            assert!(!output.contains("/home/"));
            assert!(!output.contains("Projects/piestyx"));
            assert!(!output.contains("2026-"));
            assert!(!output.contains("UTC"));
        }
    }

    #[test]
    fn operator_report_output_does_not_include_absolute_paths_or_timestamps() {
        let output = run_cli(["operator-report", "proposal-adapter", "markdown"])
            .expect("operator report should render");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn continuous_run_output_does_not_include_absolute_paths_or_timestamps() {
        let output = run_cli(["run-continuous", "continuous-mining", "10"])
            .expect("continuous run should render");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn comparative_run_output_does_not_include_absolute_paths_or_timestamps() {
        let output = run_cli(["run-comparative", "manual-vs-autonomy-risk", "10", "3"])
            .expect("comparative run should render");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn proposal_run_output_does_not_include_absolute_paths_or_timestamps() {
        let output = run_cli(["run-proposal", "bounded-proposal-risk", "10"])
            .expect("proposal run should render");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    #[test]
    fn demo_report_output_does_not_include_absolute_paths_or_timestamps() {
        for output in [
            run_cli(["demo-report", "latency-risk-demo", "markdown"])
                .expect("demo report should render"),
            run_cli(["demo-report", "latency-risk-demo", "lines"])
                .expect("demo report should render"),
            run_cli([
                "demo-report",
                "latency-critical-mission-evidence",
                "markdown",
            ])
            .expect("demo report should render"),
            run_cli(["demo-report", "latency-critical-mission-evidence", "lines"])
                .expect("demo report should render"),
        ] {
            assert!(!output.contains("/home/"));
            assert!(!output.contains("Projects/piestyx"));
            assert!(!output.contains("2026-"));
            assert!(!output.contains("UTC"));
        }
    }

    #[test]
    fn multi_asset_run_output_does_not_include_absolute_paths_or_timestamps() {
        let output = run_cli(["run-multi-asset", "multi-worker-mining", "10"])
            .expect("multi-asset run should render");

        assert!(!output.contains("/home/"));
        assert!(!output.contains("Projects/piestyx"));
        assert!(!output.contains("2026-"));
        assert!(!output.contains("UTC"));
    }

    fn capsule_fingerprint_line(output: &str) -> &str {
        output
            .lines()
            .find(|line| line.starts_with("fingerprint|capsule|"))
            .expect("capsule fingerprint line should be present")
    }

    #[test]
    fn exit_codes_are_stable() {
        assert_eq!(EXIT_SUCCESS, 0);
        assert_eq!(
            CliError::InvalidUsage("bad").exit_code(),
            EXIT_INVALID_USAGE
        );
        assert_eq!(
            CliError::UnsupportedScenario("bad".to_string()).exit_code(),
            EXIT_UNSUPPORTED_SCENARIO
        );
        assert_eq!(
            CliError::ScenarioFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_SCENARIO_FAILED
        );
        assert_eq!(
            CliError::ArtifactExportFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_ARTIFACT_FAILED
        );
        assert_eq!(
            CliError::CapsuleExportFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_CAPSULE_FAILED
        );
        assert_eq!(
            CliError::VerificationFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_VERIFICATION_FAILED
        );
        assert_eq!(
            CliError::ManifestValidationFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_MANIFEST_VALIDATION_FAILED
        );
        assert_eq!(
            CliError::UnsupportedOperatorReportFormat("bad".to_string()).exit_code(),
            EXIT_OPERATOR_REPORT_FAILED
        );
        assert_eq!(
            CliError::OperatorReportFailed {
                scenario: "s".to_string(),
                reason: "r".to_string(),
            }
            .exit_code(),
            EXIT_OPERATOR_REPORT_FAILED
        );
        assert_eq!(
            CliError::UnsupportedContinuousRun("bad".to_string()).exit_code(),
            EXIT_CONTINUOUS_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidMaxSteps("bad".to_string()).exit_code(),
            EXIT_CONTINUOUS_RUN_FAILED
        );
        assert_eq!(
            CliError::UnsupportedRiskRun("bad".to_string()).exit_code(),
            EXIT_RISK_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidRiskMaxSteps("bad".to_string()).exit_code(),
            EXIT_RISK_RUN_FAILED
        );
        assert_eq!(
            CliError::UnsupportedComparativeRun("bad".to_string()).exit_code(),
            EXIT_COMPARATIVE_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidComparativeMaxSteps("bad".to_string()).exit_code(),
            EXIT_COMPARATIVE_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidComparativeLatencyTicks("bad".to_string()).exit_code(),
            EXIT_COMPARATIVE_RUN_FAILED
        );
        assert_eq!(
            CliError::UnsupportedProposalRun("bad".to_string()).exit_code(),
            EXIT_PROPOSAL_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidProposalMaxSteps("bad".to_string()).exit_code(),
            EXIT_PROPOSAL_RUN_FAILED
        );
        assert_eq!(
            CliError::UnsupportedDemoReport("bad".to_string()).exit_code(),
            EXIT_DEMO_REPORT_FAILED
        );
        assert_eq!(
            CliError::UnsupportedDemoReportFormat("bad".to_string()).exit_code(),
            EXIT_DEMO_REPORT_FAILED
        );
        assert_eq!(
            CliError::UnsupportedRun("bad".to_string()).exit_code(),
            EXIT_RUN_CATALOG_FAILED
        );
        assert_eq!(
            CliError::UnsupportedMultiAssetRun("bad".to_string()).exit_code(),
            EXIT_MULTI_ASSET_RUN_FAILED
        );
        assert_eq!(
            CliError::InvalidMultiAssetMaxSteps("bad".to_string()).exit_code(),
            EXIT_MULTI_ASSET_RUN_FAILED
        );
    }
}
