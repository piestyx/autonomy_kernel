use std::collections::BTreeMap;

use autonomy_core::{
    AssignmentId, DecisionId, ObjectiveId, Position, Quantity, ResourceNodeId, StorageId, TaskId,
    Tick, WorkerId,
};
use autonomy_replay::{
    gate_task_execution_risk, parse_validate_and_record_proposal, record_action_with_policy,
    record_adapter_action_request_observed, record_adapter_action_result_observed,
    record_adapter_declaration_observed, record_adapter_rejection_observed, record_risk_assessed,
    replay_events, CommandSource, ControllerExecutionInput, ControllerExecutionStatus,
    DelayedCommandQueue, EventKind, EventLog, ExecutionError, OperatorCommand,
    TaskExecutionRiskGate, TaskRiskProjection, TelemetryState,
};
use autonomy_sim::{
    accepted_proposal_to_plan, allocate_resources, apply_action, build_mission_snapshot,
    convert_adapter_result_to_worker_action, evaluate_local_autonomy_with_context,
    evaluate_mission_goal, evaluate_mission_outcome, evaluate_task_recovery,
    generate_scripted_intelligence_proposals, select_plan_templates, selected_template_candidates,
    simulate_worker_adapter_request, ActionPolicy, AllocationCandidateTask, AllocationResult,
    AllocationTaskPriority, AllocationWorker, AllocationWorkerStatus, Assignment,
    CapabilityContext, CapabilityRequirement, ControllerDecisionReason, ControllerDecisionType,
    ControllerRiskState, DependencyContext, DependencyId, DependencyRequirementStatus,
    LocalAutonomyDecision, MissionContinuationCondition, MissionExecutionDisposition, MissionGoal,
    MissionGoalKind, MissionOutcomeExecutionState, MissionOutcomeInput, MissionOutcomeReason,
    MissionOutcomeRecoveryState, MissionOutcomeStatus, MissionPhase, MissionPhaseReason,
    MissionRiskLevel, MissionSafetyPriority, MissionSnapshotInput, PlanTemplate, PlanTemplateId,
    PlanTemplateKind, ProposalPlanIds, ProposalRejection, ResourceKind, ResourceNode,
    ResumeEligibility, ScriptedIntelligenceProposalKind, Storage, Task, TaskDependency,
    TaskDuration, TaskKind, TaskRecoveryDecisionType, TaskRecoveryMode, TaskRecoveryReason,
    TaskRecoveryRiskState, Worker, WorkerAction, WorkerAdapterAction, WorkerAdapterActionKind,
    WorkerAdapterActionRequest, WorkerAdapterActionResult, WorkerAdapterActionStatus,
    WorkerAdapterDeclaration, WorkerAdapterId, WorkerAdapterRef, WorkerAdapterRejectionReason,
    WorkerCapability, WorkerRole, WorkerStatus, WorldState,
};

const OBJECTIVE_ID: ObjectiveId = ObjectiveId(9100);
const DECISION_ID: DecisionId = DecisionId(9101);
const TASK_ID: TaskId = TaskId(9102);
const SECOND_TASK_ID: TaskId = TaskId(9103);
const ASSIGNMENT_ID: AssignmentId = AssignmentId(9104);
const PREREQUISITE_ASSIGNMENT_ID: AssignmentId = AssignmentId(9106);
const WORKER_ID: WorkerId = WorkerId(1);
const BACKUP_WORKER_ID: WorkerId = WorkerId(2);
const NODE_ID: ResourceNodeId = ResourceNodeId(1);
const STORAGE_ID: StorageId = StorageId(1);

fn world() -> WorldState {
    let mut state = WorldState::new();
    state
        .workers
        .insert(WORKER_ID, worker(WORKER_ID, WorkerStatus::Active));
    state.resource_nodes.insert(
        NODE_ID,
        ResourceNode {
            id: NODE_ID,
            kind: ResourceKind::Iron,
            position: Position::new(1, 0),
            remaining: Quantity::new(50),
        },
    );
    state.storage.insert(
        STORAGE_ID,
        Storage {
            id: STORAGE_ID,
            position: Position::new(0, 0),
            inventory: BTreeMap::from([(ResourceKind::Iron, Quantity::ZERO)]),
        },
    );
    state
}

fn worker(id: WorkerId, status: WorkerStatus) -> Worker {
    Worker {
        id,
        role: WorkerRole::Miner,
        position: Position::new(0, 0),
        battery: Quantity::new(10),
        carried: None,
        status,
    }
}

fn goal() -> MissionGoal {
    MissionGoal {
        id: OBJECTIVE_ID,
        name: "control-regression",
        kind: MissionGoalKind::MaintainStockpile {
            storage_id: STORAGE_ID,
            resource: ResourceKind::Iron,
            target_quantity: Quantity::new(10),
        },
        safety: MissionSafetyPriority::CautionAllowed,
        continuation: MissionContinuationCondition::WhileFeasible,
        required_worker_role: WorkerRole::Miner,
    }
}

fn mission(state: &WorldState) -> autonomy_sim::MissionEvaluation {
    evaluate_mission_goal(
        state,
        &goal(),
        MissionRiskLevel::Nominal,
        MissionExecutionDisposition::Clear,
    )
}

