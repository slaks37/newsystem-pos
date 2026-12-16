//! Portable New System POS business domain rules, deterministic POS pricing & tax engine,
//! input validation, and domain conflict-resolution policy catalog.

mod expenses;
mod growth;
mod growth_progression;
mod growth_score;
mod held_carts;
mod payables;
pub use growth_score::{evaluate_score, score_changes, validate_score_rules};
mod purchases;
mod shifts;
mod stocktake;
mod suppliers;
pub use expenses::*;
pub use growth::*;
pub use growth_progression::*;
pub use held_carts::*;
pub use payables::*;
pub use purchases::*;
pub use shifts::*;
pub use stocktake::*;
pub use suppliers::*;

use newsystem_pos_shared_types::{
    CreateProductRequest, MoneyError, MoneyIdr, Permission, PushCashSaleCommand, QuantityMilli,
    Role, SaleItemReceiptDto,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("permission denied: {0}")]
    Forbidden(String),
    #[error("product not found: {0}")]
    ProductNotFound(String),
    #[error("insufficient cash tendered: required {required}, tendered {tendered}")]
    InsufficientCash { required: i64, tendered: i64 },
    #[error("monetary calculation error: {0}")]
    Money(#[from] MoneyError),
}

/// Authoritative catalog product reference used during server-side or local POS quote calculation.
#[derive(Debug, Clone)]
pub struct CatalogItemSnapshot {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub price_idr: MoneyIdr,
    pub cost_idr: MoneyIdr,
    pub active: bool,
}

/// Deterministic priced sale quote produced identically on client (preview) and cloud (authoritative).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PricedSaleQuote {
    pub items: Vec<SaleItemReceiptDto>,
    pub subtotal_idr: MoneyIdr,
    pub discount_idr: MoneyIdr,
    pub tax_idr: MoneyIdr,
    pub grand_total_idr: MoneyIdr,
    pub total_cogs_idr: MoneyIdr,
    pub gross_profit_idr: MoneyIdr,
    pub cash_tendered_idr: MoneyIdr,
    pub cash_received_idr: MoneyIdr,
    pub bank_tender: Option<newsystem_pos_shared_types::BankTender>,
    pub change_idr: MoneyIdr,
}

/// Validate a new product creation command before persisting to D1.
pub fn validate_create_product(req: &CreateProductRequest) -> Result<(), DomainError> {
    if req.idempotency_key.trim().is_empty() {
        return Err(DomainError::Validation(
            "idempotency_key is required".into(),
        ));
    }
    if req.sku.trim().is_empty() || req.sku.trim().len() > 64 {
        return Err(DomainError::Validation(
            "SKU must be between 1 and 64 characters".into(),
        ));
    }
    if req.name.trim().is_empty() || req.name.trim().len() > 160 {
        return Err(DomainError::Validation(
            "Product name must be between 1 and 160 characters".into(),
        ));
    }
    if req.unit.trim().is_empty() || req.unit.trim().len() > 24 {
        return Err(DomainError::Validation(
            "Unit must be between 1 and 24 characters".into(),
        ));
    }
    if req.price_idr < 0 {
        return Err(DomainError::Validation(
            "Selling price cannot be negative".into(),
        ));
    }
    if req.cost_idr < 0 {
        return Err(DomainError::Validation(
            "Cost (HPP) cannot be negative".into(),
        ));
    }
    if req.opening_stock_milli < 0 {
        return Err(DomainError::Validation(
            "Opening stock cannot be negative".into(),
        ));
    }
    if req.min_stock_milli < 0 {
        return Err(DomainError::Validation(
            "Minimum stock threshold cannot be negative".into(),
        ));
    }
    Ok(())
}

