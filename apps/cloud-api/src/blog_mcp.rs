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
const PUBLIC_CLIENT: &str = "new-system-blog-chatgpt";
const CLIENT: &str = "new-system-blog";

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
pub(super) fn random_token() -> Result<String, ApiFailure> {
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
) -> Result<Response, ApiFailure> {
    let pairing = secret(env, "BLOG_MCP_PAIRING_KEY")?;
    let mut redirect = redirect_config(env)?;
    let query: HashMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let client = value(&query, "client_id");
    if !matches!(client, CLIENT | PUBLIC_CLIENT)
        || value(&query, "response_type") != "code"
        || value(&query, "redirect_uri") != redirect.as_str()
        || value(&query, "code_challenge_method") != "S256"
        || !matches!(value(&query, "scope"), "" | SCOPE)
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
        let res=Response::from_html("<!doctype html><html lang=id><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Hubungkan Blog New System</title><h1>Blog New System POS</h1><p>Izinkan ChatGPT membaca daftar artikel dan membuat draf di Studio.</p><form method=post><label>Kode penghubung dari CMS → Pengaturan MCP &amp; Autopost <input required name=key type=password autocomplete=off></label><button>Hubungkan</button></form></html>")?;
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
    let posted = fields(req).await?;
    let key = value(&posted, "key");
    if client == PUBLIC_CLIENT {
        let changed=db.prepare("UPDATE blog_automation SET pair_hash=NULL,pair_until=NULL WHERE id=1 AND pair_until>unixepoch() AND pair_hash=?1").bind(&[d1_str(&hash_mcp_token(key.trim()))])?.run().await?;
        if changed.meta()?.and_then(|m| m.changes) != Some(1) {
            return Err(denied());
        }
    } else if !matches_secret(key, &pairing) {
        return Err(denied());
    }
    let code = random_token()?;
    let now = Utc::now().timestamp();
    db.prepare("DELETE FROM blog_mcp_grants WHERE grant_expires<=?1 OR (access_hash IS NULL AND code_expires<=?1)").bind(&[d1_i64(now)?])?.run().await?;
    db.prepare("INSERT INTO blog_mcp_grants(code_hash,challenge,redirect_uri,code_expires,grant_expires,client_id) VALUES(?1,?2,?3,?4,?5,?6)")
        .bind(&[d1_str(&hash_mcp_token(&code)),d1_str(challenge),d1_str(redirect.as_str()),d1_i64(now+300)?,d1_i64(now+90*86400)?,d1_str(client)])?.run().await?;
    redirect
        .query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", state)
        .append_pair("iss", issuer);
    Ok(Response::redirect(
        worker::Url::parse(redirect.as_str()).map_err(|_| invalid())?,
    )?)
}

