use std::collections::BTreeMap;

use autonomy_core::{AssignmentId, ResourceNodeId, StorageId, Tick, WorkerId};

use crate::{
    capability::{canonicalize_capabilities, WorkerCapability},
    entity::{ResourceNode, Storage, Worker},
    task::TaskExecution,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldState {
    pub tick: Tick,
    pub workers: BTreeMap<WorkerId, Worker>,
    pub resource_nodes: BTreeMap<ResourceNodeId, ResourceNode>,
    pub storage: BTreeMap<StorageId, Storage>,
    pub task_executions: BTreeMap<AssignmentId, TaskExecution>,
    /// Stable worker capability declarations owned by kernel state.
    ///
    /// Transient availability, risk, telemetry, and adapter health remain
    /// contextual facts and must not be inferred from this map.
    pub worker_capabilities: BTreeMap<WorkerId, Vec<WorkerCapability>>,
}

impl WorldState {
    pub fn new() -> Self {
        Self {
            tick: Tick::ZERO,
            workers: BTreeMap::new(),
            resource_nodes: BTreeMap::new(),
            storage: BTreeMap::new(),
            task_executions: BTreeMap::new(),
            worker_capabilities: BTreeMap::new(),
        }
    }

    pub fn with_worker_capabilities(
        mut self,
        worker_id: WorkerId,
        capabilities: Vec<WorkerCapability>,
    ) -> Self {
        self.worker_capabilities
            .insert(worker_id, canonicalize_capabilities(&capabilities));
        self
    }

    pub fn stable_worker_capabilities(&self, worker_id: WorkerId) -> Option<Vec<WorkerCapability>> {
        self.worker_capabilities.get(&worker_id).cloned()
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}
