use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    ecosystem_api::{self, CreateContentRequest},
    json_response,
};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use chrono::Utc;
use newsystem_pos_ecosystem::ContentType;
use newsystem_pos_mcp_tools::{hash_mcp_token, verify_pkce_s256, JsonRpcRequest, JsonRpcResponse};
use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use newsystem_pos_security::{constant_time_eq, random_bytes};
use serde_json::{json, Value};
use std::collections::HashMap;
use worker::{D1Database, Env, Method, Request, Response};

const PATH: &str = "/api/blog-mcp";
const SCOPE: &str = "blog:draft";
const CHATGPT_CLIENT: &str = "new-system-blog";
const MUSE_CLIENT: &str = "new-system-blog-muse";
const MUSE_REDIRECT_URIS: [&str; 2] = [
    "https://agent.meta.ai/api/hatch/oauth/callback",
    "https://muse.ai/api/hatch/oauth/callback",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlogClient {
    ChatGpt,
    Muse,
}

impl BlogClient {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            CHATGPT_CLIENT => Some(Self::ChatGpt),
            MUSE_CLIENT => Some(Self::Muse),
            _ => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::ChatGpt => CHATGPT_CLIENT,
            Self::Muse => MUSE_CLIENT,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Muse => "Muse",
        }
    }

    fn pairing_secret_key(self) -> &'static str {
        match self {
            Self::ChatGpt => "BLOG_MCP_PAIRING_KEY",
            Self::Muse => "BLOG_MCP_MUSE_PAIRING_KEY",
        }
    }

    /// Secret whose presence enables this client's grants. Removing it is the
    /// per-client kill switch; grants themselves are revoked by deleting rows.
    fn enabling_secret_key(self) -> &'static str {
        match self {
            Self::ChatGpt => "BLOG_MCP_CLIENT_SECRET",
            Self::Muse => "BLOG_MCP_MUSE_PAIRING_KEY",
        }
    }
}

fn resource_is_valid(resource: &str, origin: &str) -> bool {
    resource.is_empty() || resource == format!("{origin}{PATH}")
}

fn muse_redirect(requested: &str) -> Option<url::Url> {
    MUSE_REDIRECT_URIS
        .contains(&requested)
        .then(|| url::Url::parse(requested).ok())
        .flatten()
}

pub fn handles(path: &str) -> bool {
    path == PATH
        || path.starts_with("/api/blog-mcp/")
        || matches!(
            path,
            "/.well-known/oauth-protected-resource/api/blog-mcp"
                | "/.well-known/oauth-authorization-server/api/blog-mcp/oauth"
        )
}

fn invalid() -> ApiFailure {
    ApiFailure::bad_request("Permintaan editorial tidak valid")
}
fn denied() -> ApiFailure {
    ApiFailure::unauthorized("Hubungkan akses editorial New System POS")
}
fn value<'a>(fields: &'a HashMap<String, String>, key: &str) -> &'a str {
    fields.get(key).map(String::as_str).unwrap_or("")
}
fn secret(env: &Env, key: &str) -> Result<String, ApiFailure> {
    env.secret(key)
        .map(|s| s.to_string())
        .ok()
        .filter(|s| s.len() >= 32)
        .ok_or_else(|| ApiFailure::not_found("Koneksi editorial belum dikonfigurasi"))
}
fn random_token() -> Result<String, ApiFailure> {
    Ok(URL_SAFE_NO_PAD.encode(
        random_bytes::<32>().map_err(|_| ApiFailure::internal("Gagal membuat kredensial"))?,
    ))
}
fn matches_secret(given: &str, configured: &str) -> bool {
    constant_time_eq(
        hash_mcp_token(given).as_bytes(),
        hash_mcp_token(configured).as_bytes(),
    )
}
fn output(status: u16, v: &impl serde::Serialize) -> Result<Response, ApiFailure> {
    let res = json_response(status, v)?;
    res.headers().set("Cache-Control", "no-store")?;
    Ok(res)
}
fn ask_auth(origin: &str) -> Result<Response, ApiFailure> {
    let res = output(401, &json!({"error":"invalid_token"}))?;
    res.headers().set("WWW-Authenticate",&format!("Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource/api/blog-mcp\", scope=\"{SCOPE}\""))?;
    Ok(res)
}

