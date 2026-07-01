#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerCapability {
    Mine,
    Transport,
    Repair,
    Inspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CapabilityRequirement {
    pub capability: WorkerCapability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityCompatibilityReason {
    AllRequirementsMet,
    MissingCapability { required: WorkerCapability },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityCompatibility {
    Compatible(CapabilityCompatibilityReason),
    Incompatible(CapabilityCompatibilityReason),
}

pub fn evaluate_capability_compatibility(
    worker_capabilities: &[WorkerCapability],
    requirements: &[CapabilityRequirement],
) -> CapabilityCompatibility {
    let mut capabilities = worker_capabilities.to_vec();
    capabilities.sort();
    capabilities.dedup();

    let mut ordered_requirements = requirements.to_vec();
    ordered_requirements.sort();
    ordered_requirements.dedup();

    for requirement in ordered_requirements {
        if !capabilities.contains(&requirement.capability) {
            return CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::MissingCapability {
                    required: requirement.capability,
                },
            );
        }
    }

    CapabilityCompatibility::Compatible(CapabilityCompatibilityReason::AllRequirementsMet)
}

impl CapabilityRequirement {
    pub const fn new(capability: WorkerCapability) -> Self {
        Self { capability }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        evaluate_capability_compatibility, CapabilityCompatibility, CapabilityCompatibilityReason,
        CapabilityRequirement, WorkerCapability,
    };

    #[test]
    fn compatible_worker_is_allowed_for_required_task() {
        let result = evaluate_capability_compatibility(
            &[WorkerCapability::Inspect, WorkerCapability::Mine],
            &[CapabilityRequirement::new(WorkerCapability::Mine)],
        );

        assert_eq!(
            result,
            CapabilityCompatibility::Compatible(CapabilityCompatibilityReason::AllRequirementsMet)
        );
    }

    #[test]
    fn incompatible_worker_is_blocked_with_deterministic_reason() {
        let result = evaluate_capability_compatibility(
            &[WorkerCapability::Transport],
            &[
                CapabilityRequirement::new(WorkerCapability::Inspect),
                CapabilityRequirement::new(WorkerCapability::Mine),
            ],
        );

        assert_eq!(
            result,
            CapabilityCompatibility::Incompatible(
                CapabilityCompatibilityReason::MissingCapability {
                    required: WorkerCapability::Mine,
                },
            )
        );
    }

    #[test]
    fn compatibility_evaluation_is_pure_and_non_mutating() {
        let capabilities = vec![WorkerCapability::Inspect, WorkerCapability::Mine];
        let requirements = vec![CapabilityRequirement::new(WorkerCapability::Mine)];
        let original_capabilities = capabilities.clone();
        let original_requirements = requirements.clone();

        let _result = evaluate_capability_compatibility(&capabilities, &requirements);

        assert_eq!(capabilities, original_capabilities);
        assert_eq!(requirements, original_requirements);
    }
}
