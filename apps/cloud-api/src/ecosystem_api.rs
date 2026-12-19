//! CMS, Editorial Workflows, SEO Redirects, Business Academy, Marketing Automation,
//! Public Deterministic Calculators, Templates, and Rust SSR Website Routing.

use chrono::{DateTime, SecondsFormat, Utc};
use newsystem_pos_business_tools::{
    calculate_break_even_target, calculate_capital_requirement, calculate_cash_flow,
    calculate_cash_runway, calculate_daily_sales_target, calculate_employee_commission,
    calculate_inventory_reorder, calculate_outlet_expansion, calculate_product_cost,
    calculate_profit_margin, calculate_revenue_target, BreakEvenInput, CalculatorError,
    CommissionInput, ProductCostInput, ProfitMarginInput, ReorderPointInput,
};
use newsystem_pos_ecosystem::{
    grade_quiz_submission, normalize_slug, validate_content_transition,
    validate_marketing_workflow, ContentStatus, ContentType, MarketingRole, QuizQuestionSpec,
    WorkflowDefinitionSpec,
};
use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339};
use newsystem_pos_website_ssr::{
    homepage_template, parse_homepage_content, render_academy_index, render_article_detail,
    render_blog_index, render_calculator_page, render_homepage, render_homepage_preview,
    render_homepage_with_content, render_lesson_page, render_not_found, render_robots_txt,
    render_rss_xml, render_sitemap_xml, render_static_marketing_page, render_status_page,
    render_tools_index, HomepageContent, PublicArticleSummary, PublicCourseSummary,
    PublicLessonView,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use worker::{D1Database, Env, Headers, Request, Response};

use crate::db::ApiFailure;

fn d1_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}
fn d1_i64(v: i64) -> JsValue {
    JsValue::from_f64(v as f64)
}
fn d1_opt_str(s: Option<&str>) -> JsValue {
    match s {
        Some(v) => JsValue::from_str(v),
        None => JsValue::NULL,
    }
}

fn platform_to_marketing_role(role: PlatformRole) -> Result<MarketingRole, ApiFailure> {
    match role {
        PlatformRole::PlatformOwner | PlatformRole::MarketingAdmin => {
            Ok(MarketingRole::MarketingAdmin)
        }
        PlatformRole::ContentEditor => Ok(MarketingRole::Editor),
        PlatformRole::ContentWriter => Ok(MarketingRole::Writer),
        PlatformRole::ContentPublisher => Ok(MarketingRole::Publisher),
        _ => Err(ApiFailure::forbidden(
            "Peran Anda tidak memiliki akses ke Content Studio",
        )),
    }
}

// ============================================================================
// Public Deterministic Business Calculators & Downloadable Templates
// ============================================================================

fn run_planning<T: serde::de::DeserializeOwned, R: Serialize>(
    body: serde_json::Value,
    calculate: fn(&T) -> Result<R, CalculatorError>,
) -> Result<serde_json::Value, ApiFailure> {
    let input = serde_json::from_value(body)
        .map_err(|_| ApiFailure::bad_request("Periksa kembali isian perencanaan"))?;
    let result = calculate(&input).map_err(|error| ApiFailure::bad_request(error.to_string()))?;
    serde_json::to_value(result)
        .map_err(|_| ApiFailure::internal("Hasil kalkulator tidak tersedia"))
}

