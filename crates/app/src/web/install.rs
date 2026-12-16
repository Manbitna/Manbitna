//! Public desktop discovery (022). Only the host lookup can select a school.
//! No caller-supplied path, query, cookie or return link enters the manifest.

use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use db::context::SchoolEmailIdentity;
use domain::logo::{LogoKind, MAX_LOGO_BYTES};
use serde_json::{Value, json};

use crate::Config;
use crate::http::{Problem, ProblemCode};
use crate::school::parse_logo_key;
use crate::school_host::SchoolHost;
use crate::services::{LogoStore, Services};
use crate::web::{no_store, problem};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/school.webmanifest", get(manifest))
        .route("/school-touch.png", get(touch))
}

fn branding<'a>(
    host: &'a Option<Extension<SchoolHost>>,
    headers: &HeaderMap,
) -> Result<&'a SchoolEmailIdentity, Problem> {
    host.as_ref()
        .and_then(|h| h.branding())
        .filter(|_| !cfg!(feature = "demo"))
        .ok_or_else(|| problem(ProblemCode::NotFound, headers))
}

// Check the actual IHDR instead of trusting an extension or resampling on the Worker.
// The browser still has the catalog icons if decoding the rest of the image fails.
fn square_png(bytes: &[u8]) -> bool {
    if bytes.len() <= 33
        || bytes.len() > MAX_LOGO_BYTES
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x02\0\0\0\x02\0")
    {
        return false;
    }
    let valid_depth = match bytes[25] {
        0 => matches!(bytes[24], 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(bytes[24], 8 | 16),
        3 => matches!(bytes[24], 1 | 2 | 4 | 8),
        _ => false,
    };
    valid_depth && bytes[26..28] == [0, 0] && bytes[28] <= 1
}

async fn icon(school: &SchoolEmailIdentity, store: &dyn LogoStore) -> Option<String> {
    let key = school.logo_object_key.as_deref()?;
    if parse_logo_key(key) != Some(LogoKind::Png) || !key.starts_with(&format!("{}-", school.id)) {
        return None;
    }
    let stored = store.get(key).await.ok()??;
    square_png(&stored.bytes).then(|| format!("/logos/{key}"))
}

fn palette(school: &SchoolEmailIdentity) -> &'static design::Palette {
    design::palette(&school.palette_id).unwrap_or(&design::PALETTES[0])
}

fn tile(palette: &design::Palette, size: u32) -> String {
    format!("/brand/install/{}-{size}.png", palette.id)
}

fn document(school: &SchoolEmailIdentity, logo: Option<String>) -> Value {
    let palette = palette(school);
    let png = |src: String, size: u32| {
        json!({
            "src": src, "sizes": format!("{size}x{size}"), "type": "image/png", "purpose": "any"
        })
    };
    let mut icons = vec![png(tile(palette, 192), 192), png(tile(palette, 512), 512)];
    if let Some(src) = logo {
        icons.push(png(src, 512));
    }
    json!({
        "id": "/", "scope": "/", "start_url": "/",
        "name": school.name_ar, "short_name": school.name_ar,
        "lang": "ar", "dir": "rtl", "display": "standalone",
        "theme_color": palette.light.main, "background_color": design::NEUTRALS_LIGHT.surface,
        "icons": icons
    })
}

async fn manifest(
    host: Option<Extension<SchoolHost>>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let school = branding(&host, &headers)?;
    let body = document(school, icon(school, &*services.logos).await);
    Ok(no_store(
        (
            [(header::CONTENT_TYPE, "application/manifest+json")],
            body.to_string(),
        )
            .into_response(),
    ))
}

async fn touch(
    host: Option<Extension<SchoolHost>>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let school = branding(&host, &headers)?;
    let path = icon(school, &*services.logos)
        .await
        .unwrap_or_else(|| tile(palette(school), 512));
    Ok(no_store(
        (StatusCode::FOUND, [(header::LOCATION, path)]).into_response(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::MemoryLogoStore;
    use uuid::Uuid;

    const PNG: &[u8] = include_bytes!("../../../../static/icon-512.png");

    #[test]
    fn only_a_square_launcher_png_qualifies() {
        assert!(square_png(PNG));
        assert!(!square_png(&PNG[..33]));
        assert!(!square_png(include_bytes!(
            "../../../../static/icon-192.png"
        )));
        for index in [0, 11, 12, 19, 23, 24, 25, 26, 27, 28] {
            let mut damaged = PNG.to_vec();
            damaged[index] = 255;
            assert!(!square_png(&damaged));
        }
    }

    #[tokio::test]
    async fn malformed_identity_or_missing_image_cannot_select_another_schools_logo() {
        let store = MemoryLogoStore::default();
        let key = format!("{}-0000000000000001.png", Uuid::nil());
        let mut school = SchoolEmailIdentity {
            id: Uuid::nil(),
            name_ar: "مدرسة \"A & B\"".into(),
            name_latin: None,
            palette_id: "../other".into(),
            logo_object_key: Some(key.clone()),
        };
        assert_eq!(icon(&school, &store).await, None);
        store.put(&key, PNG.to_vec(), "image/png").await.unwrap();
        school.id = Uuid::from_u128(1);
        assert_eq!(icon(&school, &store).await, None);
        let doc = document(&school, None);
        assert_eq!(doc["name"], school.name_ar);
        assert_eq!(doc["icons"][0]["src"], tile(&design::PALETTES[0], 192));
    }
}
