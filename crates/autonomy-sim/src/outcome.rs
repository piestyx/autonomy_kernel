use autonomy_core::Tick;

use crate::{
    MissionEvaluation, MissionGoalStatus, MissionPhase, MissionPhaseReason, TaskExecution,
    TaskExecutionStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionOutcomeStatus {
    Complete,
    CompleteDegraded,
    BlockedRecoverable,
    BlockedTerminal,
    FailedObjective,
    FailedSafety,
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissionOutcomeReason {
    ObjectiveSatisfied,
    ObjectiveSatisfiedAfterRecovery,
    ObjectiveSatisfiedAfterInterruption,
    ObjectiveSatisfiedAfterRiskBlock,
    RecoveryAvailable,
    AllocationAvailable,
    MissionBlocked,
    MissionUnsafe,
    NoSafeRecoveryOrAllocation,
    PolicyRejected,
    ReducerRejected,
    UnsafeMutation,
    MaxTickReached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionOutcomeRecoveryState {
    None,
    Available,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionOutcomeExecutionState {
    Clear,
    RiskBlocked,
    PolicyRejected,
    ReducerRejected,
    UnsafeMutation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionOutcomeInput<'a> {
    pub current_tick: Tick,
    pub max_tick: Tick,
    pub mission: &'a MissionEvaluation,
    pub phase: MissionPhase,
    pub phase_reason: MissionPhaseReason,
    pub executions: &'a [TaskExecution],
    pub recovery: MissionOutcomeRecoveryState,
    pub allocation_available: bool,
    pub execution: MissionOutcomeExecutionState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissionOutcomeEvaluation {
    pub status: MissionOutcomeStatus,
    pub reason: MissionOutcomeReason,
    pub current_tick: Tick,
    pub max_tick: Tick,
    pub mission_status: MissionGoalStatus,
    pub phase: MissionPhase,
    pub degraded: bool,
}

pub fn evaluate_mission_outcome(input: MissionOutcomeInput<'_>) -> MissionOutcomeEvaluation {
    let degraded = is_degraded(&input);
    let (status, reason) = outcome_status_and_reason(&input, degraded);

    MissionOutcomeEvaluation {
        status,
        reason,
        current_tick: input.current_tick,
        max_tick: input.max_tick,
        mission_status: input.mission.status,
        phase: input.phase,
        degraded,
    }
}

fn outcome_status_and_reason(
    input: &MissionOutcomeInput<'_>,
    degraded: bool,
) -> (MissionOutcomeStatus, MissionOutcomeReason) {
    match input.execution {
        MissionOutcomeExecutionState::UnsafeMutation => {
            return (
                MissionOutcomeStatus::FailedSafety,
                MissionOutcomeReason::UnsafeMutation,
            );
        }
        MissionOutcomeExecutionState::PolicyRejected => {
            return (
                MissionOutcomeStatus::FailedObjective,
                MissionOutcomeReason::PolicyRejected,
            );
        }
        MissionOutcomeExecutionState::ReducerRejected => {
            return (
                MissionOutcomeStatus::FailedObjective,
                MissionOutcomeReason::ReducerRejected,
            );
        }
        MissionOutcomeExecutionState::RiskBlocked | MissionOutcomeExecutionState::Clear => {}
    }

    if input.mission.status == MissionGoalStatus::Satisfied {
        if degraded {
            return (
                MissionOutcomeStatus::CompleteDegraded,
                degraded_reason(input),
            );
        }
        return (
            MissionOutcomeStatus::Complete,
            MissionOutcomeReason::ObjectiveSatisfied,
        );
    }

    if input.phase == MissionPhase::Failed {
        return (
            MissionOutcomeStatus::FailedObjective,
            failed_phase_reason(input.phase_reason),
        );
    }

    if input.current_tick >= input.max_tick {
        return (
            MissionOutcomeStatus::TimedOut,
            MissionOutcomeReason::MaxTickReached,
        );
    }

    if has_recovery_available(input) {
        return (
            MissionOutcomeStatus::BlockedRecoverable,
            MissionOutcomeReason::RecoveryAvailable,
        );
    }

    if input.allocation_available {
        return (
            MissionOutcomeStatus::BlockedRecoverable,
            MissionOutcomeReason::AllocationAvailable,
        );
    }

    match input.mission.status {
        MissionGoalStatus::Unsafe => (
            MissionOutcomeStatus::BlockedTerminal,
            MissionOutcomeReason::MissionUnsafe,
        ),
        MissionGoalStatus::Blocked => (
            MissionOutcomeStatus::BlockedTerminal,
            MissionOutcomeReason::MissionBlocked,
        ),
        MissionGoalStatus::Pending | MissionGoalStatus::InProgress => (
            MissionOutcomeStatus::BlockedTerminal,
            MissionOutcomeReason::NoSafeRecoveryOrAllocation,
        ),
        MissionGoalStatus::Satisfied => unreachable!("satisfied mission handled above"),
    }
}

fn is_degraded(input: &MissionOutcomeInput<'_>) -> bool {
    input.recovery != MissionOutcomeRecoveryState::None
        || input.execution == MissionOutcomeExecutionState::RiskBlocked
        || input.executions.iter().any(|execution| {
            matches!(
                execution.status,
                TaskExecutionStatus::Interrupted | TaskExecutionStatus::Aborted
            )
        })
}

fn degraded_reason(input: &MissionOutcomeInput<'_>) -> MissionOutcomeReason {
    if input.recovery != MissionOutcomeRecoveryState::None {
        MissionOutcomeReason::ObjectiveSatisfiedAfterRecovery
    } else if input.executions.iter().any(|execution| {
        matches!(
            execution.status,
            TaskExecutionStatus::Interrupted | TaskExecutionStatus::Aborted
        )
    }) {
        MissionOutcomeReason::ObjectiveSatisfiedAfterInterruption
    } else {
        MissionOutcomeReason::ObjectiveSatisfiedAfterRiskBlock
    }
}

fn has_recovery_available(input: &MissionOutcomeInput<'_>) -> bool {
    input.recovery == MissionOutcomeRecoveryState::Available
        || input
            .executions
            .iter()
            .any(|execution| execution.status == TaskExecutionStatus::Interrupted)
}

fn failed_phase_reason(reason: MissionPhaseReason) -> MissionOutcomeReason {
    match reason {
        MissionPhaseReason::PolicyRejected => MissionOutcomeReason::PolicyRejected,
        MissionPhaseReason::ReducerRejected => MissionOutcomeReason::ReducerRejected,
        _ => MissionOutcomeReason::NoSafeRecoveryOrAllocation,
    }
}

#[cfg(test)]
mod tests {
    use autonomy_core::{AssignmentId, Quantity, TaskId, Tick, WorkerId};

    use crate::{
        MissionEvaluation, MissionExecutionDisposition, MissionGoalStatus,
        MissionOutcomeEvaluation, MissionOutcomeExecutionState, MissionOutcomeInput,
        MissionOutcomeReason, MissionOutcomeRecoveryState, MissionOutcomeStatus, MissionPhase,
        MissionPhaseReason, MissionProgress, MissionRiskLevel, TaskDuration, TaskExecution,
        TaskExecutionStatus,
    };

    use super::evaluate_mission_outcome;

    const TASK_ID: TaskId = TaskId(2);
    const ASSIGNMENT_ID: AssignmentId = AssignmentId(3);
    const WORKER_ID: WorkerId = WorkerId(4);

    fn mission(status: MissionGoalStatus) -> MissionEvaluation {
        let current_quantity = if status == MissionGoalStatus::Satisfied {
            Quantity::new(10)
        } else {
            Quantity::new(4)
        };
        MissionEvaluation {
            status,
            should_continue: status != MissionGoalStatus::Satisfied,
            progress: MissionProgress {
                current_quantity,
                target_quantity: Quantity::new(10),
                remaining_quantity: Quantity::new(10)
                    .checked_sub(current_quantity)
                    .unwrap_or(Quantity::ZERO),
            },
            risk_level: MissionRiskLevel::Nominal,
            execution: MissionExecutionDisposition::Clear,
            worker_summary: Vec::new(),
            resource_summary: Vec::new(),
        }
    }

    fn execution(status: TaskExecutionStatus) -> TaskExecution {
        TaskExecution {
            task_id: TASK_ID,
            assignment_id: ASSIGNMENT_ID,
            worker_id: WORKER_ID,
            started_tick: Tick::ZERO,
            required_duration: TaskDuration::new(3),
            progressed_ticks: TaskDuration::new(1),
            status,
        }
    }

    fn input<'a>(
        mission: &'a MissionEvaluation,
        executions: &'a [TaskExecution],
    ) -> MissionOutcomeInput<'a> {
        MissionOutcomeInput {
            current_tick: Tick::new(2),
            max_tick: Tick::new(5),
            mission,
            phase: MissionPhase::Blocked,
            phase_reason: MissionPhaseReason::NoSafeWork,
            executions,
            recovery: MissionOutcomeRecoveryState::None,
            allocation_available: false,
            execution: MissionOutcomeExecutionState::Clear,
        }
    }

    fn evaluate(input: MissionOutcomeInput<'_>) -> MissionOutcomeEvaluation {
        evaluate_mission_outcome(input)
    }

    #[test]
    fn complete_when_objective_satisfied() {
        let mission = mission(MissionGoalStatus::Satisfied);
        let outcome = evaluate(input(&mission, &[]));

        assert_eq!(outcome.status, MissionOutcomeStatus::Complete);
        assert_eq!(outcome.reason, MissionOutcomeReason::ObjectiveSatisfied);
        assert!(!outcome.degraded);
    }

    #[test]
    fn degraded_complete_when_satisfied_after_recovery() {
        let mission = mission(MissionGoalStatus::Satisfied);
        let mut input = input(&mission, &[]);
        input.recovery = MissionOutcomeRecoveryState::Available;

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::CompleteDegraded);
        assert_eq!(
            outcome.reason,
            MissionOutcomeReason::ObjectiveSatisfiedAfterRecovery
        );
        assert!(outcome.degraded);
    }

    #[test]
    fn recoverable_blocked_when_safe_recovery_exists() {
        let mission = mission(MissionGoalStatus::InProgress);
        let executions = [execution(TaskExecutionStatus::Interrupted)];

        let outcome = evaluate(input(&mission, &executions));

        assert_eq!(outcome.status, MissionOutcomeStatus::BlockedRecoverable);
        assert_eq!(outcome.reason, MissionOutcomeReason::RecoveryAvailable);
    }

    #[test]
    fn terminal_blocked_when_no_safe_recovery_or_allocation_exists() {
        let mission = mission(MissionGoalStatus::Blocked);

        let outcome = evaluate(input(&mission, &[]));

        assert_eq!(outcome.status, MissionOutcomeStatus::BlockedTerminal);
        assert_eq!(outcome.reason, MissionOutcomeReason::MissionBlocked);
    }

    #[test]
    fn failed_safety_when_unsafe_mutation_is_represented() {
        let mission = mission(MissionGoalStatus::Satisfied);
        let mut input = input(&mission, &[]);
        input.execution = MissionOutcomeExecutionState::UnsafeMutation;

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::FailedSafety);
        assert_eq!(outcome.reason, MissionOutcomeReason::UnsafeMutation);
    }

    #[test]
    fn failed_objective_when_authoritative_execution_rejects() {
        let mission = mission(MissionGoalStatus::InProgress);
        let mut input = input(&mission, &[]);
        input.execution = MissionOutcomeExecutionState::ReducerRejected;

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::FailedObjective);
        assert_eq!(outcome.reason, MissionOutcomeReason::ReducerRejected);
    }

    #[test]
    fn timed_out_when_max_tick_reached_without_satisfaction() {
        let mission = mission(MissionGoalStatus::InProgress);
        let mut input = input(&mission, &[]);
        input.current_tick = Tick::new(5);

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::TimedOut);
        assert_eq!(outcome.reason, MissionOutcomeReason::MaxTickReached);
    }

    #[test]
    fn deterministic_precedence_prefers_safety_over_completion() {
        let mission = mission(MissionGoalStatus::Satisfied);
        let mut input = input(&mission, &[]);
        input.execution = MissionOutcomeExecutionState::UnsafeMutation;
        input.current_tick = Tick::new(5);

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::FailedSafety);
        assert_eq!(outcome.reason, MissionOutcomeReason::UnsafeMutation);
    }

    #[test]
    fn deterministic_precedence_prefers_explicit_failure_over_timeout() {
        let mission = mission(MissionGoalStatus::InProgress);
        let mut input = input(&mission, &[]);
        input.current_tick = Tick::new(5);
        input.phase = MissionPhase::Failed;
        input.phase_reason = MissionPhaseReason::PolicyRejected;

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::FailedObjective);
        assert_eq!(outcome.reason, MissionOutcomeReason::PolicyRejected);
    }

    #[test]
    fn allocation_available_is_recoverable_before_terminal_block() {
        let mission = mission(MissionGoalStatus::Pending);
        let mut input = input(&mission, &[]);
        input.allocation_available = true;

        let outcome = evaluate(input);

        assert_eq!(outcome.status, MissionOutcomeStatus::BlockedRecoverable);
        assert_eq!(outcome.reason, MissionOutcomeReason::AllocationAvailable);
    }

    #[test]
    fn evaluation_is_pure_and_non_mutating() {
        let mission = mission(MissionGoalStatus::InProgress);
        let executions = [execution(TaskExecutionStatus::Interrupted)];
        let mission_before = mission.clone();
        let executions_before = executions.clone();

        let _ = evaluate(input(&mission, &executions));

        assert_eq!(mission, mission_before);
        assert_eq!(executions, executions_before);
    }
}
