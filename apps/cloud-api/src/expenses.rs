use chrono::{Days, FixedOffset, NaiveDate, SecondsFormat, Utc};
use newsystem_pos_domain::{expense_text, normalize_expense};
use newsystem_pos_finance::{accounts, BalancedJournal, JournalLineSpec};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreateExpense, ExpenseDetails, ExpenseEntry, ExpenseFunding,
    ExpensePage, MoneyIdr, PeriodFinanceSummary, Permission, ReverseExpense,
};
use serde::{de::DeserializeOwned, Deserialize};
use worker::{D1Database, D1PreparedStatement, Method, Request, Response};

use crate::{
    db::{append_journal_stmts, d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const EXPENSES: &str = "/api/v1/finance/expenses";
const SUMMARY: &str = "/api/v1/finance/period-summary";
const PROJECTION: &str = "SELECT e.id,e.amount_idr,e.category,e.funding,e.description,e.document_reference,
    e.recorded_at,e.actor_id AS recorded_by,r.recorded_at AS reversed_at,r.actor_id AS reversed_by,r.reason AS reversal_reason
    FROM operating_expenses e LEFT JOIN expense_reversals r ON r.expense_id=e.id";

fn is_id(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value)
}

fn check_id(value: &str) -> Result<(), ApiFailure> {
    if is_id(value) {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID biaya atau kunci idempotensi tidak valid",
        ))
    }
}

fn not_found() -> ApiFailure {
    ApiFailure::not_found("Biaya operasional tidak ditemukan")
}

async fn get(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<ExpenseEntry, ApiFailure> {
    db.prepare(format!(
        "{PROJECTION} WHERE e.id=?1 AND e.merchant_id=?2 AND e.outlet_id=?3"
    ))
    .bind(&[
        d1_str(id),
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
    ])?
    .first(None)
    .await?
    .ok_or_else(not_found)
}

async fn list(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<ExpensePage, ApiFailure> {
    let url = req.url()?;
    let before = url
        .query_pairs()
        .find(|(name, _)| name == "before")
        .map(|(_, value)| value.into_owned());
    let (time, id) = match before.as_deref() {
        Some(value) => {
            let (time, id) = value
                .split_once('|')
                .filter(|(time, id)| {
                    time.len() <= 35
                        && chrono::DateTime::parse_from_rfc3339(time).is_ok()
                        && is_id(id)
                })
                .ok_or_else(|| ApiFailure::bad_request("Kursor biaya tidak valid"))?;
            (Some(time), Some(id))
        }
        None => (None, None),
    };
    let mut expenses = db
        .prepare(format!(
            "{PROJECTION}
        WHERE e.merchant_id=?1 AND e.outlet_id=?2 AND (?3 IS NULL OR (e.recorded_at,e.id)<(?3,?4))
        ORDER BY e.recorded_at DESC,e.id DESC LIMIT 51"
        ))
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(time),
            d1_opt_str(id),
        ])?
        .all()
        .await?
        .results::<ExpenseEntry>()?;
    let next_before = if expenses.len() > 50 {
        expenses.pop();
        expenses
            .last()
            .map(|value| format!("{}|{}", value.recorded_at, value.id))
    } else {
        None
    };
    Ok(ExpensePage {
        expenses,
        next_before,
    })
}

struct ExpenseJournal<'a> {
    id: &'a str,
    details: &'a ExpenseDetails,
    recorded_at: &'a str,
    reversal: bool,
}

impl ExpenseJournal<'_> {
    fn add_to(
        &self,
        db: &D1Database,
        claims: &SessionClaims,
        batch: &mut Vec<D1PreparedStatement>,
    ) -> Result<(), ApiFailure> {
        let offset = match self.details.funding {
            ExpenseFunding::Bank => accounts::BANK_SETTLEMENT,
            ExpenseFunding::Payable => accounts::ACCOUNTS_PAYABLE,
        };
        let amount = MoneyIdr(self.details.amount_idr);
        let (entry_type, description, debit, credit) = if self.reversal {
            (
                "OPERATING_EXPENSE_REVERSAL",
                "Pembalik biaya operasional",
                offset,
                accounts::OPERATING_EXPENSES,
            )
        } else {
            (
                "OPERATING_EXPENSE",
                self.details.description.as_str(),
                accounts::OPERATING_EXPENSES,
                offset,
            )
        };
        let journal = BalancedJournal::build(
            entry_type,
            self.id,
            description,
            vec![
                JournalLineSpec::debit(debit, amount),
                JournalLineSpec::credit(credit, amount),
            ],
        )
        .map_err(|error| ApiFailure::bad_request(error.to_string()))?;
        append_journal_stmts(
            db,
            batch,
            &new_uuid_v7(),
            &claims.merchant_id,
            &claims.outlet_id,
            &journal,
            self.recorded_at,
        )
    }
}

