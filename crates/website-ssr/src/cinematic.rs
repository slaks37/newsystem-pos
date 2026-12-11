use crate::marketing::SiteLink;
use crate::{escape_html, render_layout_with_head, PageMeta};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt::Write, sync::OnceLock};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
enum Scene {
    Beginning,
    Starter,
    Builder,
    Grower,
    Scaler,
    Expander,
    Academy,
    Investment,
    Purpose,
    Future,
}

impl Scene {
    const CORE: [Self; 7] = [
        Self::Beginning,
        Self::Starter,
        Self::Builder,
        Self::Grower,
        Self::Scaler,
        Self::Expander,
        Self::Future,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Beginning => "beginning",
            Self::Starter => "starter",
            Self::Builder => "builder",
            Self::Grower => "grower",
            Self::Scaler => "scaler",
            Self::Expander => "expander",
            Self::Academy => "academy",
            Self::Investment => "investment",
            Self::Purpose => "purpose",
            Self::Future => "future",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Camera {
    #[default]
    Natural,
    Detail,
    Wide,
}

impl Camera {
    fn key(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::Detail => "detail",
            Self::Wide => "wide",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Look {
    #[default]
    Daylight,
    Dusk,
}

impl Look {
    fn key(self) -> &'static str {
        match self {
            Self::Daylight => "daylight",
            Self::Dusk => "dusk",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Transition {
    #[default]
    Soft,
    Steady,
    Hold,
}

impl Transition {
    fn key(self) -> &'static str {
        match self {
            Self::Soft => "soft",
            Self::Steady => "steady",
            Self::Hold => "hold",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Focus {
    #[default]
    World,
    Equipment,
    Milestone,
}

impl Focus {
    fn key(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::Equipment => "equipment",
            Self::Milestone => "milestone",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Award {
    FirstSale,
    ThirtyDays,
    ProfitMaster,
    CustomerChampion,
    TeamBuilder,
    HundredMillion,
    SecondStore,
    MultiOutlet,
    ExpansionReady,
    InvestmentReady,
}

impl Award {
    fn captions(self) -> (&'static str, &'static str) {
        match self {
            Self::FirstSale => ("FIRST", "First Sale"),
            Self::ThirtyDays => ("30 HARI", "30 Days Strong"),
            Self::ProfitMaster => ("LABA", "Profit Master"),
            Self::CustomerChampion => ("RETENSI", "Customer Champion"),
            Self::TeamBuilder => ("TIM", "Team Builder"),
            Self::HundredMillion => ("100 JT", "100 Million Club"),
            Self::SecondStore => ("CABANG", "Second Store"),
            Self::MultiOutlet => ("4 TOKO", "Multi-Outlet"),
            Self::ExpansionReady => ("EKSPANSI", "Expansion Ready"),
            Self::InvestmentReady => ("SIAP", "Investment Ready"),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Metric {
    label: String,
    value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Chapter {
    scene: Scene,
    nav: String,
    eyebrow: String,
    title: String,
    subtitle: Option<String>,
    copy: String,
    primary: Option<SiteLink>,
    secondary: Option<SiteLink>,
    note: Option<String>,
    alt: String,
    poster: Scene,
    #[serde(default)]
    metrics: Vec<Metric>,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    camera: Camera,
    #[serde(default)]
    look: Look,
    #[serde(default)]
    transition: Transition,
    #[serde(default)]
    focus: Focus,
    achievement: Option<Award>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CinematicStory {
    chapters: Vec<Chapter>,
}

impl CinematicStory {
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        let mut seen = HashSet::new();
        let core: Vec<_> = self
            .chapters
            .iter()
            .map(|chapter| chapter.scene)
            .filter(|scene| Scene::CORE.contains(scene))
            .collect();
        if self.chapters.len() != 10
            || core != Scene::CORE
            || self
                .chapters
                .first()
                .is_none_or(|c| c.scene != Scene::Beginning || c.hidden)
            || self
                .chapters
                .last()
                .is_none_or(|c| c.scene != Scene::Future || c.hidden)
            || self.chapters[..6]
                .iter()
                .any(|c| !Scene::CORE.contains(&c.scene))
        {
            return Err(
                "Urutkan bab inti dari pembuka hingga ekspansi. Tampilkan pembuka dan penutup.",
            );
        }
        for c in &self.chapters {
            let required_ok = [
                (&c.nav, 36),
                (&c.eyebrow, 60),
                (&c.title, 116),
                (&c.copy, 270),
                (&c.alt, 170),
            ]
            .iter()
            .all(|(text, limit)| super::marketing::valid_text(text, *limit));
            let extra_ok = [&c.subtitle, &c.note].iter().all(|field| {
                field
                    .as_ref()
                    .is_none_or(|text| super::marketing::valid_text(text, 230))
            });
            let links_ok = [&c.primary, &c.secondary]
                .iter()
                .all(|field| field.as_ref().is_none_or(|link| self.approved_link(link)));
            if !seen.insert(c.scene)
                || !required_ok
                || !extra_ok
                || !links_ok
                || c.metrics.len() > 3
                || c.metrics.iter().any(|m| {
                    !super::marketing::valid_text(&m.label, 48)
                        || !super::marketing::valid_text(&m.value, 44)
                })
            {
                return Err(
                    "Periksa bab unik, teks, tautan, dan maksimum tiga angka ilustratif per bab.",
                );
            }
        }
        Ok(())
    }

    fn approved_link(&self, link: &SiteLink) -> bool {
        link.valid()
            || (super::marketing::valid_text(&link.label, 55)
                && (link.path == "#simulator"
                    || self
                        .chapters
                        .iter()
                        .any(|c| !c.hidden && link.path == format!("#bab-{}", c.scene.key()))))
    }
}

pub(crate) fn cinematic_template() -> &'static CinematicStory {
    static STORY: OnceLock<CinematicStory> = OnceLock::new();
    STORY.get_or_init(|| {
        let story: CinematicStory = serde_json::from_str(include_str!("../content/cinematic.json"))
            .expect("Valid cinematic chapter payload");
        story.validate().expect("Valid cinematic seed");
        story
    })
}

pub(crate) fn poster(key: &str, alt: &str, eager: bool) -> String {
    let priority = if eager {
        r#"fetchpriority="high""#
    } else {
        r#"loading="lazy""#
    };
    format!(
        r#"<picture class="chapter-poster">
          <source media="(max-width: 700px)" width="600" height="630" srcset="/site/journey/{key}-portrait.webp">
          <img src="/site/journey/{key}-wide.webp" width="1080" height="810" {priority} decoding="async" alt="{}">
        </picture>"#,
        escape_html(alt)
    )
}

fn chapter_html(
    out: &mut String,
    chapter: &Chapter,
    ordinal: usize,
    primary_default: &SiteLink,
    hero_override: Option<&str>,
    intro_override: Option<&str>,
    hero_alt: Option<&str>,
) {
    let key = chapter.scene.key();
    let hero = chapter.scene == Scene::Beginning;
    let tag = if hero { "h1" } else { "h2" };
    let badge = chapter.achievement.map(Award::captions);
    let focus = chapter.focus.key();
    let theme = chapter.look.key();
    let camera = chapter.camera.key();
    let transition = chapter.transition.key();
    let label = escape_html(&chapter.nav);
    let title = escape_html(hero_override.unwrap_or(&chapter.title));
    let copy = escape_html(intro_override.unwrap_or(&chapter.copy));
    let extra = chapter
        .subtitle
        .as_ref()
        .map(|text| format!(r#"<p class="chapter-subtitle">{}</p>"#, escape_html(text)))
        .unwrap_or_default();
    let actions = [
        if hero {
            chapter.primary.as_ref().or(Some(primary_default))
        } else {
            chapter.primary.as_ref()
        },
        chapter.secondary.as_ref(),
    ];
    let metrics = if chapter.metrics.is_empty() {
        String::new()
    } else {
        let mut result =
            String::from(r#"<div class="chapter-metrics"><p>Contoh data ilustratif</p><dl>"#);
        for m in &chapter.metrics {
            let _ = write!(
                result,
                "<div><dt>{}</dt><dd>{}</dd></div>",
                escape_html(&m.label),
                escape_html(&m.value)
            );
        }
        result.push_str("</dl></div>");
        result
    };
    let award = badge.map(|(_,label)|format!(r#"<p class="chapter-award"><i aria-hidden="true"></i><b>{label}</b><span>Contoh pencapaian</span></p>"#))
        .unwrap_or_default();
    let note = chapter
        .note
        .as_ref()
        .map(|text| format!(r#"<p class="chapter-note">{}</p>"#, escape_html(text)))
        .unwrap_or_default();
    let primary = actions[0]
        .map(|a| a.render("site-btn site-btn-primary"))
        .unwrap_or_default();
    let secondary = actions[1]
        .map(|a| a.render("site-btn site-btn-outline"))
        .unwrap_or_default();
    let image = poster(chapter.poster.key(), hero_alt.unwrap_or(&chapter.alt), hero);

    let _ = write!(
        out,
        r#"<article id="bab-{key}" aria-labelledby="title-{key}" class="journey-chapter chapter-{key}"
        data-chapter="{key}" data-name="{label}" data-number="{ordinal:02}" data-camera="{camera}"
        data-look="{theme}" data-focus="{focus}" data-transition="{transition}" data-badge="{badge_code}">
      <div class="chapter-copy">
        <p class="chapter-eyebrow"><span aria-hidden="true"></span>{eyebrow}</p>
        <{tag} id="title-{key}">{title}</{tag}>
        {extra}<p class="chapter-body">{copy}</p>{metrics}{award}
        <div class="chapter-actions">{primary}{secondary}</div>{note}
      </div>
      <figure class="chapter-art">{image}</figure>
    </article>"#,
        eyebrow = escape_html(&chapter.eyebrow),
        badge_code = badge.map(|(code, _)| code).unwrap_or_default()
    );
}

pub(crate) fn render_journey(
    origin: &str,
    meta: &PageMeta<'_>,
    story: &CinematicStory,
    support: &str,
    primary: &SiteLink,
    legacy_hero: Option<(&str, &str, &str)>,
    preview: bool,
) -> String {
    let default_opening = &cinematic_template().chapters[0];
    let mut nav = String::new();
    let mut chapters = String::new();
    let visible: Vec<_> = story.chapters.iter().filter(|c| !c.hidden).collect();
    for (i, c) in visible.iter().enumerate() {
        let current = if i == 0 {
            r#" aria-current="location""#
        } else {
            ""
        };
        let _ = write!(
            nav,
            r##"<a href="#bab-{}" data-chapter-link="{}"{current}><span aria-hidden="true">{:02}</span><span>{}</span></a>"##,
            c.scene.key(),
            c.scene.key(),
            i + 1,
            escape_html(&c.nav)
        );
        let (legacy_title, legacy_intro, legacy_alt) =
            if i == 0 && c.title == default_opening.title && c.copy == default_opening.copy {
                legacy_hero.map_or((None, None, None), |(t, c, a)| (Some(t), Some(c), Some(a)))
            } else {
                (None, None, None)
            };
        chapter_html(
            &mut chapters,
            c,
            i + 1,
            primary,
            legacy_title,
            legacy_intro,
            legacy_alt,
        );
    }
    let sim = simulator();
    let body = format!(
        r#"<div class="cinematic-page" data-cinematic data-journey-preview="{preview}">
      <div class="journey-navigation">
        <div class="journey-navigation-inner">
          <nav class="journey-links" aria-label="Bab perjalanan">{nav}</nav>
          <button type="button" class="journey-motion" data-motion-switch aria-pressed="false" hidden>Kurangi Animasi</button>
        </div>
        <div class="journey-progress" aria-hidden="true"><span data-journey-progress></span></div>
      </div>
      <div class="journey-shell">
        <div class="world-rail" aria-hidden="true">
          <div class="world-stage">
            <canvas class="world-canvas"></canvas>
            <div class="world-hud"><span data-world-chapter>01</span><span data-world-title>Awal perjalanan</span><span class="world-hud-rule"></span><span data-world-value></span><span>Ilustrasi</span></div>
          </div>
        </div>
        <div class="journey-chapters">{chapters}</div>
      </div>
      {sim}{support}
    </div>"#
    );
    let image_origin = escape_html(origin.trim_end_matches('/'));
    let first = visible
        .first()
        .map_or("beginning", |chapter| chapter.poster.key());
    let robots = if preview {
        r#"<meta name="robots" content="noindex, nofollow">"#
    } else {
        ""
    };
    let head = format!(
        r#"{robots}
      <meta property="og:image" content="{image_origin}/site/journey/{first}-wide.webp">
      <meta name="twitter:image" content="{image_origin}/site/journey/{first}-wide.webp">
      <link rel="stylesheet" href="/site/journey.css">
      <script type="module" src="/site/journey/journey.js"></script>"#
    );
    render_layout_with_head(origin.trim_end_matches('/'), meta, &body, &head)
}

fn simulator() -> &'static str {
    r#"<section class="journey-simulator" id="simulator" aria-labelledby="simulator-title">
      <header class="simulator-heading">
        <p class="chapter-eyebrow"><span aria-hidden="true"></span>Build Your Future</p>
        <h2 id="simulator-title">Bayangkan masa depan bisnismu.</h2>
        <p>Tentukan titik awal dan tujuan. Angka dalam simulasi berasal dari rencanamu.</p>
      </header>
      <div class="simulator-layout">
        <form class="simulator-form" id="journey-simulator-form" aria-label="Simulasi perjalanan bisnis">
          <label>Jenis usaha<select disabled name="sector">
            <option value="food_beverage">Restoran &amp; Kafe</option>
            <option value="retail">Retail Umum</option>
            <option value="minimarket">Minimarket</option>
            <option value="laundry">Laundry</option>
            <option value="carwash">Carwash &amp; Detailing</option>
            <option value="salon">Barbershop &amp; Salon</option>
          </select></label>
          <div class="simulator-fields">
            <label>Omzet sekarang (Rp/bulan)<input disabled type="number" name="revenue" min="0" max="1000000000000" step="1" value="50000000" inputmode="numeric" required></label>
            <label>Target omzet (Rp/bulan)<input disabled type="number" name="targetRevenue" min="1" max="1000000000000" step="1" value="100000000" inputmode="numeric" required></label>
            <label>Outlet sekarang<input disabled type="number" name="outlets" min="1" max="20" step="1" value="1" inputmode="numeric" required></label>
            <label>Target outlet<input disabled type="number" name="targetOutlets" min="1" max="20" step="1" value="2" inputmode="numeric" required></label>
          </div>
          <label>Tujuan utama<select disabled name="objective">
            <option value="revenue">Meningkatkan omzet</option>
            <option value="profit">Meningkatkan keuntungan</option>
            <option value="operations">Merapikan operasional</option>
            <option value="team">Membangun tim</option>
            <option value="expansion">Membuka cabang baru</option>
            <option value="partnership">Mempersiapkan peluang kemitraan</option>
          </select></label>
          <p id="simulator-message" role="status"></p>
          <button type="submit" class="site-btn site-btn-primary" data-plan-submit hidden>Mulai bangun perjalanan bisnismu</button>
          <a class="site-btn site-btn-primary" href="/app" data-plan-fallback>Mulai gunakan POS gratis</a>
        </form>
        <div class="simulator-preview">
          <div class="simulator-visual" aria-hidden="true">
            <img src="/site/journey/food_beverage-wide.webp" width="1080" height="810" loading="lazy" alt="" data-simulator-poster>
            <span data-simulator-branches hidden></span>
          </div>
          <section class="simulator-result" aria-labelledby="simulator-result-title">
            <h3 id="simulator-result-title">Skenario usaha</h3>
            <dl>
              <div><dt>Omzet sekarang</dt><dd data-result="revenue">Rp50.000.000</dd></div>
              <div><dt>Target omzet</dt><dd data-result="targetRevenue">Rp100.000.000</dd></div>
              <div><dt>Perubahan yang dituju</dt><dd data-result="growth">+100%</dd></div>
              <div><dt>Outlet</dt><dd data-result="outlets">1 → 2</dd></div>
            </dl>
            <p data-result="milestone">Pencapaian yang dituju · 100 Million Club</p>
            <p data-result="next">Catat omzet bulanan dan tentukan target penjualan harian.</p>
            <p><a href="/tools/kalkulator-target-harian" data-result="learn">Kalkulator target harian</a></p>
            <p class="simulator-caption">Skenario perencanaan. Hasil usaha bergantung pada kondisi dan keputusan pemilik.</p>
          </section>
        </div>
      </div>
      <noscript><p>Untuk menghitung rencanamu, buka <a href="/tools">daftar alat gratis</a>.</p></noscript>
    </section>"#
}

pub(crate) fn achievement_gallery() -> String {
    let awards = [
        ("first-sale", Award::FirstSale),
        ("thirty-days", Award::ThirtyDays),
        ("profit-master", Award::ProfitMaster),
        ("customer-champion", Award::CustomerChampion),
        ("team-builder", Award::TeamBuilder),
        ("hundred-million", Award::HundredMillion),
        ("second-store", Award::SecondStore),
        ("multi-outlet", Award::MultiOutlet),
        ("expansion-ready", Award::ExpansionReady),
        ("investment-ready", Award::InvestmentReady),
    ];
    let mut html = String::from(
        r#"<section aria-labelledby="example-awards">
      <h2 id="example-awards">Pencapaian dalam perjalanan bisnis</h2>
      <p>Ilustrasi pencapaian. Buka Naik Kelas untuk melihat pencapaian yang sudah diverifikasi dari aktivitas usahamu.</p>
      <ul class="journey-badge-gallery">"#,
    );
    for (slug, award) in awards {
        let _ = write!(
            html,
            r#"<li><img src="/site/journey/badge-{slug}-square.webp" width="360" height="360" loading="lazy" alt=""><strong>{}</strong></li>"#,
            award.captions().1
        );
    }
    html.push_str("</ul></section>");
    html
}
