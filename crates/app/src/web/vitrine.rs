//! Public website on `manbitna.com` (`/`, `/fr`, `/en`, feature 064).
//!
//! Serves the founder-approved Waha 2 public showcase when no [`SchoolHost`] is present on the
//! request. On a school subdomain (`https://{slug}.manbitna.com/`), `/` keeps feature 014's
//! session-aware redirect to `/choose` or `/sign-in`.

use askama::Template;
use axum::Router;

use crate::Config;
#[cfg(not(feature = "demo"))]
use {
    crate::auth::session_token,
    crate::http::{Problem, Surface},
    crate::school_host::SchoolHost,
    crate::services::Services,
    crate::web::{no_store, render, see_other},
    arabic::DigitSystem,
    axum::extract::State,
    axum::http::StatusCode,
    axum::http::request::Parts,
    axum::response::{IntoResponse, Redirect, Response},
    axum::routing::get,
    i18n::{Lang, Translator},
};

#[cfg(not(feature = "demo"))]
const DEFAULT_ORIGIN: &str = "https://manbitna.com";
#[cfg(not(feature = "demo"))]
const DEFAULT_DEMO_URL: &str = "https://demo.manbitna.com";

pub fn routes() -> Router<Config> {
    let router = Router::new();
    #[cfg(not(feature = "demo"))]
    let router = router
        .route("/", get(root))
        .route("/fr", get(french))
        .route("/en", get(english))
        .route("/fr/", get(|| async { Redirect::permanent("/fr") }))
        .route("/en/", get(|| async { Redirect::permanent("/en") }));
    router
}

#[cfg(not(feature = "demo"))]
async fn root(State(config): State<Config>, parts: Parts) -> Response {
    if parts.extensions.get::<SchoolHost>().is_some() {
        let local_session = session_token(&parts, Surface::Web).is_some();
        return no_store(see_other(if local_session { "/choose" } else { "/sign-in" }));
    }
    match serve_page(config, &parts, Lang::Ar, "") {
        Ok(res) => res,
        Err(problem) => problem.into_response(),
    }
}

#[cfg(not(feature = "demo"))]
async fn french(State(config): State<Config>, parts: Parts) -> Result<Response, Problem> {
    serve_page(config, &parts, Lang::Fr, "/fr")
}

