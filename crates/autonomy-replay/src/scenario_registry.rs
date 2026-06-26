use std::error::Error;
use std::fmt;

use autonomy_sim::{mining_bootstrap_objective, objective_satisfied, MINING_BOOTSTRAP_STORAGE_ID};

use crate::{
    run_capsule::run_capsule_for_scenario,
    scenario::{
        run_mining_bootstrap, run_policy_gate, run_proposal_adapter, run_scheduled_mining,
        run_worker_failure_recovery, ScenarioError, ScenarioRun,
    },
    verifier::{verify_scenario_evidence, VerificationError, VerificationStatus},
};

const ALL_COMMANDS: &[ScenarioCommand] = &[
    ScenarioCommand::RunScenario,
    ScenarioCommand::ExportArtifactText,
    ScenarioCommand::ExportArtifactLines,
    ScenarioCommand::ExportCapsuleText,
    ScenarioCommand::ExportCapsuleLines,
    ScenarioCommand::VerifyScenario,
    ScenarioCommand::OperatorReport,
];

const MINING_BOOTSTRAP_ACCEPTANCE: &[&str] = &[
    "records objective, decision, task, assignment, and assigned worker actions",
    "final storage contains the expected iron quantity",
    "replay reconstructs the final world state",
];

const WORKER_FAILURE_ACCEPTANCE: &[&str] = &[
    "records failure injection and recovery lifecycle events",
    "records disabled-worker action rejection",
    "final state satisfies the stockpile objective after recovery",
];

const POLICY_GATE_ACCEPTANCE: &[&str] = &[
    "records policy rejection before reducer execution",
    "records corrected policy-accepted actions",
    "final state satisfies the stockpile objective",
];

const SCHEDULED_MINING_ACCEPTANCE: &[&str] = &[
    "records scheduler output for existing assignments",
    "routes scheduled actions through policy gates",
    "replay reconstructs scheduler-driven final state",
];

const PROPOSAL_ADAPTER_ACCEPTANCE: &[&str] = &[
    "records rejected and accepted constrained proposal paths",
    "accepted proposal creates lifecycle records before scheduled execution",
    "final state satisfies the stockpile objective",
];

const SCENARIO_NAMES: &[&str] = &[
    "mining-bootstrap",
    "worker-failure",
    "policy-gate",
    "scheduled-mining",
    "proposal-adapter",
];