fn task(id: TaskId) -> Task {
    Task {
        id,
        objective_id: OBJECTIVE_ID,
        decision_id: Some(DECISION_ID),
        kind: TaskKind::MineResource {
            resource: ResourceKind::Iron,
            quantity: Quantity::new(10),
            node_id: NODE_ID,
        },
    }
}

fn candidate(
    assignment_id: AssignmentId,
    task: Task,
    requirements: Vec<CapabilityRequirement>,
    dependencies: Vec<TaskDependency>,
) -> AllocationCandidateTask {
    AllocationCandidateTask {
        assignment_id,
        task,
        required_worker_role: WorkerRole::Miner,
        requirements,
        dependencies,
        priority: AllocationTaskPriority::Primary,
        blocked: false,
        unsafe_to_allocate: false,
    }
}

fn worker_input(
    worker_id: WorkerId,
    status: AllocationWorkerStatus,
    capabilities: Vec<WorkerCapability>,
) -> AllocationWorker {
    AllocationWorker {
        worker_id,
        role: WorkerRole::Miner,
        status,
        capabilities,
    }
}

fn mine_requirement() -> CapabilityRequirement {
    CapabilityRequirement::new(WorkerCapability::Mine)
}

fn assignment() -> Assignment {
    Assignment {
        id: ASSIGNMENT_ID,
        task_id: TASK_ID,
        worker_id: WORKER_ID,
    }
}

fn empty_allocation() -> AllocationResult {
    AllocationResult {
        allocations: Vec::new(),
        skipped: Vec::new(),
    }
}

fn permissive_policy() -> ActionPolicy {
    ActionPolicy {
        min_battery_reserve: Some(Quantity::ZERO),
        allow_disable_worker: true,
        allow_repair_worker: true,
        max_mine_quantity: Some(Quantity::new(10)),
    }
}

fn valid_proposal_text() -> &'static str {
    "objective=maintain_stockpile\nresource=iron\nminimum=10\nworker_id=1\nresource_node_id=1\nstorage_id=1\nmine_quantity=10"
}

fn unknown_worker_proposal_text() -> &'static str {
    "objective=maintain_stockpile\nresource=iron\nminimum=10\nworker_id=999\nresource_node_id=1\nstorage_id=1\nmine_quantity=10"
}

fn has_worker_execution_event(log: &EventLog) -> bool {
    log.events().iter().any(|event| {
        matches!(
            event.kind,
            EventKind::RiskAssessed { .. }
                | EventKind::PolicyAccepted { .. }
                | EventKind::PolicyRejected { .. }
                | EventKind::ActionRequested { .. }
                | EventKind::ActionApplied { .. }
                | EventKind::ActionRejected { .. }
                | EventKind::RiskBlockedAction { .. }
        )
    })
}

fn has_lifecycle_record_event(log: &EventLog) -> bool {
    log.events().iter().any(|event| {
        matches!(
            event.kind,
            EventKind::ObjectiveAccepted { .. }
                | EventKind::DecisionEmitted { .. }
                | EventKind::TaskCreated { .. }
                | EventKind::TaskAssigned { .. }
        )
    })
}

fn start_action() -> WorkerAction {
    WorkerAction::StartTask {
        task_id: TASK_ID,
        assignment_id: ASSIGNMENT_ID,
        worker_id: WORKER_ID,
        required_duration: TaskDuration::new(3),
    }
}

fn progress_action() -> WorkerAction {
    WorkerAction::ProgressTask {
        assignment_id: ASSIGNMENT_ID,
        worker_id: WORKER_ID,
    }
}

fn started_and_progressed_world() -> WorldState {
    let state = apply_action(&world(), &start_action()).expect("start task applies");
    apply_action(&state, &progress_action()).expect("progress task applies")
}

fn interrupted_world() -> WorldState {
    let state = started_and_progressed_world();
    apply_action(
        &state,
        &WorkerAction::InterruptTask {
            assignment_id: ASSIGNMENT_ID,
            worker_id: WORKER_ID,
        },
    )
    .expect("interrupt task applies")
}

#[test]
fn unsafe_task_never_progresses_after_risk_block() {
    let state = started_and_progressed_world();
    let before = state
        .task_executions
        .get(&ASSIGNMENT_ID)
        .expect("execution exists")
        .clone();
    let decision = LocalAutonomyDecision {
        decision: ControllerDecisionType::ContinueActiveWork {
            assignment_id: ASSIGNMENT_ID,
            worker_id: WORKER_ID,
        },
        reason: ControllerDecisionReason::ContinueAllowed,
    };
    let projections = [TaskRiskProjection {
        assignment_id: ASSIGNMENT_ID,
        projected_action: WorkerAction::Mine {
            worker_id: WORKER_ID,
            node_id: NODE_ID,
            quantity: Quantity::new(10),
        },
    }];
    let telemetry = TelemetryState {
        power_margin: autonomy_replay::PowerMargin::Critical,
        ..TelemetryState::default()
    };
    let mut log = EventLog::new();

    let result = autonomy_replay::execute_controller_decisions(
        &state,
        &mut log,
        ControllerExecutionInput {
            mission: &mission(&state),
            risk: ControllerRiskState::Caution,
            allocation: &empty_allocation(),
            capability_context: &CapabilityContext::default(),
            dependency_context: &DependencyContext::default(),
            telemetry: &telemetry,
            policy: &permissive_policy(),
            task_risk_projections: &projections,
        },
        vec![decision],
    );

    assert_eq!(
        result.outcomes[0].status,
        ControllerExecutionStatus::RiskBlocked
    );
    assert_eq!(result.final_state, state);
    assert_eq!(
        result
            .final_state
            .task_executions
            .get(&ASSIGNMENT_ID)
            .expect("execution remains")
            .progressed_ticks,
        before.progressed_ticks
    );
}

