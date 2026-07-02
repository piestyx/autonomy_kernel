use std::error::Error;
use std::fmt;

const RUN_NAMES: &[&str] = &[
    "mining-bootstrap",
    "worker-failure",
    "policy-gate",
    "scheduled-mining",
    "proposal-adapter",
    "continuous-mining",
    "latency-manual-mining",
    "risk-shift-mining",
    "manual-vs-autonomy-risk",
    "latency-critical-mission",
    "multi-risk-mission",
    "capability-reassignment-mission",
    "sequential-recovery-mission",
    "phase-transition-mission",
    "terminal-blocked-mission",
    "failed-objective-mission",
    "timed-degraded-mission",
    "bounded-proposal-risk",
    "multi-worker-mining",
    "latency-risk-demo",
    "latency-critical-mission-evidence",
];

const RUN_CATALOG: &[RunCatalogEntry] = &[
    RunCatalogEntry {
        name: "mining-bootstrap",
        kind: RunKind::FixedScenario,
        purpose: "Baseline objective-to-action mining scenario with replay-backed evidence.",
        primary_command: "cargo run -q -p autonomy-cli -- run-scenario mining-bootstrap",
    },
    RunCatalogEntry {
        name: "worker-failure",
        kind: RunKind::FixedScenario,
        purpose: "Worker failure, disabled-action rejection, repair, and resumed execution scenario.",
        primary_command: "cargo run -q -p autonomy-cli -- run-scenario worker-failure",
    },
    RunCatalogEntry {
        name: "policy-gate",
        kind: RunKind::FixedScenario,
        purpose: "Policy rejection before reducer mutation followed by corrected bounded execution.",
        primary_command: "cargo run -q -p autonomy-cli -- run-scenario policy-gate",
    },
    RunCatalogEntry {
        name: "scheduled-mining",
        kind: RunKind::FixedScenario,
        purpose: "Scheduler-driven mining and deposit execution over existing assignments.",
        primary_command: "cargo run -q -p autonomy-cli -- run-scenario scheduled-mining",
    },
    RunCatalogEntry {
        name: "proposal-adapter",
        kind: RunKind::FixedScenario,
        purpose: "Rejected and accepted constrained proposal flow before scheduled policy-gated execution.",
        primary_command: "cargo run -q -p autonomy-cli -- run-scenario proposal-adapter",
    },
    RunCatalogEntry {
        name: "continuous-mining",
        kind: RunKind::Continuous,
        purpose: "Bounded multi-step mining/deposit loop until the objective is satisfied or steps run out.",
        primary_command: "cargo run -q -p autonomy-cli -- run-continuous continuous-mining 10",
    },
    RunCatalogEntry {
        name: "latency-manual-mining",
        kind: RunKind::Latency,
        purpose: "Tick-based delayed operator command model over deterministic mining work.",
        primary_command: "cargo run -q -p autonomy-cli -- run-latency latency-manual-mining 10 3",
    },
    RunCatalogEntry {
        name: "risk-shift-mining",
        kind: RunKind::Risk,
        purpose: "Telemetry/risk shift that blocks a mining action before reducer mutation.",
        primary_command: "cargo run -q -p autonomy-cli -- run-risk risk-shift-mining 10",
    },
    RunCatalogEntry {
        name: "manual-vs-autonomy-risk",
        kind: RunKind::Comparative,
        purpose: "Compares delayed manual control with local bounded autonomy under the same risk shift.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative manual-vs-autonomy-risk 10 3",
    },
    RunCatalogEntry {
        name: "latency-critical-mission",
        kind: RunKind::Comparative,
        purpose: "Latency-critical mission comparison where delayed intervention misses the mitigation window and local bounded autonomy responds in time.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3",
    },
    RunCatalogEntry {
        name: "multi-risk-mission",
        kind: RunKind::Comparative,
        purpose: "Bounded local autonomy over sequential mission risk changes with deterministic replay evidence.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative multi-risk-mission 14 3",
    },
    RunCatalogEntry {
        name: "capability-reassignment-mission",
        kind: RunKind::Comparative,
        purpose: "Bounded mission run where capability-aware allocation selects a compatible replacement after interruption.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative capability-reassignment-mission 10 3",
    },
    RunCatalogEntry {
        name: "sequential-recovery-mission",
        kind: RunKind::Comparative,
        purpose: "Bounded mission run where interrupted multi-tick work resumes deterministically before completion.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative sequential-recovery-mission 10 3",
    },
    RunCatalogEntry {
        name: "phase-transition-mission",
        kind: RunKind::Comparative,
        purpose: "Bounded mission run exercising prepare, execute, mitigate, recover, and complete phase vocabulary.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative phase-transition-mission 10 3",
    },
    RunCatalogEntry {
        name: "terminal-blocked-mission",
        kind: RunKind::Comparative,
        purpose: "Negative bounded mission run where no safe eligible work remains and the mission blocks terminally.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative terminal-blocked-mission 10 3",
    },
    RunCatalogEntry {
        name: "failed-objective-mission",
        kind: RunKind::Comparative,
        purpose: "Negative bounded mission run where authoritative execution rejects recovery and the objective fails.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative failed-objective-mission 10 3",
    },
    RunCatalogEntry {
        name: "timed-degraded-mission",
        kind: RunKind::Comparative,
        purpose: "Negative bounded mission run that times out before mission objective completion.",
        primary_command:
            "cargo run -q -p autonomy-cli -- run-comparative timed-degraded-mission 10 3",
    },
    RunCatalogEntry {
        name: "bounded-proposal-risk",
        kind: RunKind::Proposal,
        purpose: "Scripted advisory proposal layer responding to deterministic risk context.",
        primary_command: "cargo run -q -p autonomy-cli -- run-proposal bounded-proposal-risk 10",
    },
    RunCatalogEntry {
        name: "multi-worker-mining",
        kind: RunKind::MultiAsset,
        purpose: "Scripted deterministic two-worker, two-resource-node mining run.",
        primary_command: "cargo run -q -p autonomy-cli -- run-multi-asset multi-worker-mining 10",
    },
    RunCatalogEntry {
        name: "latency-risk-demo",
        kind: RunKind::DemoReport,
        purpose: "Side-by-side latency/risk demonstration report.",
        primary_command: "cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown",
    },
    RunCatalogEntry {
        name: "latency-critical-mission-evidence",
        kind: RunKind::DemoReport,
        purpose: "Deterministic evidence bundle for the latency-critical mission comparison.",
        primary_command:
            "cargo run -q -p autonomy-cli -- demo-report latency-critical-mission-evidence markdown",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunKind {
    FixedScenario,
    Continuous,
    Latency,
    Risk,
    Comparative,
    Proposal,
    MultiAsset,
    DemoReport,
}

impl RunKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::FixedScenario => "fixed-scenario",
            Self::Continuous => "continuous",
            Self::Latency => "latency",
            Self::Risk => "risk",
            Self::Comparative => "comparative",
            Self::Proposal => "proposal",
            Self::MultiAsset => "multi-asset",
            Self::DemoReport => "demo-report",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunCatalogEntry {
    pub name: &'static str,
    pub kind: RunKind,
    pub purpose: &'static str,
    pub primary_command: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunCatalogError {
    UnsupportedRun(String),
}

impl fmt::Display for RunCatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedRun(name) => write!(f, "unsupported run '{name}'"),
        }
    }
}

