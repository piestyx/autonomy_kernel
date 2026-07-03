use autonomy_core::{AssignmentId, TaskId, WorkerId};

use crate::{
    MissionExecutionDisposition, MissionGoalStatus, MissionOutcomeStatus, MissionPhase,
    MissionRiskLevel, MissionSnapshot, MissionSnapshotAllocationSkip, MissionSnapshotCandidateWork,
    MissionSnapshotTaskExecution, TaskExecutionStatus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptedIntelligenceProposalResult {
    pub proposals: Vec<ScriptedIntelligenceProposal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptedIntelligenceProposal {
    pub proposal: ScriptedIntelligenceProposalKind,
    pub reason: ScriptedIntelligenceProposalReason,
}

impl ScriptedIntelligenceProposal {
    pub const fn requires_authority_route(&self) -> bool {
        self.proposal.requires_authority_route()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptedIntelligenceProposalKind {
    InterruptUnsafeWork {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    SuggestCandidateWork {
        assignment_id: AssignmentId,
        task_id: TaskId,
    },
    ReviewInterruptedWork {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    WaitForSafeConditions,
    NoOp,
}

impl ScriptedIntelligenceProposalKind {
    pub const fn requires_authority_route(&self) -> bool {
        matches!(
            self,
            Self::InterruptUnsafeWork { .. }
                | Self::SuggestCandidateWork { .. }
                | Self::ReviewInterruptedWork { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptedIntelligenceProposalReason {
    MissionSatisfied,
    TerminalOutcome,
    MissionBlocked,
    MissionUnsafe,
    RiskBlocked,
    UnsafeActiveWork,
    CandidateAvailable,
    InterruptedWorkPresent,
    NoSafeCandidate,
}

pub fn generate_scripted_intelligence_proposals(
    snapshot: &MissionSnapshot,
) -> ScriptedIntelligenceProposalResult {
    let mut proposals = if mission_is_satisfied(snapshot) {
        vec![proposal(
            ScriptedIntelligenceProposalKind::NoOp,
            ScriptedIntelligenceProposalReason::MissionSatisfied,
        )]
    } else if mission_has_terminal_outcome(snapshot) {
        vec![proposal(
            ScriptedIntelligenceProposalKind::NoOp,
            ScriptedIntelligenceProposalReason::TerminalOutcome,
        )]
    } else if mission_is_unsafe(snapshot) {
        unsafe_work_proposals(snapshot)
    } else if snapshot.mission.status == MissionGoalStatus::Blocked {
        vec![proposal(
            ScriptedIntelligenceProposalKind::WaitForSafeConditions,
            ScriptedIntelligenceProposalReason::MissionBlocked,
        )]
    } else {
        let candidate_proposals = candidate_work_proposals(snapshot);
        if candidate_proposals.is_empty() {
            interrupted_or_wait_proposals(snapshot)
        } else {
            candidate_proposals
        }
    };

    proposals.sort_by_key(proposal_sort_key);
    ScriptedIntelligenceProposalResult { proposals }
}

fn proposal(
    proposal: ScriptedIntelligenceProposalKind,
    reason: ScriptedIntelligenceProposalReason,
) -> ScriptedIntelligenceProposal {
    ScriptedIntelligenceProposal { proposal, reason }
}

fn mission_is_satisfied(snapshot: &MissionSnapshot) -> bool {
    snapshot.mission.status == MissionGoalStatus::Satisfied
        || matches!(
            snapshot.mission.outcome,
            Some(MissionOutcomeStatus::Complete | MissionOutcomeStatus::CompleteDegraded)
        )
}

fn mission_has_terminal_outcome(snapshot: &MissionSnapshot) -> bool {
    matches!(
        snapshot.mission.outcome,
        Some(
            MissionOutcomeStatus::BlockedTerminal
                | MissionOutcomeStatus::FailedObjective
                | MissionOutcomeStatus::FailedSafety
                | MissionOutcomeStatus::TimedOut
        )
    )
}

fn mission_is_unsafe(snapshot: &MissionSnapshot) -> bool {
    snapshot.mission.status == MissionGoalStatus::Unsafe
        || snapshot.mission.risk.level == MissionRiskLevel::Blocked
        || snapshot.mission.risk.execution == MissionExecutionDisposition::RiskBlocked
        || snapshot.mission.phase == Some(MissionPhase::Mitigate)
}

fn unsafe_work_proposals(snapshot: &MissionSnapshot) -> Vec<ScriptedIntelligenceProposal> {
    let active = active_work(snapshot);
    if active.is_empty() {
        return vec![proposal(
            ScriptedIntelligenceProposalKind::WaitForSafeConditions,
            unsafe_reason(snapshot),
        )];
    }

    active
        .into_iter()
        .map(|execution| {
            proposal(
                ScriptedIntelligenceProposalKind::InterruptUnsafeWork {
                    assignment_id: execution.assignment_id,
                    worker_id: execution.worker_id,
                },
                ScriptedIntelligenceProposalReason::UnsafeActiveWork,
            )
        })
        .collect()
}

fn active_work(snapshot: &MissionSnapshot) -> Vec<&MissionSnapshotTaskExecution> {
    let mut active = snapshot
        .task_executions
        .iter()
        .filter(|execution| execution.status == TaskExecutionStatus::InProgress)
        .collect::<Vec<_>>();
    active.sort_by_key(|execution| (execution.assignment_id, execution.worker_id));
    active
}

fn unsafe_reason(snapshot: &MissionSnapshot) -> ScriptedIntelligenceProposalReason {
    if snapshot.mission.status == MissionGoalStatus::Unsafe {
        ScriptedIntelligenceProposalReason::MissionUnsafe
    } else {
        ScriptedIntelligenceProposalReason::RiskBlocked
    }
}

fn candidate_work_proposals(snapshot: &MissionSnapshot) -> Vec<ScriptedIntelligenceProposal> {
    let mut candidates = snapshot
        .candidate_work
        .iter()
        .filter(|candidate| candidate_is_eligible(snapshot, candidate))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|candidate| {
        (
            candidate.priority,
            candidate.asset,
            candidate.task_id,
            candidate.assignment_id,
        )
    });

    candidates
        .into_iter()
        .map(|candidate| {
            proposal(
                ScriptedIntelligenceProposalKind::SuggestCandidateWork {
                    assignment_id: candidate.assignment_id,
                    task_id: candidate.task_id,
                },
                ScriptedIntelligenceProposalReason::CandidateAvailable,
            )
        })
        .collect()
}

fn candidate_is_eligible(
    snapshot: &MissionSnapshot,
    candidate: &MissionSnapshotCandidateWork,
) -> bool {
    !candidate.blocked && !candidate.unsafe_to_allocate && !candidate_has_skip(snapshot, candidate)
}

fn candidate_has_skip(
    snapshot: &MissionSnapshot,
    candidate: &MissionSnapshotCandidateWork,
) -> bool {
    snapshot
        .skipped_allocations
        .iter()
        .any(|skip| skip_matches_candidate(skip, candidate))
}

fn skip_matches_candidate(
    skip: &MissionSnapshotAllocationSkip,
    candidate: &MissionSnapshotCandidateWork,
) -> bool {
    skip.assignment_id == candidate.assignment_id && skip.task_id == candidate.task_id
}

fn interrupted_or_wait_proposals(snapshot: &MissionSnapshot) -> Vec<ScriptedIntelligenceProposal> {
    let mut interrupted = snapshot
        .task_executions
        .iter()
        .filter(|execution| execution.status == TaskExecutionStatus::Interrupted)
        .collect::<Vec<_>>();
    interrupted.sort_by_key(|execution| (execution.assignment_id, execution.worker_id));

    if interrupted.is_empty() {
        return vec![proposal(
            ScriptedIntelligenceProposalKind::WaitForSafeConditions,
            ScriptedIntelligenceProposalReason::NoSafeCandidate,
        )];
    }

    interrupted
        .into_iter()
        .map(|execution| {
            proposal(
                ScriptedIntelligenceProposalKind::ReviewInterruptedWork {
                    assignment_id: execution.assignment_id,
                    worker_id: execution.worker_id,
                },
                ScriptedIntelligenceProposalReason::InterruptedWorkPresent,
            )
        })
        .collect()
}

fn proposal_sort_key(proposal: &ScriptedIntelligenceProposal) -> (u8, u64, u64, u64, u8) {
    let (rank, assignment_id, task_id, worker_id) = match &proposal.proposal {
        ScriptedIntelligenceProposalKind::InterruptUnsafeWork {
            assignment_id,
            worker_id,
        } => (0, assignment_id.value(), 0, worker_id.value()),
        ScriptedIntelligenceProposalKind::ReviewInterruptedWork {
            assignment_id,
            worker_id,
        } => (1, assignment_id.value(), 0, worker_id.value()),
        ScriptedIntelligenceProposalKind::SuggestCandidateWork {
            assignment_id,
            task_id,
        } => (2, assignment_id.value(), task_id.value(), 0),
        ScriptedIntelligenceProposalKind::WaitForSafeConditions => (3, 0, 0, 0),
        ScriptedIntelligenceProposalKind::NoOp => (4, 0, 0, 0),
    };
    (
        rank,
        assignment_id,
        task_id,
        worker_id,
        proposal_reason_rank(proposal.reason),
    )
}

fn proposal_reason_rank(reason: ScriptedIntelligenceProposalReason) -> u8 {
    match reason {
        ScriptedIntelligenceProposalReason::MissionSatisfied => 0,
        ScriptedIntelligenceProposalReason::TerminalOutcome => 1,
        ScriptedIntelligenceProposalReason::MissionBlocked => 2,
        ScriptedIntelligenceProposalReason::MissionUnsafe => 3,
        ScriptedIntelligenceProposalReason::RiskBlocked => 4,
        ScriptedIntelligenceProposalReason::UnsafeActiveWork => 5,
        ScriptedIntelligenceProposalReason::CandidateAvailable => 6,
        ScriptedIntelligenceProposalReason::InterruptedWorkPresent => 7,
        ScriptedIntelligenceProposalReason::NoSafeCandidate => 8,
    }
}

#[cfg(test)]
mod tests {
    use autonomy_core::{AssignmentId, Quantity, ResourceNodeId, TaskId, Tick, WorkerId};

    use crate::{
        AllocationAsset, AllocationSkipReason, AllocationTaskPriority, MissionExecutionDisposition,
        MissionGoalStatus, MissionOutcomeReason, MissionOutcomeStatus, MissionPhase,
        MissionPhaseReason, MissionProgress, MissionRiskLevel, MissionSnapshot,
        MissionSnapshotAllocation, MissionSnapshotAllocationSkip, MissionSnapshotCandidateWork,
        MissionSnapshotMission, MissionSnapshotRejection, MissionSnapshotRejectionSource,
        MissionSnapshotResource, MissionSnapshotRisk, MissionSnapshotStockpile,
        MissionSnapshotTaskExecution, MissionSnapshotWorker, TaskDuration, TaskExecutionStatus,
        WorkerRole, WorkerStatus,
    };

    use super::{
        generate_scripted_intelligence_proposals, ScriptedIntelligenceProposalKind,
        ScriptedIntelligenceProposalReason,
    };

    fn assignment_id(value: u64) -> AssignmentId {
        AssignmentId::new(value)
    }

    fn task_id(value: u64) -> TaskId {
        TaskId::new(value)
    }

    fn worker_id(value: u64) -> WorkerId {
        WorkerId::new(value)
    }

    fn base_snapshot() -> MissionSnapshot {
        MissionSnapshot {
            tick: Tick::new(4),
            mission: MissionSnapshotMission {
                status: MissionGoalStatus::InProgress,
                should_continue: true,
                progress: MissionProgress {
                    current_quantity: Quantity::new(1),
                    target_quantity: Quantity::new(10),
                    remaining_quantity: Quantity::new(9),
                },
                risk: MissionSnapshotRisk {
                    level: MissionRiskLevel::Nominal,
                    execution: MissionExecutionDisposition::Clear,
                },
                phase: None,
                phase_reason: None,
                outcome: None,
                outcome_reason: None,
            },
            workers: vec![MissionSnapshotWorker {
                worker_id: worker_id(1),
                role: WorkerRole::Miner,
                world_status: WorkerStatus::Active,
                stable_capabilities: Vec::new(),
                transient_allocation_status: None,
            }],
            task_executions: Vec::new(),
            resources: Vec::<MissionSnapshotResource>::new(),
            stockpiles: Vec::<MissionSnapshotStockpile>::new(),
            candidate_work: Vec::new(),
            allocations: Vec::<MissionSnapshotAllocation>::new(),
            skipped_allocations: Vec::<MissionSnapshotAllocationSkip>::new(),
            recent_rejections: Vec::new(),
        }
    }

    fn candidate(assignment: u64, task: u64) -> MissionSnapshotCandidateWork {
        MissionSnapshotCandidateWork {
            assignment_id: assignment_id(assignment),
            task_id: task_id(task),
            asset: AllocationAsset::ResourceNode(ResourceNodeId::new(1)),
            priority: AllocationTaskPriority::Primary,
            required_worker_role: WorkerRole::Miner,
            requirements: Vec::new(),
            dependencies: Vec::new(),
            blocked: false,
            unsafe_to_allocate: false,
        }
    }

    fn execution(
        assignment: u64,
        worker: u64,
        status: TaskExecutionStatus,
    ) -> MissionSnapshotTaskExecution {
        MissionSnapshotTaskExecution {
            assignment_id: assignment_id(assignment),
            task_id: task_id(assignment),
            worker_id: worker_id(worker),
            started_tick: Tick::new(1),
            required_duration: TaskDuration::new(3),
            progressed_ticks: TaskDuration::new(1),
            remaining_ticks: TaskDuration::new(2),
            status,
        }
    }

    #[test]
    fn same_snapshot_produces_same_ordered_proposals() {
        let mut snapshot = base_snapshot();
        snapshot.candidate_work = vec![candidate(20, 20), candidate(10, 10)];

        let first = generate_scripted_intelligence_proposals(&snapshot);
        let second = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(first, second);
        assert_eq!(
            first
                .proposals
                .iter()
                .map(|proposal| &proposal.proposal)
                .collect::<Vec<_>>(),
            vec![
                &ScriptedIntelligenceProposalKind::SuggestCandidateWork {
                    assignment_id: assignment_id(10),
                    task_id: task_id(10),
                },
                &ScriptedIntelligenceProposalKind::SuggestCandidateWork {
                    assignment_id: assignment_id(20),
                    task_id: task_id(20),
                },
            ]
        );
    }

    #[test]
    fn unsafe_active_work_proposes_interrupts_without_candidate_start() {
        let mut snapshot = base_snapshot();
        snapshot.mission.risk.execution = MissionExecutionDisposition::RiskBlocked;
        snapshot.mission.phase = Some(MissionPhase::Mitigate);
        snapshot.mission.phase_reason = Some(MissionPhaseReason::RiskBlocked);
        snapshot.task_executions = vec![
            execution(20, 2, TaskExecutionStatus::InProgress),
            execution(10, 1, TaskExecutionStatus::InProgress),
        ];
        snapshot.candidate_work = vec![candidate(30, 30)];

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(
            result
                .proposals
                .iter()
                .map(|proposal| &proposal.proposal)
                .collect::<Vec<_>>(),
            vec![
                &ScriptedIntelligenceProposalKind::InterruptUnsafeWork {
                    assignment_id: assignment_id(10),
                    worker_id: worker_id(1),
                },
                &ScriptedIntelligenceProposalKind::InterruptUnsafeWork {
                    assignment_id: assignment_id(20),
                    worker_id: worker_id(2),
                },
            ]
        );
        assert!(result
            .proposals
            .iter()
            .all(|proposal| proposal.requires_authority_route()));
    }

    #[test]
    fn blocked_snapshot_waits_without_starting_candidate_work() {
        let mut snapshot = base_snapshot();
        snapshot.mission.status = MissionGoalStatus::Blocked;
        snapshot.candidate_work = vec![candidate(10, 10)];

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(result.proposals.len(), 1);
        assert_eq!(
            result.proposals[0].proposal,
            ScriptedIntelligenceProposalKind::WaitForSafeConditions
        );
        assert_eq!(
            result.proposals[0].reason,
            ScriptedIntelligenceProposalReason::MissionBlocked
        );
        assert!(!result.proposals[0].requires_authority_route());
    }

    #[test]
    fn candidate_generation_filters_blocked_and_unsafe_candidates() {
        let mut snapshot = base_snapshot();
        let mut blocked = candidate(10, 10);
        blocked.blocked = true;
        let mut unsafe_candidate = candidate(20, 20);
        unsafe_candidate.unsafe_to_allocate = true;
        snapshot.candidate_work = vec![blocked, unsafe_candidate, candidate(30, 30)];

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(
            result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::SuggestCandidateWork {
                    assignment_id: assignment_id(30),
                    task_id: task_id(30),
                },
                ScriptedIntelligenceProposalReason::CandidateAvailable,
            )]
        );
    }

    #[test]
    fn skipped_candidate_cannot_bypass_capability_or_dependency_gates() {
        let mut snapshot = base_snapshot();
        snapshot.candidate_work = vec![candidate(10, 10), candidate(20, 20)];
        snapshot.skipped_allocations = vec![
            MissionSnapshotAllocationSkip {
                assignment_id: assignment_id(10),
                task_id: task_id(10),
                reason: AllocationSkipReason::IncompatibleCapability,
            },
            MissionSnapshotAllocationSkip {
                assignment_id: assignment_id(20),
                task_id: task_id(20),
                reason: AllocationSkipReason::DependencyPending,
            },
        ];

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(
            result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::WaitForSafeConditions,
                ScriptedIntelligenceProposalReason::NoSafeCandidate,
            )]
        );
    }

    #[test]
    fn interrupted_work_is_advisory_recovery_fact() {
        let mut snapshot = base_snapshot();
        snapshot.task_executions = vec![execution(10, 1, TaskExecutionStatus::Interrupted)];

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(
            result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::ReviewInterruptedWork {
                    assignment_id: assignment_id(10),
                    worker_id: worker_id(1),
                },
                ScriptedIntelligenceProposalReason::InterruptedWorkPresent,
            )]
        );
        assert!(result.proposals[0].requires_authority_route());
    }

    #[test]
    fn no_safe_candidate_waits_without_authority_route() {
        let snapshot = base_snapshot();

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(
            result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::WaitForSafeConditions,
                ScriptedIntelligenceProposalReason::NoSafeCandidate,
            )]
        );
        assert!(!result.proposals[0].requires_authority_route());
    }

    #[test]
    fn complete_or_terminal_outcomes_emit_noop_only() {
        let mut complete = base_snapshot();
        complete.mission.status = MissionGoalStatus::Satisfied;
        complete.candidate_work = vec![candidate(10, 10)];

        let mut terminal = base_snapshot();
        terminal.mission.outcome = Some(MissionOutcomeStatus::FailedObjective);
        terminal.mission.outcome_reason = Some(MissionOutcomeReason::MaxTickReached);
        terminal.candidate_work = vec![candidate(20, 20)];

        let complete_result = generate_scripted_intelligence_proposals(&complete);
        let terminal_result = generate_scripted_intelligence_proposals(&terminal);

        assert_eq!(
            complete_result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::NoOp,
                ScriptedIntelligenceProposalReason::MissionSatisfied,
            )]
        );
        assert_eq!(
            terminal_result.proposals,
            vec![super::proposal(
                ScriptedIntelligenceProposalKind::NoOp,
                ScriptedIntelligenceProposalReason::TerminalOutcome,
            )]
        );
    }

    #[test]
    fn proposal_generation_is_read_only_and_preserves_rejection_sources() {
        let mut snapshot = base_snapshot();
        snapshot.candidate_work = vec![candidate(10, 10)];
        snapshot.recent_rejections = vec![
            MissionSnapshotRejection {
                source: MissionSnapshotRejectionSource::Proposal,
                reason: "proposal_rejected",
            },
            MissionSnapshotRejection {
                source: MissionSnapshotRejectionSource::Risk,
                reason: "risk_blocked",
            },
        ];
        let before = snapshot.clone();

        let result = generate_scripted_intelligence_proposals(&snapshot);

        assert_eq!(snapshot, before);
        assert_eq!(result.proposals.len(), 1);
        assert_eq!(
            snapshot
                .recent_rejections
                .iter()
                .map(|rejection| rejection.source)
                .collect::<Vec<_>>(),
            vec![
                MissionSnapshotRejectionSource::Proposal,
                MissionSnapshotRejectionSource::Risk,
            ]
        );
    }
}