pub fn run_public_calculator(
    tool: &str,
    body: serde_json::Value,
) -> Result<serde_json::Value, ApiFailure> {
    match tool {
        "hpp" => {
            let input: ProductCostInput = serde_json::from_value(body)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid input: {e}")))?;
            let out = calculate_product_cost(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(serde_json::to_value(out).unwrap_or_default())
        }
        "margin" => {
            let input: ProfitMarginInput = serde_json::from_value(body)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid input: {e}")))?;
            let out = calculate_profit_margin(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(serde_json::to_value(out).unwrap_or_default())
        }
        "bep" => {
            let input: BreakEvenInput = serde_json::from_value(body)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid input: {e}")))?;
            let out = calculate_break_even_target(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(serde_json::to_value(out).unwrap_or_default())
        }
        "reorder" => {
            let input: ReorderPointInput = serde_json::from_value(body)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid input: {e}")))?;
            let out = calculate_inventory_reorder(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(serde_json::to_value(out).unwrap_or_default())
        }
        "commission" => {
            let input: CommissionInput = serde_json::from_value(body)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid input: {e}")))?;
            let out = calculate_employee_commission(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(serde_json::to_value(out).unwrap_or_default())
        }
        "cash-flow" => run_planning(body, calculate_cash_flow),
        "cash-runway" => run_planning(body, calculate_cash_runway),
        "revenue-target" => run_planning(body, calculate_revenue_target),
        "daily-sales-target" => run_planning(body, calculate_daily_sales_target),
        "outlet-expansion" => run_planning(body, calculate_outlet_expansion),
        "capital-requirement" => run_planning(body, calculate_capital_requirement),
        _ => Err(ApiFailure::not_found("Calculator not found")),
    }
}

pub fn get_public_csv_template(slug: &str) -> Option<(&'static str, &'static str)> {
    match slug {
        "daily-sales" => Some((
            "new-system-pos-laporan-penjualan-harian.csv",
            "tanggal,no_struk,sku,nama_produk,qty,harga_satuan_idr,hpp_satuan_idr,diskon_idr,total_idr,laba_kotor_idr,metode_bayar\n2026-12-09,NSP-000001,KOPI-01,Es Kopi Susu Gula Aren,2,22000,8500,0,44000,27000,CASH\n",
        )),
        "stock-opname" => Some((
            "new-system-pos-stock-opname.csv",
            "tanggal,sku,nama_produk,satuan,stok_sistem,stok_fisik,selisih,hpp_satuan_idr,nilai_selisih_idr,catatan\n2026-12-09,KOPI-01,Es Kopi Susu Gula Aren,cup,10,10,0,8500,0,Sesuai\n",
        )),
        "product-hpp" => Some((
            "new-system-pos-perhitungan-hpp.csv",
            "nama_produk,biaya_bahan_idr,biaya_kemasan_idr,tenaga_kerja_idr,overhead_idr,yield_unit,hpp_per_unit_idr,target_margin_pct,saran_harga_jual_idr\nEs Kopi Susu,120000,30000,30000,20000,20,10000,50,20000\n",
        )),
        "cash-flow" => Some((
            "new-system-pos-arus-kas-umkm.csv",
            "tanggal,kategori,deskripsi,kas_masuk_idr,kas_keluar_idr,saldo_idr\n2026-12-09,Penjualan Tunai,Omzet Harian Outlet,1500000,0,1500000\n2026-12-09,Beban Bahan Baku,Belanja Kopi & Susu,0,600000,900000\n",
        )),
        _ => None,
    }
}

pub fn openapi_spec() -> Result<serde_json::Value, ApiFailure> {
    // JSON syntax is a subset of YAML 1.2. The same checked-in contract is served and generates SDK types.
    serde_json::from_str(include_str!("../../../contracts/openapi.yaml"))
        .map_err(|_| ApiFailure::internal("Kontrak API tidak tersedia"))
}

// ============================================================================
// Headless CMS & SEO Redirect Management (Sections 34, 37, 38)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateContentRequest {
    pub slug: String,
    pub content_type: ContentType,
    pub title: String,
    pub excerpt: String,
    pub body_markdown: String,
    #[serde(default = "default_category")]
    pub category: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
}

fn default_category() -> String {
    "Keuangan UMKM".into()
}

#[derive(Deserialize)]
pub struct UpdateContentRequest {
    pub expected_version: Option<i64>,
    pub title: String,
    pub excerpt: String,
    pub body_markdown: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
}

#[derive(Deserialize)]
pub struct TransitionContentRequest {
    pub expected_version: Option<i64>,
    pub target_status: ContentStatus,
    pub scheduled_at: Option<String>,
}

#[derive(Deserialize)]
pub struct RestoreRevisionRequest {
    pub version: i64,
}

#[derive(Deserialize, Serialize)]
pub struct ContentItemDto {
    pub id: String,
    pub slug: String,
    pub content_type: String,
    pub title: String,
    pub excerpt: String,
    pub body_markdown: String,
    pub category: String,
    pub author_name: String,
    pub status: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub scheduled_at: Option<String>,
    pub published_at: Option<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

pub const HOMEPAGE_SLUG: &str = "website-beranda";
pub const GROWTH_GUIDE_SLUG: &str = "growth-score-guide";

#[derive(Clone, Copy)]
#[repr(i64)]
enum PublishedLanding {
    Homepage = 1,
    GrowthGuide = 2,
}

impl PublishedLanding {
    fn parse(slug: &str, kind: &str) -> Option<Self> {
        match (slug, kind) {
            (HOMEPAGE_SLUG, "LANDING_PAGE") => Some(Self::Homepage),
            (GROWTH_GUIDE_SLUG, "LANDING_PAGE") => Some(Self::GrowthGuide),
            _ => None,
        }
    }

    fn validate(self, title: &str, body: &str) -> Result<(), ApiFailure> {
        match self {
            Self::Homepage => {
                parse_homepage_content(body).map_err(ApiFailure::bad_request)?;
            }
            Self::GrowthGuide
                if title.trim().is_empty()
                    || title.chars().count() > 100
                    || body.trim().is_empty()
                    || body.len() > 4_000 =>
            {
                return Err(ApiFailure::bad_request(
                    "Judul dan penjelasan Growth Score wajib diisi, dengan isi hingga 4 KB",
                ));
            }
            Self::GrowthGuide => {}
        }
        Ok(())
    }
}

pub async fn load_growth_guide_editor(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<Option<ContentItemDto>, ApiFailure> {
    platform_to_marketing_role(actor.role)?;
    Ok(db
        .prepare(
            "SELECT id,slug,content_type,title,excerpt,body_markdown,category,author_name,status,
                seo_title,seo_description,scheduled_at,published_at,version,created_at,updated_at
         FROM content_items WHERE slug=?1 AND content_type='LANDING_PAGE'",
        )
        .bind(&[d1_str(GROWTH_GUIDE_SLUG)])?
        .first::<ContentItemDto>(None)
        .await?)
}

#[derive(Deserialize)]
struct GrowthGuide {
    title: String,
    body_markdown: String,
}

async fn load_published_growth_guide(db: &D1Database) -> Result<Option<GrowthGuide>, ApiFailure> {
    Ok(db
        .prepare(
            "SELECT r.title,r.body_markdown FROM content_items c
         JOIN content_revisions r ON r.id=c.growth_guide_active_revision_id AND r.content_id=c.id
         WHERE c.slug=?1 AND c.content_type='LANDING_PAGE'",
        )
        .bind(&[d1_str(GROWTH_GUIDE_SLUG)])?
        .first::<GrowthGuide>(None)
        .await?)
}

#[derive(Serialize)]
pub struct HomepageEditor {
    item: Option<ContentItemDto>,
    template: &'static HomepageContent,
    revisions: Vec<HomepageRevisionSummary>,
}

#[derive(Deserialize, Serialize)]
struct HomepageRevisionSummary {
    version: i64,
    created_at: String,
    edited_by: String,
}

pub async fn load_homepage_editor(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<HomepageEditor, ApiFailure> {
    platform_to_marketing_role(actor.role)?;
    publish_due_homepage(db).await?;
    let item = db.prepare(
        "SELECT id, slug, content_type, title, excerpt, body_markdown, category, author_name, status, seo_title, seo_description, scheduled_at, published_at, version, created_at, updated_at
         FROM content_items WHERE slug = ?1 AND content_type = 'LANDING_PAGE' LIMIT 1",
    ).bind(&[d1_str(HOMEPAGE_SLUG)])?.first::<ContentItemDto>(None).await?;
    let revisions = if let Some(item) = &item {
        db.prepare(
            "SELECT version, created_at, edited_by FROM content_revisions
             WHERE content_id = ?1 ORDER BY version DESC LIMIT 40",
        )
        .bind(&[d1_str(&item.id)])?
        .all()
        .await?
        .results::<HomepageRevisionSummary>()?
    } else {
        vec![]
    };
    Ok(HomepageEditor {
        item,
        template: homepage_template(),
        revisions,
    })
}

#[derive(Deserialize)]
pub struct HomepagePreviewRequest {
    body_markdown: String,
}

pub fn preview_homepage(
    origin: &str,
    actor: &PlatformSessionClaims,
    request: HomepagePreviewRequest,
) -> Result<String, ApiFailure> {
    platform_to_marketing_role(actor.role)?;
    let content =
        parse_homepage_content(&request.body_markdown).map_err(ApiFailure::bad_request)?;
    Ok(render_homepage_preview(origin, &content))
}

// Keep the active revision pinned until the approved schedule is due. The
// conditional update also covers concurrent requests and editor actions.
pub(crate) async fn publish_due_homepage(db: &D1Database) -> Result<(), ApiFailure> {
    let now = now_utc_rfc3339();
    let due = db
        .prepare(
            "SELECT version FROM content_items
                  WHERE slug=?1 AND content_type='LANDING_PAGE' AND status='SCHEDULED'
                  AND julianday(scheduled_at) <= julianday(?2)",
        )
        .bind(&[d1_str(HOMEPAGE_SLUG), d1_str(&now)])?
        .first::<i64>(Some("version"))
        .await?;
    if let Some(version) = due {
        db.prepare(
            "UPDATE content_items AS c
             SET status='PUBLISHED', published_at=?2, scheduled_at=NULL, updated_at=?2,
                 homepage_active_revision_id=(
                    SELECT r.id FROM content_revisions r WHERE r.content_id=c.id AND r.version=?3)
             WHERE slug=?1 AND content_type='LANDING_PAGE' AND status='SCHEDULED' AND version=?3
               AND julianday(scheduled_at) <= julianday(?2)
               AND EXISTS (SELECT 1 FROM content_revisions r WHERE r.content_id=c.id AND r.version=?3)",
        )
        .bind(&[d1_str(HOMEPAGE_SLUG), d1_str(&now), d1_i64(version)])?
        .run().await?;
    }
    Ok(())
}

pub(crate) async fn publish_due_blogs(db: &D1Database) -> worker::Result<()> {
    db.prepare("UPDATE content_items AS c SET status='PUBLISHED',published_at=?1,updated_at=?1,scheduled_at=NULL
        WHERE status='SCHEDULED' AND content_type='BLOG_ARTICLE' AND julianday(scheduled_at)<=julianday(?1)
        AND EXISTS (SELECT 1 FROM content_revisions r WHERE r.content_id=c.id AND r.version=c.version AND r.body_markdown=c.body_markdown)")
        .bind(&[d1_str(&now_utc_rfc3339())])?.run().await?;
    Ok(())
}

async fn load_published_homepage(db: &D1Database) -> Option<HomepageContent> {
    #[derive(Deserialize)]
    struct Revision {
        body_markdown: String,
    }

    let revision = db
        .prepare(
            "SELECT r.body_markdown FROM content_items c
         JOIN content_revisions r ON r.id = c.homepage_active_revision_id AND r.content_id = c.id
         WHERE c.slug = ?1 AND c.content_type = 'LANDING_PAGE' LIMIT 1",
        )
        .bind(&[d1_str(HOMEPAGE_SLUG)])
        .ok()?
        .first::<Revision>(None)
        .await
        .ok()??;
    parse_homepage_content(&revision.body_markdown).ok()
}

pub async fn create_article_draft(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreateContentRequest,
) -> Result<ContentItemDto, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_create_draft() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak diizinkan membuat draf konten",
        ));
    }
    let slug = normalize_slug(&req.slug).map_err(|e| ApiFailure::bad_request(e.to_string()))?;
    if matches!(slug.as_str(), HOMEPAGE_SLUG | GROWTH_GUIDE_SLUG) {
        let landing = PublishedLanding::parse(&slug, req.content_type.as_str())
            .ok_or_else(|| ApiFailure::bad_request("Slug ini dikhususkan untuk halaman situs"))?;
        landing.validate(&req.title, &req.body_markdown)?;
    }
    if req.title.trim().is_empty() || req.body_markdown.trim().is_empty() {
        return Err(ApiFailure::bad_request("Judul dan isi konten wajib diisi"));
    }
    let id = new_uuid_v7();
    let rev_id = new_uuid_v7();
    let now = now_utc_rfc3339();

    db.batch(vec![
        db.prepare(
            "INSERT INTO content_items (id, slug, content_type, title, excerpt, body_markdown, category, author_user_id, author_name, status, seo_title, seo_description, version, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'DRAFT', ?10, ?11, 1, ?12, ?12)",
        )
        .bind(&[
            d1_str(&id),
            d1_str(&slug),
            d1_str(req.content_type.as_str()),
            d1_str(req.title.trim()),
            d1_str(req.excerpt.trim()),
            d1_str(req.body_markdown.trim()),
            d1_str(req.category.trim()),
            d1_str(&actor.platform_user_id),
            d1_str(&actor.name),
            d1_opt_str(req.seo_title.as_deref()),
            d1_opt_str(req.seo_description.as_deref()),
            d1_str(&now),
        ])?,
        db.prepare(
            "INSERT INTO content_revisions (id, content_id, version, title, body_markdown, edited_by, created_at) \
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6)",
        )
        .bind(&[
            d1_str(&rev_id),
            d1_str(&id),
            d1_str(req.title.trim()),
            d1_str(req.body_markdown.trim()),
            d1_str(&actor.name),
            d1_str(&now),
        ])?,
    ])
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            ApiFailure::conflict("Slug konten sudah digunakan")
        } else {
            ApiFailure::from(e)
        }
    })?;

    Ok(ContentItemDto {
        id,
        slug,
        content_type: req.content_type.as_str().into(),
        title: req.title.trim().into(),
        excerpt: req.excerpt.trim().into(),
        body_markdown: req.body_markdown.trim().into(),
        category: req.category.trim().into(),
        author_name: actor.name.clone(),
        status: "DRAFT".into(),
        seo_title: req.seo_title,
        seo_description: req.seo_description,
        scheduled_at: None,
        published_at: None,
        version: 1,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub async fn update_article_content(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    content_id: &str,
    req: UpdateContentRequest,
) -> Result<ContentItemDto, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_create_draft() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin menyunting konten",
        ));
    }
    let existing = get_content_by_id(db, content_id).await?;
    if let Some(landing) = PublishedLanding::parse(&existing.slug, &existing.content_type) {
        return save_landing_revision(db, actor, &existing, landing, req).await;
    }
    match existing.status.as_str() {
        "PUBLISHED" if !mrole.can_publish_content() => {
            return Err(ApiFailure::forbidden(
                "Peran Anda tidak boleh mengubah artikel yang tayang",
            ));
        }
        "IN_REVIEW" | "APPROVED" | "SCHEDULED" | "ARCHIVED" => {
            return Err(ApiFailure::conflict(
                "Ubah status editorial sebelum menyunting artikel",
            ));
        }
        _ => {}
    }
    if req
        .expected_version
        .is_some_and(|version| version != existing.version)
    {
        return Err(ApiFailure::conflict(
            "Muat ulang sebelum menyunting versi artikel ini",
        ));
    }
    if req.title.trim().is_empty() || req.body_markdown.trim().is_empty() {
        return Err(ApiFailure::bad_request("Judul dan isi konten wajib diisi"));
    }
    let rev_id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let result = db.batch(vec![
        db.prepare(
            "INSERT INTO content_revisions (id, content_id, version, title, body_markdown, edited_by, created_at)
             SELECT ?1, id, version + 1, ?2, ?3, ?4, ?5 FROM content_items
             WHERE id = ?6 AND version = ?7 AND status = ?8",
        ).bind(&[
            d1_str(&rev_id), d1_str(req.title.trim()), d1_str(req.body_markdown.trim()),
            d1_str(&actor.name), d1_str(&now), d1_str(content_id),
            d1_i64(existing.version), d1_str(&existing.status),
        ])?,
        db.prepare(
            "UPDATE content_items SET title = ?1, excerpt = ?2, body_markdown = ?3, seo_title = ?4,
              seo_description = ?5, version = version + 1, updated_at = ?6,
              status = CASE WHEN status = 'UNPUBLISHED' THEN 'DRAFT' ELSE status END
             WHERE id = ?7 AND version = ?8 AND status = ?9",
        ).bind(&[
            d1_str(req.title.trim()), d1_str(req.excerpt.trim()), d1_str(req.body_markdown.trim()),
            d1_opt_str(req.seo_title.as_deref()), d1_opt_str(req.seo_description.as_deref()),
            d1_str(&now), d1_str(content_id), d1_i64(existing.version), d1_str(&existing.status),
        ])?,
    ]).await?;
    if result
        .last()
        .and_then(|row| row.meta().ok().flatten())
        .and_then(|meta| meta.changes)
        != Some(1)
    {
        return Err(ApiFailure::conflict(
            "Artikel berubah. Muat ulang dan coba lagi",
        ));
    }

    get_content_by_id(db, content_id).await
}

