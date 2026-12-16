//! Merchant & staff self-service password reset via Brevo Transactional Email API.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration, Utc};
use newsystem_pos_security::{constant_time_eq, random_bytes, validate_password_strength};
use newsystem_pos_shared_types::{
    new_uuid_v7, ForgotPasswordRequest, ForgotPasswordResponse, ResetPasswordRequest,
    ResetPasswordResponse,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use worker::*;

use crate::crypto::hash_password_edge;
use crate::db::{d1_str, ApiFailure};
use crate::platform_auth;

const RESET_TTL_MINUTES: i64 = 15;
const BREVO_ENDPOINT: &str = "https://api.brevo.com/v3/smtp/email";
const GENERIC_SENT_MSG: &str =
    "Jika email terdaftar, kode reset kata sandi telah dikirim ke email Anda.";

fn hash_reset_code(user_id: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(user_id.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    URL_SAFE_NO_PAD.encode(hasher.finalize())
}

fn generate_six_digit_code() -> Result<String, ApiFailure> {
    let bytes = random_bytes::<4>().map_err(|e| ApiFailure::internal(e.to_string()))?;
    let num = u32::from_be_bytes(bytes) % 1_000_000;
    Ok(format!("{num:06}"))
}

fn read_brevo_key(env: &Env) -> Option<String> {
    env.secret("BREVO_API_KEY")
        .or_else(|_| env.var("BREVO_API_KEY"))
        .ok()
        .map(|v| v.to_string())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn is_dev_env(env: &Env) -> bool {
    env.var("APP_ENV")
        .map(|v| v.to_string() == "development")
        .unwrap_or(false)
}

async fn send_brevo_reset_email(
    env: &Env,
    api_key: &str,
    to_email: &str,
    to_name: &str,
    code: &str,
) -> Result<(), ApiFailure> {
    let from_email = env
        .var("EMAIL_FROM")
        .ok()
        .map(|v| v.to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "noreply@newsystem.space".to_string());
    let from_name = env
        .var("EMAIL_FROM_NAME")
        .ok()
        .map(|v| v.to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "New System POS".to_string());

    let safe_name = if to_name.trim().is_empty() {
        "Pengguna New System POS"
    } else {
        to_name.trim()
    };

    let text_content = format!(
        "Halo {safe_name},\n\n\
         Kode reset kata sandi New System POS Anda adalah: {code}\n\n\
         Kode ini berlaku selama {RESET_TTL_MINUTES} menit dan hanya dapat digunakan satu kali.\n\
         Masukkan kode ini pada halaman masuk https://pos.newsystem.space/app/masuk\n\n\
         Jika Anda tidak meminta reset kata sandi, abaikan email ini."
    );

    let html_content = format!(
        "<div style=\"font-family:system-ui,-apple-system,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#0f172a\">\
         <h2 style=\"margin:0 0 12px;color:#0f766e\">Reset Kata Sandi — New System POS</h2>\
         <p style=\"margin:0 0 16px;font-size:14px;line-height:1.6\">Halo, masukkan kode verifikasi berikut untuk mengatur ulang kata sandi akun Anda:</p>\
         <div style=\"background:#f1f5f9;border:1px solid #cbd5e1;border-radius:12px;padding:16px;text-align:center;font-size:32px;font-weight:700;letter-spacing:8px;font-family:monospace;color:#0f172a\">{code}</div>\
         <p style=\"margin:16px 0 0;font-size:13px;color:#475569;line-height:1.5\">Kode berlaku selama <strong>{RESET_TTL_MINUTES} menit</strong> dan hanya dapat dipakai satu kali. Jika Anda tidak merasa meminta reset kata sandi, abaikan email ini.</p>\
         </div>"
    );

    let payload = serde_json::json!({
        "sender": { "name": from_name, "email": from_email },
        "to": [{ "email": to_email, "name": safe_name }],
        "subject": "Kode Reset Kata Sandi — New System POS",
        "htmlContent": html_content,
        "textContent": text_content,
    });
    let body = serde_json::to_string(&payload).map_err(|e| ApiFailure::internal(e.to_string()))?;

    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    headers.set("Accept", "application/json")?;
    headers.set("api-key", api_key)?;

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_body(Some(body.into()))
        .with_headers(headers)
        .with_redirect(RequestRedirect::Manual);

    let request = Request::new_with_init(BREVO_ENDPOINT, &init).map_err(ApiFailure::from)?;
    let signal = AbortSignal::from(web_sys::AbortSignal::timeout_with_u32(8_000));
    let mut resp = Fetch::Request(request)
        .send_with_signal(&signal)
        .await
        .map_err(|_| ApiFailure {
            status: 503,
            code: "EMAIL_PROVIDER_UNAVAILABLE",
            message: "Gagal menghubungi layanan email. Coba lagi sebentar.".into(),
        })?;

    if resp.status_code() >= 300 {
        let _ = resp.text().await;
        return Err(ApiFailure {
            status: 503,
            code: "EMAIL_DELIVERY_FAILED",
            message: "Pengiriman email reset gagal. Pastikan pengirim Brevo sudah terverifikasi."
                .into(),
        });
    }
    Ok(())
}

pub async fn handle_forgot_password(
    db: &D1Database,
    env: &Env,
    req: &Request,
    body: ForgotPasswordRequest,
) -> Result<ForgotPasswordResponse, ApiFailure> {
    platform_auth::limit_merchant_register(env, req).await?;

    let email = body.email.trim().to_lowercase();
    if email.is_empty() || !email.contains('@') || email.len() > 254 {
        return Err(ApiFailure::bad_request("Masukkan alamat email yang valid"));
    }

    // Per-email throttle (max 4 requests / 60s) to protect Brevo daily quota
    let acct_key = format!("pwreset:acct:{email}");
    if !env
        .rate_limiter("COACH_LIMIT")?
        .limit(acct_key)
        .await?
        .success
    {
        return Err(ApiFailure {
            status: 429,
            code: "EDGE_RATE_LIMITED",
            message: "Terlalu banyak permintaan kode untuk email ini. Coba lagi dalam satu menit."
                .into(),
        });
    }

    #[derive(Deserialize)]
    struct UserLookup {
        id: String,
        merchant_id: String,
        name: String,
        active: i64,
    }
    let user = db
        .prepare("SELECT id, merchant_id, name, active FROM users WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&email)])?
        .first::<UserLookup>(None)
        .await?;

    let Some(user) = user else {
        return Ok(ForgotPasswordResponse {
            message: GENERIC_SENT_MSG.into(),
            dev_preview_code: None,
        });
    };
    if user.active != 1 {
        return Ok(ForgotPasswordResponse {
            message: GENERIC_SENT_MSG.into(),
            dev_preview_code: None,
        });
    }

    let brevo_key = read_brevo_key(env);
    let dev = is_dev_env(env);
    if brevo_key.is_none() && !dev {
        return Err(ApiFailure {
            status: 503,
            code: "EMAIL_NOT_CONFIGURED",
            message:
                "Layanan email reset belum dikonfigurasi. Hubungi admin untuk bantuan reset sandi."
                    .into(),
        });
    }

    let code = generate_six_digit_code()?;
    let code_hash = hash_reset_code(&user.id, &code);
    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let expires_at = (now_dt + Duration::minutes(RESET_TTL_MINUTES)).to_rfc3339();
    let token_id = new_uuid_v7();

    db.batch(vec![
        db.prepare(
            "UPDATE password_reset_tokens SET used_at = ?1 WHERE user_id = ?2 AND used_at IS NULL",
        )
        .bind(&[d1_str(&now), d1_str(&user.id)])?,
        db.prepare(
            "INSERT INTO password_reset_tokens (id, user_id, merchant_id, code_hash, expires_at, used_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
        )
        .bind(&[
            d1_str(&token_id),
            d1_str(&user.id),
            d1_str(&user.merchant_id),
            d1_str(&code_hash),
            d1_str(&expires_at),
            d1_str(&now),
        ])?,
    ])
    .await?;

    let dev_preview_code = if let Some(key) = brevo_key {
        send_brevo_reset_email(env, &key, &email, &user.name, &code).await?;
        None
    } else {
        Some(code)
    };

    Ok(ForgotPasswordResponse {
        message: GENERIC_SENT_MSG.into(),
        dev_preview_code,
    })
}

pub async fn handle_reset_password(
    db: &D1Database,
    env: &Env,
    req: &Request,
    body: ResetPasswordRequest,
) -> Result<ResetPasswordResponse, ApiFailure> {
    platform_auth::limit_merchant_login_ip(env, req).await?;

    let email = body.email.trim().to_lowercase();
    let code = body.code.trim();
    if email.is_empty() || !email.contains('@') {
        return Err(ApiFailure::bad_request("Alamat email tidak valid"));
    }
    platform_auth::limit_merchant_login_account(env, &email).await?;

    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiFailure::bad_request(
            "Kode reset harus terdiri dari 6 digit angka",
        ));
    }
    validate_password_strength(&body.new_password)
        .map_err(|e| ApiFailure::bad_request(e.to_string()))?;

    #[derive(Deserialize)]
    struct ResetCandidate {
        token_id: String,
        user_id: String,
        merchant_id: String,
        outlet_id: String,
        code_hash: String,
        expires_at: String,
    }
    let candidate = db
        .prepare(
            "SELECT t.id AS token_id, u.id AS user_id, u.merchant_id, u.outlet_id, t.code_hash, t.expires_at \
             FROM password_reset_tokens t \
             JOIN users u ON u.id = t.user_id \
             WHERE u.email = ?1 AND u.active = 1 AND t.used_at IS NULL \
             ORDER BY t.created_at DESC LIMIT 1",
        )
        .bind(&[d1_str(&email)])?
        .first::<ResetCandidate>(None)
        .await?;

    let Some(candidate) = candidate else {
        return Err(ApiFailure::bad_request(
            "Kode reset tidak valid atau sudah kedaluwarsa",
        ));
    };

    let now = Utc::now().to_rfc3339();
    if candidate.expires_at < now {
        return Err(ApiFailure::bad_request(
            "Kode reset sudah kedaluwarsa. Minta kode baru.",
        ));
    }

    let provided_hash = hash_reset_code(&candidate.user_id, code);
    if !constant_time_eq(provided_hash.as_bytes(), candidate.code_hash.as_bytes()) {
        return Err(ApiFailure::bad_request(
            "Kode reset tidak valid atau sudah kedaluwarsa",
        ));
    }

    let new_hash = hash_password_edge(&body.new_password)
        .await
        .map_err(ApiFailure::bad_request)?;
    let audit_id = new_uuid_v7();

    db.batch(vec![
        db.prepare("UPDATE password_reset_tokens SET used_at = ?1 WHERE id = ?2 AND used_at IS NULL")
            .bind(&[d1_str(&now), d1_str(&candidate.token_id)])?,
        db.prepare("UPDATE users SET password_hash = ?1 WHERE id = ?2 AND merchant_id = ?3")
            .bind(&[
                d1_str(&new_hash),
                d1_str(&candidate.user_id),
                d1_str(&candidate.merchant_id),
            ])?,
        db.prepare("DELETE FROM sessions WHERE user_id = ?1 AND merchant_id = ?2")
            .bind(&[d1_str(&candidate.user_id), d1_str(&candidate.merchant_id)])?,
        db.prepare(
            "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
             VALUES (?1, ?2, ?3, ?4, 'password-reset-email', 'PASSWORD_RESET_COMPLETED', 'user', ?4, '{\"via\":\"email_code\"}', ?5)",
        )
        .bind(&[
            d1_str(&audit_id),
            d1_str(&candidate.merchant_id),
            d1_str(&candidate.outlet_id),
            d1_str(&candidate.user_id),
            d1_str(&now),
        ])?,
    ])
    .await?;

    Ok(ResetPasswordResponse {
        message: "Kata sandi berhasil diperbarui. Silakan masuk dengan kata sandi baru Anda."
            .into(),
    })
}
