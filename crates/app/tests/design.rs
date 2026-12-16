//! `/design` routes (feature 009 T027, T028): status codes, root attributes and switches.

use app::{Config, router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn on() -> Config {
    Config {
        design_reference: true,
        ..Config::default()
    }
}

async fn get(config: Config, uri: &str) -> (StatusCode, String) {
    let res = router(config)
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

const PAGES: [&str; 5] = [
    "/design",
    "/design/colours",
    "/design/type",
    "/design/space",
    "/design/icons",
];

#[tokio::test]
async fn every_page_is_arabic_rtl_and_follows_the_defaults() {
    for page in PAGES {
        let (status, html) = get(on(), page).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(
            html.contains(r#"lang="ar" dir="rtl""#),
            "{page}: lang and dir"
        );
        assert!(
            html.contains(r#"data-style="waha""#),
            "{page}: default style"
        );
        assert!(
            !html.contains("data-palette="),
            "{page}: no palette outside a school"
        );
        assert!(
            !html.contains("data-theme="),
            "{page}: theme follows the device"
        );
    }
}

#[tokio::test]
async fn switches_set_the_root_attributes() {
    for page in PAGES {
        let (status, html) = get(
            on(),
            &format!("{page}?palette=sidr&style=waha&theme=dark"),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(
            html.contains(r#"data-palette="sidr" data-style="waha" data-theme="dark""#),
            "{page}: root attributes"
        );
    }
    let (_, light) = get(on(), "/design/colours?theme=light").await;
    assert!(light.contains(r#"data-theme="light""#));
}

#[tokio::test]
async fn empty_switch_values_mean_absent() {
    let (status, html) = get(on(), "/design/type?palette=&theme=").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!html.contains("data-palette=") && !html.contains("data-theme="));
}

#[tokio::test]
async fn every_catalog_palette_is_accepted() {
    for p in design::PALETTES.iter() {
        let (status, html) = get(on(), &format!("/design/colours?palette={}", p.id)).await;
        assert_eq!(status, StatusCode::OK, "{}", p.id);
        assert!(html.contains(&format!(r#"data-palette="{}""#, p.id)));
    }
}

#[tokio::test]
async fn invalid_switches_answer_400() {
    for bad in [
        "palette=nope",
        "palette=ink",
        "style=comic",
        "style=daftar",
        "theme=sepia",
    ] {
        for page in PAGES {
            let (status, _) = get(on(), &format!("{page}?{bad}")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{page}?{bad}");
        }
    }
}

#[tokio::test]
async fn design_is_not_served_when_the_config_disables_it() {
    for page in PAGES {
        let (status, _) = get(Config::default(), page).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{page}");
    }
}

#[tokio::test]
async fn layout_links_assets_and_inlines_the_sprite_once() {
    let (_, html) = get(on(), "/design/icons").await;
    assert_eq!(html.matches("rel=\"manifest\"").count(), 1);
    assert!(!html.contains("/school.webmanifest") && !html.contains("/js/install.js"));
    for needle in [
        r#"href="/css/tokens.css""#,
        r#"href="/css/base.css""#,
        r#"href="/manifest.webmanifest""#,
        r#"rel="icon" href="/favicon.svg""#,
        r#"rel="apple-touch-icon" href="/apple-touch-icon.png""#,
        // The @font-face rules live in tokens.css; the UI face is preloaded (012 research R2).
        r#"rel="preload" href="/fonts/plex-arabic-400.woff2""#,
        r#"type="speculationrules""#,
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
    assert_eq!(
        html.matches(r#"<symbol id="i-check""#).count(),
        1,
        "sprite inlined once"
    );
    assert!(
        html.contains(r##"data-mirror="true"><use href="#i-arrow-left""##),
        "mirrored icon flagged"
    );
}

#[tokio::test]
async fn nonce_is_per_request_and_carried_by_the_inline_script() {
    let (_, a) = get(on(), "/design").await;
    let (_, b) = get(on(), "/design").await;
    let nonce = |html: &str| {
        let i = html.find("nonce=\"").unwrap() + 7;
        html[i..i + html[i..].find('"').unwrap()].to_string()
    };
    let (na, nb) = (nonce(&a), nonce(&b));
    assert_ne!(na, nb);
    assert_eq!(a.matches(&format!("nonce=\"{na}\"")).count(), 1);
}

#[tokio::test]
async fn colours_page_shows_computed_contrast_and_status_words() {
    let (_, html) = get(on(), "/design/colours").await;
    assert!(html.contains("حاضر") && html.contains("غائب") && html.contains("لم يُسجَّل"));
    for p in design::PALETTES.iter() {
        assert!(html.contains(p.name_ar), "{}", p.id);
    }
    // sidr light: white on its main, computed by the same function as the catalog check.
    let sidr = design::PALETTES.iter().find(|p| p.id == "sidr").unwrap();
    let r = design::contrast_ratio(sidr.light.on_main, sidr.light.main).unwrap();
    assert!(html.contains(&format!("{r:.1}:1")));
}

#[tokio::test]
async fn type_page_has_marked_arabic_and_both_digit_systems() {
    let (_, html) = get(on(), "/design/type").await;
    assert!(html.contains('\u{064E}'), "fatha present");
    assert!(html.contains("٠١٢٣٤٥٦٧٨٩") || html.contains("٠ ١ ٢ ٣"));
    assert!(html.contains("0 1 2 3 4 5 6 7 8 9"));
}
