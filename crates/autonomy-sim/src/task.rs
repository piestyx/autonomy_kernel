use autonomy_core::{
    AssignmentId, DecisionId, ObjectiveId, Quantity, ResourceNodeId, StorageId, TaskId, Tick,
    WorkerId,
};

use crate::entity::ResourceKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub id: DecisionId,
    pub objective_id: ObjectiveId,
    pub kind: DecisionKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionKind {
    CreateTask { task_id: TaskId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub objective_id: ObjectiveId,
    pub decision_id: Option<DecisionId>,
    pub kind: TaskKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskDuration(pub u64);

impl TaskDuration {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskExecutionStatus {
    NotStarted,
    InProgress,
    Completed,
    Interrupted,
    Aborted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskExecution {
    pub task_id: TaskId,
    pub assignment_id: AssignmentId,
    pub worker_id: WorkerId,
    pub started_tick: Tick,
    pub required_duration: TaskDuration,
    pub progressed_ticks: TaskDuration,
    pub status: TaskExecutionStatus,
}

impl TaskExecution {
    pub fn remaining_ticks(&self) -> TaskDuration {
        self.required_duration
            .checked_sub(self.progressed_ticks)
            .unwrap_or(TaskDuration::ZERO)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskKind {
    MineResource {
        resource: ResourceKind,
        quantity: Quantity,
        node_id: ResourceNodeId,
    },
    DepositResource {
        storage_id: StorageId,
    },
}