const SCENARIO_MANIFESTS: &[ScenarioManifest] = &[
    ScenarioManifest {
        name: "mining-bootstrap",
        title: "Mining Bootstrap",
        category: ScenarioCategory::Baseline,
        purpose: "Demonstrates the baseline objective-to-action mining flow with deterministic replay.",
        supported_commands: ALL_COMMANDS,
        expected: ScenarioExpectations {
            replay_verified: true,
            objective_satisfied: true,
            event_count: 12,
            final_tick: 4,
            capsule_fingerprint: "fp:9538baa1a717709c",
        },
        acceptance: MINING_BOOTSTRAP_ACCEPTANCE,
    },
    ScenarioManifest {
        name: "worker-failure",
        title: "Worker Failure",
        category: ScenarioCategory::FailureRecovery,
        purpose: "Demonstrates deterministic local worker failure, rejected disabled action, repair, and resumed execution.",
        supported_commands: ALL_COMMANDS,
        expected: ScenarioExpectations {
            replay_verified: true,
            objective_satisfied: true,
            event_count: 20,
            final_tick: 6,
            capsule_fingerprint: "fp:b47e993160f60816",
        },
        acceptance: WORKER_FAILURE_ACCEPTANCE,
    },
    ScenarioManifest {
        name: "policy-gate",
        title: "Policy Gate",
        category: ScenarioCategory::Policy,
        purpose: "Demonstrates deterministic policy rejection before reducer execution and corrected bounded action execution.",
        supported_commands: ALL_COMMANDS,
        expected: ScenarioExpectations {
            replay_verified: true,
            objective_satisfied: true,
            event_count: 11,
            final_tick: 2,
            capsule_fingerprint: "fp:801ebed20ebce2ec",
        },
        acceptance: POLICY_GATE_ACCEPTANCE,
    },
    ScenarioManifest {
        name: "scheduled-mining",
        title: "Scheduled Mining",
        category: ScenarioCategory::Scheduler,
        purpose: "Demonstrates deterministic scheduler-driven mining and deposit execution.",
        supported_commands: ALL_COMMANDS,
        expected: ScenarioExpectations {
            replay_verified: true,
            objective_satisfied: true,
            event_count: 14,
            final_tick: 2,
            capsule_fingerprint: "fp:2561cf6285eb36bc",
        },
        acceptance: SCHEDULED_MINING_ACCEPTANCE,
    },
    ScenarioManifest {
        name: "proposal-adapter",
        title: "Proposal Adapter",
        category: ScenarioCategory::Proposal,
        purpose: "Demonstrates rejected and accepted constrained proposal flows before scheduled policy-gated execution.",
        supported_commands: ALL_COMMANDS,
        expected: ScenarioExpectations {
            replay_verified: true,
            objective_satisfied: true,
            event_count: 19,
            final_tick: 2,
            capsule_fingerprint: "fp:12e4c5b1f89a7d8c",
        },
        acceptance: PROPOSAL_ADAPTER_ACCEPTANCE,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioManifest {
    pub name: &'static str,
    pub title: &'static str,
    pub category: ScenarioCategory,
    pub purpose: &'static str,
    pub supported_commands: &'static [ScenarioCommand],
    pub expected: ScenarioExpectations,
    pub acceptance: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScenarioCategory {
    Baseline,
    FailureRecovery,
    Policy,
    Scheduler,
    Proposal,
}

impl ScenarioCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::FailureRecovery => "failure-recovery",
            Self::Policy => "policy",
            Self::Scheduler => "scheduler",
            Self::Proposal => "proposal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScenarioCommand {
    RunScenario,
    ExportArtifactText,
    ExportArtifactLines,
    ExportCapsuleText,
    ExportCapsuleLines,
    VerifyScenario,
    OperatorReport,
}

impl ScenarioCommand {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RunScenario => "run-scenario",
            Self::ExportArtifactText => "export-artifact text",
            Self::ExportArtifactLines => "export-artifact lines",
            Self::ExportCapsuleText => "export-capsule text",
            Self::ExportCapsuleLines => "export-capsule lines",
            Self::VerifyScenario => "verify-scenario",
            Self::OperatorReport => "operator-report",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScenarioExpectations {
    pub replay_verified: bool,
    pub objective_satisfied: bool,
    pub event_count: usize,
    pub final_tick: u64,
    pub capsule_fingerprint: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioManifestValidation {
    pub scenario_name: String,
    pub passed: bool,
    pub checks: Vec<ScenarioManifestCheck>,
    pub failures: Vec<ScenarioManifestFailure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScenarioManifestCheckName {
    ScenarioExists,
    EventCountMatches,
    FinalTickMatches,
    ReplayVerifiedMatches,
    ObjectiveSatisfiedMatches,
    CapsuleFingerprintMatches,
    EvidenceVerificationPasses,
}

impl ScenarioManifestCheckName {
    const ALL: [Self; 7] = [
        Self::ScenarioExists,
        Self::EventCountMatches,
        Self::FinalTickMatches,
        Self::ReplayVerifiedMatches,
        Self::ObjectiveSatisfiedMatches,
        Self::CapsuleFingerprintMatches,
        Self::EvidenceVerificationPasses,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ScenarioExists => "ScenarioExists",
            Self::EventCountMatches => "EventCountMatches",
            Self::FinalTickMatches => "FinalTickMatches",
            Self::ReplayVerifiedMatches => "ReplayVerifiedMatches",
            Self::ObjectiveSatisfiedMatches => "ObjectiveSatisfiedMatches",
            Self::CapsuleFingerprintMatches => "CapsuleFingerprintMatches",
            Self::EvidenceVerificationPasses => "EvidenceVerificationPasses",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioManifestCheckStatus {
    Passed,
    Failed,
}

impl ScenarioManifestCheckStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioManifestCheck {
    pub name: ScenarioManifestCheckName,
    pub status: ScenarioManifestCheckStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScenarioManifestFailure {
    EventCountMismatch {
        expected: usize,
        actual: usize,
    },
    FinalTickMismatch {
        expected: u64,
        actual: u64,
    },
    ReplayVerifiedMismatch {
        expected: bool,
        actual: bool,
    },
    ObjectiveSatisfiedMismatch {
        expected: bool,
        actual: bool,
    },
    CapsuleFingerprintMismatch {
        expected: &'static str,
        actual: String,
    },
    EvidenceVerificationFailed,
}

impl ScenarioManifestFailure {
    const fn check_name(&self) -> ScenarioManifestCheckName {
        match self {
            Self::EventCountMismatch { .. } => ScenarioManifestCheckName::EventCountMatches,
            Self::FinalTickMismatch { .. } => ScenarioManifestCheckName::FinalTickMatches,
            Self::ReplayVerifiedMismatch { .. } => ScenarioManifestCheckName::ReplayVerifiedMatches,
            Self::ObjectiveSatisfiedMismatch { .. } => {
                ScenarioManifestCheckName::ObjectiveSatisfiedMatches
            }
            Self::CapsuleFingerprintMismatch { .. } => {
                ScenarioManifestCheckName::CapsuleFingerprintMatches
            }
            Self::EvidenceVerificationFailed => {
                ScenarioManifestCheckName::EvidenceVerificationPasses
            }
        }
    }
}

impl fmt::Display for ScenarioManifestFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventCountMismatch { expected, actual } => {
                write!(f, "EventCountMismatch expected={expected} actual={actual}")
            }
            Self::FinalTickMismatch { expected, actual } => {
                write!(f, "FinalTickMismatch expected={expected} actual={actual}")
            }
            Self::ReplayVerifiedMismatch { expected, actual } => {
                write!(
                    f,
                    "ReplayVerifiedMismatch expected={} actual={}",
                    bool_label(*expected),
                    bool_label(*actual)
                )
            }
            Self::ObjectiveSatisfiedMismatch { expected, actual } => {
                write!(
                    f,
                    "ObjectiveSatisfiedMismatch expected={} actual={}",
                    bool_label(*expected),
                    bool_label(*actual)
                )
            }
            Self::CapsuleFingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "CapsuleFingerprintMismatch expected={expected} actual={actual}"
                )
            }
            Self::EvidenceVerificationFailed => write!(f, "EvidenceVerificationFailed"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScenarioRegistryError {
    UnsupportedScenario(String),
    ScenarioFailed(ScenarioError),
    VerificationFailed(VerificationError),
}

impl fmt::Display for ScenarioRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScenario(name) => write!(f, "unsupported scenario '{name}'"),
            Self::ScenarioFailed(error) => write!(f, "{error}"),
            Self::VerificationFailed(error) => write!(f, "{error}"),
        }
    }
}

impl Error for ScenarioRegistryError {}

pub fn scenario_manifests() -> &'static [ScenarioManifest] {
    SCENARIO_MANIFESTS
}

pub fn scenario_manifest(name: &str) -> Option<&'static ScenarioManifest> {
    SCENARIO_MANIFESTS
        .iter()
        .find(|manifest| manifest.name == name)
}

pub fn supported_scenario_names() -> &'static [&'static str] {
    SCENARIO_NAMES
}

pub fn validate_scenario_against_manifest(
    scenario_name: &str,
) -> Result<ScenarioManifestValidation, ScenarioRegistryError> {
    let manifest = scenario_manifest(scenario_name)
        .ok_or_else(|| ScenarioRegistryError::UnsupportedScenario(scenario_name.to_string()))?;

    validate_manifest(manifest)
}

pub fn validate_manifest(
    manifest: &ScenarioManifest,
) -> Result<ScenarioManifestValidation, ScenarioRegistryError> {
    let run = run_known_scenario(manifest.name).map_err(ScenarioRegistryError::ScenarioFailed)?;
    let capsule =
        run_capsule_for_scenario(manifest.name).map_err(ScenarioRegistryError::ScenarioFailed)?;
    let verification = verify_scenario_evidence(manifest.name)
        .map_err(ScenarioRegistryError::VerificationFailed)?;
    let actual_replay_verified = verification.replay_verified;
    let actual_objective_satisfied = objective_satisfied(
        &run.final_state,
        &mining_bootstrap_objective(),
        MINING_BOOTSTRAP_STORAGE_ID,
    );
    let actual_capsule_fingerprint = capsule.fingerprints.capsule.to_string();

    let mut failures = Vec::new();
    if run.events.len() != manifest.expected.event_count {
        failures.push(ScenarioManifestFailure::EventCountMismatch {
            expected: manifest.expected.event_count,
            actual: run.events.len(),
        });
    }
    if run.final_state.tick.value() != manifest.expected.final_tick {
        failures.push(ScenarioManifestFailure::FinalTickMismatch {
            expected: manifest.expected.final_tick,
            actual: run.final_state.tick.value(),
        });
    }
    if actual_replay_verified != manifest.expected.replay_verified {
        failures.push(ScenarioManifestFailure::ReplayVerifiedMismatch {
            expected: manifest.expected.replay_verified,
            actual: actual_replay_verified,
        });
    }
    if actual_objective_satisfied != manifest.expected.objective_satisfied {
        failures.push(ScenarioManifestFailure::ObjectiveSatisfiedMismatch {
            expected: manifest.expected.objective_satisfied,
            actual: actual_objective_satisfied,
        });
    }
    if actual_capsule_fingerprint != manifest.expected.capsule_fingerprint {
        failures.push(ScenarioManifestFailure::CapsuleFingerprintMismatch {
            expected: manifest.expected.capsule_fingerprint,
            actual: actual_capsule_fingerprint,
        });
    }
    if verification.status != VerificationStatus::Passed {
        failures.push(ScenarioManifestFailure::EvidenceVerificationFailed);
    }

    let checks = ScenarioManifestCheckName::ALL
        .into_iter()
        .map(|name| ScenarioManifestCheck {
            name,
            status: if failures.iter().any(|failure| failure.check_name() == name) {
                ScenarioManifestCheckStatus::Failed
            } else {
                ScenarioManifestCheckStatus::Passed
            },
        })
        .collect::<Vec<_>>();

    Ok(ScenarioManifestValidation {
        scenario_name: manifest.name.to_string(),
        passed: failures.is_empty(),
        checks,
        failures,
    })
}

pub fn export_scenario_manifest_text(manifest: &ScenarioManifest) -> String {
    let mut output = String::new();
    output.push_str("scenario: ");
    output.push_str(manifest.name);
    output.push('\n');
    output.push_str("title: ");
    output.push_str(manifest.title);
    output.push('\n');
    output.push_str("category: ");
    output.push_str(manifest.category.label());
    output.push('\n');
    output.push_str("purpose: ");
    output.push_str(manifest.purpose);
    output.push('\n');
    output.push_str("expected_replay_verified: ");
    output.push_str(bool_label(manifest.expected.replay_verified));
    output.push('\n');
    output.push_str("expected_objective_satisfied: ");
    output.push_str(bool_label(manifest.expected.objective_satisfied));
    output.push('\n');
    output.push_str("expected_events: ");
    output.push_str(&manifest.expected.event_count.to_string());
    output.push('\n');
    output.push_str("expected_final_tick: ");
    output.push_str(&manifest.expected.final_tick.to_string());
    output.push('\n');
    output.push_str("expected_capsule_fingerprint: ");
    output.push_str(manifest.expected.capsule_fingerprint);
    output.push('\n');
    output.push_str("commands:\n");
    for command in manifest.supported_commands {
        output.push_str("- ");
        output.push_str(command.label());
        output.push('\n');
    }
    output.push_str("acceptance:\n");
    for criterion in manifest.acceptance {
        output.push_str("- ");
        output.push_str(criterion);
        output.push('\n');
    }
    output
}

pub fn export_manifest_validation_text(validation: &ScenarioManifestValidation) -> String {
    let mut output = String::new();
    output.push_str("scenario: ");
    output.push_str(&validation.scenario_name);
    output.push('\n');
    output.push_str("manifest_validation: ");
    output.push_str(if validation.passed {
        "passed"
    } else {
        "failed"
    });
    output.push('\n');
    output.push_str("checks: ");
    output.push_str(&validation.checks.len().to_string());
    output.push('\n');
    output.push_str("failures: ");
    output.push_str(&validation.failures.len().to_string());
    output.push('\n');
    for check in &validation.checks {
        output.push_str("check: ");
        output.push_str(check.name.label());
        output.push(' ');
        output.push_str(check.status.label());
        output.push('\n');
    }
    for failure in &validation.failures {
        output.push_str("failure: ");
        output.push_str(&failure.to_string());
        output.push('\n');
    }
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

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        export_manifest_validation_text, export_scenario_manifest_text, scenario_manifest,
        scenario_manifests, supported_scenario_names, validate_manifest,
        validate_scenario_against_manifest, ScenarioCategory, ScenarioCommand,
        ScenarioExpectations, ScenarioManifestFailure,
    };

    #[test]
    fn registry_contains_exactly_the_five_known_scenarios() {
        assert_eq!(scenario_manifests().len(), 5);
        assert_eq!(
            supported_scenario_names(),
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
    fn registry_order_is_deterministic() {
        let names = scenario_manifests()
            .iter()
            .map(|manifest| manifest.name)
            .collect::<Vec<_>>();

        assert_eq!(names, supported_scenario_names());
    }

    #[test]
    fn scenario_names_are_unique() {
        let names = scenario_manifests()
            .iter()
            .map(|manifest| manifest.name)
            .collect::<BTreeSet<_>>();

        assert_eq!(names.len(), scenario_manifests().len());
    }

    #[test]
    fn scenario_manifest_returns_known_scenarios() {
        assert_eq!(
            scenario_manifest("scheduled-mining").map(|manifest| manifest.title),
            Some("Scheduled Mining")
        );
    }

    #[test]
    fn scenario_manifest_rejects_unknown_scenario() {
        assert!(scenario_manifest("unknown").is_none());
    }

    #[test]
    fn every_manifest_has_required_metadata() {
        for manifest in scenario_manifests() {
            assert!(!manifest.title.is_empty());
            assert!(!manifest.purpose.is_empty());
            assert!(!manifest.acceptance.is_empty());
            assert!(!manifest.supported_commands.is_empty());
        }
    }

    #[test]
    fn every_manifest_capsule_fingerprint_has_expected_format() {
        for manifest in scenario_manifests() {
            let fingerprint = manifest.expected.capsule_fingerprint;
            assert_eq!(fingerprint.len(), 19);
            assert!(fingerprint.starts_with("fp:"));
            assert!(fingerprint
                .strip_prefix("fp:")
                .unwrap()
                .chars()
                .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase()));
        }
    }

    #[test]
    fn manifest_validation_passes_for_all_known_scenarios() {
        for name in supported_scenario_names() {
            let validation =
                validate_scenario_against_manifest(name).expect("validation should run");
            assert!(validation.passed, "{name} should pass manifest validation");
            assert!(validation.failures.is_empty());
        }
    }

    #[test]
    fn manifest_validation_detects_event_count_mismatch() {
        let mut manifest = scenario_manifest("scheduled-mining").unwrap().clone();
        manifest.expected.event_count += 1;

        let validation = validate_manifest(&manifest).expect("validation should run");
        assert!(validation
            .failures
            .iter()
            .any(|failure| matches!(failure, ScenarioManifestFailure::EventCountMismatch { .. })));
    }

    #[test]
    fn manifest_validation_detects_final_tick_mismatch() {
        let mut manifest = scenario_manifest("scheduled-mining").unwrap().clone();
        manifest.expected.final_tick += 1;

        let validation = validate_manifest(&manifest).expect("validation should run");
        assert!(validation
            .failures
            .iter()
            .any(|failure| matches!(failure, ScenarioManifestFailure::FinalTickMismatch { .. })));
    }

    #[test]
    fn manifest_validation_detects_capsule_fingerprint_mismatch() {
        let mut manifest = scenario_manifest("scheduled-mining").unwrap().clone();
        manifest.expected.capsule_fingerprint = "fp:0000000000000000";

        let validation = validate_manifest(&manifest).expect("validation should run");
        assert!(validation.failures.iter().any(|failure| matches!(
            failure,
            ScenarioManifestFailure::CapsuleFingerprintMismatch { .. }
        )));
    }

    #[test]
    fn show_manifest_text_is_deterministic() {
        let manifest = scenario_manifest("scheduled-mining").unwrap();
        let first = export_scenario_manifest_text(manifest);
        let second = export_scenario_manifest_text(manifest);

        assert_eq!(first, second);
        assert!(first.contains("scenario: scheduled-mining\n"));
        assert!(first.contains("expected_capsule_fingerprint: fp:2561cf6285eb36bc\n"));
    }

    #[test]
    fn manifest_validation_text_is_deterministic() {
        let validation =
            validate_scenario_against_manifest("scheduled-mining").expect("validation should run");
        let first = export_manifest_validation_text(&validation);
        let second = export_manifest_validation_text(&validation);

        assert_eq!(first, second);
        assert!(first.contains("manifest_validation: passed\n"));
    }

    #[test]
    fn manifest_output_contains_no_timestamps_or_paths() {
        let manifest = scenario_manifest("proposal-adapter").unwrap();
        let validation =
            validate_scenario_against_manifest("proposal-adapter").expect("validation should run");

        for output in [
            export_scenario_manifest_text(manifest),
            export_manifest_validation_text(&validation),
        ] {
            assert!(!output.contains("/home/"));
            assert!(!output.contains("Projects/piestyx"));
            assert!(!output.contains("2026-"));
            assert!(!output.contains("UTC"));
        }
    }

    #[test]
    fn manifest_types_are_explicit_and_ordered() {
        let manifest = scenario_manifest("policy-gate").unwrap();

        assert_eq!(manifest.category, ScenarioCategory::Policy);
        assert!(manifest
            .supported_commands
            .contains(&ScenarioCommand::VerifyScenario));
        assert_eq!(
            manifest.expected,
            ScenarioExpectations {
                replay_verified: true,
                objective_satisfied: true,
                event_count: 11,
                final_tick: 2,
                capsule_fingerprint: "fp:801ebed20ebce2ec",
            }
        );
    }

    #[test]
    fn unsupported_manifest_validation_fails_deterministically() {
        assert!(validate_scenario_against_manifest("unknown").is_err());
    }
}
