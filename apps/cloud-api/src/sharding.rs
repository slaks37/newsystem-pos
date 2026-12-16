//! Tenant D1 Shard Router & Scheduled TTL Pruning.
//!
//! Architecture:
//! - Primary binding `"DB"` acts as both the control-plane directory (`tenant_shard_registry`,
//!   `user_shard_directory`), global CMS/platform DB, and Shard 0 for legacy tenants.
//! - Additional D1 bindings listed in `SHARD_BINDINGS` (e.g. `"DB,DB_SHARD_1,DB_SHARD_2,..."`)
//!   each receive up to `SHARD_MAX_TENANTS` (default 50) new tenants before overflowing to the
//!   next shard (or least-loaded shard once all configured shards reach the soft target).
//! - Signed `SessionClaims.shard` routes authenticated requests directly to the tenant's D1
//!   binding with zero extra directory round-trips.
//! - Scheduled Cron TTL pruning removes only ephemeral technical records (`idempotency_keys` > 7d,
//!   `event_outbox` > 30d, expired `password_reset_tokens` > 1d, expired `sessions` > 30d) in
//!   bounded batches without ever touching sales receipts, stock movements, or accounting journals.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use worker::*;

use crate::db::{d1_str, ApiFailure};

pub const PRIMARY_SHARD: &str = "DB";
const DEFAULT_MAX_TENANTS_PER_SHARD: i64 = 50;
const PRUNE_BATCH_LIMIT: i64 = 1000;
const IDEMPOTENCY_TTL_DAYS: i64 = 7;
const EVENT_OUTBOX_TTL_DAYS: i64 = 30;
const PASSWORD_RESET_TTL_DAYS: i64 = 1;
const EXPIRED_SESSION_TTL_DAYS: i64 = 30;

/// Return the ordered list of valid, bound D1 shard names from `SHARD_BINDINGS` (always starts with `"DB"`).
pub fn configured_shards(env: &Env) -> Vec<String> {
    let raw = env
        .var("SHARD_BINDINGS")
        .ok()
        .map(|v| v.to_string())
        .unwrap_or_else(|| PRIMARY_SHARD.to_string());

    let mut shards = Vec::new();
    for part in raw.split(',') {
        let name = part.trim();
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            continue;
        }
        if env.d1(name).is_ok() && !shards.iter().any(|s| s == name) {
            shards.push(name.to_string());
        }
    }
    if shards.is_empty() {
        shards.push(PRIMARY_SHARD.to_string());
    }
    shards
}