/// Deterministically validate and price a cash sale against authoritative catalog prices.
/// Enforces RBAC checks for custom price overrides and discounts so tampered client payloads fail.
pub fn price_cash_sale<F>(
    cmd: &PushCashSaleCommand,
    actor_role: Role,
    lookup_product: F,
) -> Result<PricedSaleQuote, DomainError>
where
    F: Fn(&str) -> Option<CatalogItemSnapshot>,
{
    if cmd.transaction_id.trim().is_empty() || cmd.idempotency_key.trim().is_empty() {
        return Err(DomainError::Validation(
            "transaction_id and idempotency_key are required".into(),
        ));
    }
    if cmd.items.is_empty() {
        return Err(DomainError::Validation(
            "Sale must contain at least one line item".into(),
        ));
    }
    if cmd.order_discount_idr < 0 {
        return Err(DomainError::Validation(
            "Order discount cannot be negative".into(),
        ));
    }
    if cmd.order_discount_idr > 0 && !actor_role.has_permission(Permission::DiscountOverride) {
        return Err(DomainError::Forbidden(
            "Role is not authorized to apply manual order discounts".into(),
        ));
    }
    if !(0..=10_000).contains(&cmd.tax_bps) {
        return Err(DomainError::Validation(
            "tax_bps must be between 0 and 10000".into(),
        ));
    }

    let mut priced_items = Vec::with_capacity(cmd.items.len());
    let mut subtotal = MoneyIdr::ZERO;
    let mut total_line_discounts = MoneyIdr::ZERO;
    let mut total_cogs = MoneyIdr::ZERO;

    for line in &cmd.items {
        if line.quantity_milli <= 0 {
            return Err(DomainError::Validation(
                "Line item quantity must be strictly positive".into(),
            ));
        }
        if line.discount_idr < 0 {
            return Err(DomainError::Validation(
                "Line discount cannot be negative".into(),
            ));
        }
        if line.discount_idr > 0 && !actor_role.has_permission(Permission::DiscountOverride) {
            return Err(DomainError::Forbidden(
                "Role is not authorized to apply manual line discounts".into(),
            ));
        }

        let product = lookup_product(&line.product_id)
            .ok_or_else(|| DomainError::ProductNotFound(line.product_id.clone()))?;
        if !product.active {
            return Err(DomainError::Validation(format!(
                "Product '{}' is inactive",
                product.name
            )));
        }

        let effective_unit_price = match line.custom_unit_price_idr {
            Some(custom) => {
                if !actor_role.has_permission(Permission::PriceOverride) {
                    return Err(DomainError::Forbidden(
                        "Role is not authorized to override product price".into(),
                    ));
                }
                MoneyIdr::non_negative(custom)?
            }
            None => product.price_idr,
        };

        let qty = QuantityMilli(line.quantity_milli);
        let gross_line = qty.line_total(effective_unit_price)?;
        let line_discount = MoneyIdr::non_negative(line.discount_idr)?;
        if line_discount > gross_line {
            return Err(DomainError::Validation(format!(
                "Discount exceeds gross line total for SKU {}",
                product.sku
            )));
        }
        let net_line = gross_line.checked_sub(line_discount)?;
        let line_cogs = qty.line_total(product.cost_idr)?;

        subtotal = subtotal.checked_add(gross_line)?;
        total_line_discounts = total_line_discounts.checked_add(line_discount)?;
        total_cogs = total_cogs.checked_add(line_cogs)?;

        priced_items.push(SaleItemReceiptDto {
            product_id: product.id,
            sku: product.sku,
            name: product.name,
            unit: product.unit,
            quantity_milli: line.quantity_milli,
            unit_price_idr: effective_unit_price.0,
            unit_cost_idr: product.cost_idr.0,
            discount_idr: line_discount.0,
            line_total_idr: net_line.0,
            line_cogs_idr: line_cogs.0,
        });
    }

    let order_discount = MoneyIdr::non_negative(cmd.order_discount_idr)?;
    let total_discount = total_line_discounts.checked_add(order_discount)?;
    if total_discount > subtotal {
        return Err(DomainError::Validation(
            "Total discount cannot exceed subtotal".into(),
        ));
    }

    let net_revenue = subtotal.checked_sub(total_discount)?;
    let tax = net_revenue.apply_bps(cmd.tax_bps)?;
    let grand_total = net_revenue.checked_add(tax)?;
    let gross_profit = net_revenue.checked_sub(total_cogs)?;

    let bank_tender = if let Some(mut tender) = cmd.bank_tender.clone() {
        if !actor_role.has_permission(Permission::ManualBankPayment) {
            return Err(DomainError::Forbidden(
                "Pencatatan transfer memerlukan kasir berwenang".into(),
            ));
        }
        let invalid = if tender.full_method.is_some() {
            tender.method_code() == "INVALID"
                || tender.amount_idr != grand_total.0
                || cmd.cash_tendered_idr != 0
        } else {
            tender.amount_idr >= grand_total.0
        };
        if cmd.was_offline || tender.amount_idr <= 0 || invalid {
            return Err(DomainError::Validation(
                "Periksa koneksi, metode dan nominal pembayaran nontunai".into(),
            ));
        }
        tender.reference = expense_text(&tender.reference, "Referensi transfer bank", 100)?;
        Some(tender)
    } else {
        None
    };
    let cash_received = grand_total.checked_sub(MoneyIdr(
        bank_tender.as_ref().map_or(0, |tender| tender.amount_idr),
    ))?;
    let cash_tendered = MoneyIdr::non_negative(cmd.cash_tendered_idr)?;
    if cash_tendered < cash_received {
        return Err(DomainError::InsufficientCash {
            required: cash_received.0,
            tendered: cash_tendered.0,
        });
    }
    let change = cash_tendered.checked_sub(cash_received)?;

    Ok(PricedSaleQuote {
        items: priced_items,
        subtotal_idr: subtotal,
        discount_idr: total_discount,
        tax_idr: tax,
        grand_total_idr: grand_total,
        total_cogs_idr: total_cogs,
        gross_profit_idr: gross_profit,
        cash_tendered_idr: cash_tendered,
        cash_received_idr: cash_received,
        bank_tender,
        change_idr: change,
    })
}

