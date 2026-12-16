//! Staff portal with one platform session for operations, CMS, and partnerships.

pub fn render_platform_console() -> String {
    include_str!("console/portal.html")
        .replace(
            "<!-- PLATFORM_LOGIN -->",
            include_str!("console/login.html"),
        )
        .replace(
            "<!-- PLATFORM_PANEL -->",
            include_str!("console/platform-panel.html"),
        )
        .replace("<!-- CMS_PANEL -->", include_str!("console/cms-panel.html"))
        .replace(
            "<!-- PARTNERSHIP_PANEL -->",
            include_str!("console/partnership-panel.html"),
        )
        .replace(
            "<!-- HOMEPAGE_EDITOR -->",
            include_str!("console/homepage-editor.html"),
        )
        .replace(
            "<!-- GROWTH_GUIDE -->",
            include_str!("console/growth-guide.html"),
        )
        .replace(
            "<!-- GROWTH_RULE_EDITOR -->",
            include_str!("console/growth-rule-editor.html"),
        )
        .replace(
            "/* PLATFORM_SESSION */",
            include_str!("console/platform-session.js"),
        )
        .replace(
            "/* PLATFORM_PANEL */",
            include_str!("console/platform-panel.js"),
        )
        .replace("/* CMS_PANEL */", include_str!("console/cms-panel.js"))
        .replace(
            "/* PARTNERSHIP_PANEL */",
            include_str!("console/capital.js"),
        )
        .replace(
            "/* HOMEPAGE_EDITOR */",
            include_str!("console/homepage-editor.js"),
        )
        .replace(
            "/* GROWTH_GUIDE */",
            include_str!("console/growth-guide.js"),
        )
        .replace(
            "/* GROWTH_RULE_EDITOR */",
            include_str!("console/growth-rule-editor.js"),
        )
        .replace("/* PORTAL_CSS */", include_str!("console/portal.css"))
        .replace("/* PORTAL */", include_str!("console/portal.js"))
}

use newsystem_pos_platform_intelligence::PlatformRole;
use worker::{Method, Response, Result};

pub const ADMIN_HOST: &str = "admin.newsystem.space";

pub fn legacy_portal_section(path: &str) -> Option<&'static str> {
    if path == "/studio" || path.starts_with("/studio/") {
        Some("/admin#cms")
    } else if matches!(path, "/capital" | "/capital/") {
        Some("/admin#kemitraan")
    } else if path.starts_with("/admin/") {
        Some("/admin")
    } else {
        None
    }
}

pub fn redirect_to_portal(separate_host: bool, path: &str) -> Result<Response> {
    let location = if separate_host {
        format!("https://{ADMIN_HOST}{path}")
    } else {
        path.to_owned()
    };
    let mut response = Response::empty()?.with_status(302);
    response.headers_mut().set("Location", &location)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

pub fn is_admin_host_path(path: &str, method: &Method) -> bool {
    if path.starts_with("/api/v1/platform/")
        || path == "/api/v1/content"
        || path.starts_with("/api/v1/content/")
        || path.starts_with("/api/v1/seo/")
        || path.starts_with("/api/v1/marketing/")
        || (path.starts_with("/api/v1/learning/") && !path.ends_with("/quiz"))
    {
        return true;
    }
    method == &Method::Get
        && (matches!(
            path,
            "/" | "/admin"
                | "/admin/cinematic-preview"
                | "/styles.css"
                | "/site/brand.css"
                | "/site/journey.css"
                | "/site/plus-jakarta-sans-latin.woff2"
                | "/site/fraunces-latin.woff2"
        ) || path.starts_with("/site/journey/")
            || legacy_portal_section(path).is_some())
}

pub fn portal_access(role: PlatformRole) -> serde_json::Value {
    let overview = role.can_view_platform_overview();
    let transactions = role.can_inspect_transactions_with_grant();
    let trends = role.can_view_market_intelligence();
    let score_rules = crate::growth_score::rules::can_manage(role);
    serde_json::json!({
        "platform": overview,
        "clients": crate::platform_api::can_list_clients(role),
        "team": matches!(role, PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin),
        "staff": role == PlatformRole::PlatformOwner,
        "audit": matches!(role, PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin | PlatformRole::SecurityAnalyst),
        "cms": role.is_marketing_role(),
        "kemitraan": crate::partnership::review::can_review(role),
        "overview": overview,
        "transactions": transactions,
        "trends": trends,
        "score_rules": score_rules
    })
}
