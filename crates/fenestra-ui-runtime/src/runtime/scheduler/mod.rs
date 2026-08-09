mod types;

use fenestra_ui_ir::prototype::InvalidationSet;

use super::transaction::{UiRuntime, UiTransaction};
use super::view::CommittedRuntimeSnapshot;

use types::{CONTROL_ENVELOPE_BYTES, VISUAL_ENVELOPE_BYTES};
pub use types::{
    QueueCapacity, QueueStats, ScheduledCommit, SchedulerAction, SchedulerCapacity, SchedulerError,
    SchedulerErrorKind, SchedulerLane, SchedulerStats, SchedulerTick,
};

struct PendingVisual {
    snapshot: CommittedRuntimeSnapshot,
    invalidation: InvalidationSet,
    earliest_tick: SchedulerTick,
    latest_tick: SchedulerTick,
}

/// Single-owner bounded scheduler around one logical UI runtime.
pub struct UiScheduler {
    runtime: UiRuntime,
    capacity: SchedulerCapacity,
    pending_visual: Option<PendingVisual>,
    request_action_pending: bool,
    last_tick: Option<SchedulerTick>,
}

impl UiScheduler {
    /// Creates a scheduler after validating every publication-critical bound.
    pub fn new(runtime: UiRuntime, capacity: SchedulerCapacity) -> Result<Self, SchedulerError> {
        validate_capacity(&runtime, capacity)?;
        Ok(Self {
            runtime,
            capacity,
            pending_visual: None,
            request_action_pending: false,
            last_tick: None,
        })
    }

    /// Returns an immutable handle to the current committed generation.
    #[must_use]
    pub fn committed(&self) -> CommittedRuntimeSnapshot {
        self.runtime.committed()
    }

    /// Begins a detached transaction against the current generation.
    #[must_use]
    pub fn begin_transaction(&self) -> UiTransaction {
        self.runtime.begin_transaction()
    }

    /// Returns the explicit scheduler lane capacities.
    #[must_use]
    pub const fn capacity(&self) -> SchedulerCapacity {
        self.capacity
    }

    /// Commits one transaction and coalesces its visual publication.
    pub fn commit(
        &mut self,
        transaction: UiTransaction,
        tick: SchedulerTick,
    ) -> Result<ScheduledCommit, SchedulerError> {
        self.observe_tick(tick)?;
        let receipt = self.runtime.commit(transaction).map_err(|error| {
            SchedulerError::new(
                SchedulerErrorKind::Transaction(error.kind()),
                error.operation_index(),
            )
        })?;
        let summary = ScheduledCommit::new(
            receipt.generation(),
            receipt.mutations().len(),
            receipt.invalidation(),
        );
        drop(receipt);
        if summary.is_empty() {
            return Ok(summary);
        }

        let snapshot = self.runtime.committed();
        match self.pending_visual.as_mut() {
            Some(pending) => {
                pending.snapshot = snapshot;
                pending.invalidation = pending.invalidation.union(summary.invalidation());
                pending.latest_tick = tick;
            }
            None => {
                self.pending_visual = Some(PendingVisual {
                    snapshot,
                    invalidation: summary.invalidation(),
                    earliest_tick: tick,
                    latest_tick: tick,
                });
                self.request_action_pending = true;
            }
        }
        Ok(summary)
    }

    /// Advances one adapter-facing action without invoking foreign code.
    pub fn next_action(
        &mut self,
        tick: SchedulerTick,
    ) -> Result<Option<SchedulerAction>, SchedulerError> {
        self.observe_tick(tick)?;
        if self.request_action_pending {
            self.request_action_pending = false;
            return Ok(Some(SchedulerAction::RequestFrame));
        }
        Ok(None)
    }

    /// Returns bounded lane accounting without retaining another snapshot.
    #[must_use]
    pub fn stats(&self) -> SchedulerStats {
        let visual = self
            .pending_visual
            .as_ref()
            .map_or_else(QueueStats::empty, |pending| {
                QueueStats::occupied(pending.earliest_tick, pending.latest_tick)
            });
        SchedulerStats::new(visual)
    }

    fn observe_tick(&mut self, tick: SchedulerTick) -> Result<(), SchedulerError> {
        if self.last_tick.is_some_and(|last| tick < last) {
            return Err(SchedulerError::new(
                SchedulerErrorKind::TickRegression,
                None,
            ));
        }
        self.last_tick = Some(tick);
        Ok(())
    }
}

fn validate_capacity(
    runtime: &UiRuntime,
    capacity: SchedulerCapacity,
) -> Result<(), SchedulerError> {
    let visual = capacity.visual();
    if visual.max_items() < 1 || visual.max_bytes() < VISUAL_ENVELOPE_BYTES {
        return Err(SchedulerError::new(
            SchedulerErrorKind::CapacityTooSmall(SchedulerLane::Visual),
            None,
        ));
    }
    let controls = capacity.controls();
    if controls.max_items() < 1 || controls.max_bytes() < CONTROL_ENVELOPE_BYTES {
        return Err(SchedulerError::new(
            SchedulerErrorKind::CapacityTooSmall(SchedulerLane::Controls),
            None,
        ));
    }
    let required_retained = capacity
        .in_flight()
        .max_items()
        .checked_add(1)
        .ok_or_else(|| SchedulerError::new(SchedulerErrorKind::RetainedGenerationCapacity, None))?;
    if runtime.capacity.retained_generations() < required_retained {
        return Err(SchedulerError::new(
            SchedulerErrorKind::RetainedGenerationCapacity,
            None,
        ));
    }
    Ok(())
}