async fn fields(req: &mut Request) -> Result<HashMap<String, String>, ApiFailure> {
    let body = req.bytes().await?;
    if body.len() > 4096 {
        return Err(invalid());
    }
    Ok(url::form_urlencoded::parse(&body).into_owned().collect())
}

fn redirect_config(env: &Env) -> Result<url::Url, ApiFailure> {
    let redirect = env.var("BLOG_MCP_REDIRECT_URI")?.to_string();
    let uri = url::Url::parse(&redirect).map_err(|_| invalid())?;
    if uri.origin().ascii_serialization() != "https://chatgpt.com"
        || uri.fragment().is_some()
        || uri.query().is_some()
        || !(uri.path() == "/connector_platform_oauth_redirect"
            || uri.path().starts_with("/connector/oauth/"))
    {
        return Err(invalid());
    }
    Ok(uri)
}

async fn authorize(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    issuer: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let query: HashMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(client) = BlogClient::from_id(value(&query, "client_id")) else {
        return Err(invalid());
    };
    let pairing = secret(env, client.pairing_secret_key())?;
    let mut redirect = match client {
        BlogClient::ChatGpt => {
            let configured = redirect_config(env)?;
            if value(&query, "redirect_uri") != configured.as_str() {
                return Err(invalid());
            }
            configured
        }
        BlogClient::Muse => muse_redirect(value(&query, "redirect_uri")).ok_or_else(invalid)?,
    };
    if value(&query, "response_type") != "code"
        || value(&query, "code_challenge_method") != "S256"
        || !matches!(value(&query, "scope"), "" | SCOPE)
        || !resource_is_valid(value(&query, "resource"), origin)
    {
        return Err(invalid());
    }
    let challenge = value(&query, "code_challenge");
    let state = value(&query, "state");
    if challenge.len() != 43
        || URL_SAFE_NO_PAD
            .decode(challenge)
            .map_or(true, |b| b.len() != 32)
        || state.len() > 1500
    {
        return Err(invalid());
    }
    if req.method() == Method::Get {
        let res=Response::from_html(format!("<!doctype html><html lang=id><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Hubungkan Blog New System</title><h1>Blog New System POS</h1><p>Izinkan {} membaca daftar artikel dan membuat draf di Studio.</p><form method=post><label>Kunci penghubung <input required name=key type=password autocomplete=off></label><button>Hubungkan</button></form></html>", client.display_name()))?;
        for (k, v) in [
            ("Cache-Control", "no-store"),
            ("Referrer-Policy", "no-referrer"),
            (
                "Content-Security-Policy",
                "default-src 'none'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
            ),
        ] {
            res.headers().set(k, v)?;
        }
        return Ok(res);
    }
    if req.method() != Method::Post {
        return Err(invalid());
    }
    crate::platform_auth::limit_auth_source(env, req).await?;
    if !matches_secret(value(&fields(req).await?, "key"), &pairing) {
        return Err(denied());
    }
    let code = random_token()?;
    let now = Utc::now().timestamp();
    db.prepare("DELETE FROM blog_mcp_grants WHERE grant_expires<=?1 OR (access_hash IS NULL AND code_expires<=?1)").bind(&[d1_i64(now)?])?.run().await?;
    db.prepare("INSERT INTO blog_mcp_grants(code_hash,client_id,challenge,redirect_uri,code_expires,grant_expires) VALUES(?1,?2,?3,?4,?5,?6)")
        .bind(&[d1_str(&hash_mcp_token(&code)),d1_str(client.id()),d1_str(challenge),d1_str(redirect.as_str()),d1_i64(now+300)?,d1_i64(now+90*86400)?])?.run().await?;
    redirect
        .query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", state)
        .append_pair("iss", issuer);
    Ok(Response::redirect(
        worker::Url::parse(redirect.as_str()).map_err(|_| invalid())?,
    )?)
}