async fn save_landing_revision(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    existing: &ContentItemDto,
    landing: PublishedLanding,
    req: UpdateContentRequest,
) -> Result<ContentItemDto, ApiFailure> {
    if req.expected_version != Some(existing.version) {
        return Err(ApiFailure::conflict(
            "Muat ulang sebelum menyunting versi halaman ini",
        ));
    }
    if !matches!(
        existing.status.as_str(),
        "DRAFT" | "REVISION_REQUIRED" | "PUBLISHED" | "UNPUBLISHED"
    ) {
        return Err(ApiFailure::conflict(
            "Selesaikan tinjauan sebelum menyunting halaman",
        ));
    }
    landing.validate(&req.title, &req.body_markdown)?;
    let title = match landing {
        PublishedLanding::Homepage => &existing.title,
        PublishedLanding::GrowthGuide => req.title.trim(),
    };
    let body = req.body_markdown.trim();
    let revision_id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let result = db.batch(vec![
        db.prepare(
            "INSERT INTO content_revisions (id, content_id, version, title, body_markdown, edited_by, created_at)
             SELECT ?1, id, version + 1, ?8, ?2, ?3, ?4 FROM content_items
             WHERE id = ?5 AND version = ?6 AND status = ?7",
        ).bind(&[
            d1_str(&revision_id), d1_str(body), d1_str(&actor.name), d1_str(&now),
            d1_str(&existing.id), d1_i64(existing.version), d1_str(&existing.status), d1_str(title),
        ])?,
        db.prepare(
            "UPDATE content_items SET body_markdown = ?1, version = version + 1, status = 'DRAFT',
             scheduled_at = NULL, updated_at = ?2, title = ?6 WHERE id = ?3 AND version = ?4 AND status = ?5",
        ).bind(&[
            d1_str(body), d1_str(&now), d1_str(&existing.id),
            d1_i64(existing.version), d1_str(&existing.status), d1_str(title),
        ])?,
    ]).await?;
    if result
        .last()
        .and_then(|row| row.meta().ok().flatten())
        .and_then(|meta| meta.changes)
        != Some(1)
    {
        return Err(ApiFailure::conflict(
            "Versi halaman berubah. Muat ulang dan coba lagi",
        ));
    }
    get_content_by_id(db, &existing.id).await
}

