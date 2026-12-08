//! Cloudflare Workers native Web Crypto PBKDF2-HMAC-SHA256 implementation (ADR-005).
//! Executes in native BoringSSL (<2 ms Worker CPU time) to respect the Cloudflare Free 10 ms CPU cap
//! while remaining 100% wire-compatible with `karsa-security` (`pbkdf2_sha256$<iters>$<salt>$<hash>`).

use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
use karsa_security::{
    constant_time_eq, encode_pbkdf2_record, parse_pbkdf2_record, random_bytes,
    validate_password_strength, PBKDF2_ITERATIONS,
};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

fn get_subtle_crypto() -> Result<web_sys::SubtleCrypto, String> {
    let global = js_sys::global();
    let crypto_val = Reflect::get(&global, &JsValue::from_str("crypto"))
        .map_err(|_| "Web Crypto unavailable".to_string())?;
    let crypto: web_sys::Crypto = crypto_val
        .dyn_into()
        .map_err(|_| "Failed to cast Web Crypto".to_string())?;
    Ok(crypto.subtle())
}

async fn derive_pbkdf2_sha256(
    password: &str,
    salt: &[u8],
    iterations: u32,
) -> Result<[u8; 32], String> {
    let subtle = get_subtle_crypto()?;

    let pw_bytes = Uint8Array::from(password.as_bytes());
    let usages = Array::of1(&JsValue::from_str("deriveBits"));
    let key_promise = subtle
        .import_key_with_str("raw", &pw_bytes, "PBKDF2", false, &usages)
        .map_err(|e| format!("import_key error: {e:?}"))?;
    let key_js = JsFuture::from(key_promise)
        .await
        .map_err(|e| format!("import_key await error: {e:?}"))?;
    let base_key: web_sys::CryptoKey = key_js
        .dyn_into()
        .map_err(|_| "Failed to cast CryptoKey".to_string())?;

    let salt_u8 = Uint8Array::from(salt);
    let params = Object::new();
    Reflect::set(&params, &JsValue::from_str("name"), &JsValue::from_str("PBKDF2"))
        .map_err(|e| format!("params set name: {e:?}"))?;
    Reflect::set(&params, &JsValue::from_str("salt"), &salt_u8)
        .map_err(|e| format!("params set salt: {e:?}"))?;
    Reflect::set(
        &params,
        &JsValue::from_str("iterations"),
        &JsValue::from_f64(iterations as f64),
    )
    .map_err(|e| format!("params set iterations: {e:?}"))?;
    Reflect::set(
        &params,
        &JsValue::from_str("hash"),
        &JsValue::from_str("SHA-256"),
    )
    .map_err(|e| format!("params set hash: {e:?}"))?;

    let bits_promise = subtle
        .derive_bits_with_object(&params, &base_key, 256)
        .map_err(|e| format!("derive_bits error: {e:?}"))?;
    let bits_js = JsFuture::from(bits_promise)
        .await
        .map_err(|e| format!("derive_bits await error: {e:?}"))?;
    let ab: ArrayBuffer = bits_js
        .dyn_into()
        .map_err(|_| "derive_bits did not return ArrayBuffer".to_string())?;
    let bytes = Uint8Array::new(&ab).to_vec();
    if bytes.len() != 32 {
        return Err("derived key length mismatch".into());
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

pub async fn hash_password_edge(password: &str) -> Result<String, String> {
    validate_password_strength(password).map_err(|e| e.to_string())?;
    let salt = random_bytes::<16>().map_err(|e| e.to_string())?;
    let derived = derive_pbkdf2_sha256(password, &salt, PBKDF2_ITERATIONS).await?;
    Ok(encode_pbkdf2_record(PBKDF2_ITERATIONS, &salt, &derived))
}

pub async fn verify_password_edge(password: &str, stored: &str) -> Result<bool, String> {
    let (iterations, salt, expected) = parse_pbkdf2_record(stored).map_err(|e| e.to_string())?;
    let actual = derive_pbkdf2_sha256(password, &salt, iterations).await?;
    Ok(constant_time_eq(&actual, &expected))
}