#[test]
fn risk_block_happens_before_reducer_mutation() {
    let state = world();
    let action = start_action();
    let telemetry = TelemetryState {
        power_margin: autonomy_replay::PowerMargin::Critical,
        ..TelemetryState::default()
    };

    let gate = gate_task_execution_risk(
        &telemetry,
        &action,
        Some(&WorkerAction::Mine {
            worker_id: WORKER_ID,
            node_id: NODE_ID,
            quantity: Quantity::new(10),
        }),
    );

    assert!(matches!(gate, TaskExecutionRiskGate::Blocked { .. }));
    assert!(!state.task_executions.contains_key(&ASSIGNMENT_ID));
}

#[test]
fn policy_rejection_remains_distinct_from_risk_block() {
    let state = world();
    let action = WorkerAction::Mine {
        worker_id: WORKER_ID,
        node_id: NODE_ID,
        quantity: Quantity::new(10),
    };
    let gate = gate_task_execution_risk(&TelemetryState::default(), &action, None);
    let policy = ActionPolicy {
        max_mine_quantity: Some(Quantity::new(1)),
        ..permissive_policy()
    };
    let mut log = EventLog::new();

    let result = record_action_with_policy(&state, &mut log, action, None, &policy);

    assert!(matches!(gate, TaskExecutionRiskGate::Allowed { .. }));
    assert!(matches!(result, Err(ExecutionError::Policy(_))));
}

#[test]
fn reducer_invalidity_remains_distinct_from_policy_and_risk() {
    let state = world();
    let action = WorkerAction::Mine {
        worker_id: WORKER_ID,
        node_id: ResourceNodeId::new(999),
        quantity: Quantity::new(1),
    };
    let gate = gate_task_execution_risk(&TelemetryState::default(), &action, None);
    let mut log = EventLog::new();

    let result = record_action_with_policy(&state, &mut log, action, None, &permissive_policy());

    assert!(matches!(gate, TaskExecutionRiskGate::Allowed { .. }));
    assert!(matches!(result, Err(ExecutionError::Sim(_))));
}

#[test]
fn policy_denied_action_is_not_reducer_attempted() {
    let state = world();
    let action = WorkerAction::Mine {
        worker_id: WORKER_ID,
        node_id: NODE_ID,
        quantity: Quantity::new(10),
    };
    let policy = ActionPolicy {
        max_mine_quantity: Some(Quantity::new(1)),
        ..permissive_policy()
    };
    let mut log = EventLog::new();

    let result = record_action_with_policy(&state, &mut log, action, None, &policy);

    assert!(matches!(result, Err(ExecutionError::Policy(_))));
    assert_eq!(state, world());
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::PolicyRejected { .. })));
    assert!(!log.events().iter().any(|event| matches!(
        event.kind,
        EventKind::ActionRequested { .. }
            | EventKind::ActionApplied { .. }
            | EventKind::ActionRejected { .. }
    )));
}

#[test]
fn mechanically_invalid_action_is_reducer_rejected_after_earlier_gates_pass() {
    let state = world();
    let action = WorkerAction::Mine {
        worker_id: WORKER_ID,
        node_id: ResourceNodeId::new(999),
        quantity: Quantity::new(1),
    };
    let gate = gate_task_execution_risk(&TelemetryState::default(), &action, None);
    let mut log = EventLog::new();

    let result = record_action_with_policy(&state, &mut log, action, None, &permissive_policy());

    assert!(matches!(gate, TaskExecutionRiskGate::Allowed { .. }));
    assert!(matches!(result, Err(ExecutionError::Sim(_))));
    assert_eq!(state, world());
    assert!(matches!(
        log.events()[0].kind,
        EventKind::PolicyAccepted { .. }
    ));
    assert!(matches!(
        log.events()[1].kind,
        EventKind::ActionRequested { .. }
    ));
    assert!(matches!(
        log.events()[2].kind,
        EventKind::ActionRejected { .. }
    ));
    assert!(!log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::RiskBlockedAction { .. })));
}

#[test]
fn rejected_proposal_does_not_create_lifecycle_records_or_actions() {
    let state = world();
    let mut log = EventLog::new();

    let result =
        parse_validate_and_record_proposal(&state, &mut log, unknown_worker_proposal_text());

    assert!(matches!(result, Err(ProposalRejection::Validation(_))));
    assert_eq!(
        replay_events(&state, log.events()).expect("proposal rejection should replay inertly"),
        state
    );
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ProposalRejected { .. })));
    assert!(!log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ProposalAccepted { .. })));
    assert!(!has_lifecycle_record_event(&log));
    assert!(!has_worker_execution_event(&log));
}