impl Error for RunCatalogError {}

pub fn run_catalog() -> &'static [RunCatalogEntry] {
    RUN_CATALOG
}

pub fn supported_run_names() -> &'static [&'static str] {
    RUN_NAMES
}

pub fn run_catalog_entry(name: &str) -> Option<&'static RunCatalogEntry> {
    RUN_CATALOG.iter().find(|entry| entry.name == name)
}

#[cfg(test)]
mod tests {
    use super::{run_catalog, run_catalog_entry, supported_run_names, RunKind};

    #[test]
    fn catalog_contains_all_expected_runs() {
        assert_eq!(
            supported_run_names(),
            &[
                "mining-bootstrap",
                "worker-failure",
                "policy-gate",
                "scheduled-mining",
                "proposal-adapter",
                "continuous-mining",
                "latency-manual-mining",
                "risk-shift-mining",
                "manual-vs-autonomy-risk",
                "latency-critical-mission",
                "multi-risk-mission",
                "capability-reassignment-mission",
                "sequential-recovery-mission",
                "phase-transition-mission",
                "terminal-blocked-mission",
                "failed-objective-mission",
                "timed-degraded-mission",
                "bounded-proposal-risk",
                "multi-worker-mining",
                "latency-risk-demo",
                "latency-critical-mission-evidence",
            ]
        );
    }

    #[test]
    fn catalog_order_is_deterministic() {
        let names: Vec<&str> = run_catalog().iter().map(|entry| entry.name).collect();
        assert_eq!(names, supported_run_names());
    }

    #[test]
    fn catalog_names_are_unique_and_complete() {
        let mut names: Vec<&str> = run_catalog().iter().map(|entry| entry.name).collect();
        names.sort_unstable();
        names.dedup();

        assert_eq!(names.len(), run_catalog().len());
    }

    #[test]
    fn every_entry_has_purpose_and_primary_command() {
        for entry in run_catalog() {
            assert!(!entry.purpose.is_empty());
            assert!(entry
                .primary_command
                .starts_with("cargo run -q -p autonomy-cli -- "));
        }
    }

    #[test]
    fn entry_lookup_returns_expected_demo_report() {
        let entry = run_catalog_entry("latency-risk-demo").expect("entry should exist");

        assert_eq!(entry.kind, RunKind::DemoReport);
        assert_eq!(
            entry.purpose,
            "Side-by-side latency/risk demonstration report."
        );
    }

    #[test]
    fn entry_lookup_returns_expected_latency_critical_mission() {
        let entry = run_catalog_entry("latency-critical-mission").expect("entry should exist");

        assert_eq!(entry.kind, RunKind::Comparative);
        assert_eq!(
            entry.primary_command,
            "cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3"
        );
    }

    #[test]
    fn entry_lookup_returns_expected_latency_critical_evidence_bundle() {
        let entry =
            run_catalog_entry("latency-critical-mission-evidence").expect("entry should exist");

        assert_eq!(entry.kind, RunKind::DemoReport);
        assert_eq!(
            entry.primary_command,
            "cargo run -q -p autonomy-cli -- demo-report latency-critical-mission-evidence markdown"
        );
    }
}
