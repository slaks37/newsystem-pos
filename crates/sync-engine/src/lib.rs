//! Reusable offline-first synchronization state machine, outbox lifecycle,
//! cursor-based missed-event detector, and retry backoff calculator.

use std::collections::HashSet;

use newsystem_pos_shared_types::{
    OfflineTxState, PushCashSaleCommand, SaleTransactionDto, SyncEventEnvelope,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SyncError {
    #[error("illegal outbox state transition from {from:?} to {to:?}")]
    IllegalTransition {
        from: OfflineTxState,
        to: OfflineTxState,
    },
}

/// Durable local outbox entry persisted in IndexedDB / SQLite before acknowledging local completion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxRecord {
    pub id: String,
    pub idempotency_key: String,
    pub local_seq: i64,
    pub state: OfflineTxState,
    pub command: PushCashSaleCommand,
    /// Local preview receipt snapshot preserved even across offline app restart.
    pub local_receipt_preview: SaleTransactionDto,
    pub retry_count: u32,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl OutboxRecord {
    pub fn can_transition(from: OfflineTxState, to: OfflineTxState) -> bool {
        use OfflineTxState::*;
        matches!(
            (from, to),
            (Draft, LocallyCommitted)
                | (LocallyCommitted, PendingCloudSync)
                | (LocallyCommitted, HubConfirmed)
                | (LocallyCommitted, Syncing)
                | (HubConfirmed, PendingCloudSync)
                | (HubConfirmed, Syncing)
                | (PendingCloudSync, Syncing)
                | (Syncing, CloudConfirmed)
                | (Syncing, ReconciliationRequired)
                | (Syncing, PendingCloudSync)
        )
    }

    pub fn transition_to(
        &mut self,
        next: OfflineTxState,
        now_iso: String,
    ) -> Result<(), SyncError> {
        if !Self::can_transition(self.state, next) {
            return Err(SyncError::IllegalTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        self.updated_at = now_iso;
        Ok(())
    }

    /// True if this record has not yet received authoritative cloud confirmation.
    pub fn is_unsynchronized(&self) -> bool {
        !matches!(
            self.state,
            OfflineTxState::CloudConfirmed | OfflineTxState::ReconciliationRequired
        )
    }
}

/// Action required when receiving an event from WebSocket or pull feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceAction {
    /// Already processed (`outlet_seq <= cursor` or duplicate `event_id`).
    DuplicateIgnore,
    /// Exact next monotonic event (`outlet_seq == cursor + 1`) — safe to apply immediately.
    ApplyImmediate,
    /// Sequence gap detected (`outlet_seq > cursor + 1`) — pull missed events from `after_seq`.
    GapPullRequired { after_seq: i64 },
}

/// Tracks authoritative per-outlet sequence cursor and applied event IDs.
#[derive(Debug, Default, Clone)]
pub struct SyncCursorTracker {
    pub last_outlet_seq: i64,
    applied_event_ids: HashSet<String>,
}

impl SyncCursorTracker {
    pub fn new(last_outlet_seq: i64, applied_event_ids: impl IntoIterator<Item = String>) -> Self {
        Self {
            last_outlet_seq,
            applied_event_ids: applied_event_ids.into_iter().collect(),
        }
    }

    pub fn classify(&self, event: &SyncEventEnvelope) -> SequenceAction {
        if self.applied_event_ids.contains(&event.event_id)
            || event.outlet_seq <= self.last_outlet_seq
        {
            return SequenceAction::DuplicateIgnore;
        }
        if event.outlet_seq == self.last_outlet_seq + 1 {
            SequenceAction::ApplyImmediate
        } else {
            SequenceAction::GapPullRequired {
                after_seq: self.last_outlet_seq,
            }
        }
    }

    pub fn mark_applied(&mut self, event_id: String, outlet_seq: i64) {
        self.applied_event_ids.insert(event_id);
        if outlet_seq > self.last_outlet_seq {
            self.last_outlet_seq = outlet_seq;
        }
    }

    pub fn reset_to_snapshot(&mut self, snapshot_seq: i64) {
        if snapshot_seq > self.last_outlet_seq {
            self.last_outlet_seq = snapshot_seq;
        }
    }
}

/// Exponential backoff with deterministic bounded jitter (milliseconds) to avoid retry storms.
pub fn compute_retry_backoff_ms(attempt: u32, jitter_seed: u64) -> u64 {
    let exp = attempt.min(6);
    let base_ms: u64 = 1_000_u64.saturating_mul(1_u64 << exp); // 1s, 2s, 4s, 8s, 16s, 32s, 64s
    let capped_ms = base_ms.min(60_000);
    let jitter_window = (capped_ms / 4).max(1);
    let jitter = jitter_seed % jitter_window;
    capped_ms.saturating_add(jitter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use newsystem_pos_shared_types::{new_uuid_v7, PaymentMethod, PaymentVerificationState};

    fn sample_outbox() -> OutboxRecord {
        let tx_id = new_uuid_v7();
        let cmd = PushCashSaleCommand {
            transaction_id: tx_id.clone(),
            idempotency_key: tx_id.clone(),
            client_created_at: "2026-12-09T01:00:00Z".into(),
            cashier_shift_id: None,
            customer_id: None,
            held_cart_id: None,
            was_offline: true,
            items: vec![],
            order_discount_idr: 0,
            tax_bps: 0,
            cash_tendered_idr: 10_000,
            bank_tender: None,
            note: None,
        };
        let receipt = SaleTransactionDto {
            id: tx_id.clone(),
            receipt_number: "OFFLINE-001".into(),
            merchant_id: "m1".into(),
            outlet_id: "o1".into(),
            device_id: "d1".into(),
            cashier_user_id: "u1".into(),
            idempotency_key: tx_id.clone(),
            held_cart_id: None,
            status: "COMPLETED".into(),
            sync_state: OfflineTxState::LocallyCommitted,
            payment_method: PaymentMethod::Cash,
            payment_verification: PaymentVerificationState::PaidVerified,
            bank_tender: None,
            bank_refund_reference: None,
            subtotal_idr: 10_000,
            discount_idr: 0,
            tax_idr: 0,
            grand_total_idr: 10_000,
            total_cogs_idr: 4_000,
            gross_profit_idr: 6_000,
            cash_tendered_idr: 10_000,
            change_idr: 0,
            was_offline: true,
            reconciliation_required: false,
            note: None,
            client_created_at: "2026-12-09T01:00:00Z".into(),
            accepted_at: "2026-12-09T01:00:00Z".into(),
            outlet_seq: 0,
            items: vec![],
        };
        OutboxRecord {
            id: tx_id.clone(),
            idempotency_key: tx_id,
            local_seq: 1,
            state: OfflineTxState::Draft,
            command: cmd,
            local_receipt_preview: receipt,
            retry_count: 0,
            last_error: None,
            created_at: "2026-12-09T01:00:00Z".into(),
            updated_at: "2026-12-09T01:00:00Z".into(),
        }
    }

    #[test]
    fn outbox_blocks_skipping_local_commit_and_tracks_sync_lifecycle() {
        let mut rec = sample_outbox();
        // Illegal: cannot jump directly from Draft -> CloudConfirmed
        assert!(rec
            .transition_to(OfflineTxState::CloudConfirmed, "t1".into())
            .is_err());

        rec.transition_to(OfflineTxState::LocallyCommitted, "t1".into())
            .unwrap();
        assert!(rec.is_unsynchronized());
        rec.transition_to(OfflineTxState::PendingCloudSync, "t2".into())
            .unwrap();
        rec.transition_to(OfflineTxState::Syncing, "t3".into())
            .unwrap();
        // Simulated transient failure falls back to PendingCloudSync
        rec.transition_to(OfflineTxState::PendingCloudSync, "t4".into())
            .unwrap();
        rec.transition_to(OfflineTxState::Syncing, "t5".into())
            .unwrap();
        rec.transition_to(OfflineTxState::CloudConfirmed, "t6".into())
            .unwrap();
        assert!(!rec.is_unsynchronized());
    }

    #[test]
    fn cursor_tracker_detects_duplicates_immediate_and_gaps() {
        let mut tracker = SyncCursorTracker::new(5, []);
        let mk_ev = |id: &str, seq: i64| SyncEventEnvelope {
            event_id: id.into(),
            outlet_seq: seq,
            merchant_id: "m1".into(),
            outlet_id: "o1".into(),
            device_id: "d1".into(),
            actor_id: "u1".into(),
            event_type: "SaleCompleted".into(),
            schema_version: 1,
            entity_id: "tx1".into(),
            entity_version: 1,
            client_timestamp: "t".into(),
            accepted_at: "t".into(),
            idempotency_key: "k".into(),
            payload: serde_json::json!({}),
        };

        assert_eq!(
            tracker.classify(&mk_ev("e5", 5)),
            SequenceAction::DuplicateIgnore
        );
        assert_eq!(
            tracker.classify(&mk_ev("e6", 6)),
            SequenceAction::ApplyImmediate
        );
        tracker.mark_applied("e6".into(), 6);
        assert_eq!(
            tracker.classify(&mk_ev("e6", 6)),
            SequenceAction::DuplicateIgnore
        );
        assert_eq!(
            tracker.classify(&mk_ev("e9", 9)),
            SequenceAction::GapPullRequired { after_seq: 6 }
        );
    }

    #[test]
    fn retry_backoff_is_bounded_and_monotonic() {
        let b0 = compute_retry_backoff_ms(0, 123);
        let b3 = compute_retry_backoff_ms(3, 123);
        let b10 = compute_retry_backoff_ms(10, 123);
        assert!((1_000..=1_250).contains(&b0));
        assert!(b3 > b0);
        assert!(b10 <= 75_000);
    }
}