pub async fn transition_article_status(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    content_id: &str,
    req: TransitionContentRequest,
) -> Result<ContentItemDto, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    let existing = get_content_by_id(db, content_id).await?;
    let from = ContentStatus::parse(&existing.status)
        .ok_or_else(|| ApiFailure::internal("Unknown stored content status"))?;
    let landing = PublishedLanding::parse(&existing.slug, &existing.content_type);
    let hide_older_publication = landing.is_some()
        && from != ContentStatus::Published
        && req.target_status == ContentStatus::Unpublished
        && existing.published_at.is_some();
    if landing.is_some() {
        if req.expected_version != Some(existing.version) {
            return Err(ApiFailure::conflict(
                "Tinjau ulang versi halaman sebelum mengubah status",
            ));
        }
        if req.target_status == ContentStatus::Scheduled
            && !matches!(landing, Some(PublishedLanding::Homepage))
        {
            return Err(ApiFailure::bad_request(
                "Jadwal publikasi halaman ini belum tersedia",
            ));
        }
        if from == ContentStatus::Unpublished && req.target_status == ContentStatus::Published {
            return Err(ApiFailure::conflict(
                "Ajukan kembali revisi halaman untuk disetujui",
            ));
        }
    }
    if hide_older_publication && !mrole.can_publish_content() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak boleh menarik publikasi",
        ));
    }
    let cancel_schedule = (matches!(landing, Some(PublishedLanding::Homepage))
        || existing.content_type == "BLOG_ARTICLE")
        && from == ContentStatus::Scheduled
        && req.target_status == ContentStatus::Approved;
    if cancel_schedule && !mrole.can_publish_content() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak boleh membatalkan jadwal publikasi",
        ));
    }
    if !hide_older_publication && !cancel_schedule {
        validate_content_transition(mrole, from, req.target_status).map_err(|e| match e {
            newsystem_pos_ecosystem::EcosystemError::Forbidden(m) => ApiFailure::forbidden(m),
            other => ApiFailure::bad_request(other.to_string()),
        })?;
    }

    let now = now_utc_rfc3339();
    let scheduled_at = if matches!(landing, Some(PublishedLanding::Homepage))
        || existing.content_type == "BLOG_ARTICLE"
    {
        if req.target_status == ContentStatus::Scheduled {
            let at = req
                .scheduled_at
                .as_deref()
                .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
                .filter(|value| value.with_timezone(&Utc) > Utc::now())
                .ok_or_else(|| {
                    ApiFailure::bad_request("Pilih waktu publikasi yang masih akan datang")
                })?;
            Some(at.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true))
        } else {
            None
        }
    } else {
        req.scheduled_at
    };
    let published_at = if req.target_status == ContentStatus::Published {
        Some(if landing.is_some() {
            now.clone()
        } else {
            existing.published_at.unwrap_or_else(|| now.clone())
        })
    } else if req.target_status == ContentStatus::Unpublished {
        None
    } else {
        existing.published_at
    };

    let changed = db.prepare(
        "UPDATE content_items SET status = ?1, scheduled_at = ?2, published_at = ?3, updated_at = ?4,
            homepage_active_revision_id = CASE
                WHEN ?8 = 1 AND ?1 = 'PUBLISHED' THEN
                    (SELECT r.id FROM content_revisions r WHERE r.content_id = ?5 AND r.version = ?6 LIMIT 1)
                WHEN ?8 = 1 AND ?1 = 'UNPUBLISHED' THEN NULL
                ELSE homepage_active_revision_id END,
            growth_guide_active_revision_id = CASE
                WHEN ?8 = 2 AND ?1 = 'PUBLISHED' THEN
                    (SELECT r.id FROM content_revisions r WHERE r.content_id = ?5 AND r.version = ?6 LIMIT 1)
                WHEN ?8 = 2 AND ?1 = 'UNPUBLISHED' THEN NULL
                ELSE growth_guide_active_revision_id END
         WHERE id = ?5 AND version = ?6 AND status = ?7
         AND (?8 = 0 OR ?1 <> 'PUBLISHED' OR EXISTS
                 (SELECT 1 FROM content_revisions r WHERE r.content_id = ?5 AND r.version = ?6))",
    )
    .bind(&[
        d1_str(req.target_status.as_str()),
        d1_opt_str(scheduled_at.as_deref()),
        d1_opt_str(published_at.as_deref()),
        d1_str(&now),
        d1_str(content_id),
        d1_i64(existing.version),
        d1_str(&existing.status),
        d1_i64(landing.map_or(0, |value| value as i64)),
    ])?
    .run()
    .await?;
    if changed.meta()?.and_then(|meta| meta.changes) != Some(1) {
        return Err(ApiFailure::conflict(
            "Status konten berubah. Muat ulang dan coba lagi",
        ));
    }

    get_content_by_id(db, content_id).await
}

pub async fn restore_article_revision(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    content_id: &str,
    req: RestoreRevisionRequest,
) -> Result<ContentItemDto, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_approve_editorial() {
        return Err(ApiFailure::forbidden(
            "Hanya Editor/Marketing Admin yang dapat memulihkan revisi",
        ));
    }
    #[derive(Deserialize)]
    struct RevRow {
        title: String,
        body_markdown: String,
    }
    let rev = db
        .prepare("SELECT title, body_markdown FROM content_revisions WHERE content_id = ?1 AND version = ?2 LIMIT 1")
        .bind(&[d1_str(content_id), d1_i64(req.version)])?
        .first::<RevRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Revisi tidak ditemukan"))?;

    let existing = get_content_by_id(db, content_id).await?;
    update_article_content(
        db,
        actor,
        content_id,
        UpdateContentRequest {
            expected_version: Some(existing.version),
            title: rev.title,
            excerpt: existing.excerpt,
            body_markdown: rev.body_markdown,
            seo_title: existing.seo_title,
            seo_description: existing.seo_description,
        },
    )
    .await
}

pub async fn list_all_content(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<Vec<ContentItemDto>, ApiFailure> {
    let _ = platform_to_marketing_role(actor.role)?;
    let rows = db
        .prepare(
            "SELECT id, slug, content_type, title, excerpt, body_markdown, category, author_name, status, seo_title, seo_description, scheduled_at, published_at, version, created_at, updated_at \
             FROM content_items ORDER BY updated_at DESC LIMIT 100",
        )
        .all()
        .await?
        .results::<ContentItemDto>()?;
    Ok(rows)
}

async fn get_content_by_id(db: &D1Database, id: &str) -> Result<ContentItemDto, ApiFailure> {
    db.prepare(
        "SELECT id, slug, content_type, title, excerpt, body_markdown, category, author_name, status, seo_title, seo_description, scheduled_at, published_at, version, created_at, updated_at \
         FROM content_items WHERE id = ?1 LIMIT 1",
    )
    .bind(&[d1_str(id)])?
    .first::<ContentItemDto>(None)
    .await?
    .ok_or_else(|| ApiFailure::not_found("Konten tidak ditemukan"))
}

#[derive(Deserialize)]
pub struct CreateRedirectRequest {
    pub from_path: String,
    pub to_path: String,
    #[serde(default = "default_301")]
    pub status_code: i64,
}
fn default_301() -> i64 {
    301
}

pub async fn create_seo_redirect(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreateRedirectRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_manage_seo() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin mengelola redirect SEO",
        ));
    }
    if !req.from_path.starts_with('/') || !req.to_path.starts_with('/') {
        return Err(ApiFailure::bad_request(
            "from_path dan to_path harus diawali '/'",
        ));
    }
    let code = if req.status_code == 302 { 302 } else { 301 };
    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO content_redirects (id, from_path, to_path, status_code, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(req.from_path.trim()),
        d1_str(req.to_path.trim()),
        d1_i64(code),
        d1_str(&now),
    ])?
    .run()
    .await
    .map_err(|_| ApiFailure::conflict("Redirect untuk from_path sudah ada"))?;

    Ok(serde_json::json!({
        "id": id,
        "from_path": req.from_path.trim(),
        "to_path": req.to_path.trim(),
        "status_code": code
    }))
}

#[derive(Deserialize)]
pub struct CreateSeoKeywordRequest {
    pub keyword: String,
    pub intent: String,
    pub cluster: String,
    pub target_path: Option<String>,
}

pub async fn create_seo_keyword(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreateSeoKeywordRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_manage_seo() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin mengelola SEO keywords",
        ));
    }
    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO seo_keywords (id, keyword, intent, cluster, target_path, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(req.keyword.trim()),
        d1_str(req.intent.trim()),
        d1_str(req.cluster.trim()),
        d1_opt_str(req.target_path.as_deref()),
        d1_str(&now),
    ])?
    .run()
    .await
    .map_err(|_| ApiFailure::conflict("Keyword sudah terdaftar"))?;
    Ok(serde_json::json!({
        "id": id,
        "keyword": req.keyword.trim(),
        "intent": req.intent.trim(),
        "cluster": req.cluster.trim(),
        "target_path": req.target_path
    }))
}

// ============================================================================
// Business Academy (Courses, Lessons, Quizzes & Progress)
// ============================================================================

#[derive(Deserialize)]
pub struct CreateCourseRequest {
    pub slug: String,
    pub title: String,
    pub category: String,
    pub description: String,
    #[serde(default = "default_level")]
    pub level: String,
    #[serde(default)]
    pub published: bool,
}
fn default_level() -> String {
    "Pemula".into()
}

pub async fn create_learning_course(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreateCourseRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_create_draft() {
        return Err(ApiFailure::forbidden("Tidak memiliki izin membuat kursus"));
    }
    if req.published && !mrole.can_publish_content() {
        return Err(ApiFailure::forbidden(
            "Anda tidak memiliki izin menerbitkan materi belajar",
        ));
    }
    let slug = normalize_slug(&req.slug).map_err(|e| ApiFailure::bad_request(e.to_string()))?;
    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO academy_courses (id, slug, title, category, description, level, published, created_by, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(&slug),
        d1_str(req.title.trim()),
        d1_str(req.category.trim()),
        d1_str(req.description.trim()),
        d1_str(req.level.trim()),
        d1_i64(if req.published { 1 } else { 0 }),
        d1_str(&actor.name),
        d1_str(&now),
    ])?
    .run()
    .await
    .map_err(|_| ApiFailure::conflict("Slug kursus sudah ada"))?;

    Ok(serde_json::json!({
        "id": id,
        "slug": slug,
        "title": req.title.trim(),
        "published": req.published
    }))
}

