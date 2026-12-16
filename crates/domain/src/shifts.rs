use newsystem_pos_shared_types::Role;

use crate::DomainError;

pub const MAX_CASHIER_COUNT_IDR: i64 = 1_000_000_000_000;

pub fn validate_cashier_amount(amount_idr: i64, allow_zero: bool) -> Result<(), DomainError> {
    if (i64::from(!allow_zero)..=MAX_CASHIER_COUNT_IDR).contains(&amount_idr) {
        Ok(())
    } else {
        Err(DomainError::Validation("Nominal kas di luar batas".into()))
    }
}

pub fn validate_cashier_note(note: &str) -> Result<&str, DomainError> {
    let note = note.trim();
    if note.is_empty() || note.len() > 300 {
        return Err(DomainError::Validation(
            "Isi alasan kas dengan 1–300 byte".into(),
        ));
    }
    Ok(note)
}

pub const fn can_supervise_cashier_shifts(role: Role) -> bool {
    matches!(
        role,
        Role::Owner | Role::Admin | Role::OutletManager | Role::Supervisor
    )
}
