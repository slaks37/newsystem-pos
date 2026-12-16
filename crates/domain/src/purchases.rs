use std::collections::BTreeSet;

use newsystem_pos_shared_types::{MoneyError, MoneyIdr, PurchaseLineInput, QuantityMilli, Role};

use crate::DomainError;

pub const MAX_PURCHASE_LINES: usize = 20;
pub const MAX_PURCHASE_UNIT_COST_IDR: i64 = 1_000_000_000_000;

pub fn validate_purchase_lines(
    input: &[PurchaseLineInput],
) -> Result<(Vec<i64>, i64), DomainError> {
    if !(1..=MAX_PURCHASE_LINES).contains(&input.len()) {
        return Err(DomainError::Validation(
            "Pilih 1–20 produk untuk pesanan pembelian".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut totals = Vec::with_capacity(input.len());
    let mut sum = MoneyIdr::ZERO;
    for line in input {
        if line.product_id.is_empty()
            || line.product_id.len() > 128
            || !seen.insert(&line.product_id)
            || !(1..=crate::MAX_STOCKTAKE_QUANTITY).contains(&line.quantity_milli)
            || !(0..=MAX_PURCHASE_UNIT_COST_IDR).contains(&line.unit_cost_idr)
        {
            return Err(DomainError::Validation(
                "Produk duplikat, kuantitas atau biaya pembelian tidak valid".into(),
            ));
        }
        let total = QuantityMilli(line.quantity_milli).line_total(MoneyIdr(line.unit_cost_idr))?;
        sum = sum.checked_add(total)?;
        totals.push(total.0);
    }
    Ok((totals, sum.0))
}

pub const fn can_approve_purchase(role: Role) -> bool {
    matches!(role, Role::Owner | Role::Admin | Role::OutletManager)
}

pub fn received_average_cost(
    prior_milli: i64,
    prior_cost_idr: i64,
    line: &PurchaseLineInput,
) -> Result<i64, DomainError> {
    let on_hand = i128::from(prior_milli.max(0));
    let incoming = i128::from(line.quantity_milli);
    if incoming <= 0 || prior_cost_idr < 0 || line.unit_cost_idr < 0 {
        return Err(DomainError::Validation(
            "Data valuasi penerimaan tidak valid".into(),
        ));
    }
    let total = on_hand + incoming;
    let value = on_hand * i128::from(prior_cost_idr) + incoming * i128::from(line.unit_cost_idr);
    (i64::try_from((value + total / 2) / total))
        .map_err(|_| DomainError::Money(MoneyError::Overflow))
}