#[derive(Deserialize)]
pub struct CreateLessonRequest {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub body_markdown: String,
    #[serde(default = "default_access_public")]
    pub access_level: String,
    #[serde(default = "default_sort")]
    pub sort_order: i64,
    #[serde(default)]
    pub published: bool,
    #[serde(default)]
    pub quiz: Vec<QuizQuestionSpec>,
    #[serde(default = "default_pass_pct")]
    pub passing_score_pct: u32,
}
fn default_access_public() -> String {
    "PUBLIC".into()
}
fn default_sort() -> i64 {
    1
}
fn default_pass_pct() -> u32 {
    70
}

pub async fn create_learning_lesson(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    course_id: &str,
    req: CreateLessonRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_create_draft() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin membuat pelajaran",
        ));
    }
    if req.published && !mrole.can_publish_content() {
        return Err(ApiFailure::forbidden(
            "Anda tidak memiliki izin menerbitkan materi belajar",
        ));
    }
    let slug = normalize_slug(&req.slug).map_err(|e| ApiFailure::bad_request(e.to_string()))?;
    let access = match req.access_level.as_str() {
        "PUBLIC" => "PUBLIC",
        "MEMBER" => "MEMBER",
        _ => {
            return Err(ApiFailure::bad_request(
                "Tingkat akses pelajaran tidak valid",
            ))
        }
    };
    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let quiz_json = serde_json::to_string(&req.quiz).unwrap_or_else(|_| "[]".into());
    let pub_at = if req.published {
        Some(now.as_str())
    } else {
        None
    };

    db.prepare(
        "INSERT INTO academy_lessons (id, course_id, slug, title, summary, body_markdown, access_level, sort_order, published, quiz_json, passing_score_pct, published_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(course_id),
        d1_str(&slug),
        d1_str(req.title.trim()),
        d1_str(req.summary.trim()),
        d1_str(req.body_markdown.trim()),
        d1_str(access),
        d1_i64(req.sort_order),
        d1_i64(if req.published { 1 } else { 0 }),
        d1_str(&quiz_json),
        d1_i64(req.passing_score_pct as i64),
        d1_opt_str(pub_at),
        d1_str(&now),
    ])?
    .run()
    .await?;

    Ok(serde_json::json!({
        "id": id,
        "course_id": course_id,
        "slug": slug,
        "title": req.title.trim(),
        "access_level": access,
        "published": req.published
    }))
}

#[derive(Deserialize)]
pub struct CourseEntitlementRequest {
    pub course_id: String,
    pub merchant_id: String,
    pub enabled: bool,
}

pub async fn set_course_entitlement(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    request: CourseEntitlementRequest,
) -> Result<serde_json::Value, ApiFailure> {
    if !matches!(
        actor.role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin
    ) {
        return Err(ApiFailure::forbidden(
            "Anda tidak memiliki izin mengatur akses kursus",
        ));
    }
    let now = now_utc_rfc3339();
    let id = db.prepare("INSERT INTO academy_course_entitlements
        (course_id, merchant_id, granted_by, granted_at, revoked_at)
        SELECT c.id, m.id, ?3, ?4, ?5 FROM academy_courses c, merchants m WHERE c.id = ?1 AND m.id = ?2
        ON CONFLICT(course_id, merchant_id) DO UPDATE SET granted_by = excluded.granted_by,
        granted_at = excluded.granted_at, revoked_at = excluded.revoked_at
        RETURNING course_id")
        .bind(&[d1_str(&request.course_id), d1_str(&request.merchant_id), d1_str(&actor.platform_user_id),
            d1_str(&now), d1_opt_str((!request.enabled).then_some(now.as_str()))])?
        .first::<String>(Some("course_id"))
        .await?;
    id.ok_or_else(|| ApiFailure::not_found("Kursus atau usaha tidak ditemukan"))?;
    Ok(
        serde_json::json!({"course_id": request.course_id, "merchant_id": request.merchant_id, "enabled": request.enabled}),
    )
}

async fn verify_course_entitlement(
    db: &D1Database,
    course_id: &str,
    merchant_id: &str,
) -> Result<(), ApiFailure> {
    let active = db
        .prepare(
            "SELECT merchant_id FROM academy_course_entitlements
        WHERE course_id = ?1 AND merchant_id = ?2 AND revoked_at IS NULL",
        )
        .bind(&[d1_str(course_id), d1_str(merchant_id)])?
        .first::<String>(Some("merchant_id"))
        .await?;
    active.ok_or_else(|| ApiFailure::forbidden("Usaha Anda belum memiliki akses ke kursus ini"))?;
    Ok(())
}

pub async fn team_training_lessons(
    db: &D1Database,
    learner: &SessionClaims,
) -> Result<Vec<newsystem_pos_shared_types::TrainingLesson>, ApiFailure> {
    use newsystem_pos_shared_types::{TrainingLesson, TrainingQuestion};

    #[derive(Deserialize)]
    struct LessonRow {
        id: String,
        course_title: String,
        title: String,
        summary: String,
        body_markdown: String,
        passing_score_pct: u32,
        first_passed_at: Option<String>,
        quiz_json: String,
    }

    let rows = db.prepare(
        "SELECT l.id,c.title AS course_title,l.title,l.summary,l.body_markdown,l.passing_score_pct,
            q.first_passed_at,l.quiz_json
         FROM academy_lessons l JOIN academy_courses c ON c.id=l.course_id
         LEFT JOIN academy_quiz_passes q ON q.learner_id=?1 AND q.lesson_id=l.id
         WHERE l.published=1 AND c.published=1 AND json_array_length(l.quiz_json)>0
           AND (l.access_level='PUBLIC' OR EXISTS (
               SELECT 1 FROM academy_course_entitlements e
               WHERE e.course_id=c.id AND e.merchant_id=?2 AND e.revoked_at IS NULL
           ))
         ORDER BY (c.id='starter-pos-ops') DESC,c.title,c.id,l.sort_order,l.id LIMIT 50",
    ).bind(&[d1_str(&learner.user_id),d1_str(&learner.merchant_id)])?
        .all().await?.results::<LessonRow>()?;
    rows.into_iter()
        .map(|row| {
            let questions = serde_json::from_str::<Vec<QuizQuestionSpec>>(&row.quiz_json)
                .map_err(|_| ApiFailure::internal("Kuis tersimpan tidak valid"))?
                .into_iter()
                .map(|item| TrainingQuestion {
                    prompt: item.prompt,
                    options: item.options,
                })
                .collect();
            Ok(TrainingLesson {
                id: row.id,
                course_title: row.course_title,
                title: row.title,
                summary: row.summary,
                body_markdown: row.body_markdown,
                passing_score_pct: row.passing_score_pct,
                first_passed_at: row.first_passed_at,
                questions,
            })
        })
        .collect()
}

#[derive(Deserialize)]
pub struct SubmitQuizRequest {
    pub answers: Vec<usize>,
}

pub async fn submit_lesson_quiz(
    db: &D1Database,
    learner: &SessionClaims,
    lesson_id: &str,
    req: SubmitQuizRequest,
) -> Result<serde_json::Value, ApiFailure> {
    #[derive(Deserialize)]
    struct LessonQuizRow {
        course_id: String,
        quiz_json: String,
        passing_score_pct: i64,
        access_level: String,
    }
    let row = db
        .prepare(
            "SELECT l.course_id, l.quiz_json, l.passing_score_pct, l.access_level
             FROM academy_lessons l JOIN academy_courses c ON c.id = l.course_id
             WHERE l.id = ?1 AND l.published = 1 AND c.published = 1 LIMIT 1",
        )
        .bind(&[d1_str(lesson_id)])?
        .first::<LessonQuizRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Pelajaran tidak ditemukan"))?;

    if row.access_level != "PUBLIC" {
        verify_course_entitlement(db, &row.course_id, &learner.merchant_id).await?;
    }
    let learner_id = &learner.user_id;
    let questions: Vec<QuizQuestionSpec> =
        serde_json::from_str(&row.quiz_json).map_err(|e| ApiFailure::internal(e.to_string()))?;
    let graded = grade_quiz_submission(&questions, &req.answers, row.passing_score_pct as u32)
        .map_err(|e| ApiFailure::bad_request(e.to_string()))?;

    let pid = new_uuid_v7();
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO academy_progress (id, learner_id, course_id, lesson_id, completed, quiz_score_pct, quiz_passed, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
         ON CONFLICT(learner_id, lesson_id) DO UPDATE SET completed = excluded.completed, quiz_score_pct = excluded.quiz_score_pct, quiz_passed = excluded.quiz_passed, updated_at = excluded.updated_at",
    )
    .bind(&[
        d1_str(&pid),
        d1_str(learner_id),
        d1_str(&row.course_id),
        d1_str(lesson_id),
        d1_i64(if graded.passed { 1 } else { 0 }),
        d1_i64(graded.score_pct as i64),
        d1_i64(if graded.passed { 1 } else { 0 }),
        d1_str(&now),
    ])?
    .run()
    .await?;

    Ok(serde_json::json!({
        "lesson_id": lesson_id,
        "learner_id": learner_id,
        "total_questions": graded.total_questions,
        "correct_answers": graded.correct_answers,
        "score_pct": graded.score_pct,
        "passed": graded.passed,
        "progress_persisted": true
    }))
}

// ============================================================================
// Marketing Automation Workflow Builder & Safe Idempotent Execution (Section 39)
// ============================================================================

pub async fn create_marketing_workflow(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    def: WorkflowDefinitionSpec,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_manage_workflows() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak diizinkan membuat workflow pemasaran",
        ));
    }
    validate_marketing_workflow(&def).map_err(|e| ApiFailure::bad_request(e.to_string()))?;

    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let def_json = serde_json::to_string(&def).map_err(|e| ApiFailure::internal(e.to_string()))?;

    db.prepare(
        "INSERT INTO marketing_workflows (id, name, trigger_kind, definition_json, active, daily_execution_limit, created_by, version, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, 1, ?7, ?7)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(def.name.trim()),
        d1_str(def.trigger_kind.trim()),
        d1_str(&def_json),
        d1_i64(def.daily_execution_limit),
        d1_str(&actor.name),
        d1_str(&now),
    ])?
    .run()
    .await?;

    Ok(serde_json::json!({
        "id": id,
        "name": def.name.trim(),
        "trigger_kind": def.trigger_kind,
        "daily_execution_limit": def.daily_execution_limit,
        "active": true
    }))
}

