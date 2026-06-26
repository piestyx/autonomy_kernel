use autonomy_core::Tick;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TelemetryState {
    pub terrain_stability: TerrainStability,
    pub power_margin: PowerMargin,
}

impl TelemetryState {
    pub const fn new() -> Self {
        Self {
            terrain_stability: TerrainStability::Stable,
            power_margin: PowerMargin::Nominal,
        }
    }

    pub fn apply_update(&mut self, update: &TelemetryUpdate) {
        match update {
            TelemetryUpdate::TerrainStability { value, .. } => {
                self.terrain_stability = *value;
            }
            TelemetryUpdate::PowerMargin { value, .. } => {
                self.power_margin = *value;
            }
        }
    }
}

impl Default for TelemetryState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainStability {
    Stable,
    Degraded,
    Unsafe,
}

impl TerrainStability {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Degraded => "degraded",
            Self::Unsafe => "unsafe",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMargin {
    Nominal,
    Low,
    Critical,
}

impl PowerMargin {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nominal => "nominal",
            Self::Low => "low",
            Self::Critical => "critical",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TelemetryUpdate {
    TerrainStability { tick: Tick, value: TerrainStability },
    PowerMargin { tick: Tick, value: PowerMargin },
}

impl TelemetryUpdate {
    pub const fn tick(self) -> Tick {
        match self {
            Self::TerrainStability { tick, .. } | Self::PowerMargin { tick, .. } => tick,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::TerrainStability { .. } => "terrain_stability",
            Self::PowerMargin { .. } => "power_margin",
        }
    }
}

pub fn apply_due_telemetry_updates(
    telemetry: &mut TelemetryState,
    current_tick: Tick,
    updates: &[TelemetryUpdate],
    applied: &mut [bool],
) -> Vec<TelemetryUpdate> {
    let mut due = Vec::new();
    for (index, update) in updates.iter().enumerate() {
        if !applied[index] && update.tick().value() <= current_tick.value() {
            telemetry.apply_update(update);
            applied[index] = true;
            due.push(*update);
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::{
        apply_due_telemetry_updates, PowerMargin, TelemetryState, TelemetryUpdate, TerrainStability,
    };
    use autonomy_core::Tick;

    #[test]
    fn telemetry_default_is_deterministic() {
        assert_eq!(
            TelemetryState::default(),
            TelemetryState {
                terrain_stability: TerrainStability::Stable,
                power_margin: PowerMargin::Nominal,
            }
        );
    }

    #[test]
    fn updates_apply_at_intended_tick_not_before() {
        let updates = [TelemetryUpdate::TerrainStability {
            tick: Tick::new(2),
            value: TerrainStability::Unsafe,
        }];
        let mut applied = [false];
        let mut telemetry = TelemetryState::default();

        assert!(
            apply_due_telemetry_updates(&mut telemetry, Tick::new(1), &updates, &mut applied,)
                .is_empty()
        );
        assert_eq!(telemetry.terrain_stability, TerrainStability::Stable);

        let due = apply_due_telemetry_updates(&mut telemetry, Tick::new(2), &updates, &mut applied);
        assert_eq!(due, updates);
        assert_eq!(telemetry.terrain_stability, TerrainStability::Unsafe);
    }

    #[test]
    fn same_tick_updates_are_deterministic_in_input_order() {
        let updates = [
            TelemetryUpdate::TerrainStability {
                tick: Tick::new(2),
                value: TerrainStability::Degraded,
            },
            TelemetryUpdate::TerrainStability {
                tick: Tick::new(2),
                value: TerrainStability::Unsafe,
            },
            TelemetryUpdate::PowerMargin {
                tick: Tick::new(2),
                value: PowerMargin::Low,
            },
        ];
        let mut applied = [false, false, false];
        let mut telemetry = TelemetryState::default();

        let due = apply_due_telemetry_updates(&mut telemetry, Tick::new(2), &updates, &mut applied);

        assert_eq!(due, updates);
        assert_eq!(telemetry.terrain_stability, TerrainStability::Unsafe);
        assert_eq!(telemetry.power_margin, PowerMargin::Low);
    }
}