async fn exchange(req: &mut Request, env: &Env, db: &D1Database) -> Result<Response, ApiFailure> {
    let fields = fields(req).await?;
    let basic = req
        .headers()
        .get("Authorization")?
        .and_then(|h| STANDARD.decode(h.strip_prefix("Basic ")?).ok())
        .and_then(|b| String::from_utf8(b).ok());
    let (id, key) = basic
        .as_deref()
        .and_then(|s| s.split_once(':'))
        .unwrap_or((value(&fields, "client_id"), value(&fields, "client_secret")));
    if !(id == PUBLIC_CLIENT && key.is_empty() && basic.is_none())
        && (id != CLIENT || !matches_secret(key, &secret(env, "BLOG_MCP_CLIENT_SECRET")?))
    {
        return output(401, &json!({"error":"invalid_client"}));
    }
    let now = Utc::now().timestamp();
    let access = random_token()?;
    let refresh = random_token()?;
    let auth_hash = d1_str(&hash_mcp_token(&access));
    let refresh_hash = d1_str(&hash_mcp_token(&refresh));
    let valid = d1_i64(now + 3600)?;
    let ts = d1_i64(now)?;
    let updated=match value(&fields,"grant_type"){
        "authorization_code"=>{
            let code=d1_str(&hash_mcp_token(value(&fields,"code")));
            let redirect=d1_str(value(&fields,"redirect_uri"));
            let challenge=db.prepare("SELECT challenge FROM blog_mcp_grants WHERE code_hash=?1 AND redirect_uri=?2 AND code_expires>?3 AND access_hash IS NULL AND client_id=?4").bind(&[code.clone(),redirect.clone(),ts.clone(),d1_str(id)])?.first::<String>(Some("challenge")).await?;
            if !challenge.is_some_and(|c|verify_pkce_s256(value(&fields,"code_verifier"),&c).is_ok()){
                return output(400,&json!({"error":"invalid_grant"}))
            }
            db.prepare("UPDATE blog_mcp_grants SET access_hash=?4,access_expires=?5,refresh_hash=?6 WHERE code_hash=?1 AND redirect_uri=?2 AND code_expires>?3 AND access_hash IS NULL AND client_id=?7 RETURNING code_hash").bind(&[code,redirect,ts,auth_hash,valid,refresh_hash,d1_str(id)])?
        }
        "refresh_token"=>db.prepare("UPDATE blog_mcp_grants SET access_hash=?3,access_expires=?4,refresh_hash=?5 WHERE refresh_hash=?1 AND grant_expires>?2 AND client_id=?6 RETURNING code_hash")
            .bind(&[d1_str(&hash_mcp_token(value(&fields,"refresh_token"))),ts,auth_hash,valid,refresh_hash,d1_str(id)])?,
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
            json!({"site":"New System POS","language":"id","sitemap":"https://pos.newsystem.space/sitemap.xml","rules":["Mulai dari masalah operasional UMKM Indonesia","Gunakan sumber kredibel bertanggal dan cantumkan tautannya","Periksa kemiripan topik sebelum membuat draf","Beri jawaban langsung, contoh hitung dan langkah praktik. Gunakan ## untuk subjudul dan [nama sumber](https://...) untuk rujukan. Tautkan fitur atau materi yang relevan dari sitemap. Jangan mengarang testimoni atau data. Isi seo_title dan seo_description yang unik","Draf ditinjau melalui Studio New System POS"]}),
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
            let optional =
                |key: &str, max: usize| args.get(key).map(|_| input(key, max)).transpose();
            let seo_title = optional("seo_title", 180)?;
            let seo_description = optional("seo_description", 320)?;
            if db.prepare("SELECT 1 AS found FROM content_items WHERE slug=?1 OR (content_type='BLOG_ARTICLE' AND lower(trim(title))=lower(?2)) LIMIT 1").bind(&[d1_str(&slug),d1_str(&title)])?.first::<i32>(Some("found")).await?.is_some(){
                return Err(ApiFailure::conflict("Judul atau slug sudah ada. Periksa list_posts."));
            }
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
                    seo_title,
                    seo_description,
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
    secret(env, "BLOG_MCP_CLIENT_SECRET")?;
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
    // Discover tools before consent. Never downgrade an invalid bearer to anonymous.
    let anonymous = req.headers().get("Authorization")?.is_none();
    if anonymous && call.method == "tools/call" {
        if call.params["name"] != "list_posts" {
            return ask_auth(origin);
        }
        let rows = db
            .prepare(
                "SELECT title,slug,status,published_at FROM content_items
            WHERE content_type='BLOG_ARTICLE' AND status='PUBLISHED'
            ORDER BY published_at DESC LIMIT 50",
            )
            .all()
            .await?
            .results::<Value>()?;
        let data = json!({"items": rows});
        return reply(
            json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data}),
        );
    }
    if !anonymous {
        let raw = req.headers().get("Authorization")?.unwrap_or_default();
        let Some(raw) = raw.strip_prefix("Bearer ") else {
            return ask_auth(origin);
        };
        if raw.len() != 43 {
            return ask_auth(origin);
        }
        let now = d1_i64(Utc::now().timestamp())?;
        if db.prepare("SELECT code_hash FROM blog_mcp_grants WHERE access_hash=?1 AND access_expires>?2 AND grant_expires>?2")
        .bind(&[d1_str(&hash_mcp_token(raw)),now])?.first::<String>(Some("code_hash")).await?.is_none(){
        return ask_auth(origin)
    }
    }
    let oauth = json!({"type":"oauth2","scopes":[SCOPE]});
    let protected = json!([oauth]);
    let mixed = json!([{"type":"noauth"},oauth]);
    match call.method.as_str() {
        "tools/list" => reply(json!({"tools":[
            {"name":"blog_guide","securitySchemes":protected,"_meta":{"securitySchemes":protected},"description":"Baca panduan editorial New System POS","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}},
            {"name":"list_posts","securitySchemes":mixed,"_meta":{"securitySchemes":mixed},"description":"Daftar hingga 50 artikel terbit. Dengan izin editorial, termasuk draf dan artikel terjadwal.","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}},
            {"name":"create_draft","securitySchemes":protected,"_meta":{"securitySchemes":protected},"description":"Simpan satu draf blog New System POS untuk ditinjau di Studio. Slug unik, tidak tersedia perintah publikasi.","inputSchema":{"type":"object","properties":{
              "slug":{"type":"string"},"title":{"type":"string"},"excerpt":{"type":"string"},"body_markdown":{"type":"string"},"category":{"type":"string"},"seo_title":{"type":"string","maxLength":180},"seo_description":{"type":"string","maxLength":320}},"required":["slug","title","excerpt","body_markdown","category"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}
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
            authorize(req, env, &env.d1("DB")?, &issuer).await
        }
        (Method::Post, "/api/blog-mcp/oauth/token") => exchange(req, env, &env.d1("DB")?).await,
        (_, PATH) => rpc(req, env, &env.d1("DB")?, origin).await,
        _ => Err(ApiFailure::not_found("Rute editorial tidak tersedia")),
    }
}