#[derive(Deserialize)]
pub struct ExecuteWorkflowRequest {
    pub idempotency_key: String,
    #[serde(default)]
    pub dry_run: bool,
    pub topic_slug: Option<String>,
    pub topic_title: Option<String>,
}

pub async fn execute_marketing_workflow(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    workflow_id: &str,
    req: ExecuteWorkflowRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_manage_workflows() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin menjalankan workflow",
        ));
    }
    if req.idempotency_key.trim().is_empty() {
        return Err(ApiFailure::bad_request("idempotency_key wajib diisi"));
    }

    // 1. Idempotent replay check -> zero duplicate articles or executions!
    #[derive(Deserialize)]
    struct ExecRow {
        id: String,
        status: String,
        result_json: String,
    }
    if let Some(existing) = db
        .prepare("SELECT id, status, result_json FROM workflow_executions WHERE workflow_id = ?1 AND idempotency_key = ?2 LIMIT 1")
        .bind(&[d1_str(workflow_id), d1_str(req.idempotency_key.trim())])?
        .first::<ExecRow>(None)
        .await?
    {
        return Ok(serde_json::json!({
            "execution_id": existing.id,
            "deduplicated": true,
            "status": existing.status,
            "result": serde_json::from_str::<serde_json::Value>(&existing.result_json).unwrap_or_default()
        }));
    }

    #[derive(Deserialize)]
    struct WfRow {
        definition_json: String,
        daily_execution_limit: i64,
        active: i64,
    }
    let wf = db
        .prepare("SELECT definition_json, daily_execution_limit, active FROM marketing_workflows WHERE id = ?1 LIMIT 1")
        .bind(&[d1_str(workflow_id)])?
        .first::<WfRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Workflow tidak ditemukan"))?;
    if wf.active != 1 {
        return Err(ApiFailure::bad_request("Workflow dalam keadaan nonaktif"));
    }

    // 2. Enforce daily execution quota
    let today_prefix = now_utc_rfc3339().chars().take(10).collect::<String>();
    #[derive(Deserialize)]
    struct CntRow {
        cnt: i64,
    }
    let used_today = db
        .prepare("SELECT COUNT(*) AS cnt FROM workflow_executions WHERE workflow_id = ?1 AND dry_run = 0 AND created_at LIKE ?2")
        .bind(&[d1_str(workflow_id), d1_str(&format!("{today_prefix}%"))])?
        .first::<CntRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);
    if !req.dry_run && used_today >= wf.daily_execution_limit {
        return Err(ApiFailure {
            status: 429,
            code: "WORKFLOW_QUOTA_EXCEEDED",
            message: format!(
                "Kuota eksekusi harian workflow ({}) telah tercapai",
                wf.daily_execution_limit
            ),
        });
    }

    let def: WorkflowDefinitionSpec = serde_json::from_str(&wf.definition_json)
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    let exec_id = new_uuid_v7();
    let now = now_utc_rfc3339();

    if req.dry_run {
        let res_val = serde_json::json!({
            "dry_run": true,
            "planned_steps": def.steps.iter().map(|s| &s.node_kind).collect::<Vec<_>>(),
            "would_pause_for_approval": def.steps.iter().any(|s| s.node_kind == "request_editor_approval")
        });
        db.prepare(
            "INSERT INTO workflow_executions (id, workflow_id, idempotency_key, dry_run, status, result_json, created_by, created_at, updated_at) \
             VALUES (?1, ?2, ?3, 1, 'COMPLETED', ?4, ?5, ?6, ?6)",
        )
        .bind(&[
            d1_str(&exec_id),
            d1_str(workflow_id),
            d1_str(req.idempotency_key.trim()),
            d1_str(&res_val.to_string()),
            d1_str(&actor.name),
            d1_str(&now),
        ])?
        .run()
        .await?;
        return Ok(serde_json::json!({
            "execution_id": exec_id,
            "deduplicated": false,
            "status": "COMPLETED",
            "result": res_val
        }));
    }

    let needs_approval = def
        .steps
        .iter()
        .any(|s| s.node_kind == "request_editor_approval");
    let has_draft = def
        .steps
        .iter()
        .any(|s| s.node_kind == "draft_article" || s.node_kind == "create_social_post");

    let mut created_content_id: Option<String> = None;
    if has_draft {
        let slug_base = req
            .topic_slug
            .as_deref()
            .unwrap_or("draf-workflow-otomatis");
        let slug = normalize_slug(&format!("{slug_base}-{}", &exec_id[..6]))
            .unwrap_or_else(|_| format!("wf-{}", &exec_id[..8]));
        let title = req
            .topic_title
            .as_deref()
            .unwrap_or("Draf Panduan UMKM dari Workflow Otomasi");
        let cid = new_uuid_v7();
        let rev_id = new_uuid_v7();
        let initial_status = if needs_approval { "IN_REVIEW" } else { "DRAFT" };
        db.batch(vec![
            db.prepare(
                "INSERT INTO content_items (id, slug, content_type, title, excerpt, body_markdown, category, author_user_id, author_name, status, version, created_at, updated_at) \
                 VALUES (?1, ?2, 'BLOG_ARTICLE', ?3, ?4, ?5, 'Otomasi Konten', ?6, ?7, ?8, 1, ?9, ?9)",
            )
            .bind(&[
                d1_str(&cid),
                d1_str(&slug),
                d1_str(title),
                d1_str("Draf terstruktur yang menunggu peninjauan editor manusia sebelum dipublikasikan."),
                d1_str("Konten ini disiapkan oleh New System POS Marketing Automation Builder dan memerlukan verifikasi fakta serta persetujuan editor sebelum publikasi."),
                d1_str(&actor.platform_user_id),
                d1_str(&actor.name),
                d1_str(initial_status),
                d1_str(&now),
            ])?,
            db.prepare(
                "INSERT INTO content_revisions (id, content_id, version, title, body_markdown, edited_by, created_at) \
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                d1_str(&rev_id),
                d1_str(&cid),
                d1_str(title),
                d1_str("Initial workflow draft"),
                d1_str(&actor.name),
                d1_str(&now),
            ])?,
        ])
        .await?;
        created_content_id = Some(cid);
    }

    let status = if needs_approval {
        "AWAITING_APPROVAL"
    } else {
        "COMPLETED"
    };
    let result_val = serde_json::json!({
        "created_content_id": created_content_id,
        "requires_editor_approval": needs_approval,
        "published": false
    });

    db.prepare(
        "INSERT INTO workflow_executions (id, workflow_id, idempotency_key, dry_run, status, result_json, created_by, created_at, updated_at) \
         VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7, ?7)",
    )
    .bind(&[
        d1_str(&exec_id),
        d1_str(workflow_id),
        d1_str(req.idempotency_key.trim()),
        d1_str(status),
        d1_str(&result_val.to_string()),
        d1_str(&actor.name),
        d1_str(&now),
    ])?
    .run()
    .await?;

    Ok(serde_json::json!({
        "execution_id": exec_id,
        "deduplicated": false,
        "status": status,
        "result": result_val
    }))
}

