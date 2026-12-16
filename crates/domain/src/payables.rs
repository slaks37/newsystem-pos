use newsystem_pos_shared_types::RecordSupplierPayment;

use crate::{expense_text, DomainError};

pub fn normalize_supplier_payment(
    mut input: RecordSupplierPayment,
) -> Result<RecordSupplierPayment, DomainError> {
    if !(1..=9_007_199_254_740_991).contains(&input.amount_idr) {
        return Err(DomainError::Validation(
            "Nominal pembayaran pemasok tidak valid".into(),
        ));
    }
    input.bank_reference = expense_text(&input.bank_reference, "Referensi pembayaran bank", 100)?;
    Ok(input)
}