async fn exchange(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let fields = fields(req).await?;
    if !resource_is_valid(value(&fields, "resource"), origin) {
        return output(400, &json!({"error":"invalid_target"}));
    }
    let basic = req
        .headers()
        .get("Authorization")?
        .and_then(|h| STANDARD.decode(h.strip_prefix("Basic ")?).ok())
        .and_then(|b| String::from_utf8(b).ok());
    let basic_credentials = basic.as_deref().and_then(|s| s.split_once(':'));
    let (id, key) =
        basic_credentials.unwrap_or((value(&fields, "client_id"), value(&fields, "client_secret")));
    let Some(client) = BlogClient::from_id(id) else {
        return output(401, &json!({"error":"invalid_client"}));
    };
    // A form client_id, when sent alongside Basic auth, must name the same client.
    let form_client_id = value(&fields, "client_id");
    if !form_client_id.is_empty() && form_client_id != client.id() {
        return output(401, &json!({"error":"invalid_client"}));
    }
    match client {
        BlogClient::ChatGpt => {
            if !matches_secret(key, &secret(env, "BLOG_MCP_CLIENT_SECRET")?) {
                return output(401, &json!({"error":"invalid_client"}));
            }
        }
        BlogClient::Muse => {
            // Public PKCE client: no client secret in any form. Possession is
            // proven by the code verifier, and grants are bound to this client.
            if basic_credentials.is_some() || !value(&fields, "client_secret").is_empty() {
                return output(401, &json!({"error":"invalid_client"}));
            }
            // Fail closed until the operator configures Muse pairing.
            secret(env, client.enabling_secret_key())?;
        }
    }
    let now = Utc::now().timestamp();
    let access = random_token()?;
    let refresh = random_token()?;
    let auth_hash = d1_str(&hash_mcp_token(&access));
    let refresh_hash = d1_str(&hash_mcp_token(&refresh));
    let valid = d1_i64(now + 3600)?;
    let ts = d1_i64(now)?;
    let client_id = d1_str(client.id());
    let updated=match value(&fields,"grant_type"){
        "authorization_code"=>{
            let code=d1_str(&hash_mcp_token(value(&fields,"code")));
            let redirect=d1_str(value(&fields,"redirect_uri"));
            let challenge=db.prepare("SELECT challenge FROM blog_mcp_grants WHERE code_hash=?1 AND client_id=?2 AND redirect_uri=?3 AND code_expires>?4 AND access_hash IS NULL").bind(&[code.clone(),client_id.clone(),redirect.clone(),ts.clone()])?.first::<String>(Some("challenge")).await?;
            if !challenge.is_some_and(|c|verify_pkce_s256(value(&fields,"code_verifier"),&c).is_ok()){
                return output(400,&json!({"error":"invalid_grant"}))
            }
            db.prepare("UPDATE blog_mcp_grants SET access_hash=?5,access_expires=?6,refresh_hash=?7 WHERE code_hash=?1 AND client_id=?2 AND redirect_uri=?3 AND code_expires>?4 AND access_hash IS NULL RETURNING code_hash").bind(&[code,client_id,redirect,ts,auth_hash,valid,refresh_hash])?
        }
        "refresh_token"=>db.prepare("UPDATE blog_mcp_grants SET access_hash=?4,access_expires=?5,refresh_hash=?6 WHERE refresh_hash=?1 AND client_id=?2 AND grant_expires>?3 RETURNING code_hash")
            .bind(&[d1_str(&hash_mcp_token(value(&fields,"refresh_token"))),client_id,ts,auth_hash,valid,refresh_hash])?,
        _=>return output(400,&json!({"error":"unsupported_grant_type"}))
    }.first::<String>(Some("code_hash")).await?;
    if updated.is_none() {
        return output(400, &json!({"error":"invalid_grant"}));
    }
    output(
        200,
        &json!({"access_token":access,"refresh_token":refresh,"token_type":"Bearer","expires_in":3600,"scope":SCOPE}),
    )
}