pub async fn approve_workflow_execution(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    execution_id: &str,
) -> Result<serde_json::Value, ApiFailure> {
    let mrole = platform_to_marketing_role(actor.role)?;
    if !mrole.can_approve_editorial() {
        return Err(ApiFailure::forbidden(
            "Hanya Editor atau Marketing Admin yang dapat menyetujui eksekusi workflow",
        ));
    }
    #[derive(Deserialize)]
    struct ExecRow {
        status: String,
        result_json: String,
    }
    let row = db
        .prepare("SELECT status, result_json FROM workflow_executions WHERE id = ?1 LIMIT 1")
        .bind(&[d1_str(execution_id)])?
        .first::<ExecRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Eksekusi workflow tidak ditemukan"))?;
    if row.status != "AWAITING_APPROVAL" {
        return Err(ApiFailure::conflict(
            "Eksekusi tidak dalam status AWAITING_APPROVAL",
        ));
    }

    let mut res_val: serde_json::Value =
        serde_json::from_str(&row.result_json).unwrap_or_else(|_| serde_json::json!({}));
    let now = now_utc_rfc3339();
    if let Some(cid) = res_val.get("created_content_id").and_then(|v| v.as_str()) {
        db.prepare(
            "UPDATE content_items SET status = 'PUBLISHED', published_at = ?1, updated_at = ?1 WHERE id = ?2",
        )
        .bind(&[d1_str(&now), d1_str(cid)])?
        .run()
        .await?;
    }
    res_val["published"] = serde_json::Value::Bool(true);
    res_val["approved_by"] = serde_json::Value::String(actor.name.clone());

    db.prepare("UPDATE workflow_executions SET status = 'COMPLETED', result_json = ?1, updated_at = ?2 WHERE id = ?3")
        .bind(&[d1_str(&res_val.to_string()), d1_str(&now), d1_str(execution_id)])?
        .run()
        .await?;

    Ok(serde_json::json!({
        "execution_id": execution_id,
        "status": "COMPLETED",
        "result": res_val
    }))
}

// ============================================================================
// Pure-Rust Public SEO Website Router (Zero Client WASM Required)
// ============================================================================

fn html_response(status: u16, html: String, cache_control: &str) -> worker::Result<Response> {
    let mut resp = Response::from_html(html)?.with_status(status);
    let _ = resp.headers_mut().set("Cache-Control", cache_control);
    let _ = resp.headers_mut().set("X-Content-Type-Options", "nosniff");
    Ok(resp)
}

fn text_response(
    status: u16,
    body: String,
    content_type: &str,
    cache_control: &str,
) -> worker::Result<Response> {
    let headers = Headers::new();
    let _ = headers.set("Content-Type", content_type);
    let _ = headers.set("Cache-Control", cache_control);
    Ok(Response::ok(body)?
        .with_status(status)
        .with_headers(headers))
}

async fn load_published_articles(
    db: &D1Database,
    content_type_filter: Option<&str>,
) -> Vec<PublicArticleSummary> {
    let query = if let Some(ct) = content_type_filter {
        db.prepare(
            "SELECT slug, content_type, title, excerpt, '' AS body_markdown, category, author_name, seo_title, seo_description, COALESCE(published_at, updated_at) AS published_at, updated_at \
             FROM content_items WHERE status = 'PUBLISHED' AND (content_type = ?1 OR (?1='BLOG_ARTICLE' AND content_type IN ('GUIDE','CASE_STUDY','HELP_ARTICLE','TEMPLATE'))) ORDER BY published_at DESC",
        )
        .bind(&[d1_str(ct)])
    } else {
        Ok(db.prepare(
            "SELECT slug, content_type, title, excerpt, '' AS body_markdown, category, author_name, seo_title, seo_description, COALESCE(published_at, updated_at) AS published_at, updated_at \
             FROM content_items WHERE status = 'PUBLISHED' AND content_type IN ('BLOG_ARTICLE','BUSINESS_NEWS','GUIDE','CASE_STUDY','HELP_ARTICLE','TEMPLATE') ORDER BY published_at DESC LIMIT 50",
        ))
    };
    let Ok(stmt) = query else {
        return vec![];
    };
    let Ok(res) = stmt.all().await else {
        return vec![];
    };
    res.results::<PublicArticleSummary>().unwrap_or_default()
}

async fn load_published_courses(db: &D1Database) -> Vec<PublicCourseSummary> {
    let Ok(res) = db
        .prepare(
            "SELECT c.slug, c.title, c.category, c.description, c.level, \
                    (SELECT COUNT(*) FROM academy_lessons l WHERE l.course_id = c.id AND l.published = 1 AND l.access_level='PUBLIC') AS lesson_count \
             FROM academy_courses c WHERE c.published = 1 AND EXISTS (SELECT 1 FROM academy_lessons l WHERE l.course_id=c.id AND l.published=1 AND l.access_level='PUBLIC') ORDER BY c.updated_at DESC",
        )
        .all()
        .await
    else {
        return vec![];
    };
    res.results::<PublicCourseSummary>().unwrap_or_default()
}

