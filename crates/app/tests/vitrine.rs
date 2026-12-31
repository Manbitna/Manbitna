//! Public website on `manbitna.com` (`/`, `/fr`, `/en`, feature 064).

#![cfg(not(feature = "demo"))]

use std::path::Path;

use app::school_host::WebOrigin;
use app::{Config, router_for_origin};
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get(host: &str, uri: &str) -> (StatusCode, HeaderMap, String) {
    let origin = WebOrigin::production("https://manbitna.com", true).unwrap();
    let app = router_for_origin(Config::default(), &origin);
    let req = Request::builder()
        .uri(uri)
        .header("host", host)
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn localized_public_routes_render_waha_2_with_seo_and_csp_clean_markup() {
    let cases = [
        ("/", "ar", "rtl", "https://manbitna.com/", "حفظ القرآن.", "جرّب منبتنا", "الدخول إلى مدرستي", "مدرستي", "/connect?lang=ar", "/privacy"),
        ("/fr", "fr", "ltr", "https://manbitna.com/fr", "mémorisation du Coran.", "Essayer Manbitna", "Accéder à mon école", "Mon école", "/connect?lang=fr", "/privacy?lang=fr"),
        ("/en", "en", "ltr", "https://manbitna.com/en", "Qur’an memorisation.", "Try Manbitna", "Sign in to school", "My school", "/connect?lang=en", "/privacy?lang=en"),
    ];

    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    for (path, lang, dir, canonical, hero_em, cta_demo, cta_connect, cta_connect_short, connect_href, privacy_href) in cases {
        let (status, headers, html) = get("manbitna.com", path).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(!html.contains(r#"name="robots" content="noindex""#), "{path}: must be indexable");
        assert!(html.contains(&format!(r#"<html lang="{lang}" dir="{dir}">"#)), "{path}");
        assert!(html.contains(&format!(r#"<link rel="canonical" href="{canonical}">"#)), "{path}");
        assert!(html.contains(r#"<link rel="alternate" hreflang="ar" href="https://manbitna.com/">"#), "{path}");
        assert!(html.contains(r#"<link rel="alternate" hreflang="fr" href="https://manbitna.com/fr">"#), "{path}");
        assert!(html.contains(r#"<link rel="alternate" hreflang="en" href="https://manbitna.com/en">"#), "{path}");
        assert!(html.contains(r#"<link rel="alternate" hreflang="x-default" href="https://manbitna.com/">"#), "{path}");
        assert!(html.contains(&format!("<em>{hero_em}</em>")), "{path}");
        assert!(html.contains(cta_demo), "{path}");
        assert!(html.contains(cta_connect), "{path}");
        assert!(html.contains(cta_connect_short), "{path}");
        assert!(!html.contains("v-header-cta"), "{path}: repeated demo CTA removed from header");
        assert!(html.contains(&format!(r#"class="v-btn v-btn--secondary v-header-connect" href="{connect_href}""#)), "{path}: desktop header connect");
        assert!(html.contains(&format!(r#"class="v-btn v-btn--secondary v-header-connect-short" href="{connect_href}""#)), "{path}: mobile header connect");
        assert!(html.contains(&format!(r#"class="v-nav-connect" href="{connect_href}""#)), "{path}: drawer connect");
        assert!(html.contains(&format!(r#"class="v-footer-connect" href="{connect_href}""#)), "{path}: footer connect");
        assert!(html.contains(r#"href="https://demo.manbitna.com""#), "{path}");
        assert!(html.contains(r#"href="mailto:contact@manbitna.com"#), "{path}");
        assert!(html.contains(&format!(r#"href="{privacy_href}""#)), "{path}");

        // CSP nonce matches inline JSON-LD script, with zero inline styles, event handlers or Google Fonts.
        let csp = headers["content-security-policy"].to_str().unwrap();
        let nonce = csp
            .split("'nonce-")
            .nth(1)
            .and_then(|s| s.split('\'').next())
            .expect("CSP nonce");
        let ld_marker = format!(r#"<script type="application/ld+json" nonce="{nonce}">"#);
        let ld_body = html
            .split_once(&ld_marker)
            .and_then(|(_, rest)| rest.split_once("</script>"))
            .map(|(json, _)| json)
            .expect("JSON-LD block with per-request nonce");
        let ld: serde_json::Value = serde_json::from_str(ld_body).expect("valid JSON-LD");
        assert_eq!(ld["@type"], "SoftwareApplication");
        assert_eq!(ld["offers"]["price"], "0");
        assert_eq!(ld["offers"]["priceCurrency"], "DZD");

        assert!(!html.contains("<style"), "{path}: no inline <style>");
        assert!(!html.contains(" style="), "{path}: no inline style= attribute under CSP");
        assert!(!html.contains(" onclick="), "{path}: no inline event attribute");
        assert!(!html.contains("fonts.googleapis.com"), "{path}: no external Google Fonts");
        assert!(
            !html
                .replace("vitrine-canvas", "")
                .replace("vitrine-art.css", "")
                .contains("vitrine-"),
            "{path}: no unresolved Fluent key"
        );

        // Mockup review chrome and comparison panes are excluded from production.
        for excluded in ["?view=original", "?view=compare", "Waha review", "id=\"panes\"", "PROMPT.md", "open-demo-modal", "demo-strip"] {
            assert!(!html.contains(excluded), "{path}: excluded mockup artifact {excluded} present");
        }

        // Approved Waha 2 workflow sections, single-row preview overlays, paper onboarding, 8 palettes & 3 collapsed FAQs.
        assert!(html.contains(r#"class="preview-layout today""#), "{path}: Today single-row filter overlay");
        assert!(html.contains(r#"class="preview-layout fees""#), "{path}: Fees single-row filter overlay");
        assert_eq!(html.matches(r#"class="conversation-filters""#).count(), 3, "{path}: 3 conversation filter overlays");
        assert!(html.contains("<span>الكل</span><span>الخاصة</span><span>المجموعات</span><span>النقاشات</span>"), "{path}");
        assert!(html.contains(r#"src="/vitrine/sheet.png""#) && html.contains(r#"src="/vitrine/scan.png""#), "{path}");
        assert_eq!(html.matches("data-palette-btn=").count(), 8, "{path}: all 8 curated palettes");
        assert_eq!(html.matches("data-role=").count(), 5, "{path}: all 5 phone roles");
        assert_eq!(html.matches("data-platform=").count(), 2, "{path}: iPhone and Android platform switches");
        assert_eq!(html.matches(r#"class="v-faq-item""#).count(), 3, "{path}: 3 Waha 2 FAQ items");
        assert!(!html.contains(r#"class="v-faq-item" open"#), "{path}: FAQs start collapsed");
        assert!(html.contains(r#"<dialog id="zoom">"#), "{path}: zoom modal");

        // Every referenced /vitrine/ image exists on disk under static/.
        for part in html.split(r#"src="/vitrine/"#).skip(1) {
            let rel = part.split('"').next().unwrap();
            let file = repo_root.join("static/vitrine").join(rel);
            assert!(file.is_file(), "{path}: missing static asset {}", file.display());
        }
    }
}

#[tokio::test]
async fn trailing_slashes_redirect_and_school_subdomains_do_not_serve_public_marketing_routes() {
    for (from, to) in [("/fr/", "/fr"), ("/en/", "/en")] {
        let (status, headers, _) = get("manbitna.com", from).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(headers["location"], to);
    }

    for path in ["/fr", "/en"] {
        let (status, _, _) = get("sidr.manbitna.com", path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "school subdomain must reject {path}");
    }

    // Without a DB handle, school-host `/` fails closed in school_host::route rather than falling back to the public site.
    let (school_root, _, body) = get("sidr.manbitna.com", "/").await;
    assert_eq!(school_root, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!body.contains("vitrine-canvas"));
}
