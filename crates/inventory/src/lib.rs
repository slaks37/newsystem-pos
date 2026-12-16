//! Append-only inventory movement ledger and reconciliation engine for New System POS.
//! Prevents direct arbitrary stock edits; enforces movement sign invariants and
//! offline-safe negative-stock reconciliation policies.

use newsystem_pos_shared_types::{MoneyError, MoneyIdr, NegativeStockPolicy, QuantityMilli};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MovementType {
    Opening,
    SaleOut,
    RefundIn,
    PurchaseIn,
    AdjustmentIn,
    AdjustmentOut,
}

impl MovementType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "OPENING",
            Self::SaleOut => "SALE_OUT",
            Self::RefundIn => "REFUND_IN",
            Self::PurchaseIn => "PURCHASE_IN",
            Self::AdjustmentIn => "ADJUSTMENT_IN",
            Self::AdjustmentOut => "ADJUSTMENT_OUT",
        }
    }

    pub fn expects_positive(self) -> bool {
        matches!(
            self,
            Self::Opening | Self::RefundIn | Self::PurchaseIn | Self::AdjustmentIn
        )
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InventoryError {
    #[error("quantity must be non-zero for movement {0:?}")]
    ZeroQuantity(MovementType),
    #[error("movement {movement_type:?} has invalid sign delta {delta_milli}")]
    InvalidSign {
        movement_type: MovementType,
        delta_milli: i64,
    },
    #[error("insufficient stock for product {product_id}: available={available_milli}, requested={requested_milli}")]
    InsufficientStock {
        product_id: String,
        available_milli: i64,
        requested_milli: i64,
    },
    #[error("inventory quantity overflow: {0}")]
    Money(#[from] MoneyError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedMovement {
    pub product_id: String,
    pub movement_type: MovementType,
    pub quantity_delta_milli: QuantityMilli,
    pub unit_cost_idr: MoneyIdr,
    pub reference_id: String,
    pub note: Option<String>,
}

impl ValidatedMovement {
    pub fn new(
        product_id: impl Into<String>,
        movement_type: MovementType,
        quantity_delta_milli: i64,
        unit_cost_idr: MoneyIdr,
        reference_id: impl Into<String>,
        note: Option<String>,
    ) -> Result<Self, InventoryError> {
        if quantity_delta_milli == 0 {
            return Err(InventoryError::ZeroQuantity(movement_type));
        }
        if movement_type.expects_positive() && quantity_delta_milli < 0 {
            return Err(InventoryError::InvalidSign {
                movement_type,
                delta_milli: quantity_delta_milli,
            });
        }
        if !movement_type.expects_positive() && quantity_delta_milli > 0 {
            return Err(InventoryError::InvalidSign {
                movement_type,
                delta_milli: quantity_delta_milli,
            });
        }
        Ok(Self {
            product_id: product_id.into(),
            movement_type,
            quantity_delta_milli: QuantityMilli(quantity_delta_milli),
            unit_cost_idr,
            reference_id: reference_id.into(),
            note,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StockDeductionOutcome {
    pub new_balance_milli: QuantityMilli,
    pub went_negative: bool,
    pub reconciliation_required: bool,
}

/// Evaluate stock deduction respecting online vs offline policy.
/// Critical product rule: completed offline sales are NEVER silently discarded
/// when stock turns negative on sync — they commit and flag `reconciliation_required`.
pub fn evaluate_stock_deduction(
    product_id: &str,
    current_balance_milli: i64,
    requested_qty_milli: i64,
    was_offline: bool,
    policy: NegativeStockPolicy,
) -> Result<StockDeductionOutcome, InventoryError> {
    if requested_qty_milli <= 0 {
        return Err(InventoryError::ZeroQuantity(MovementType::SaleOut));
    }
    let next =
        QuantityMilli(current_balance_milli).checked_sub(QuantityMilli(requested_qty_milli))?;
    let went_negative = next.0 < 0;

    if went_negative {
        match policy {
            NegativeStockPolicy::StrictBlock if !was_offline => {
                return Err(InventoryError::InsufficientStock {
                    product_id: product_id.to_string(),
                    available_milli: current_balance_milli,
                    requested_milli: requested_qty_milli,
                });
            }
            NegativeStockPolicy::BlockWhenOnlineAllowOffline if !was_offline => {
                return Err(InventoryError::InsufficientStock {
                    product_id: product_id.to_string(),
                    available_milli: current_balance_milli,
                    requested_milli: requested_qty_milli,
                });
            }
            // Offline completed sales ALWAYS commit with reconciliation flag rather than silent drop!
            _ => {
                return Ok(StockDeductionOutcome {
                    new_balance_milli: next,
                    went_negative: true,
                    reconciliation_required: true,
                });
            }
        }
    }

    Ok(StockDeductionOutcome {
        new_balance_milli: next,
        went_negative: false,
        reconciliation_required: false,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconciliationCheck {
    pub ledger_sum_milli: i64,
    pub materialized_balance_milli: i64,
    pub discrepancy_milli: i64,
    pub reconciled: bool,
}

pub fn reconcile_balance(
    movement_deltas_milli: &[i64],
    materialized_balance_milli: i64,
) -> ReconciliationCheck {
    let ledger_sum: i64 = movement_deltas_milli.iter().copied().sum();
    let discrepancy = materialized_balance_milli - ledger_sum;
    ReconciliationCheck {
        ledger_sum_milli: ledger_sum,
        materialized_balance_milli,
        discrepancy_milli: discrepancy,
        reconciled: discrepancy == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_enforces_sign_invariants() {
        assert!(ValidatedMovement::new(
            "p1",
            MovementType::SaleOut,
            -2_000,
            MoneyIdr(5_000),
            "tx1",
            None
        )
        .is_ok());
        assert!(ValidatedMovement::new(
            "p1",
            MovementType::SaleOut,
            2_000,
            MoneyIdr(5_000),
            "tx1",
            None
        )
        .is_err());
        assert!(ValidatedMovement::new(
            "p1",
            MovementType::RefundIn,
            2_000,
            MoneyIdr(5_000),
            "tx1",
            None
        )
        .is_ok());
        assert!(ValidatedMovement::new(
            "p1",
            MovementType::Opening,
            0,
            MoneyIdr(5_000),
            "p1",
            None
        )
        .is_err());
    }

    #[test]
    fn offline_sale_never_silently_dropped_when_negative() {
        // Online blocked when stock insufficient under BlockWhenOnlineAllowOffline
        let online = evaluate_stock_deduction(
            "p1",
            1_000,
            2_000,
            false,
            NegativeStockPolicy::BlockWhenOnlineAllowOffline,
        );
        assert!(matches!(
            online,
            Err(InventoryError::InsufficientStock { .. })
        ));

        // Offline accepted and flagged for reconciliation
        let offline = evaluate_stock_deduction(
            "p1",
            1_000,
            2_000,
            true,
            NegativeStockPolicy::BlockWhenOnlineAllowOffline,
        )
        .unwrap();
        assert_eq!(offline.new_balance_milli, QuantityMilli(-1_000));
        assert!(offline.went_negative);
        assert!(offline.reconciliation_required);
    }

    #[test]
    fn ledger_reconciliation_detects_exact_match_and_drift() {
        let ok = reconcile_balance(&[10_000, -2_000, -3_000, 1_000], 6_000);
        assert!(ok.reconciled);
        assert_eq!(ok.discrepancy_milli, 0);

        let drift = reconcile_balance(&[10_000, -2_000], 7_000);
        assert!(!drift.reconciled);
        assert_eq!(drift.discrepancy_milli, -1_000);
    }
}