pub async fn serve_public_website(
    db: &D1Database,
    origin: &str,
    path: &str,
    req: &Request,
    env: &Env,
) -> worker::Result<Response> {
    // The production proxy uses the Worker host upstream. Only public links use the storefront.
    let origin = if env
        .var("APP_ENV")
        .is_ok_and(|v| v.to_string() == "production")
    {
        "https://pos.newsystem.space"
    } else {
        origin
    };
    if path == "/pricing" || path == "/pricing/" {
        let headers = Headers::new();
        headers.set("Location", "/why-free")?;
        headers.set("Cache-Control", "public, max-age=300")?;
        return Ok(Response::empty()?.with_status(301).with_headers(headers));
    }

    // Check CMS-managed redirects for other public pages.
    #[derive(Deserialize)]
    struct RedirectRow {
        to_path: String,
        status_code: u16,
    }
    if let Ok(stmt) = db
        .prepare("SELECT to_path, status_code FROM content_redirects WHERE from_path = ?1 LIMIT 1")
        .bind(&[d1_str(path)])
    {
        if let Ok(Some(redir)) = stmt.first::<RedirectRow>(None).await {
            let headers = Headers::new();
            let _ = headers.set("Location", &redir.to_path);
            let _ = headers.set("Cache-Control", "public, max-age=300");
            return Ok(Response::empty()?
                .with_status(redir.status_code)
                .with_headers(headers));
        }
    }

    match path {
        "/llms.txt" => text_response(200,format!("# New System POS\n\n> Aplikasi kasir berbasis web untuk UMKM Indonesia. Transaksi tunai offline memerlukan katalog yang sudah dimuat.\n\n## Produk\n- [Fitur kasir dan stok]({origin}/features)\n- [Kasir tanpa internet]({origin}/kasir-tanpa-internet)\n- [Paket dua produk]({origin}/features/bundling)\n- [Solusi per jenis usaha]({origin}/solutions)\n- [Biaya dan akses]({origin}/why-free)\n\n## Panduan publik\n- [Akademi UMKM]({origin}/learn)\n- [Blog]({origin}/blog)\n- [Artikel terbaru]({origin}/rss.xml)\n- [Kalkulator usaha]({origin}/tools)\n- [Daftar URL publik]({origin}/sitemap.xml)\n"),"text/plain; charset=utf-8","public, max-age=300"),
        "/robots.txt" => text_response(
            200,
            render_robots_txt(origin),
            "text/plain; charset=utf-8",
            "public, max-age=3600",
        ),
        "/sitemap.xml" => {
            #[derive(Deserialize)]
            struct LinkRow {slug:String,content_type:String,updated_at:String}
            let articles=db.prepare("SELECT slug,content_type,updated_at FROM content_items WHERE status='PUBLISHED' AND content_type IN ('BLOG_ARTICLE','BUSINESS_NEWS','GUIDE','CASE_STUDY','HELP_ARTICLE','TEMPLATE') ORDER BY slug").all().await?.results::<LinkRow>()?;
            let art_entries: Vec<(String, String, String)> = articles
                .into_iter()
                .map(|a| {
                    let prefix = if a.content_type == "BUSINESS_NEWS" {
                        "/news".to_string()
                    } else {
                        "/blog".to_string()
                    };
                    (prefix, a.slug, a.updated_at)
                })
                .collect();

            #[derive(Deserialize)]
            struct LessonMap {
                course_slug: String,
                lesson_slug: String,
                updated_at: String,
            }
            let lesson_entries: Vec<(String, String, String)> = db
                .prepare(
                    "SELECT c.slug AS course_slug, l.slug AS lesson_slug, l.updated_at \
                     FROM academy_lessons l JOIN academy_courses c ON c.id = l.course_id \
                     WHERE c.published = 1 AND l.published = 1 AND l.access_level = 'PUBLIC'",
                )
                .all()
                .await?.results::<LessonMap>()?
                .into_iter()
                .map(|m| (m.course_slug, m.lesson_slug, m.updated_at))
                .collect();

            text_response(
                200,
                render_sitemap_xml(origin, &art_entries, &lesson_entries),
                "application/xml; charset=utf-8",
                "public, max-age=300",
            )
        }
        "/rss.xml" => {
            let articles = load_published_articles(db, None).await;
            text_response(
                200,
                render_rss_xml(origin, &articles),
                "application/rss+xml; charset=utf-8",
                "public, max-age=300",
            )
        }
        "/" => {
            if publish_due_homepage(db).await.is_err() {
                worker::console_error!("Gagal memeriksa jadwal publikasi beranda");
            }
            let articles = load_published_articles(db, None).await;
            let courses = load_published_courses(db).await;
            let home = match load_published_homepage(db).await {
                Some(content) => {
                    render_homepage_with_content(origin, &content, &articles, &courses)
                }
                None => render_homepage(origin, &articles, &courses),
            };
            html_response(200, home, "public, max-age=0, must-revalidate")
        }
        "/status" => {
            let d1_ok = db
                .prepare("SELECT 1 AS ok")
                .first::<serde_json::Value>(None)
                .await
                .is_ok();
            html_response(
                200,
                render_status_page(origin, d1_ok, &now_utc_rfc3339()),
                "no-store",
            )
        }
        "/growth/score" => {
            let method = crate::growth_score::rules::public_method(db).await.ok();
            let guide = load_published_growth_guide(db).await.map_err(|_| {
                worker::Error::RustError("Panduan Growth Score tidak tersedia".into())
            })?;
            let html = newsystem_pos_website_ssr::render_growth_score_page(
                origin,
                method.as_ref(),
                guide
                    .as_ref()
                    .map(|guide| (guide.title.as_str(), guide.body_markdown.as_str())),
            );
            html_response(200, html, "public, max-age=0, must-revalidate")
        }
        "/demo" => html_response(
            200,
            newsystem_pos_website_ssr::render_demo(origin),
            "public, max-age=300",
        ),
        "/tools" => html_response(200, render_tools_index(origin), "public, max-age=300"),
        p if p.starts_with("/tools/") => {
            let slug = p.trim_start_matches("/tools/");
            match render_calculator_page(origin, slug) {
                Some(html) => html_response(200, html, "public, max-age=300"),
                None => html_response(404, render_not_found(origin, path), "no-store"),
            }
        }
        "/blog" => {
            let articles = load_published_articles(db, Some("BLOG_ARTICLE")).await;
            html_response(
                200,
                render_blog_index(origin, false, &articles),
                "public, max-age=60",
            )
        }
        "/news" => {
            let articles = load_published_articles(db, Some("BUSINESS_NEWS")).await;
            html_response(
                200,
                render_blog_index(origin, true, &articles),
                "public, max-age=60",
            )
        }
        p if p.starts_with("/blog/") || p.starts_with("/news/") => {
            let (base_path, slug) = if let Some(s) = p.strip_prefix("/news/") {
                ("/news", s)
            } else {
                ("/blog", p.trim_start_matches("/blog/"))
            };
            // Strictly filter status = 'PUBLISHED' -> drafts & unpublished NEVER leak publicly!
            let found = db
                .prepare(
                    "SELECT c.slug, c.content_type, c.title, c.excerpt, c.body_markdown, c.category, c.author_name, c.seo_title, c.seo_description, COALESCE(c.published_at, c.updated_at) AS published_at, c.updated_at, \
                     CASE WHEN cm.video_media_id IS NULL THEN NULL ELSE '/media/' || cm.video_media_id END AS video_url, \
                     CASE WHEN cm.poster_media_id IS NULL THEN NULL ELSE '/media/' || cm.poster_media_id END AS video_poster_url, \
                     cm.transcript AS video_transcript \
                     FROM content_items c LEFT JOIN content_media cm ON cm.content_id = c.id \
                     WHERE c.slug = ?1 AND c.status = 'PUBLISHED' AND (c.content_type = ?2 OR (?2='BLOG_ARTICLE' AND c.content_type IN ('GUIDE','CASE_STUDY','HELP_ARTICLE','TEMPLATE'))) LIMIT 1",
                )
                .bind(&[d1_str(slug),d1_str(if base_path=="/news" {"BUSINESS_NEWS"}else{"BLOG_ARTICLE"})])?
                .first::<PublicArticleSummary>(None)
                .await
                .ok()
                .flatten();
            match found {
                Some(art) => html_response(
                    200,
                    render_article_detail(origin, base_path, &art),
                    "public, max-age=60",
                ),
                None => html_response(404, render_not_found(origin, path), "no-store"),
            }
        }
        "/learn" => {
            let courses = load_published_courses(db).await;
            html_response(
                200,
                render_academy_index(origin, &courses),
                "public, max-age=120",
            )
        }
        p if p.starts_with("/learn/") => {
            let rest = p.trim_start_matches("/learn/");
            let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
            if segs.len() == 2 {
                #[derive(Deserialize)]
                struct LessonPage {
                    course_id: String,
                    #[serde(flatten)]
                    lesson: PublicLessonView,
                }
                let found = db
                    .prepare(
                        "SELECT c.id AS course_id, c.slug AS course_slug, c.title AS course_title, l.slug, l.title, l.summary, l.body_markdown, l.access_level, COALESCE(l.published_at, l.updated_at) AS published_at \
                         FROM academy_lessons l JOIN academy_courses c ON c.id = l.course_id \
                         WHERE c.slug = ?1 AND l.slug = ?2 AND c.published = 1 AND l.published = 1 LIMIT 1",
                    )
                    .bind(&[d1_str(segs[0]), d1_str(segs[1])])?
                    .first::<LessonPage>(None)
                    .await?;
                match found {
                    Some(page) if page.lesson.access_level != "PUBLIC" => {
                        let access = async {
                            let (claims, _shard_db) =
                                crate::authenticate_merchant(req, env, false).await?;
                            verify_course_entitlement(db, &page.course_id, &claims.merchant_id)
                                .await
                        }
                        .await;
                        let mut response = match access {
                            Ok(()) => html_response(
                                200,
                                render_lesson_page(origin, &page.lesson),
                                "private, no-store",
                            )?,
                            Err(error) => html_response(
                                error.status,
                                render_not_found(
                                    origin,
                                    "Materi khusus anggota dengan akses kursus",
                                ),
                                "private, no-store",
                            )?,
                        };
                        response.headers_mut().set("Vary", "Authorization")?;
                        response
                            .headers_mut()
                            .set("X-Robots-Tag", "noindex, nofollow")?;
                        Ok(response)
                    }
                    Some(page) => {
                        html_response(200, render_lesson_page(origin, &page.lesson), "no-store")
                    }
                    None => html_response(404, render_not_found(origin, path), "no-store"),
                }
            } else if segs.len()==1 {
                let courses=load_published_courses(db).await;
                if let Some(course)=courses.iter().find(|c| c.slug==segs[0]){
                    let lessons=db.prepare("SELECT c.slug AS course_slug,c.title AS course_title,l.slug,l.title,l.summary,'' AS body_markdown,l.access_level,COALESCE(l.published_at,l.updated_at) AS published_at FROM academy_lessons l JOIN academy_courses c ON c.id=l.course_id WHERE c.slug=?1 AND c.published=1 AND l.published=1 AND l.access_level='PUBLIC' ORDER BY l.sort_order,l.title").bind(&[d1_str(segs[0])])?.all().await?.results::<PublicLessonView>()?;
                    html_response(200,newsystem_pos_website_ssr::render_course(origin,course,&lessons),"public, max-age=60")
                } else {html_response(404,render_not_found(origin,path),"no-store")}
            } else {html_response(404,render_not_found(origin,path),"no-store")}
        }
        other => {
            let slug = other.trim_start_matches('/');
            match render_static_marketing_page(origin, slug) {
                Some(html) => html_response(200, html, "public, max-age=300"),
                None => html_response(404, render_not_found(origin, path), "no-store"),
            }
        }
    }
}