async fn editorial(db: &D1Database, name: &str, args: &Value) -> Result<Value, ApiFailure> {
    match name {
        "blog_guide" => Ok(
            json!({"site":"New System POS","language":"id","rules":["Mulai dari masalah operasional UMKM Indonesia","Gunakan sumber kredibel bertanggal dan cantumkan tautannya","Periksa kemiripan topik sebelum membuat draf","Buat judul, ringkasan dan isi Markdown","Draf ditinjau melalui Studio New System POS"]}),
        ),
        "list_posts" => {
            let rows=db.prepare("SELECT title,slug,status,updated_at FROM content_items WHERE content_type='BLOG_ARTICLE' ORDER BY updated_at DESC LIMIT 50").all().await?.results::<Value>()?;
            Ok(json!({"items":rows}))
        }
        "create_draft" => {
            let input = |key: &str, max: usize| {
                args[key]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.len() <= max)
                    .map(str::to_owned)
                    .ok_or_else(invalid)
            };
            let slug = input("slug", 100)?;
            let title = input("title", 180)?;
            let excerpt = input("excerpt", 500)?;
            let body_markdown = input("body_markdown", 42000)?;
            let category = input("category", 100)?;
            let now = Utc::now().timestamp();
            let actor = PlatformSessionClaims {
                domain: "newsystem_pos_platform_admin".into(),
                jti: String::new(),
                platform_user_id: "blog-mcp".into(),
                email: String::new(),
                name: "Editorial New System POS".into(),
                role: PlatformRole::ContentWriter,
                iat: now,
                exp: now,
            };
            let draft = ecosystem_api::create_article_draft(
                db,
                &actor,
                CreateContentRequest {
                    slug,
                    content_type: ContentType::BlogArticle,
                    title,
                    excerpt,
                    body_markdown,
                    category,
                    seo_title: None,
                    seo_description: None,
                },
            )
            .await?;
            Ok(json!({"id":draft.id,"slug":draft.slug,"title":draft.title,"status":draft.status}))
        }
        _ => Err(ApiFailure::not_found("Tool editorial tidak tersedia")),
    }
}