#[test]
fn accepted_proposal_creates_inert_plan_data_without_worker_execution() {
    let state = world();
    let before = state.clone();
    let mut log = EventLog::new();

    let proposal = parse_validate_and_record_proposal(&state, &mut log, valid_proposal_text())
        .expect("proposal should validate");
    let plan = accepted_proposal_to_plan(
        &proposal,
        ProposalPlanIds {
            objective_id: OBJECTIVE_ID,
            decision_id: DECISION_ID,
            mine_task_id: TASK_ID,
            mine_assignment_id: ASSIGNMENT_ID,
            deposit_task_id: SECOND_TASK_ID,
            deposit_assignment_id: PREREQUISITE_ASSIGNMENT_ID,
        },
    );

    assert_eq!(state, before);
    assert_eq!(plan.mine_assignment.worker_id, WORKER_ID);
    assert_eq!(
        replay_events(&state, log.events()).expect("proposal acceptance should replay inertly"),
        state
    );
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ProposalAccepted { .. })));
    assert!(!has_lifecycle_record_event(&log));
    assert!(!has_worker_execution_event(&log));
}

#[test]
fn controller_harness_mutates_only_via_reducer_event_path() {
    let state = world();
    let allocation = AllocationResult {
        allocations: vec![autonomy_sim::ResourceAllocation {
            assignment: assignment(),
            task: task(TASK_ID),
            asset: autonomy_sim::AllocationAsset::ResourceNode(NODE_ID),
            worker_capabilities: vec![WorkerCapability::Mine],
            task_requirements: vec![mine_requirement()],
            dependencies: Vec::new(),
        }],
        skipped: Vec::new(),
    };
    let capability_context = CapabilityContext::from_allocation_result(&allocation);
    let dependency_context = DependencyContext::from_allocation_result(&allocation);
    let decision = LocalAutonomyDecision {
        decision: ControllerDecisionType::StartAllocatedWork {
            assignment: assignment(),
            task: task(TASK_ID),
            required_duration: TaskDuration::new(3),
        },
        reason: ControllerDecisionReason::AllocationAvailable,
    };
    let mut log = EventLog::new();

    let result = autonomy_replay::execute_controller_decisions(
        &state,
        &mut log,
        ControllerExecutionInput {
            mission: &mission(&state),
            risk: ControllerRiskState::Nominal,
            allocation: &allocation,
            capability_context: &capability_context,
            dependency_context: &dependency_context,
            telemetry: &TelemetryState::default(),
            policy: &permissive_policy(),
            task_risk_projections: &[],
        },
        vec![decision],
    );

    assert!(!state.task_executions.contains_key(&ASSIGNMENT_ID));
    assert_eq!(
        result.outcomes[0].status,
        ControllerExecutionStatus::Applied
    );
    assert!(result
        .final_state
        .task_executions
        .contains_key(&ASSIGNMENT_ID));
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
}

#[test]
fn controller_decision_evaluation_is_inert_until_harness_executes() {
    let state = world();
    let before = state.clone();
    let allocation = AllocationResult {
        allocations: vec![autonomy_sim::ResourceAllocation {
            assignment: assignment(),
            task: task(TASK_ID),
            asset: autonomy_sim::AllocationAsset::ResourceNode(NODE_ID),
            worker_capabilities: vec![WorkerCapability::Mine],
            task_requirements: vec![mine_requirement()],
            dependencies: Vec::new(),
        }],
        skipped: Vec::new(),
    };
    let capability_context = CapabilityContext::from_allocation_result(&allocation);
    let dependency_context = DependencyContext::from_allocation_result(&allocation);

    let decisions = evaluate_local_autonomy_with_context(
        &state,
        &mission(&state),
        ControllerRiskState::Nominal,
        &allocation,
        &capability_context,
        &dependency_context,
    );

    assert_eq!(state, before);
    assert!(state.task_executions.is_empty());
    assert!(decisions.decisions.iter().any(|decision| {
        matches!(
            decision.decision,
            ControllerDecisionType::StartAllocatedWork { .. }
        )
    }));

    let mut log = EventLog::new();
    let result = autonomy_replay::execute_controller_decisions(
        &state,
        &mut log,
        ControllerExecutionInput {
            mission: &mission(&state),
            risk: ControllerRiskState::Nominal,
            allocation: &allocation,
            capability_context: &capability_context,
            dependency_context: &dependency_context,
            telemetry: &TelemetryState::default(),
            policy: &permissive_policy(),
            task_risk_projections: &[],
        },
        decisions.decisions,
    );

    assert!(result
        .final_state
        .task_executions
        .contains_key(&ASSIGNMENT_ID));
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
}

