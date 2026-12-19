//! Public privacy policy (feature 035 US1): no session, three languages, every section.

use app::{Config, router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get(uri: &str, accept: Option<&str>) -> (StatusCode, String) {
    let mut req = Request::builder().uri(uri);
    if let Some(a) = accept {
        req = req.header("accept-language", a);
    }
    let res = router(Config::default()).oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn arabic_by_default_without_a_session() {
    let (status, html) = get("/privacy", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(r#"lang="ar" dir="rtl""#));
    assert!(html.contains("سياسة الخصوصية"));
    assert!(html.contains("privacy@manbitna.com"));
}

#[tokio::test]
async fn language_from_the_address_then_the_browser() {
    let (_, fr) = get("/privacy?lang=fr", None).await;
    assert!(fr.contains(r#"lang="fr" dir="ltr""#) && fr.contains("Politique de confidentialité"));
    let (_, en) = get("/privacy", Some("en-GB,en;q=0.9")).await;
    assert!(en.contains(r#"lang="en" dir="ltr""#) && en.contains("Privacy policy"));
    let (_, unknown) = get("/privacy?lang=xx", None).await;
    assert!(unknown.contains(r#"lang="ar""#));
}

#[tokio::test]
async fn every_language_has_the_thirteen_sections() {
    for lang in ["ar", "fr", "en"] {
        let (_, html) = get(&format!("/privacy?lang={lang}"), None).await;
        assert_eq!(html.matches("<h2").count(), 13, "{lang}");
        assert_eq!(html.matches("<li>").count(), 9, "{lang}");
        assert!(!html.contains("privacy-s"), "{lang}: a key is missing its text");
    }
}