pub fn max_tenants_per_shard(env: &Env) -> i64 {
    env.var("SHARD_MAX_TENANTS")
        .ok()
        .and_then(|v| v.to_string().trim().parse::<i64>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(DEFAULT_MAX_TENANTS_PER_SHARD)
}

pub fn open_shard(env: &Env, binding: &str) -> Result<D1Database, ApiFailure> {
    let name = if binding.trim().is_empty() {
        PRIMARY_SHARD
    } else {
        binding.trim()
    };
    env.d1(name)
        .map_err(|e| ApiFailure::internal(format!("D1 shard '{name}' unavailable: {e}")))
}

pub fn all_shard_dbs(env: &Env) -> Vec<(String, D1Database)> {
    configured_shards(env)
        .into_iter()
        .filter_map(|name| env.d1(&name).ok().map(|db| (name, db)))
        .collect()
}

/// Resolve which D1 shard hosts `email` using primary `user_shard_directory`, defaulting to `"DB"` for legacy users.
pub async fn resolve_user_shard(
    primary_db: &D1Database,
    email: &str,
) -> Result<String, ApiFailure> {
    let normalized = email.trim().to_lowercase();
    if normalized.is_empty() {
        return Ok(PRIMARY_SHARD.to_string());
    }
    let found = primary_db
        .prepare("SELECT shard_binding FROM user_shard_directory WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&normalized)])?
        .first::<String>(Some("shard_binding"))
        .await?;
    Ok(found.unwrap_or_else(|| PRIMARY_SHARD.to_string()))
}

/// Global uniqueness check across all shards (checks `user_shard_directory` + legacy `DB.users`).
pub async fn email_exists_globally(
    primary_db: &D1Database,
    email: &str,
) -> Result<bool, ApiFailure> {
    let normalized = email.trim().to_lowercase();
    let in_dir = primary_db
        .prepare("SELECT email FROM user_shard_directory WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&normalized)])?
        .first::<String>(Some("email"))
        .await?;
    if in_dir.is_some() {
        return Ok(true);
    }
    let in_legacy = primary_db
        .prepare("SELECT id FROM users WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&normalized)])?
        .first::<String>(Some("id"))
        .await?;
    Ok(in_legacy.is_some())
}

/// Select the target D1 shard for a newly registering tenant:
/// picks the first configured shard with `< SHARD_MAX_TENANTS` tenants (default 50),
/// or the least-loaded shard if all shards have reached the soft cap.
pub async fn pick_shard_for_new_tenant(
    primary_db: &D1Database,
    env: &Env,
) -> Result<String, ApiFailure> {
    let shards = configured_shards(env);
    if shards.len() <= 1 {
        return Ok(shards
            .into_iter()
            .next()
            .unwrap_or_else(|| PRIMARY_SHARD.to_string()));
    }

    #[derive(Deserialize)]
    struct ShardCountRow {
        shard_binding: String,
        cnt: i64,
    }
    let rows = primary_db
        .prepare(
            "SELECT shard_binding, COUNT(*) AS cnt FROM tenant_shard_registry GROUP BY shard_binding",
        )
        .all()
        .await?
        .results::<ShardCountRow>()?;

    let mut counts: HashMap<String, i64> = shards.iter().map(|s| (s.clone(), 0)).collect();
    for r in rows {
        if let Some(entry) = counts.get_mut(&r.shard_binding) {
            *entry = r.cnt;
        }
    }

    // Account for legacy pre-sharding merchants on primary "DB" not yet listed in tenant_shard_registry
    if let Some(primary_count) = counts.get_mut(PRIMARY_SHARD) {
        let legacy_extra = primary_db
            .prepare(
                "SELECT COUNT(*) AS cnt FROM merchants m \
                 WHERE NOT EXISTS (SELECT 1 FROM tenant_shard_registry r WHERE r.merchant_id = m.id)",
            )
            .first::<i64>(Some("cnt"))
            .await?
            .unwrap_or(0);
        *primary_count += legacy_extra;
    }

    let soft_cap = max_tenants_per_shard(env);
    if let Some(first_available) = shards
        .iter()
        .find(|name| counts.get(*name).copied().unwrap_or(0) < soft_cap)
    {
        return Ok(first_available.clone());
    }

    // All configured shards reached soft_cap -> pick least-loaded shard
    let least = shards
        .into_iter()
        .min_by_key(|name| counts.get(name).copied().unwrap_or(0))
        .unwrap_or_else(|| PRIMARY_SHARD.to_string());
    Ok(least)
}

pub async fn record_tenant_shard(
    primary_db: &D1Database,
    merchant_id: &str,
    owner_email: &str,
    shard_binding: &str,
) -> Result<(), ApiFailure> {
    let now = Utc::now().to_rfc3339();
    let email = owner_email.trim().to_lowercase();
    primary_db
        .batch(vec![
            primary_db
                .prepare(
                    "INSERT OR REPLACE INTO tenant_shard_registry (merchant_id, shard_binding, created_at) \
                     VALUES (?1, ?2, ?3)",
                )
                .bind(&[d1_str(merchant_id), d1_str(shard_binding), d1_str(&now)])?,
            primary_db
                .prepare(
                    "INSERT OR REPLACE INTO user_shard_directory (email, merchant_id, shard_binding, created_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .bind(&[
                    d1_str(&email),
                    d1_str(merchant_id),
                    d1_str(shard_binding),
                    d1_str(&now),
                ])?,
        ])
        .await?;
    Ok(())
}

pub async fn record_user_shard(
    primary_db: &D1Database,
    email: &str,
    merchant_id: &str,
    shard_binding: &str,
) -> Result<(), ApiFailure> {
    let now = Utc::now().to_rfc3339();
    let email = email.trim().to_lowercase();
    primary_db
        .prepare(
            "INSERT OR REPLACE INTO user_shard_directory (email, merchant_id, shard_binding, created_at) \
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&[
            d1_str(&email),
            d1_str(merchant_id),
            d1_str(shard_binding),
            d1_str(&now),
        ])?
        .run()
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PruneSummary {
    pub shard: String,
    pub idempotency_keys_deleted: i64,
    pub event_outbox_deleted: i64,
    pub password_reset_tokens_deleted: i64,
    pub expired_sessions_deleted: i64,
}

async fn delete_bounded(db: &D1Database, sql: &str, cutoff: &str) -> Result<i64, ApiFailure> {
    let res = db
        .prepare(sql)
        .bind(&[d1_str(cutoff), (PRUNE_BATCH_LIMIT as f64).into()])?
        .run()
        .await?;
    Ok(res
        .meta()
        .ok()
        .flatten()
        .and_then(|m| m.changes)
        .unwrap_or(0) as i64)
}

/// Prune expired ephemeral technical records on a single D1 shard without ever touching
/// receipts, stock movements, or accounting journals.
pub async fn prune_expired_records(
    shard_name: &str,
    db: &D1Database,
) -> Result<PruneSummary, ApiFailure> {
    let now = Utc::now();
    let idem_cutoff = (now - Duration::days(IDEMPOTENCY_TTL_DAYS)).to_rfc3339();
    let outbox_cutoff = (now - Duration::days(EVENT_OUTBOX_TTL_DAYS)).to_rfc3339();
    let reset_cutoff = (now - Duration::days(PASSWORD_RESET_TTL_DAYS)).to_rfc3339();
    let session_cutoff = (now - Duration::days(EXPIRED_SESSION_TTL_DAYS)).to_rfc3339();

    let idempotency_keys_deleted = delete_bounded(
        db,
        "DELETE FROM idempotency_keys WHERE rowid IN (\
            SELECT rowid FROM idempotency_keys WHERE created_at < ?1 LIMIT ?2\
         )",
        &idem_cutoff,
    )
    .await?;

    let event_outbox_deleted = delete_bounded(
        db,
        "DELETE FROM event_outbox WHERE rowid IN (\
            SELECT rowid FROM event_outbox WHERE accepted_at < ?1 LIMIT ?2\
         )",
        &outbox_cutoff,
    )
    .await?;

    let password_reset_tokens_deleted = delete_bounded(
        db,
        "DELETE FROM password_reset_tokens WHERE rowid IN (\
            SELECT rowid FROM password_reset_tokens WHERE expires_at < ?1 LIMIT ?2\
         )",
        &reset_cutoff,
    )
    .await?;

    let expired_sessions_deleted = delete_bounded(
        db,
        "DELETE FROM sessions WHERE rowid IN (\
            SELECT rowid FROM sessions WHERE expires_at < ?1 LIMIT ?2\
         )",
        &session_cutoff,
    )
    .await?;

    Ok(PruneSummary {
        shard: shard_name.to_string(),
        idempotency_keys_deleted,
        event_outbox_deleted,
        password_reset_tokens_deleted,
        expired_sessions_deleted,
    })
}

/// Run TTL pruning across all configured D1 shards (called from `#[event(scheduled)]`).
pub async fn prune_all_shards(env: &Env) -> Vec<PruneSummary> {
    let mut out = Vec::new();
    for (name, db) in all_shard_dbs(env) {
        match prune_expired_records(&name, &db).await {
            Ok(summary) => {
                if summary.idempotency_keys_deleted > 0
                    || summary.event_outbox_deleted > 0
                    || summary.password_reset_tokens_deleted > 0
                    || summary.expired_sessions_deleted > 0
                {
                    console_log!(
                        "TTL prune [{}]: idem={}, outbox={}, reset_tokens={}, sessions={}",
                        summary.shard,
                        summary.idempotency_keys_deleted,
                        summary.event_outbox_deleted,
                        summary.password_reset_tokens_deleted,
                        summary.expired_sessions_deleted
                    );
                }
                out.push(summary);
            }
            Err(err) => {
                console_error!("TTL prune failed on shard {}: {}", name, err.message);
            }
        }
    }
    out
}