#[test]
fn mission_snapshot_does_not_mutate_world_or_event_log() {
    let state = world();
    let before = state.clone();
    let mission = mission(&state);
    let log = EventLog::new();
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Mine],
    )];
    let candidates = [candidate(
        ASSIGNMENT_ID,
        task(TASK_ID),
        vec![mine_requirement()],
        Vec::new(),
    )];

    let snapshot = build_mission_snapshot(MissionSnapshotInput {
        state: &state,
        mission: &mission,
        phase: None,
        outcome: None,
        allocation: None,
        workers: &workers,
        candidate_tasks: &candidates,
        recent_rejections: &[],
    });

    assert_eq!(state, before);
    assert!(log.events().is_empty());
    assert_eq!(snapshot.tick, state.tick);
    assert_eq!(snapshot.candidate_work.len(), 1);
    assert!(snapshot.allocations.is_empty());
    assert!(!has_worker_execution_event(&log));
}

#[test]
fn scripted_snapshot_proposal_is_advisory_until_kernel_routing() {
    let state = world();
    let before = state.clone();
    let mission = mission(&state);
    let log = EventLog::new();
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Mine],
    )];
    let candidates = [candidate(
        ASSIGNMENT_ID,
        task(TASK_ID),
        vec![mine_requirement()],
        Vec::new(),
    )];
    let snapshot = build_mission_snapshot(MissionSnapshotInput {
        state: &state,
        mission: &mission,
        phase: None,
        outcome: None,
        allocation: None,
        workers: &workers,
        candidate_tasks: &candidates,
        recent_rejections: &[],
    });

    let proposals = generate_scripted_intelligence_proposals(&snapshot);

    assert_eq!(state, before);
    assert!(log.events().is_empty());
    assert_eq!(proposals.proposals.len(), 1);
    assert!(matches!(
        proposals.proposals[0].proposal,
        ScriptedIntelligenceProposalKind::SuggestCandidateWork {
            assignment_id: ASSIGNMENT_ID,
            task_id: TASK_ID,
        }
    ));
    assert!(proposals.proposals[0].requires_authority_route());
    assert!(state.task_executions.is_empty());
    assert!(!has_worker_execution_event(&log));
}

#[test]
fn template_candidates_are_candidate_only_until_allocation_and_controller_gates() {
    let state = world();
    let before = state.clone();
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Mine],
    )];
    let template = PlanTemplate {
        id: PlanTemplateId::new(1),
        kind: PlanTemplateKind::GenericOrderedWork,
        priority: 0,
        candidates: vec![candidate(
            ASSIGNMENT_ID,
            task(TASK_ID),
            vec![mine_requirement()],
            Vec::new(),
        )],
    };

    let selection = select_plan_templates(&state, &mission(&state), &workers, &[template]);
    let candidates = selected_template_candidates(&selection);

    assert_eq!(state, before);
    assert_eq!(candidates.len(), 1);
    assert!(state.task_executions.is_empty());

    let allocation = allocate_resources(&state, &mission(&state), &workers, &candidates);
    let capability_context = CapabilityContext::from_allocation_inputs(&workers, &candidates);
    let dependency_context = DependencyContext::from_candidate_tasks(&candidates);
    let decisions = evaluate_local_autonomy_with_context(
        &state,
        &mission(&state),
        ControllerRiskState::Nominal,
        &allocation,
        &capability_context,
        &dependency_context,
    );

    assert_eq!(state, before);
    assert!(decisions.decisions.iter().any(|decision| {
        matches!(
            decision.decision,
            ControllerDecisionType::StartAllocatedWork { .. }
        )
    }));
}

#[test]
fn ineligible_template_candidate_cannot_bypass_capability_or_dependency_gates() {
    let mut state = world();
    state = apply_action(
        &state,
        &WorkerAction::StartTask {
            task_id: SECOND_TASK_ID,
            assignment_id: PREREQUISITE_ASSIGNMENT_ID,
            worker_id: WORKER_ID,
            required_duration: TaskDuration::new(3),
        },
    )
    .expect("prerequisite task starts");
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Transport],
    )];
    let template = PlanTemplate {
        id: PlanTemplateId::new(2),
        kind: PlanTemplateKind::GenericOrderedWork,
        priority: 0,
        candidates: vec![candidate(
            ASSIGNMENT_ID,
            task(TASK_ID),
            vec![mine_requirement()],
            vec![TaskDependency {
                id: DependencyId::new(1),
                prerequisite_assignment_id: PREREQUISITE_ASSIGNMENT_ID,
                required_status: DependencyRequirementStatus::Completed,
            }],
        )],
    };

    let selection = select_plan_templates(&state, &mission(&state), &workers, &[template]);
    let candidates = selected_template_candidates(&selection);
    let allocation = allocate_resources(&state, &mission(&state), &workers, &candidates);
    let capability_context = CapabilityContext::from_allocation_inputs(&workers, &candidates);
    let dependency_context = DependencyContext::from_candidate_tasks(&candidates);
    let decisions = evaluate_local_autonomy_with_context(
        &state,
        &mission(&state),
        ControllerRiskState::Nominal,
        &allocation,
        &capability_context,
        &dependency_context,
    );

    assert!(candidates.is_empty());
    assert!(allocation.allocations.is_empty());
    assert!(decisions.decisions.iter().all(|decision| {
        !matches!(
            decision.decision,
            ControllerDecisionType::StartAllocatedWork { .. }
        )
    }));
}

