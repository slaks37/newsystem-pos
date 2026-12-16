use std::collections::BTreeMap;

use newsystem_pos_shared_types::{
    MoneyError, MoneyIdr, QuantityMilli, StocktakeCount, StocktakeLine,
};

use crate::DomainError;

pub const MAX_STOCKTAKE_PRODUCTS: usize = 20;
pub const MAX_STOCKTAKE_QUANTITY: i64 = 1_000_000_000_000;

pub fn checked_stocktake_counts(
    counts: Vec<StocktakeCount>,
) -> Result<BTreeMap<String, i64>, DomainError> {
    if !(1..=MAX_STOCKTAKE_PRODUCTS).contains(&counts.len()) {
        return Err(DomainError::Validation(
            "Isi hitung fisik untuk 1–20 produk".into(),
        ));
    }
    let mut distinct = BTreeMap::new();
    for count in counts {
        if !(0..=MAX_STOCKTAKE_QUANTITY).contains(&count.counted_milli) {
            return Err(DomainError::Validation(
                "Hitung fisik berada di luar batas".into(),
            ));
        }
        if distinct
            .insert(count.product_id, count.counted_milli)
            .is_some()
        {
            return Err(DomainError::Validation(
                "Produk hitung fisik harus unik".into(),
            ));
        }
    }
    Ok(distinct)
}

/// Calculate debit/credit buckets separately so a gain cannot hide a loss.
pub fn stocktake_valuation(lines: &[StocktakeLine]) -> Result<(MoneyIdr, MoneyIdr), DomainError> {
    let mut gains = MoneyIdr::ZERO;
    let mut losses = MoneyIdr::ZERO;
    for line in lines {
        let count = line.counted_milli.ok_or_else(|| {
            DomainError::Validation("Hitung semua produk sebelum menerapkan opname".into())
        })?;
        let delta = QuantityMilli(count)
            .checked_sub(QuantityMilli(line.book_milli))?
            .0;
        let amount = QuantityMilli(delta.checked_abs().ok_or(MoneyError::Overflow)?)
            .line_total(MoneyIdr(line.unit_cost_idr))?;
        if delta > 0 {
            gains = gains.checked_add(amount)?;
        } else {
            losses = losses.checked_add(amount)?;
        }
    }
    Ok((gains, losses))
}

pub fn parse_stocktake_quantity(raw: &str) -> Option<i64> {
    let text = raw.trim().replace(',', ".");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    if whole.is_empty()
        || !whole.bytes().all(|digit| digit.is_ascii_digit())
        || fraction.len() > 3
        || !fraction.bytes().all(|digit| digit.is_ascii_digit())
    {
        return None;
    }
    let whole_milli = whole.parse::<i64>().ok()?.checked_mul(1_000)?;
    let fraction_milli = format!("{fraction:0<3}").parse::<i64>().ok()?;
    whole_milli
        .checked_add(fraction_milli)
        .filter(|quantity| *quantity <= MAX_STOCKTAKE_QUANTITY)
}
