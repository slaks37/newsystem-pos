use crate::cinematic::{
    achievement_gallery, cinematic_template, poster, render_journey, CinematicStory,
};
use crate::{
    escape_html, render_layout_with_head, PageMeta, PublicArticleSummary, PublicCourseSummary,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt::Write, sync::OnceLock};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SiteLink {
    pub(crate) label: String,
    pub(crate) path: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "snake_case")]
enum SectionKind {
    Philosophy,
    Journey,
    Features,
    Solutions,
    Growth,
    Demo,
    Learn,
    Tools,
    Partnership,
    Trust,
    Insights,
}

impl SectionKind {
    fn class(self) -> &'static str {
        match self {
            Self::Philosophy => "philosophy",
            Self::Journey => "journey",
            Self::Features => "features",
            Self::Solutions => "solutions",
            Self::Growth => "growth",
            Self::Demo => "demo",
            Self::Learn => "learn",
            Self::Tools => "tools",
            Self::Partnership => "partnership",
            Self::Trust => "trust",
            Self::Insights => "insights",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Item {
    title: String,
    #[serde(default)]
    body: String,
    link: Option<SiteLink>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Section {
    kind: SectionKind,
    title: String,
    body: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    items: Vec<Item>,
    note: Option<String>,
    action: Option<SiteLink>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Question {
    question: String,
    answer: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HomepageContent {
    seo_title: String,
    seo_description: String,
    headline: [String; 3],
    intro: String,
    primary: SiteLink,
    secondary: SiteLink,
    image_alt: String,
    sections: Vec<Section>,
    faq: Vec<Question>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cinematic: Option<CinematicStory>,
}

pub fn homepage_template() -> &'static HomepageContent {
    static TEMPLATE: OnceLock<HomepageContent> = OnceLock::new();
    TEMPLATE.get_or_init(|| {
        let mut page = parse_homepage_content(include_str!("../content/homepage.json"))
            .expect("Valid homepage seed");
        page.cinematic = Some(cinematic_template().clone());
        page
    })
}

pub fn parse_homepage_content(input: &str) -> Result<HomepageContent, &'static str> {
    if input.len() > 42_000 {
        return Err("Ukuran konten beranda melebihi batas");
    }
    let page: HomepageContent =
        serde_json::from_str(input).map_err(|_| "Format konten beranda tidak valid")?;
    if !valid_text(&page.seo_title, 100)
        || !valid_text(&page.seo_description, 240)
        || !valid_text(&page.intro, 400)
        || !valid_text(&page.image_alt, 180)
        || !page.headline.iter().all(|line| valid_text(line, 48))
        || !page.primary.valid()
        || !page.secondary.valid()
        || page.sections.len() > 11
        || page.faq.len() > 16
    {
        return Err("Periksa judul, deskripsi, tautan, dan jumlah bagian");
    }

    let mut kinds = HashSet::new();
    for section in &page.sections {
        if !kinds.insert(section.kind)
            || !valid_text(&section.title, 110)
            || !valid_text(&section.body, 520)
            || section
                .note
                .as_ref()
                .is_some_and(|note| !valid_text(note, 180))
            || section.action.as_ref().is_some_and(|link| !link.valid())
            || section.items.len() > 8
            || section.items.iter().any(|item| {
                !valid_text(&item.title, 85)
                    || item.body.chars().count() > 300
                    || item.link.as_ref().is_some_and(|link| !link.valid())
            })
        {
            return Err("Tiap bagian harus unik dengan teks dan tautan yang valid");
        }
    }
    if page
        .faq
        .iter()
        .any(|qa| !valid_text(&qa.question, 140) || !valid_text(&qa.answer, 520))
    {
        return Err("Periksa pertanyaan dan jawaban FAQ");
    }
    if let Some(cinematic) = &page.cinematic {
        cinematic.validate()?;
    }
    Ok(page)
}

pub(crate) fn valid_text(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max
}

impl SiteLink {
    pub(crate) fn valid(&self) -> bool {
        valid_text(&self.label, 55)
            && (ALLOWED_LINKS.contains(&self.path.as_str())
                || pages().iter().any(|page| page.path == self.path)
                || crate::planning::paths().any(|path| path == self.path))
    }

    pub(crate) fn render(&self, class: &str) -> String {
        format!(
            r#"<a class="{class}" href="{}">{}</a>"#,
            escape_html(&self.path),
            escape_html(&self.label)
        )
    }
}

const ALLOWED_LINKS: &[&str] = &[
    "/",
    "/app",
    "/app/masuk",
    "/app/growth",
    "/app/partnership",
    "/demo",
    "/demo?sector=retail",
    "/demo?sector=minimarket",
    "/features",
    "/aplikasi-kasir",
    "/kasir-tanpa-internet",
    "/solutions",
    "/solutions/restoran",
    "/solutions/retail",
    "/solutions/minimarket",
    "/solutions/laundry",
    "/solutions/carwash",
    "/solutions/barbershop",
    "/learn",
    "/tools",
    "/tools/kalkulator-hpp",
    "/tools/kalkulator-margin",
    "/tools/kalkulator-restock",
    "/templates",
    "/blog",
    "/news",
    "/api/v1/openapi.json",
    "/developers",
    "/integrations",
    "/security",
    "/privacy",
    "/terms",
    "/status",
    "/help",
];

pub fn render_homepage_with_content(
    origin: &str,
    copy: &HomepageContent,
    articles: &[PublicArticleSummary],
    courses: &[PublicCourseSummary],
) -> String {
    render_homepage_mode(origin, copy, articles, courses, false)
}

pub fn render_homepage_preview(origin: &str, copy: &HomepageContent) -> String {
    render_homepage_mode(origin, copy, &[], &[], true)
}

fn render_homepage_mode(
    origin: &str,
    copy: &HomepageContent,
    articles: &[PublicArticleSummary],
    courses: &[PublicCourseSummary],
    preview: bool,
) -> String {
    let mut sections = String::new();
    for section in copy.sections.iter().filter(|section| !section.hidden) {
        render_section(&mut sections, section, articles, courses);
    }

    let faq = copy.faq.iter().fold(String::new(), |mut out, qa| {
        let _ = write!(
            out,
            "<details><summary>{}</summary><p>{}</p></details>",
            escape_html(&qa.question),
            escape_html(&qa.answer)
        );
        out
    });
    let faq_section = if faq.is_empty() {
        String::new()
    } else {
        format!(
            r#"<section class="site-frame site-faq"><h2>Pertanyaan umum</h2><div>{faq}</div></section>"#
        )
    };
    let schema = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "SoftwareApplication",
        "url":format!("{origin}/"),
        "publisher":{"@type":"Organization","name":"New System POS","url":format!("{origin}/")},
        "name": "New System POS",
        "applicationCategory": "BusinessApplication",
        "operatingSystem": "Web, Progressive Web App",
        "inLanguage": "id-ID",
        "description": copy.seo_description,
        "offers": { "@type": "Offer", "price": "0", "priceCurrency": "IDR" }
    })
    .to_string();
    let resources = if sections.is_empty() {
        String::new()
    } else {
        format!(
            r#"<details class="journey-resources"><summary>Produk, panduan, dan alat bisnis</summary>{sections}</details>"#
        )
    };
    let support = format!(
        r#"{resources}<section class="site-frame site-faq"><h2>Panduan kasir untuk UMKM</h2>
    <p>Mulai dari <a class="site-inline-link" href="/kasir-tanpa-internet">menyiapkan kasir offline</a>, <a class="site-inline-link" href="/features/bundling">membuat paket hemat</a> atau <a class="site-inline-link" href="/tools/kalkulator-hpp">menghitung HPP</a>.</p>
    <p><a class="site-inline-link" href="/learn">Belajar mengelola usaha</a> · <a class="site-inline-link" href="/blog">Baca blog UMKM</a></p></section>{faq_section}"#
    );
    let title = copy.headline.join(" ");
    let template = homepage_template();
    let legacy = (copy.headline != template.headline || copy.intro != template.intro).then_some((
        title.as_str(),
        copy.intro.as_str(),
        copy.image_alt.as_str(),
    ));
    render_journey(
        origin,
        &PageMeta {
            title: &copy.seo_title,
            description: &copy.seo_description,
            canonical_path: "/",
            og_type: "website",
            json_ld: Some(schema),
        },
        copy.cinematic
            .as_ref()
            .unwrap_or_else(|| cinematic_template()),
        &support,
        &copy.primary,
        legacy,
        preview,
    )
}

fn render_section(
    out: &mut String,
    section: &Section,
    articles: &[PublicArticleSummary],
    courses: &[PublicCourseSummary],
) {
    let id = section.kind.class();
    let _ = write!(
        out,
        r#"<section class="site-band site-band-{id}" id="{id}"><div class="site-frame">
<header class="site-band-heading"><h2>{}</h2><p>{}</p></header>"#,
        escape_html(&section.title),
        escape_html(&section.body)
    );
    if !section.items.is_empty() {
        out.push_str(r#"<ul class="site-cards">"#);
        for item in &section.items {
            let _ = write!(out, "<li><h3>{}</h3>", escape_html(&item.title));
            if !item.body.is_empty() {
                let _ = write!(out, "<p>{}</p>", escape_html(&item.body));
            }
            if let Some(link) = &item.link {
                let _ = write!(
                    out,
                    r#"<a class="site-card-link" href="{}" aria-label="{}"><span aria-hidden="true">↗</span></a>"#,
                    escape_html(&link.path),
                    escape_html(&link.label)
                );
            }
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    if section.kind == SectionKind::Learn && !courses.is_empty() {
        out.push_str(r#"<ul class="site-editorial-links">"#);
        for course in courses
            .iter()
            .filter(|course| course.lesson_count > 0)
            .take(3)
        {
            let _ = write!(
                out,
                r#"<li><a href="/learn/{}">{}</a></li>"#,
                escape_html(&course.slug),
                escape_html(&course.title)
            );
        }
        out.push_str("</ul>");
    }
    if section.kind == SectionKind::Insights && !articles.is_empty() {
        out.push_str(r#"<ul class="site-editorial-links">"#);
        for article in articles.iter().take(3) {
            let prefix = if article.content_type == "BUSINESS_NEWS" {
                "/news"
            } else {
                "/blog"
            };
            let _ = write!(
                out,
                r#"<li><a href="{prefix}/{}">{}</a></li>"#,
                escape_html(&article.slug),
                escape_html(&article.title)
            );
        }
        out.push_str("</ul>");
    }
    if let Some(note) = &section.note {
        let _ = write!(out, r#"<p class="site-note">{}</p>"#, escape_html(note));
    }
    if let Some(action) = &section.action {
        out.push_str(&action.render("site-btn site-btn-outline"));
    }
    out.push_str("</div></section>");
}

#[derive(Debug, Deserialize)]
struct InfoPage {
    path: String,
    title: String,
    description: String,
    heading: String,
    intro: String,
    #[serde(default)]
    details: Vec<Item>,
    #[serde(default)]
    links: Vec<SiteLink>,
}

fn pages() -> &'static [InfoPage] {
    static PAGES: OnceLock<Vec<InfoPage>> = OnceLock::new();
    PAGES.get_or_init(|| {
        serde_json::from_str(include_str!("../content/pages.json")).expect("Valid page catalog")
    })
}

pub(crate) fn public_paths() -> impl Iterator<Item = &'static str> {
    pages().iter().map(|page| page.path.as_str())
}

pub(crate) fn render_info_page(origin: &str, slug: &str) -> Option<String> {
    render_info_page_with_sections(origin, slug, "")
}

fn render_info_page_with_sections(origin: &str, slug: &str, sections: &str) -> Option<String> {
    let page = pages()
        .iter()
        .find(|page| page.path.strip_prefix('/') == Some(slug))?;
    let mut body = format!(
        r#"<article class="site-frame site-detail"><nav aria-label="Breadcrumb"><a href="/">Beranda</a> <span aria-hidden="true">/</span> {}</nav><header><h1>{}</h1><p>{}</p></header>"#,
        escape_html(&page.heading),
        escape_html(&page.heading),
        escape_html(&page.intro)
    );
    let art = match slug {
        "solutions/restoran" => Some(("food_beverage", "Miniatur kedai dengan kasir dan teras")),
        "solutions/retail" | "solutions/minimarket" => {
            Some(("retail", "Miniatur toko retail dengan rak dan kasir"))
        }
        "solutions/laundry" => Some((
            "laundry",
            "Miniatur laundry dengan mesin cuci dan meja layanan",
        )),
        "solutions/carwash" => Some((
            "carwash",
            "Miniatur tempat cuci kendaraan dengan dua area layanan",
        )),
        "solutions/barbershop" => Some((
            "salon",
            "Miniatur barbershop dengan kursi pangkas dan area tunggu",
        )),
        "features/pos" => Some(("starter", "Kasir dan struk transaksi di dalam Kopi Mula")),
        "features/inventory" => Some(("builder", "Peralatan dan operasional stok di Kopi Mula")),
        "features/multi-outlet" | "growth" => {
            Some(("expander", "Jaringan Kopi Mula dengan empat outlet"))
        }
        "partnership" | "investment" => Some(("investment", "Ilustrasi pusat kemitraan usaha")),
        _ => None,
    };
    if let Some((image, alt)) = art {
        let _ = write!(
            body,
            r#"<figure class="journey-detail-art">{}</figure>"#,
            poster(image, alt, true)
        );
    }
    if slug == "growth/achievements" {
        body.push_str(&achievement_gallery());
    }
    for item in &page.details {
        let _ = write!(
            body,
            "<section><h2>{}</h2><p>{}</p>",
            escape_html(&item.title),
            escape_html(&item.body)
        );
        if let Some(link) = &item.link {
            body.push_str(&link.render("site-inline-link"));
        }
        body.push_str("</section>");
    }
    body.push_str(sections);
    if !page.links.is_empty() {
        body.push_str(r#"<div class="site-actions">"#);
        for link in &page.links {
            body.push_str(&link.render("site-btn site-btn-outline"));
        }
        body.push_str("</div>");
    }
    body.push_str("</article>");
    Some(render_layout_with_head(
        origin,
        &PageMeta {
            title: &page.title,
            description: &page.description,
            canonical_path: &page.path,
            og_type: "website",
            json_ld: None,
        },
        &body,
        if art.is_some() || slug == "growth/achievements" {
            r#"<link rel="stylesheet" href="/site/journey.css">"#
        } else {
            ""
        },
    ))
}

pub fn render_growth_score_page(
    origin: &str,
    method: Option<&newsystem_pos_shared_types::PublishedScoreMethod>,
    guide: Option<(&str, &str)>,
) -> String {
    let mut sections = String::new();
    if let Some(method) = method {
        let rules = &method.rules;
        let _ = write!(
            sections,
            r#"<section aria-labelledby="method-title"><h2 id="method-title">Metode skor versi {}</h2>
            <p>Skor menggunakan {} hari kalender WIB yang sudah selesai. Nilai keseluruhan ditampilkan saat cakupan bukti mencapai {}%.</p>
            <dl class="grid gap-3 sm:grid-cols-2">"#,
            method.version, rules.window_days, rules.min_coverage_pct
        );
        for criterion in &rules.criteria {
            let (label, description, _) = criterion.dimension.labels();
            let _ = write!(
                sections,
                r#"<div><dt class="text-lg font-semibold">{} · {}%</dt><dd>{}</dd></div>"#,
                escape_html(label),
                criterion.weight_pct,
                escape_html(description)
            );
        }
        sections.push_str("</dl></section>");
    }
    if let Some((title, body)) = guide {
        let _ = write!(sections, "<section><h2>{}</h2>", escape_html(title));
        for paragraph in body.lines().filter(|line| !line.trim().is_empty()) {
            let _ = write!(sections, "<p>{}</p>", escape_html(paragraph));
        }
        sections.push_str("</section>");
    }
    sections.push_str(r#"<div class="site-actions"><a class="site-btn site-btn-primary" href="/app/growth">Lihat skor usahamu</a></div>"#);
    render_info_page_with_sections(origin, "growth/score", &sections)
        .expect("registered Growth Score page")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homepage_template_and_catalog_are_valid() {
        let template = homepage_template();
        assert!(template.primary.valid());
        assert!(template.secondary.valid());
        let mut paths = HashSet::new();
        for page in pages() {
            assert!(paths.insert(&page.path));
            assert!(page.links.iter().all(SiteLink::valid));
            assert!(page
                .details
                .iter()
                .filter_map(|item| item.link.as_ref())
                .all(SiteLink::valid));
        }
    }

    #[test]
    fn home_rejects_unlisted_links_and_escapes_text() {
        let mut copy = homepage_template().clone();
        copy.primary.path = "javascript:invalid".into();
        assert!(parse_homepage_content(&serde_json::to_string(&copy).unwrap()).is_err());

        copy.primary.path = "/app".into();
        copy.headline[0] = "<contoh daring>".into();
        let html = render_homepage_with_content("https://pos.test", &copy, &[], &[]);
        assert!(html.contains("&lt;contoh daring&gt;"));
        assert!(!html.contains("<contoh daring>"));
    }
}