async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    input: CreateExpense,
) -> Result<ExpenseEntry, ApiFailure> {
    let id = &input.idempotency_key;
    check_id(id)?;
    let details = normalize_expense(input.details)?;
    let now = now_utc_rfc3339();
    let insert = db.prepare("INSERT INTO operating_expenses (id,merchant_id,outlet_id,amount_idr,category,funding,description,
        document_reference,actor_id,device_id,recorded_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)")
        .bind(&[d1_str(id), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_i64(details.amount_idr)?,
          d1_str(details.category.as_str()), d1_str(details.funding.as_str()), d1_str(&details.description),
          d1_str(&details.document_reference), d1_str(&claims.user_id), d1_str(&claims.device_id), d1_str(&now)])?;
    let mut batch = vec![insert];
    ExpenseJournal {
        id,
        details: &details,
        recorded_at: &now,
        reversal: false,
    }
    .add_to(db, claims, &mut batch)?;
    match db.batch(batch).await {
        Ok(_) => get(db, claims, id).await,
        Err(error) if error.to_string().contains("operating_expenses.id") => {
            let existing = get(db, claims, id).await?;
            if existing.recorded_by == claims.user_id && existing.details == details {
                Ok(existing)
            } else {
                Err(ApiFailure::conflict(
                    "Kunci sudah digunakan untuk biaya lain",
                ))
            }
        }
        Err(error) if error.to_string().contains("expense_actor_ineligible") => Err(
            ApiFailure::forbidden("Hanya petugas keuangan pada cabang yang dapat mencatat biaya"),
        ),
        Err(error) => Err(error.into()),
    }
}

async fn reverse(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: ReverseExpense,
) -> Result<ExpenseEntry, ApiFailure> {
    check_id(&input.idempotency_key)?;
    let reason = expense_text(&input.reason, "Alasan pembalik", 200)?;
    let existing = get(db, claims, id).await?;
    let now = now_utc_rfc3339();
    let insert = db
        .prepare(
            "INSERT INTO expense_reversals (id,expense_id,reason,actor_id,device_id,recorded_at)
        VALUES(?1,?2,?3,?4,?5,?6)",
        )
        .bind(&[
            d1_str(&input.idempotency_key),
            d1_str(id),
            d1_str(&reason),
            d1_str(&claims.user_id),
            d1_str(&claims.device_id),
            d1_str(&now),
        ])?;
    let mut batch = vec![insert];
    ExpenseJournal {
        id,
        details: &existing.details,
        recorded_at: &now,
        reversal: true,
    }
    .add_to(db, claims, &mut batch)?;
    match db.batch(batch).await {
        Ok(_) => get(db, claims, id).await,
        Err(error) if error.to_string().contains("expense_reversals.") => {
            let retry = db.prepare("SELECT 1 AS ok FROM expense_reversals WHERE expense_id=?1 AND id=?2 AND actor_id=?3 AND reason=?4")
                .bind(&[d1_str(id),d1_str(&input.idempotency_key),d1_str(&claims.user_id),d1_str(&reason)])?
                .first::<i32>(Some("ok")).await?.is_some();
            if retry {
                get(db, claims, id).await
            } else {
                Err(ApiFailure::conflict(
                    "Biaya sudah dibalik atau kunci sudah dipakai",
                ))
            }
        }
        Err(error) if error.to_string().contains("expense_actor_ineligible") => Err(
            ApiFailure::forbidden("Hanya petugas keuangan pada cabang yang dapat membalik biaya"),
        ),
        Err(error) => Err(error.into()),
    }
}

fn date(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .filter(|value| raw.len() == 10 && value.to_string() == raw)
}

fn window(from: &str, through: &str) -> Result<(String, String), ApiFailure> {
    let invalid = || ApiFailure::bad_request("Pilih rentang tanggal WIB paling banyak 366 hari");
    let start = date(from).ok_or_else(invalid)?;
    let last = date(through).ok_or_else(invalid)?;
    let duration = last.signed_duration_since(start).num_days();
    if !(0..366).contains(&duration) {
        return Err(invalid());
    }
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid WIB offset");
    let utc_boundary = |day: NaiveDate| {
        day.and_hms_opt(0, 0, 0)?
            .and_local_timezone(wib)
            .single()
            .map(|date| {
                date.with_timezone(&Utc)
                    .to_rfc3339_opts(SecondsFormat::Secs, false)
            })
    };
    let end = last.checked_add_days(Days::new(1)).ok_or_else(invalid)?;
    Ok((
        utc_boundary(start).ok_or_else(invalid)?,
        utc_boundary(end).ok_or_else(invalid)?,
    ))
}

