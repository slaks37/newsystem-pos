//! Auditable double-entry accounting engine for New System POS.
//! Enforces balanced journal construction (`SUM(debit_idr) == SUM(credit_idr)`),
//! immutability via reversal entries, and zero floating-point arithmetic.

use newsystem_pos_shared_types::{MoneyError, MoneyIdr};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod accounts {
    pub const CASH_OUTLET: &str = "1000";
    pub const BANK_SETTLEMENT: &str = "1100";
    pub const INVENTORY_ASSET: &str = "1200";
    pub const ACCOUNTS_PAYABLE: &str = "2000";
    pub const TAX_PAYABLE: &str = "2100";
    pub const OWNER_EQUITY: &str = "3000";
    pub const SALES_REVENUE: &str = "4000";
    pub const SALES_RETURNS: &str = "4100";
    pub const COGS_HPP: &str = "5000";
    pub const OPERATING_EXPENSES: &str = "5100";
    pub const INVENTORY_ADJUSTMENT: &str = "5200";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccountCategory {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

impl AccountCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asset => "ASSET",
            Self::Liability => "LIABILITY",
            Self::Equity => "EQUITY",
            Self::Revenue => "REVENUE",
            Self::Expense => "EXPENSE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSeed {
    pub code: &'static str,
    pub name: &'static str,
    pub category: AccountCategory,
}

pub fn default_chart_of_accounts() -> Vec<AccountSeed> {
    vec![
        AccountSeed {
            code: accounts::CASH_OUTLET,
            name: "Kas Outlet",
            category: AccountCategory::Asset,
        },
        AccountSeed {
            code: accounts::BANK_SETTLEMENT,
            name: "Bank & Settlement Digital",
            category: AccountCategory::Asset,
        },
        AccountSeed {
            code: accounts::INVENTORY_ASSET,
            name: "Persediaan Barang",
            category: AccountCategory::Asset,
        },
        AccountSeed {
            code: accounts::ACCOUNTS_PAYABLE,
            name: "Utang Usaha",
            category: AccountCategory::Liability,
        },
        AccountSeed {
            code: accounts::TAX_PAYABLE,
            name: "Utang Pajak (PPN)",
            category: AccountCategory::Liability,
        },
        AccountSeed {
            code: accounts::OWNER_EQUITY,
            name: "Modal Pemilik",
            category: AccountCategory::Equity,
        },
        AccountSeed {
            code: accounts::SALES_REVENUE,
            name: "Pendapatan Penjualan",
            category: AccountCategory::Revenue,
        },
        AccountSeed {
            code: accounts::SALES_RETURNS,
            name: "Retur Penjualan",
            category: AccountCategory::Revenue,
        },
        AccountSeed {
            code: accounts::COGS_HPP,
            name: "Harga Pokok Penjualan (HPP)",
            category: AccountCategory::Expense,
        },
        AccountSeed {
            code: accounts::OPERATING_EXPENSES,
            name: "Beban Operasional",
            category: AccountCategory::Expense,
        },
        AccountSeed {
            code: accounts::INVENTORY_ADJUSTMENT,
            name: "Penyesuaian & Selisih Stok",
            category: AccountCategory::Expense,
        },
    ]
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FinanceError {
    #[error("journal entry must contain at least two lines")]
    EmptyJournal,
    #[error("invalid journal line for account {account_code}: debit={debit}, credit={credit}")]
    InvalidLine {
        account_code: String,
        debit: i64,
        credit: i64,
    },
    #[error("unbalanced journal entry: total_debit={total_debit} != total_credit={total_credit}")]
    Unbalanced { total_debit: i64, total_credit: i64 },
    #[error("money overflow: {0}")]
    Money(#[from] MoneyError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLineSpec {
    pub account_code: String,
    pub debit_idr: MoneyIdr,
    pub credit_idr: MoneyIdr,
}

impl JournalLineSpec {
    pub fn debit(account_code: impl Into<String>, amount: MoneyIdr) -> Self {
        Self {
            account_code: account_code.into(),
            debit_idr: amount,
            credit_idr: MoneyIdr::ZERO,
        }
    }

    pub fn credit(account_code: impl Into<String>, amount: MoneyIdr) -> Self {
        Self {
            account_code: account_code.into(),
            debit_idr: MoneyIdr::ZERO,
            credit_idr: amount,
        }
    }
}

/// Guaranteed-balanced double-entry journal ready for atomic persistence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalancedJournal {
    pub entry_type: String,
    pub reference_id: String,
    pub description: String,
    pub total_debit_idr: MoneyIdr,
    pub total_credit_idr: MoneyIdr,
    pub lines: Vec<JournalLineSpec>,
}

impl BalancedJournal {
    pub fn build(
        entry_type: impl Into<String>,
        reference_id: impl Into<String>,
        description: impl Into<String>,
        lines: Vec<JournalLineSpec>,
    ) -> Result<Self, FinanceError> {
        if lines.len() < 2 {
            return Err(FinanceError::EmptyJournal);
        }
        let mut total_debit = MoneyIdr::ZERO;
        let mut total_credit = MoneyIdr::ZERO;
        for line in &lines {
            let valid = (line.debit_idr.0 > 0 && line.credit_idr.0 == 0)
                || (line.credit_idr.0 > 0 && line.debit_idr.0 == 0);
            if !valid {
                return Err(FinanceError::InvalidLine {
                    account_code: line.account_code.clone(),
                    debit: line.debit_idr.0,
                    credit: line.credit_idr.0,
                });
            }
            total_debit = total_debit.checked_add(line.debit_idr)?;
            total_credit = total_credit.checked_add(line.credit_idr)?;
        }
        if total_debit != total_credit {
            return Err(FinanceError::Unbalanced {
                total_debit: total_debit.0,
                total_credit: total_credit.0,
            });
        }
        Ok(Self {
            entry_type: entry_type.into(),
            reference_id: reference_id.into(),
            description: description.into(),
            total_debit_idr: total_debit,
            total_credit_idr: total_credit,
            lines,
        })
    }
}

/// Build balanced double-entry journal for a completed cash sale.
///
/// - Debit 1000 Cash (`net_revenue + tax`)
/// - Credit 4000 Sales Revenue (`net_revenue`)
/// - Credit 2100 Tax Payable (`tax`, if > 0)
/// - Debit 5000 COGS/HPP (`total_cogs`, if > 0)
/// - Credit 1200 Inventory Asset (`total_cogs`, if > 0)
pub fn build_cash_sale_journal(
    transaction_id: &str,
    receipt_number: &str,
    net_revenue: MoneyIdr,
    tax: MoneyIdr,
    total_cogs: MoneyIdr,
) -> Result<BalancedJournal, FinanceError> {
    build_sale_journal(
        transaction_id,
        receipt_number,
        net_revenue,
        tax,
        total_cogs,
        MoneyIdr::ZERO,
    )
}

pub fn build_sale_journal(
    transaction_id: &str,
    receipt_number: &str,
    net_revenue: MoneyIdr,
    tax: MoneyIdr,
    total_cogs: MoneyIdr,
    bank_portion: MoneyIdr,
) -> Result<BalancedJournal, FinanceError> {
    let cash_received = net_revenue.checked_add(tax)?.checked_sub(bank_portion)?;
    let mut lines = Vec::with_capacity(6);
    if cash_received.0 > 0 {
        lines.push(JournalLineSpec::debit(accounts::CASH_OUTLET, cash_received));
    }
    if bank_portion.0 > 0 {
        lines.push(JournalLineSpec::debit(
            accounts::BANK_SETTLEMENT,
            bank_portion,
        ));
    }
    if net_revenue.0 > 0 {
        lines.push(JournalLineSpec::credit(
            accounts::SALES_REVENUE,
            net_revenue,
        ));
    }
    if tax.0 > 0 {
        lines.push(JournalLineSpec::credit(accounts::TAX_PAYABLE, tax));
    }
    if total_cogs.0 > 0 {
        lines.push(JournalLineSpec::debit(accounts::COGS_HPP, total_cogs));
        lines.push(JournalLineSpec::credit(
            accounts::INVENTORY_ASSET,
            total_cogs,
        ));
    }
    BalancedJournal::build(
        if bank_portion.0 > 0 && cash_received.0 == 0 {
            "NONCASH_SALE"
        } else if bank_portion.0 > 0 {
            "SPLIT_SALE"
        } else {
            "CASH_SALE"
        },
        transaction_id,
        if bank_portion.0 > 0 && cash_received.0 == 0 {
            format!("Penjualan nontunai {receipt_number}")
        } else if bank_portion.0 > 0 {
            format!("Penjualan Tunai dan Transfer {receipt_number}")
        } else {
            format!("Penjualan Tunai {receipt_number}")
        },
        lines,
    )
}

/// Build balanced double-entry journal for a cash refund reversal.
/// Never edits original journal; creates linked compensating entry.
pub fn build_cash_refund_journal(
    transaction_id: &str,
    receipt_number: &str,
    net_revenue: MoneyIdr,
    tax: MoneyIdr,
    total_cogs: MoneyIdr,
) -> Result<BalancedJournal, FinanceError> {
    build_refund_journal(
        transaction_id,
        receipt_number,
        net_revenue,
        tax,
        total_cogs,
        MoneyIdr::ZERO,
    )
}

pub fn build_refund_journal(
    transaction_id: &str,
    receipt_number: &str,
    net_revenue: MoneyIdr,
    tax: MoneyIdr,
    total_cogs: MoneyIdr,
    bank_portion: MoneyIdr,
) -> Result<BalancedJournal, FinanceError> {
    let cash_returned = net_revenue.checked_add(tax)?.checked_sub(bank_portion)?;
    let mut lines = Vec::with_capacity(6);
    if net_revenue.0 > 0 {
        lines.push(JournalLineSpec::debit(accounts::SALES_RETURNS, net_revenue));
    }
    if tax.0 > 0 {
        lines.push(JournalLineSpec::debit(accounts::TAX_PAYABLE, tax));
    }
    if cash_returned.0 > 0 {
        lines.push(JournalLineSpec::credit(
            accounts::CASH_OUTLET,
            cash_returned,
        ));
    }
    if bank_portion.0 > 0 {
        lines.push(JournalLineSpec::credit(
            accounts::BANK_SETTLEMENT,
            bank_portion,
        ));
    }
    if total_cogs.0 > 0 {
        lines.push(JournalLineSpec::debit(
            accounts::INVENTORY_ASSET,
            total_cogs,
        ));
        lines.push(JournalLineSpec::credit(accounts::COGS_HPP, total_cogs));
    }
    BalancedJournal::build(
        if bank_portion.0 > 0 && cash_returned.0 == 0 {
            "NONCASH_REFUND"
        } else if bank_portion.0 > 0 {
            "SPLIT_REFUND"
        } else {
            "CASH_REFUND"
        },
        transaction_id,
        if bank_portion.0 > 0 && cash_returned.0 == 0 {
            format!("Retur nontunai {receipt_number}")
        } else if bank_portion.0 > 0 {
            format!("Retur Tunai dan Transfer {receipt_number}")
        } else {
            format!("Retur & Pengembalian Dana {receipt_number}")
        },
        lines,
    )
}

/// Build balanced journal for opening stock valuation (`Debit 1200 Inventory`, `Credit 3000 Owner Equity`).
pub fn build_opening_stock_journal(
    product_id: &str,
    sku: &str,
    valuation: MoneyIdr,
) -> Result<Option<BalancedJournal>, FinanceError> {
    if valuation.0 <= 0 {
        return Ok(None);
    }
    let journal = BalancedJournal::build(
        "OPENING_STOCK",
        product_id,
        format!("Saldo Awal Persediaan {sku}"),
        vec![
            JournalLineSpec::debit(accounts::INVENTORY_ASSET, valuation),
            JournalLineSpec::credit(accounts::OWNER_EQUITY, valuation),
        ],
    )?;
    Ok(Some(journal))
}

/// Build balanced journal for stock adjustment (positive -> Debit Inventory / Credit Adjustment; negative -> Debit Adjustment / Credit Inventory).
pub fn build_stock_adjustment_journal(
    movement_id: &str,
    sku: &str,
    valuation_delta_signed: i64,
) -> Result<Option<BalancedJournal>, FinanceError> {
    if valuation_delta_signed == 0 {
        return Ok(None);
    }
    let abs_val = MoneyIdr(valuation_delta_signed.abs());
    let lines = if valuation_delta_signed > 0 {
        vec![
            JournalLineSpec::debit(accounts::INVENTORY_ASSET, abs_val),
            JournalLineSpec::credit(accounts::INVENTORY_ADJUSTMENT, abs_val),
        ]
    } else {
        vec![
            JournalLineSpec::debit(accounts::INVENTORY_ADJUSTMENT, abs_val),
            JournalLineSpec::credit(accounts::INVENTORY_ASSET, abs_val),
        ]
    };
    let journal = BalancedJournal::build(
        "STOCK_ADJUSTMENT",
        movement_id,
        format!("Penyesuaian Persediaan {sku}"),
        lines,
    )?;
    Ok(Some(journal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cash_sale_journal_always_balances_with_tax_and_cogs() {
        let j = build_cash_sale_journal(
            "tx-1",
            "KRS-0001",
            MoneyIdr(44_000),
            MoneyIdr(4_840),
            MoneyIdr(17_000),
        )
        .unwrap();
        assert_eq!(j.total_debit_idr, MoneyIdr(65_840));
        assert_eq!(j.total_credit_idr, MoneyIdr(65_840));
        assert_eq!(j.lines.len(), 5);
    }

    #[test]
    fn refund_journal_perfectly_reverses_sale_impact() {
        let sale = build_cash_sale_journal(
            "tx-1",
            "KRS-0001",
            MoneyIdr(100_000),
            MoneyIdr(11_000),
            MoneyIdr(40_000),
        )
        .unwrap();
        let refund = build_cash_refund_journal(
            "tx-1",
            "KRS-0001",
            MoneyIdr(100_000),
            MoneyIdr(11_000),
            MoneyIdr(40_000),
        )
        .unwrap();

        let sum_acct = |code: &str| -> i64 {
            sale.lines
                .iter()
                .chain(refund.lines.iter())
                .filter(|l| l.account_code == code)
                .map(|l| l.debit_idr.0 - l.credit_idr.0)
                .sum()
        };
        assert_eq!(sum_acct(accounts::CASH_OUTLET), 0);
        assert_eq!(sum_acct(accounts::INVENTORY_ASSET), 0);
        assert_eq!(sum_acct(accounts::COGS_HPP), 0);
        assert_eq!(sum_acct(accounts::TAX_PAYABLE), 0);
        // Gross sales (4000) stays intact as credit 100k while returns (4100) records debit 100k -> net revenue = 0
        assert_eq!(
            sum_acct(accounts::SALES_REVENUE) + sum_acct(accounts::SALES_RETURNS),
            0
        );
    }

    #[test]
    fn unbalanced_journal_is_impossible_to_construct() {
        let err = BalancedJournal::build(
            "MANUAL",
            "ref-1",
            "Broken entry",
            vec![
                JournalLineSpec::debit(accounts::CASH_OUTLET, MoneyIdr(10_000)),
                JournalLineSpec::credit(accounts::SALES_REVENUE, MoneyIdr(9_000)),
            ],
        )
        .unwrap_err();
        assert!(matches!(err, FinanceError::Unbalanced { .. }));
    }
}