async fn rpc(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    // Fail closed when neither client is configured, as before Muse support.
    if secret(env, BlogClient::ChatGpt.enabling_secret_key()).is_err()
        && secret(env, BlogClient::Muse.enabling_secret_key()).is_err()
    {
        return Err(ApiFailure::not_found(
            "Koneksi editorial belum dikonfigurasi",
        ));
    }
    if req.method() == Method::Get {
        return ask_auth(origin);
    }
    if req.method() != Method::Post {
        return Err(invalid());
    }
    let body = req.bytes().await?;
    if body.len() > 65536 {
        return Err(invalid());
    }
    let call: JsonRpcRequest = serde_json::from_slice(&body).map_err(|_| invalid())?;
    if call.jsonrpc != "2.0" {
        return Err(invalid());
    }
    if call.method.starts_with("notifications/") {
        return Ok(Response::empty()?.with_status(202));
    }
    let reply = |v| output(200, &JsonRpcResponse::ok(call.id.clone(), v));
    if call.method == "initialize" {
        let version = match call.params["protocolVersion"].as_str() {
            Some(v @ ("2025-11-25" | "2025-06-18" | "2025-03-26")) => v,
            _ => "2025-03-26",
        };
        return reply(
            json!({"protocolVersion":version,"serverInfo":{"name":"new-system-blog","version":"1.0.0"},"capabilities":{"tools":{}}}),
        );
    }
    if call.method == "ping" {
        return reply(json!({}));
    }
    let raw = req.headers().get("Authorization")?.unwrap_or_default();
    let Some(raw) = raw.strip_prefix("Bearer ") else {
        return ask_auth(origin);
    };
    if raw.len() != 43 {
        return ask_auth(origin);
    }
    let now = d1_i64(Utc::now().timestamp())?;
    let grant_client = db.prepare("SELECT client_id FROM blog_mcp_grants WHERE access_hash=?1 AND access_expires>?2 AND grant_expires>?2")
        .bind(&[d1_str(&hash_mcp_token(raw)),now])?.first::<String>(Some("client_id")).await?;
    let Some(client) = grant_client.as_deref().and_then(BlogClient::from_id) else {
        return ask_auth(origin);
    };
    // Per-client kill switch: removing a client's enabling secret disables its
    // outstanding access tokens without affecting the other client.
    if secret(env, client.enabling_secret_key()).is_err() {
        return ask_auth(origin);
    }
    match call.method.as_str() {
        "tools/list" => reply(json!({"tools":[
            {"name":"blog_guide","description":"Baca panduan editorial New System POS","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}},
            {"name":"list_posts","description":"Daftar 50 artikel blog terakhir dan statusnya","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}},
            {"name":"create_draft","description":"Simpan satu draf blog New System POS untuk ditinjau di Studio. Slug unik, tidak tersedia perintah publikasi.","inputSchema":{"type":"object","properties":{
              "slug":{"type":"string"},"title":{"type":"string"},"excerpt":{"type":"string"},"body_markdown":{"type":"string"},"category":{"type":"string"}},"required":["slug","title","excerpt","body_markdown","category"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}
        ]})),
        "tools/call" => {
            let name = call.params["name"].as_str().unwrap_or("");
            match editorial(db, name, &call.params["arguments"]).await {
                Ok(data) => reply(
                    json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data}),
                ),
                Err(e) => reply(
                    json!({"isError":true,"content":[{"type":"text","text":if e.status>=500{"Penyimpanan draf gagal".into()}else{e.message}}]}),
                ),
            }
        }
        _ => output(
            200,
            &JsonRpcResponse::err(call.id, -32601, "Method not found"),
        ),
    }
}

pub async fn handle(
    req: &mut Request,
    env: &Env,
    path: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    // The production reverse proxy forwards requests using its Worker origin.
    // OAuth identifiers must match the public URL configured in ChatGPT.
    let origin = if env
        .var("APP_ENV")
        .is_ok_and(|mode| mode.to_string() == "production")
    {
        "https://pos.newsystem.space"
    } else {
        origin
    };
    let issuer = format!("{origin}{PATH}/oauth");
    match (req.method(), path) {
        (Method::Get, "/.well-known/oauth-protected-resource/api/blog-mcp") => output(
            200,
            &json!({
                "resource":format!("{origin}{PATH}"),"authorization_servers":[issuer],"scopes_supported":[SCOPE],"bearer_methods_supported":["header"]
            }),
        ),
        (Method::Get, "/.well-known/oauth-authorization-server/api/blog-mcp/oauth") => output(
            200,
            &json!({
                "issuer":issuer,"authorization_endpoint":format!("{issuer}/authorize"),"token_endpoint":format!("{issuer}/token"),
                "response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],
                "scopes_supported":[SCOPE],"code_challenge_methods_supported":["S256"],"token_endpoint_auth_methods_supported":["client_secret_basic","client_secret_post","none"],
                "authorization_response_iss_parameter_supported":true
            }),
        ),
        (Method::Get | Method::Post, "/api/blog-mcp/oauth/authorize") => {
            authorize(req, env, &env.d1("DB")?, &issuer, origin).await
        }
        (Method::Post, "/api/blog-mcp/oauth/token") => {
            exchange(req, env, &env.d1("DB")?, origin).await
        }
        (_, PATH) => rpc(req, env, &env.d1("DB")?, origin).await,
        _ => Err(ApiFailure::not_found("Rute editorial tidak tersedia")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clients_are_distinct_and_named() {
        assert_eq!(
            BlogClient::from_id("new-system-blog"),
            Some(BlogClient::ChatGpt)
        );
        assert_eq!(
            BlogClient::from_id("new-system-blog-muse"),
            Some(BlogClient::Muse)
        );
        assert_eq!(BlogClient::from_id("new-system-blog-other"), None);
        assert_eq!(BlogClient::ChatGpt.display_name(), "ChatGPT");
        assert_eq!(BlogClient::Muse.display_name(), "Muse");
        assert_ne!(
            BlogClient::ChatGpt.pairing_secret_key(),
            BlogClient::Muse.pairing_secret_key()
        );
    }

    #[test]
    fn muse_redirects_are_exact_allowlist_only() {
        for uri in MUSE_REDIRECT_URIS {
            assert_eq!(muse_redirect(uri).unwrap().as_str(), uri);
        }
        for uri in [
            "https://agent.meta.ai/api/hatch/oauth/callback/",
            "https://agent.meta.ai/api/hatch/oauth/callback?next=/",
            "https://agent.meta.ai.evil.example/api/hatch/oauth/callback",
            "https://chatgpt.com/connector_platform_oauth_redirect",
            "http://muse.ai/api/hatch/oauth/callback",
        ] {
            assert!(muse_redirect(uri).is_none(), "{uri}");
        }
    }

    #[test]
    fn resource_must_match_canonical_blog_mcp_when_present() {
        let origin = "https://pos.newsystem.space";
        assert!(resource_is_valid("", origin));
        assert!(resource_is_valid(
            "https://pos.newsystem.space/api/blog-mcp",
            origin
        ));
        assert!(!resource_is_valid(
            "https://pos.newsystem.space/api/blog-mcp/",
            origin
        ));
        assert!(!resource_is_valid(
            "https://pos.newsystem.space/mcp",
            origin
        ));
        assert!(!resource_is_valid(
            "https://origin-pos.newsystem.space/api/blog-mcp",
            origin
        ));
    }
}