#[test]
fn worker_adapter_contract_cannot_bypass_kernel_event_path() {
    let state = world();
    let declaration = WorkerAdapterDeclaration::new(
        WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID),
        vec![WorkerCapability::Mine],
        vec![WorkerAdapterActionKind::Move],
    );
    let request = WorkerAdapterActionRequest {
        adapter: WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID),
        action: WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        },
    };
    let mut log = EventLog::new();

    let action = autonomy_sim::validate_worker_adapter_request(&declaration, &request)
        .expect("supported adapter request should validate");
    let gate = gate_task_execution_risk(&TelemetryState::default(), &action, None);

    assert!(matches!(gate, TaskExecutionRiskGate::Allowed { .. }));
    assert_eq!(state, world());

    let final_state =
        record_action_with_policy(&state, &mut log, action, None, &permissive_policy())
            .expect("kernel path should apply valid adapter-derived action");

    assert_ne!(final_state, state);
    assert!(log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));
    assert_eq!(
        replay_events(&state, log.events()).expect("adapter-derived event stream should replay"),
        final_state
    );
}

#[test]
fn worker_adapter_evidence_events_are_inert_until_kernel_execution_path() {
    let state = world();
    let adapter = WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID);
    let declaration = WorkerAdapterDeclaration::new(
        adapter,
        vec![WorkerCapability::Mine],
        vec![WorkerAdapterActionKind::Move],
    );
    let request = WorkerAdapterActionRequest {
        adapter,
        action: WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        },
    };
    let mut log = EventLog::new();
    let result = simulate_worker_adapter_request(&declaration, &request)
        .expect("supported request should produce simulated adapter evidence");

    record_adapter_action_result_observed(&mut log, state.tick, result);
    record_adapter_rejection_observed(
        &mut log,
        state.tick,
        adapter,
        WorkerAdapterRejectionReason::UnsupportedActionKind {
            kind: WorkerAdapterActionKind::Deposit,
        },
    );

    assert_eq!(state, world());
    assert_eq!(
        replay_events(&state, log.events()).expect("adapter evidence replay should be inert"),
        state
    );
    assert!(!log.events().iter().any(|event| matches!(
        event.kind,
        EventKind::ActionRequested { .. }
            | EventKind::ActionApplied { .. }
            | EventKind::PolicyRejected { .. }
            | EventKind::RiskBlockedAction { .. }
            | EventKind::ActionRejected { .. }
    )));
}

#[test]
fn invalid_adapter_conversion_fails_before_risk_policy_or_reducer() {
    let state = world();
    let adapter = WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID);
    let declaration = WorkerAdapterDeclaration::new(
        adapter,
        vec![WorkerCapability::Mine],
        vec![WorkerAdapterActionKind::Move],
    );
    let request = WorkerAdapterActionRequest {
        adapter,
        action: WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        },
    };
    let mismatched_result = WorkerAdapterActionResult {
        request: WorkerAdapterActionRequest {
            adapter,
            action: WorkerAdapterAction::Deposit {
                storage_id: STORAGE_ID,
            },
        },
        status: WorkerAdapterActionStatus::Completed,
    };
    let mut log = EventLog::new();

    record_adapter_action_request_observed(&mut log, state.tick, request.clone());
    record_adapter_action_result_observed(&mut log, state.tick, mismatched_result.clone());
    let converted =
        convert_adapter_result_to_worker_action(&declaration, &request, &mismatched_result);

    assert_eq!(
        converted,
        Err(WorkerAdapterRejectionReason::ResultActionKindMismatch {
            expected: WorkerAdapterActionKind::Move,
            actual: WorkerAdapterActionKind::Deposit,
        })
    );
    assert_eq!(
        replay_events(&state, log.events())
            .expect("invalid adapter evidence should replay inertly"),
        state
    );
    assert!(!has_worker_execution_event(&log));
    assert_eq!(state, world());
}

#[test]
fn redirected_move_rejects_the_original_completion_before_execution() {
    let state = world();
    let adapter = WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID);
    let declaration = WorkerAdapterDeclaration::new(
        adapter,
        vec![WorkerCapability::Transport],
        vec![WorkerAdapterActionKind::Move],
    );
    let movement = |x| WorkerAdapterActionRequest {
        adapter,
        action: WorkerAdapterAction::Move {
            to: Position::new(x, 0),
        },
    };
    let redirected = movement(-1);
    let original_result = simulate_worker_adapter_request(&declaration, &movement(1)).unwrap();
    let reason =
        convert_adapter_result_to_worker_action(&declaration, &redirected, &original_result)
            .expect_err("an earlier destination must not authorise the new move");
    assert_eq!(
        reason,
        WorkerAdapterRejectionReason::ResultActionPayloadMismatch {
            kind: WorkerAdapterActionKind::Move,
        }
    );

    let mut log = EventLog::new();
    record_adapter_action_request_observed(&mut log, state.tick, redirected.clone());
    record_adapter_action_result_observed(&mut log, state.tick, original_result);
    record_adapter_rejection_observed(&mut log, state.tick, adapter, reason);
    assert!(!has_worker_execution_event(&log));
    assert_eq!(replay_events(&state, log.events()).unwrap(), state);
    let evidence = autonomy_replay::export_event_stream_lines(log.events());
    assert!(evidence.contains("action=Move|to=-1,0"));
    assert!(evidence.contains("action=Move|to=1,0|status=completed"));
    assert!(evidence.contains("result_action_payload_mismatch|kind=move"));

    let fresh = simulate_worker_adapter_request(&declaration, &redirected).unwrap();
    assert_eq!(
        convert_adapter_result_to_worker_action(&declaration, &redirected, &fresh),
        Ok(WorkerAction::Move {
            worker_id: WORKER_ID,
            to: Position::new(-1, 0)
        })
    );
}