/// Authoritative domain-specific conflict resolution strategy (never LWW for financial/stock ledgers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictDomain {
    Sales,
    Payments,
    Inventory,
    Finance,
    Loyalty,
    Products,
    Pricing,
    Customers,
    Bookings,
    TableOccupancy,
    Refunds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictStrategy {
    AppendOnlyTransactions,
    IdempotencyAndProviderVerification,
    MovementLedger,
    BalancedJournalEntries,
    PointsMovementLedger,
    VersionedOptimisticUpdates,
    EffectiveDatedVersions,
    VersionedMergeRules,
    AtomicReservations,
    CentralizedReservationControl,
    AuthorizedReversalTransactions,
}

pub fn conflict_policy_for(domain: ConflictDomain) -> ConflictStrategy {
    match domain {
        ConflictDomain::Sales => ConflictStrategy::AppendOnlyTransactions,
        ConflictDomain::Payments => ConflictStrategy::IdempotencyAndProviderVerification,
        ConflictDomain::Inventory => ConflictStrategy::MovementLedger,
        ConflictDomain::Finance => ConflictStrategy::BalancedJournalEntries,
        ConflictDomain::Loyalty => ConflictStrategy::PointsMovementLedger,
        ConflictDomain::Products => ConflictStrategy::VersionedOptimisticUpdates,
        ConflictDomain::Pricing => ConflictStrategy::EffectiveDatedVersions,
        ConflictDomain::Customers => ConflictStrategy::VersionedMergeRules,
        ConflictDomain::Bookings => ConflictStrategy::AtomicReservations,
        ConflictDomain::TableOccupancy => ConflictStrategy::CentralizedReservationControl,
        ConflictDomain::Refunds => ConflictStrategy::AuthorizedReversalTransactions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use newsystem_pos_shared_types::{new_uuid_v7, SaleLineInputDto};

    fn sample_catalog(id: &str) -> Option<CatalogItemSnapshot> {
        if id == "prod-kopi" {
            Some(CatalogItemSnapshot {
                id: "prod-kopi".into(),
                sku: "KOPI-01".into(),
                name: "Es Kopi Susu Gula Aren".into(),
                unit: "cup".into(),
                price_idr: MoneyIdr(22_000),
                cost_idr: MoneyIdr(8_500),
                active: true,
            })
        } else {
            None
        }
    }

    #[test]
    fn cash_sale_calculates_exact_totals_tax_cogs_and_change() {
        let cmd = PushCashSaleCommand {
            transaction_id: new_uuid_v7(),
            idempotency_key: new_uuid_v7(),
            client_created_at: "2026-12-09T01:00:00Z".into(),
            cashier_shift_id: None,
            customer_id: None,
            held_cart_id: None,
            was_offline: false,
            items: vec![SaleLineInputDto {
                product_id: "prod-kopi".into(),
                quantity_milli: 2_000,
                discount_idr: 0,
                custom_unit_price_idr: None,
            }],
            order_discount_idr: 0,
            tax_bps: 1_100, // 11% PPN
            cash_tendered_idr: 50_000,
            bank_tender: None,
            note: None,
        };
        let quote = price_cash_sale(&cmd, Role::Cashier, sample_catalog).unwrap();
        assert_eq!(quote.subtotal_idr, MoneyIdr(44_000));
        assert_eq!(quote.tax_idr, MoneyIdr(4_840));
        assert_eq!(quote.grand_total_idr, MoneyIdr(48_840));
        assert_eq!(quote.total_cogs_idr, MoneyIdr(17_000));
        assert_eq!(quote.gross_profit_idr, MoneyIdr(27_000));
        assert_eq!(quote.change_idr, MoneyIdr(1_160));
    }

    #[test]
    fn cashier_cannot_override_price_or_apply_unauthorized_discount() {
        let base_cmd = PushCashSaleCommand {
            transaction_id: new_uuid_v7(),
            idempotency_key: new_uuid_v7(),
            client_created_at: "2026-12-09T01:00:00Z".into(),
            cashier_shift_id: None,
            customer_id: None,
            held_cart_id: None,
            was_offline: false,
            items: vec![SaleLineInputDto {
                product_id: "prod-kopi".into(),
                quantity_milli: 1_000,
                discount_idr: 0,
                custom_unit_price_idr: Some(1_000),
            }],
            order_discount_idr: 0,
            tax_bps: 0,
            cash_tendered_idr: 50_000,
            bank_tender: None,
            note: None,
        };
        let err = price_cash_sale(&base_cmd, Role::Cashier, sample_catalog).unwrap_err();
        assert!(matches!(err, DomainError::Forbidden(_)));

        // Owner IS permitted to override price
        let owner_quote = price_cash_sale(&base_cmd, Role::Owner, sample_catalog).unwrap();
        assert_eq!(owner_quote.grand_total_idr, MoneyIdr(1_000));
    }
}
