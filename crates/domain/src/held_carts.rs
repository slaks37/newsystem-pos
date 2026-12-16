use std::collections::HashSet;

use newsystem_pos_shared_types::HeldCart;

use crate::DomainError;

pub fn validate_held_cart(cart: &HeldCart) -> Result<(), DomainError> {
    if cart.label.len() > 80 || cart.label.chars().any(char::is_control) {
        return Err(DomainError::Validation(
            "Nama keranjang paling banyak 80 byte".into(),
        ));
    }
    if cart.items.is_empty() || !matches!(cart.tax_bps, 0 | 1100) {
        return Err(DomainError::Validation(
            "Keranjang atau pilihan pajak tidak valid".into(),
        ));
    }
    let mut products = HashSet::new();
    if cart.items.iter().any(|item| {
        item.product_id.is_empty() || item.quantity_milli <= 0 || !products.insert(&item.product_id)
    }) {
        return Err(DomainError::Validation(
            "Isi keranjang tidak dapat disimpan".into(),
        ));
    }
    Ok(())
}