#[derive(Deserialize)]
struct AccountNet {
    account_code: String,
    debit_minus_credit: String,
}

async fn summarize(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<PeriodFinanceSummary, ApiFailure> {
    let query = req.url()?;
    let from = query
        .query_pairs()
        .find(|(key, _)| key == "from")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let through = query
        .query_pairs()
        .find(|(key, _)| key == "through")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let (start, exclusive_end) = window(&from, &through)?;
    let rows = db.prepare("SELECT l.account_code,CAST(SUM(l.debit_idr-l.credit_idr) AS TEXT) AS debit_minus_credit
        FROM journal_entries e JOIN journal_lines l ON l.journal_entry_id=e.id AND l.merchant_id=e.merchant_id AND l.outlet_id=e.outlet_id
        WHERE e.merchant_id=?1 AND e.outlet_id=?2 AND e.created_at>=?3 AND e.created_at<?4
          AND l.account_code IN (?5,?6,?7,?8,?9,?10) GROUP BY l.account_code")
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(&start), d1_str(&exclusive_end),
            d1_str(accounts::SALES_REVENUE), d1_str(accounts::SALES_RETURNS), d1_str(accounts::COGS_HPP),
            d1_str(accounts::OPERATING_EXPENSES), d1_str(accounts::CASH_OUTLET), d1_str(accounts::BANK_SETTLEMENT)])?
        .all().await?.results::<AccountNet>()?;
    let out_of_range = || {
        ApiFailure::bad_request(
            "Ringkasan terlalu besar. Gunakan rentang tanggal yang lebih pendek.",
        )
    };
    let net = |account: &str| -> Result<i128, ApiFailure> {
        rows.iter()
            .find(|row| row.account_code == account)
            .map_or(Ok(0), |row| {
                row.debit_minus_credit.parse().map_err(|_| out_of_range())
            })
    };
    let exact = |value: i128| -> Result<i64, ApiFailure> {
        let value = i64::try_from(value).map_err(|_| out_of_range())?;
        d1_i64(value).map_err(|_| out_of_range())?;
        Ok(value)
    };
    let sales = -net(accounts::SALES_REVENUE)? - net(accounts::SALES_RETURNS)?;
    let cogs = net(accounts::COGS_HPP)?;
    let expenses = net(accounts::OPERATING_EXPENSES)?;
    let gross_profit = sales - cogs;
    Ok(PeriodFinanceSummary {
        from,
        through,
        net_sales_idr: exact(sales)?,
        cogs_idr: exact(cogs)?,
        gross_profit_idr: exact(gross_profit)?,
        operating_expenses_idr: exact(expenses)?,
        profit_after_expenses_idr: exact(gross_profit - expenses)?,
        cash_ledger_net_idr: exact(net(accounts::CASH_OUTLET)?)?,
        bank_ledger_net_idr: exact(net(accounts::BANK_SETTLEMENT)?)?,
    })
}

async fn decode<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data biaya tidak valid"))
}

pub fn is_route(path: &str) -> bool {
    path == EXPENSES
        || path == SUMMARY
        || path
            .strip_prefix(EXPENSES)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    let permission = if method == &Method::Get {
        Permission::FinanceRead
    } else {
        Permission::FinanceWrite
    };
    enforce_permission(claims, permission)
        .map_err(|error| ApiFailure::forbidden(error.to_string()))?;
    match (method, path) {
        (Method::Get, SUMMARY) => Ok(json_response(200, &summarize(db, claims, req).await?)?),
        (Method::Get, EXPENSES) => Ok(json_response(200, &list(db, claims, req).await?)?),
        (Method::Post, EXPENSES) => Ok(json_response(
            200,
            &create(db, claims, decode(req).await?).await?,
        )?),
        _ => {
            let suffix = path
                .strip_prefix(EXPENSES)
                .and_then(|value| value.strip_prefix('/'))
                .ok_or_else(not_found)?;
            let (id, action) = suffix.split_once('/').unwrap_or((suffix, ""));
            check_id(id)?;
            let result = match (method, action) {
                (Method::Get, "") => get(db, claims, id).await?,
                (Method::Post, "reverse") => reverse(db, claims, id, decode(req).await?).await?,
                _ => return Err(not_found()),
            };
            Ok(json_response(200, &result)?)
        }
    }
}