#[cfg(not(feature = "demo"))]
async fn english(State(config): State<Config>, parts: Parts) -> Result<Response, Problem> {
    serve_page(config, &parts, Lang::En, "/en")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PreviewOverlay {
    None,
    TodayFilters,
    FeesFilters,
    ConversationFilters,
}

pub struct DesktopPreviewTab {
    pub id: &'static str,
    pub label: String,
    pub screen: &'static str,
    pub url: &'static str,
    pub caption: String,
    pub overlay: PreviewOverlay,
    pub selected: bool,
}

pub struct PhoneRolePreview {
    pub id: &'static str,
    pub label: String,
    pub ios_screen: &'static str,
    pub ios_tone: &'static str,
    pub ios_caption: String,
    pub android_screen: &'static str,
    pub android_tone: &'static str,
    pub android_caption: String,
    pub selected: bool,
}

pub struct PalettePreview {
    pub id: &'static str,
    pub name: String,
    pub example_url: &'static str,
    pub screen: &'static str,
    pub selected: bool,
}

pub struct CommitmentItem {
    pub num: &'static str,
    pub title: String,
    pub body: String,
}

pub struct FaqItem {
    pub question: String,
    pub answer: String,
}

pub struct OverlayLabels {
    pub all: String,
    pub direct: String,
    pub groups: String,
    pub discussions: String,
    pub search_name: String,
    pub search_today: String,
    pub from: String,
    pub to: String,
    pub fees_filters: [String; 3],
    pub today_filters: [String; 4],
}

#[derive(Template)]
#[template(path = "pages/vitrine.html")]
pub struct VitrinePage {
    pub lang: &'static str,
    pub dir: &'static str,
    pub nonce: String,
    pub canonical_url: String,
    pub alt_ar_url: String,
    pub alt_fr_url: String,
    pub alt_en_url: String,
    pub demo_url: String,
    pub connect_href: &'static str,
    pub privacy_href: &'static str,
    pub meta_title: String,
    pub meta_description: String,
    pub ld_json: String,
    pub brand: String,
    pub skip_label: String,
    pub theme_label: String,
    pub lang_group_label: String,
    pub menu_label: String,
    pub enlarge_label: String,
    pub dismiss_label: String,
    pub nav_day: String,
    pub nav_progress: String,
    pub nav_comms: String,
    pub nav_mobile: String,
    pub nav_start: String,
    pub nav_faq: String,
    pub cta_demo: String,
    pub cta_connect: String,
    pub cta_connect_short: String,
    pub cta_contact: String,
    pub hero_line1: String,
    pub hero_line2: String,
    pub hero_em: String,
    pub hero_lead: String,
    pub hero_note: String,
    pub hero_phone_alt: String,
    pub day_h2: String,
    pub day_lead: String,
    pub day_tabs: Vec<DesktopPreviewTab>,
    pub progress_h2: String,
    pub progress_lead: String,
    pub progress_tabs: Vec<DesktopPreviewTab>,
    pub comms_h2: String,
    pub comms_lead: String,
    pub comms_tabs: Vec<DesktopPreviewTab>,
    pub mobile_h2: String,
    pub mobile_lead: String,
    pub mobile_platforms_label: String,
    pub platform_iphone: String,
    pub platform_android: String,
    pub mobile_roles: Vec<PhoneRolePreview>,
    pub start_h2: String,
    pub start_steps: [String; 3],
    pub start_sheet_alt: String,
    pub start_scan_alt: String,
    pub identity_h2: String,
    pub identity_lead: String,
    pub palettes_label: String,
    pub palettes: Vec<PalettePreview>,
    pub about_h2: String,
    pub about_story: String,
    pub commitments: Vec<CommitmentItem>,
    pub faq_h2: String,
    pub faq_lead: String,
    pub faqs: Vec<FaqItem>,
    pub closing_h2: String,
    pub closing_sub: String,
    pub footer_member_note: String,
    pub footer_tagline: String,
    pub footer_demo: String,
    pub footer_privacy: String,
    pub ov: OverlayLabels,
}

#[cfg(not(feature = "demo"))]
fn serve_page(config: Config, parts: &Parts, lang: Lang, suffix: &str) -> Result<Response, Problem> {
    let tr = Translator::new(lang, DigitSystem::Latn);
    let ar = Translator::new(Lang::Ar, DigitSystem::Latn);
    let origin_base = parts
        .extensions
        .get::<Services>()
        .map_or(DEFAULT_ORIGIN, |s| s.settings.app_origin.base())
        .trim_end_matches('/');
    let demo_url = parts
        .extensions
        .get::<Services>()
        .and_then(|s| s.settings.app_origin.zone())
        .map_or_else(|| DEFAULT_DEMO_URL.to_owned(), |(zone, _)| format!("https://demo.{zone}"));

    let canonical_url = if suffix.is_empty() {
        format!("{origin_base}/")
    } else {
        format!("{origin_base}{suffix}")
    };
    let alt_ar_url = format!("{origin_base}/");
    let alt_fr_url = format!("{origin_base}/fr");
    let alt_en_url = format!("{origin_base}/en");
    let privacy_href = match lang {
        Lang::Ar => "/privacy",
        Lang::Fr => "/privacy?lang=fr",
        Lang::En => "/privacy?lang=en",
    };
    let connect_href = match lang {
        Lang::Ar => "/connect?lang=ar",
        Lang::Fr => "/connect?lang=fr",
        Lang::En => "/connect?lang=en",
    };

    let ld_json = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "SoftwareApplication",
        "name": "Manbitna · منبتنا",
        "url": canonical_url,
        "applicationCategory": "EducationalApplication",
        "operatingSystem": "Web, Android, iOS",
        "inLanguage": ["ar", "fr", "en"],
        "description": tr.t("vitrine-ld-description"),
        "offers": {
            "@type": "Offer",
            "price": "0",
            "priceCurrency": "DZD"
        }
    })
    .to_string()
    .replace('<', "\\u003c");

    let day_tabs = [
        ("home", "vitrine-day-tab-home", "desk-director-home", "https://nour.manbitna.com/director/", "vitrine-day-cap-home", PreviewOverlay::None),
        ("today", "vitrine-day-tab-today", "desk-director-today", "https://nour.manbitna.com/director/office/today", "vitrine-day-cap-today", PreviewOverlay::TodayFilters),
        ("register", "vitrine-day-tab-register", "desk-teacher-register", "https://nour.manbitna.com/teacher/sessions/register", "vitrine-day-cap-register", PreviewOverlay::None),
        ("finance", "vitrine-day-tab-finance", "desk-finance-tuition", "https://nour.manbitna.com/finance/tuition", "vitrine-day-cap-finance", PreviewOverlay::FeesFilters),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, label, screen, url, cap, overlay))| DesktopPreviewTab {
        id,
        label: tr.t(label),
        screen,
        url,
        caption: tr.t(cap),
        overlay,
        selected: i == 0,
    })
    .collect();

    let progress_tabs = [
        ("mem", "vitrine-progress-tab-mem", "desk-guardian-mem-map", "https://nour.manbitna.com/guardian/progress/memorization", "vitrine-progress-cap-mem"),
        ("sum", "vitrine-progress-tab-sum", "desk-guardian-summary", "https://nour.manbitna.com/guardian/progress", "vitrine-progress-cap-sum"),
        ("rep", "vitrine-progress-tab-rep", "desk-guardian-rep-map", "https://nour.manbitna.com/guardian/progress/repetition", "vitrine-progress-cap-rep"),
        ("rec", "vitrine-progress-tab-rec", "desk-teacher-recitation", "https://nour.manbitna.com/teacher/groups/recitation", "vitrine-progress-cap-rec"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, label, screen, url, cap))| DesktopPreviewTab {
        id,
        label: tr.t(label),
        screen,
        url,
        caption: tr.t(cap),
        overlay: PreviewOverlay::None,
        selected: i == 0,
    })
    .collect();

    let comms_tabs = [
        ("group", "vitrine-comms-tab-group", "desk-comms-group", "https://nour.manbitna.com/director/conversations", "vitrine-comms-cap-group", PreviewOverlay::ConversationFilters),
        ("dm", "vitrine-comms-tab-dm", "desk-comms-dm", "https://nour.manbitna.com/director/conversations/direct", "vitrine-comms-cap-dm", PreviewOverlay::ConversationFilters),
        ("disc", "vitrine-comms-tab-disc", "desk-comms-disc", "https://nour.manbitna.com/director/conversations/discussion", "vitrine-comms-cap-disc", PreviewOverlay::ConversationFilters),
        ("pres", "vitrine-comms-tab-pres", "desk-comms-presence", "https://nour.manbitna.com/director/presence", "vitrine-comms-cap-pres", PreviewOverlay::None),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, label, screen, url, cap, overlay))| DesktopPreviewTab {
        id,
        label: tr.t(label),
        screen,
        url,
        caption: tr.t(cap),
        overlay,
        selected: i == 0,
    })
    .collect();

    let mobile_roles = [
        ("director", "vitrine-role-director", "mob-director-home", "school", "vitrine-role-director-ios", "mob-director-search", "school", "vitrine-role-director-android"),
        ("guardian", "vitrine-role-guardian", "mob-guardian-home", "school", "vitrine-role-guardian-ios", "mob-guardian-mem-map", "surface", "vitrine-role-guardian-android"),
        ("teacher", "vitrine-role-teacher", "mob-teacher-register", "school", "vitrine-role-teacher-ios", "mob-teacher-recitation", "sand", "vitrine-role-teacher-android"),
        ("admin", "vitrine-role-admin", "mob-admin-scan", "sand", "vitrine-role-admin-ios", "mob-admin-students", "sand", "vitrine-role-admin-android"),
        ("finance", "vitrine-role-finance", "mob-finance-home", "school", "vitrine-role-finance-ios", "mob-finance-tuition", "sand", "vitrine-role-finance-android"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, label, ios_screen, ios_tone, ios_cap, android_screen, android_tone, android_cap))| PhoneRolePreview {
        id,
        label: tr.t(label),
        ios_screen,
        ios_tone,
        ios_caption: tr.t(ios_cap),
        android_screen,
        android_tone,
        android_caption: tr.t(android_cap),
        selected: i == 0,
    })
    .collect();

    let palettes = [
        ("sidr", "vitrine-pal-sidr", "https://nour.manbitna.com", "pal-sidr"),
        ("nour", "vitrine-pal-nour", "https://manar.manbitna.com", "pal-nour"),
        ("zaytoun", "vitrine-pal-zaytoun", "https://zaytoun.manbitna.com", "pal-zaytoun"),
        ("rumman", "vitrine-pal-rumman", "https://rumman.manbitna.com", "pal-rumman"),
        ("bahr", "vitrine-pal-bahr", "https://bahr.manbitna.com", "pal-bahr"),
        ("layl", "vitrine-pal-layl", "https://layl.manbitna.com", "pal-layl"),
        ("teen", "vitrine-pal-teen", "https://teen.manbitna.com", "pal-teen"),
        ("khuzama", "vitrine-pal-khuzama", "https://khuzama.manbitna.com", "pal-khuzama"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, name_key, example_url, screen))| PalettePreview {
        id,
        name: tr.t(name_key),
        example_url,
        screen,
        selected: i == 0,
    })
    .collect();

    let commitments = [
        ("01", "vitrine-commit-1-h3", "vitrine-commit-1-p"),
        ("02", "vitrine-commit-2-h3", "vitrine-commit-2-p"),
        ("03", "vitrine-commit-3-h3", "vitrine-commit-3-p"),
        ("04", "vitrine-commit-4-h3", "vitrine-commit-4-p"),
    ]
    .into_iter()
    .map(|(num, title, body)| CommitmentItem {
        num,
        title: tr.t(title),
        body: tr.t(body),
    })
    .collect();

    let faqs = [
        ("vitrine-faq-1-q", "vitrine-faq-1-a"),
        ("vitrine-faq-2-q", "vitrine-faq-2-a"),
        ("vitrine-faq-3-q", "vitrine-faq-3-a"),
    ]
    .into_iter()
    .map(|(q, a)| FaqItem {
        question: tr.t(q),
        answer: tr.t(a),
    })
    .collect();

    let ov = OverlayLabels {
        all: ar.t("vitrine-ov-all"),
        direct: ar.t("vitrine-ov-direct"),
        groups: ar.t("vitrine-ov-groups"),
        discussions: ar.t("vitrine-ov-discussions"),
        search_name: ar.t("vitrine-ov-search-name"),
        search_today: ar.t("vitrine-ov-search-today"),
        from: ar.t("vitrine-ov-from"),
        to: ar.t("vitrine-ov-to"),
        fees_filters: [
            ar.t("vitrine-ov-month"),
            ar.t("vitrine-ov-group"),
            ar.t("vitrine-ov-view"),
        ],
        today_filters: [
            ar.t("vitrine-ov-group"),
            ar.t("vitrine-ov-teacher"),
            ar.t("vitrine-ov-room"),
            ar.t("vitrine-ov-status"),
        ],
    };

    let page = VitrinePage {
        lang: lang.code(),
        dir: lang.dir(),
        nonce: (config.nonce)(),
        canonical_url,
        alt_ar_url,
        alt_fr_url,
        alt_en_url,
        demo_url,
        connect_href,
        privacy_href,
        meta_title: tr.t("vitrine-meta-title"),
        meta_description: tr.t("vitrine-meta-description"),
        ld_json,
        brand: tr.t("vitrine-brand"),
        skip_label: tr.t("vitrine-skip"),
        theme_label: tr.t("vitrine-theme-label"),
        lang_group_label: tr.t("vitrine-lang-group"),
        menu_label: tr.t("vitrine-menu"),
        enlarge_label: tr.t("vitrine-enlarge"),
        dismiss_label: tr.t("vitrine-dismiss"),
        nav_day: tr.t("vitrine-nav-day"),
        nav_progress: tr.t("vitrine-nav-progress"),
        nav_comms: tr.t("vitrine-nav-comms"),
        nav_mobile: tr.t("vitrine-nav-mobile"),
        nav_start: tr.t("vitrine-nav-start"),
        nav_faq: tr.t("vitrine-nav-faq"),
        cta_demo: tr.t("vitrine-cta-demo"),
        cta_connect: tr.t("vitrine-cta-connect"),
        cta_connect_short: tr.t("vitrine-cta-connect-short"),
        cta_contact: tr.t("vitrine-cta-contact"),
        hero_line1: tr.t("vitrine-hero-line1"),
        hero_line2: tr.t("vitrine-hero-line2"),
        hero_em: tr.t("vitrine-hero-em"),
        hero_lead: tr.t("vitrine-hero-lead"),
        hero_note: tr.t("vitrine-hero-note"),
        hero_phone_alt: tr.t("vitrine-hero-phone-alt"),
        day_h2: tr.t("vitrine-day-h2"),
        day_lead: tr.t("vitrine-day-lead"),
        day_tabs,
        progress_h2: tr.t("vitrine-progress-h2"),
        progress_lead: tr.t("vitrine-progress-lead"),
        progress_tabs,
        comms_h2: tr.t("vitrine-comms-h2"),
        comms_lead: tr.t("vitrine-comms-lead"),
        comms_tabs,
        mobile_h2: tr.t("vitrine-mobile-h2"),
        mobile_lead: tr.t("vitrine-mobile-lead"),
        mobile_platforms_label: tr.t("vitrine-mobile-platforms-label"),
        platform_iphone: tr.t("vitrine-platform-iphone"),
        platform_android: tr.t("vitrine-platform-android"),
        mobile_roles,
        start_h2: tr.t("vitrine-start-h2"),
        start_steps: [
            tr.t("vitrine-start-step1"),
            tr.t("vitrine-start-step2"),
            tr.t("vitrine-start-step3"),
        ],
        start_sheet_alt: tr.t("vitrine-start-sheet-alt"),
        start_scan_alt: tr.t("vitrine-start-scan-alt"),
        identity_h2: tr.t("vitrine-identity-h2"),
        identity_lead: tr.t("vitrine-identity-lead"),
        palettes_label: tr.t("vitrine-palettes-label"),
        palettes,
        about_h2: tr.t("vitrine-about-h2"),
        about_story: tr.t("vitrine-about-story"),
        commitments,
        faq_h2: tr.t("vitrine-faq-h2"),
        faq_lead: tr.t("vitrine-faq-lead"),
        faqs,
        closing_h2: tr.t("vitrine-closing-h2"),
        closing_sub: tr.t("vitrine-closing-sub"),
        footer_member_note: tr.t("vitrine-footer-member-note"),
        footer_tagline: tr.t("vitrine-footer-tagline"),
        footer_demo: tr.t("vitrine-footer-demo"),
        footer_privacy: tr.t("vitrine-footer-privacy"),
        ov,
    };

    render(StatusCode::OK, &page, &parts.headers)
}
