use autonomy_core::{
    AssignmentId, Position, Quantity, ResourceNodeId, StorageId, TaskId, WorkerId,
};

use crate::TaskDuration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerAction {
    Move {
        worker_id: WorkerId,
        to: Position,
    },
    Mine {
        worker_id: WorkerId,
        node_id: ResourceNodeId,
        quantity: Quantity,
    },
    Deposit {
        worker_id: WorkerId,
        storage_id: StorageId,
    },
    Recharge {
        worker_id: WorkerId,
        amount: Quantity,
    },
    Wait {
        worker_id: WorkerId,
    },
    DisableWorker {
        worker_id: WorkerId,
    },
    RepairWorker {
        worker_id: WorkerId,
    },
    StartTask {
        task_id: TaskId,
        assignment_id: AssignmentId,
        worker_id: WorkerId,
        required_duration: TaskDuration,
    },
    ProgressTask {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    ResumeTask {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    InterruptTask {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
    AbortTask {
        assignment_id: AssignmentId,
        worker_id: WorkerId,
    },
}
