use newsystem_pos_shared_types::ExpenseDetails;

use crate::DomainError;

pub const MAX_EXPENSE_IDR: i64 = 1_000_000_000_000;

pub fn normalize_expense(mut details: ExpenseDetails) -> Result<ExpenseDetails, DomainError> {
    if !(1..=MAX_EXPENSE_IDR).contains(&details.amount_idr) {
        return Err(DomainError::Validation(
            "Nominal biaya harus lebih dari nol dan paling banyak Rp1 triliun".into(),
        ));
    }
    details.description = expense_text(&details.description, "Deskripsi biaya", 200)?;
    details.document_reference = expense_text(&details.document_reference, "Referensi bukti", 100)?;
    Ok(details)
}

pub fn expense_text(value: &str, label: &str, max: usize) -> Result<String, DomainError> {
    let value = value.trim();
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return Err(DomainError::Validation(format!(
            "{label} wajib diisi hingga {max} byte"
        )));
    }
    Ok(value.to_owned())
}
