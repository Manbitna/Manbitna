//! Android App Links verification (feature 001 T049; contracts/web-routes.md `/.well-known/assetlinks.json`).
//!
//! Serves the Digital Asset Links JSON for the app's verified invitation and inbox paths
//! (001 T049 and 005 T030).
//! SHA-256 signing-certificate fingerprints come from `ANDROID_APP_CERT_SHA256` (comma-separated
//! colon-hex strings). When unset, returns `[]` so no placeholder fingerprint is ever published.

use axum::extract::Extension;
use axum::http::StatusCode;
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{Value, json};

use crate::Config;

pub const ANDROID_PACKAGE: &str = "com.manbitna.app";

/// Configured SHA-256 certificate fingerprints for Android App Links verification.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssetLinks {
    pub sha256_cert_fingerprints: Vec<String>,
}

impl AssetLinks {
    /// Parses a comma-separated list of SHA-256 colon-hex fingerprints, ignoring blank entries.
    pub fn from_csv(raw: &str) -> Self {
        let mut fingerprints = Vec::new();
        for part in raw.split(',') {
            let trimmed = part.trim().to_ascii_uppercase();
            if !trimmed.is_empty() && !fingerprints.contains(&trimmed) {
                fingerprints.push(trimmed);
            }
        }
        AssetLinks { sha256_cert_fingerprints: fingerprints }
    }
}

pub fn routes() -> Router<Config> {
    Router::new().route("/.well-known/assetlinks.json", get(assetlinks))
}

/// Digital Asset Links JSON for `com.manbitna.app`. Empty array when no fingerprint is configured.
pub fn assetlinks_json(fingerprints: &[String]) -> Value {
    if fingerprints.is_empty() {
        return json!([]);
    }
    json!([{
        "relation": ["delegate_permission/common.handle_all_urls"],
        "target": {
            "namespace": "android_app",
            "package_name": ANDROID_PACKAGE,
            "sha256_cert_fingerprints": fingerprints,
        }
    }])
}

async fn assetlinks(links: Option<Extension<AssetLinks>>) -> Response {
    let fingerprints = links.map(|Extension(l)| l.sha256_cert_fingerprints).unwrap_or_default();
    let mut response = (StatusCode::OK, assetlinks_json(&fingerprints).to_string()).into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[test]
    fn from_csv_normalises_and_deduplicates() {
        let links = AssetLinks::from_csv(" aa:bb , , AA:BB, cc:dd ");
        assert_eq!(links.sha256_cert_fingerprints, vec!["AA:BB", "CC:DD"]);
        assert!(AssetLinks::from_csv(" , ").sha256_cert_fingerprints.is_empty());
    }

    #[test]
    fn empty_fingerprints_produce_empty_array() {
        assert_eq!(assetlinks_json(&[]), json!([]));
    }

    #[tokio::test]
    async fn route_serves_digital_asset_links_json() {
        let fp = "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99";
        let app = crate::router(Config::default()).layer(Extension(AssetLinks::from_csv(fp)));
        let res = app
            .oneshot(Request::get("/.well-known/assetlinks.json").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers().get(header::CONTENT_TYPE).unwrap(), "application/json");
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body[0]["relation"][0], "delegate_permission/common.handle_all_urls");
        assert_eq!(body[0]["target"]["namespace"], "android_app");
        assert_eq!(body[0]["target"]["package_name"], ANDROID_PACKAGE);
        assert_eq!(body[0]["target"]["sha256_cert_fingerprints"][0], fp);
    }
}
