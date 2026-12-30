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
        assert_eq!(html.matches("<li>").count(), 10, "{lang}");
        assert!(!html.contains("privacy-"), "{lang}: a key is missing its text");
    }
}

#[tokio::test]
async fn version_six_is_current_and_earlier_versions_stay_readable() {
    let (_, current) = get("/privacy?lang=en", None).await;
    assert!(current.contains("Version 6, in effect from 29 December 2026"));
    assert!(current.contains("the last child you opened") && !current.contains("We use no other cookies"));
    let (status, five) = get("/privacy?lang=en&version=5", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(five.contains("Version 5, in effect from 27 December 2026") && five.contains("no longer in effect") && five.contains("We use no other cookies"));
    // 053 FR-019: support may come in unasked, and see and do what a member can.
    assert!(current.contains("without the school asking first") && current.contains("private messages"), "{current}");
    assert!(!current.contains("only to give support the school asked for"));
    assert!(current.contains("a recording of about the last minute"));
    assert!(current.contains(r#"href="/privacy?lang=en&#38;version=4""#), "{current}");
    assert!(current.contains(r#"href="/privacy?lang=en&#38;version=3""#), "{current}");
    assert!(current.contains("your email address") && !current.contains("They contain no personal details"));
    assert!(current.contains("log monitoring") && current.contains(r#"href="/privacy?lang=en&#38;version=1""#), "{current}");

    let (status, four) = get("/privacy?lang=en&version=4", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(four.contains("Version 4, in effect from 26 December 2026") && four.contains("no longer in effect"));
    assert!(four.contains("only to give support the school asked for") && four.contains("a recording of"));

    let (status, three) = get("/privacy?lang=en&version=3", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(three.contains("Version 3, in effect from 25 December 2026") && three.contains("no longer in effect"));
    assert!(three.contains("your email address") && !three.contains("a recording of"));

    let (status, two) = get("/privacy?lang=en&version=2", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(two.contains("Version 2, in effect from 24 December 2026") && two.contains("no longer in effect"));
    assert!(two.contains("They contain no personal details") && !two.contains("your email address"));

    let (status, old) = get("/privacy?lang=en&version=1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(old.contains("Version 1, in effect from 19 December 2026") && old.contains("no longer in effect"));
    assert!(!old.contains("log monitoring") && !old.contains("Technical logs"));
    assert_eq!(old.matches("<li>").count(), 9);
    assert!(old.contains("lang=ar&#38;version=1"), "switching language keeps the version");

    let (status, none) = get("/privacy?lang=fr&version=7", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(none.contains("n’existe pas") && none.contains(r#"href="/privacy?lang=fr""#) && !none.contains("<h2"));
}