#[test]
fn simulated_adapter_action_converts_and_routes_through_kernel_authority() {
    let state = world();
    let adapter = WorkerAdapterRef::new(WorkerAdapterId::new(1), WORKER_ID);
    let declaration = WorkerAdapterDeclaration::new(
        adapter,
        vec![WorkerCapability::Mine],
        vec![WorkerAdapterActionKind::Move],
    );
    let request = WorkerAdapterActionRequest {
        adapter,
        action: WorkerAdapterAction::Move {
            to: Position::new(1, 0),
        },
    };
    let mut log = EventLog::new();

    record_adapter_declaration_observed(&mut log, state.tick, declaration.clone());
    record_adapter_action_request_observed(&mut log, state.tick, request.clone());
    let result = simulate_worker_adapter_request(&declaration, &request)
        .expect("supported request should produce simulated adapter evidence");
    record_adapter_action_result_observed(&mut log, state.tick, result.clone());

    assert_eq!(
        replay_events(&state, log.events()).expect("adapter evidence alone should replay inertly"),
        state
    );
    assert!(!log
        .events()
        .iter()
        .any(|event| matches!(event.kind, EventKind::ActionApplied { .. })));

    let action = convert_adapter_result_to_worker_action(&declaration, &request, &result)
        .expect("completed adapter result should explicitly convert");
    let gate = gate_task_execution_risk(&TelemetryState::default(), &action, None);
    let TaskExecutionRiskGate::Allowed { assessment } = gate else {
        panic!("nominal telemetry should allow converted adapter action");
    };
    record_risk_assessed(&mut log, state.tick, action.clone(), assessment);

    let final_state =
        record_action_with_policy(&state, &mut log, action, None, &permissive_policy())
            .expect("converted adapter action should execute through kernel path");

    assert_ne!(final_state, state);
    assert!(matches!(
        log.events()[0].kind,
        EventKind::AdapterDeclarationObserved { .. }
    ));
    assert!(matches!(
        log.events()[1].kind,
        EventKind::AdapterActionRequestObserved { .. }
    ));
    assert!(matches!(
        log.events()[2].kind,
        EventKind::AdapterActionResultObserved { .. }
    ));
    assert!(matches!(
        log.events()[3].kind,
        EventKind::RiskAssessed { .. }
    ));
    assert!(matches!(
        log.events()[4].kind,
        EventKind::PolicyAccepted { .. }
    ));
    assert!(matches!(
        log.events()[5].kind,
        EventKind::ActionRequested { .. }
    ));
    assert!(matches!(
        log.events()[6].kind,
        EventKind::ActionApplied { .. }
    ));
    assert_eq!(
        replay_events(&state, log.events()).expect("converted adapter execution should replay"),
        final_state
    );
}

#[test]
fn disabled_worker_cannot_resume_or_receive_replacement_assignment() {
    let mut state = interrupted_world();
    state
        .workers
        .get_mut(&WORKER_ID)
        .expect("worker exists")
        .status = WorkerStatus::Disabled;
    state.workers.insert(
        BACKUP_WORKER_ID,
        worker(BACKUP_WORKER_ID, WorkerStatus::Active),
    );
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Blocked,
        vec![WorkerCapability::Mine],
    )];
    let candidates = [candidate(
        ASSIGNMENT_ID,
        task(TASK_ID),
        vec![mine_requirement()],
        Vec::new(),
    )];
    let allocation = allocate_resources(&state, &mission(&state), &workers, &candidates);

    let recovery = evaluate_task_recovery(
        &state,
        &mission(&state),
        TaskRecoveryRiskState::Safe,
        &allocation,
        ASSIGNMENT_ID,
        TaskRecoveryMode::PreserveProgress,
    );

    assert!(allocation.allocations.is_empty());
    assert_eq!(
        recovery.resume,
        ResumeEligibility::Ineligible(TaskRecoveryReason::WorkerDisabled)
    );
    assert_eq!(recovery.reason, TaskRecoveryReason::NoReplacementAvailable);
    assert!(!matches!(
        recovery.decision,
        TaskRecoveryDecisionType::StartReplacementWork { .. }
    ));
}

#[test]
fn incompatible_worker_is_never_allocated() {
    let state = world();
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Transport],
    )];
    let candidates = [candidate(
        ASSIGNMENT_ID,
        task(TASK_ID),
        vec![mine_requirement()],
        Vec::new(),
    )];

    let allocation = allocate_resources(&state, &mission(&state), &workers, &candidates);

    assert!(allocation.allocations.is_empty());
    assert_eq!(
        allocation.skipped[0].reason,
        autonomy_sim::AllocationSkipReason::IncompatibleCapability
    );
}

#[test]
fn dependency_blocked_task_is_never_started() {
    let mut state = world();
    state = apply_action(
        &state,
        &WorkerAction::StartTask {
            task_id: SECOND_TASK_ID,
            assignment_id: PREREQUISITE_ASSIGNMENT_ID,
            worker_id: WORKER_ID,
            required_duration: TaskDuration::new(3),
        },
    )
    .expect("prerequisite task starts");
    let workers = [worker_input(
        WORKER_ID,
        AllocationWorkerStatus::Available,
        vec![WorkerCapability::Mine],
    )];
    let dependency = TaskDependency {
        id: DependencyId::new(1),
        prerequisite_assignment_id: PREREQUISITE_ASSIGNMENT_ID,
        required_status: DependencyRequirementStatus::Completed,
    };
    let candidates = [candidate(
        ASSIGNMENT_ID,
        task(TASK_ID),
        vec![mine_requirement()],
        vec![dependency],
    )];
    let allocation = allocate_resources(&state, &mission(&state), &workers, &candidates);
    let capability_context = CapabilityContext::from_allocation_inputs(&workers, &candidates);
    let dependency_context = DependencyContext::from_candidate_tasks(&candidates);

    let decisions = evaluate_local_autonomy_with_context(
        &state,
        &mission(&state),
        ControllerRiskState::Nominal,
        &allocation,
        &capability_context,
        &dependency_context,
    );

    assert!(allocation.allocations.is_empty());
    assert!(decisions.decisions.iter().all(|decision| {
        !matches!(
            decision.decision,
            ControllerDecisionType::StartAllocatedWork { .. }
        )
    }));
}

#[test]
fn interrupted_eligible_task_can_resume_and_preserve_progress() {
    let state = interrupted_world();
    let before = state
        .task_executions
        .get(&ASSIGNMENT_ID)
        .expect("execution exists")
        .progressed_ticks;

    let recovery = evaluate_task_recovery(
        &state,
        &mission(&state),
        TaskRecoveryRiskState::Safe,
        &empty_allocation(),
        ASSIGNMENT_ID,
        TaskRecoveryMode::PreserveProgress,
    );
    let action = autonomy_sim::task_recovery_decision_to_action(&recovery)
        .expect("eligible recovery maps to resume action");
    let resumed = apply_action(&state, &action).expect("resume applies through reducer");

    assert!(matches!(
        recovery.decision,
        autonomy_sim::TaskRecoveryDecisionType::ResumeInterruptedWork { .. }
    ));
    assert_eq!(
        resumed
            .task_executions
            .get(&ASSIGNMENT_ID)
            .expect("execution remains")
            .progressed_ticks,
        before
    );
}

#[test]
fn aborted_task_cannot_resume() {
    let state = apply_action(
        &interrupted_world(),
        &WorkerAction::AbortTask {
            assignment_id: ASSIGNMENT_ID,
            worker_id: WORKER_ID,
        },
    )
    .expect("abort applies");

    let recovery = evaluate_task_recovery(
        &state,
        &mission(&state),
        TaskRecoveryRiskState::Safe,
        &empty_allocation(),
        ASSIGNMENT_ID,
        TaskRecoveryMode::PreserveProgress,
    );

    assert_eq!(recovery.reason, TaskRecoveryReason::AbortedTerminal);
    assert!(autonomy_sim::task_recovery_decision_to_action(&recovery).is_none());
}

#[test]
fn mission_outcome_precedence_is_deterministic() {
    let mission = mission(&world());
    let input = MissionOutcomeInput {
        current_tick: Tick::new(10),
        max_tick: Tick::new(10),
        mission: &mission,
        phase: MissionPhase::Failed,
        phase_reason: MissionPhaseReason::PolicyRejected,
        executions: &[],
        recovery: MissionOutcomeRecoveryState::Available,
        allocation_available: true,
        execution: MissionOutcomeExecutionState::UnsafeMutation,
    };

    let outcome = evaluate_mission_outcome(input);

    assert_eq!(outcome.status, MissionOutcomeStatus::FailedSafety);
    assert_eq!(outcome.reason, MissionOutcomeReason::UnsafeMutation);
}

#[test]
fn delayed_manual_command_cannot_apply_before_latency_eligibility() {
    let mut queue = DelayedCommandQueue::new();
    let submitted_at = Tick::new(2);
    let id = queue.submit(
        submitted_at,
        3,
        CommandSource::Operator,
        OperatorCommand::Action(WorkerAction::Wait {
            worker_id: WORKER_ID,
        }),
    );

    assert!(queue.eligible_at_or_before(Tick::new(4)).is_empty());
    assert_eq!(queue.pending_count(), 1);

    let eligible = queue.eligible_at_or_before(Tick::new(5));
    assert_eq!(eligible.len(), 1);
    assert_eq!(eligible[0].id, id);
    queue.mark_applied(id);
    assert_eq!(queue.pending_count(), 0);
}
