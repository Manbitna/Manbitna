//! Variables of the base layout `templates/layouts/base.html` (feature 009 T025).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::assets::SPRITE;

/// Everything the base layout needs. Feature 001 (T057) fills it from the school row and the
/// account; `/design` fills it from its query switches.
#[derive(Clone, Debug)]
pub struct Layout {
    /// BCP 47 language of the page (`ar`, `fr`, `en`).
    pub lang: &'static str,
    /// `rtl` or `ltr`.
    pub dir: &'static str,
    /// Document title.
    pub title: String,
    /// Palette id from the catalog. `None` outside a school (ink).
    pub palette: Option<&'static str>,
    /// Typeface id (`readex_pro` or `rubik`).
    pub typeface: &'static str,
    /// `light` or `dark`. `None` follows the device.
    pub theme: Option<&'static str>,
    /// Per-request CSP nonce for the inline `<style>` and speculation rules `<script>`.
    pub nonce: String,
    /// Accessible name of the skip link (from the translation layer).
    pub skip_label: String,
}

impl Layout {
    /// Arabic, right-to-left, Readex Pro, outside a school, following the device.
    pub fn arabic(title: impl Into<String>, nonce: String, skip_label: impl Into<String>) -> Self {
        Layout {
            lang: "ar",
            dir: "rtl",
            title: title.into(),
            palette: None,
            typeface: design::DEFAULT_TYPEFACE.id(),
            theme: None,
            nonce,
            skip_label: skip_label.into(),
        }
    }

    /// The icon sprite, inlined once per page.
    pub fn sprite(&self) -> &'static str {
        SPRITE
    }

    /// URL of the current typeface's web font (preloaded; the other one is never fetched).
    pub fn font_url(&self) -> &'static str {
        match design::Typeface::from_id(self.typeface) {
            Some(design::Typeface::Rubik) => "/fonts/rubik.woff2",
            _ => "/fonts/readex-pro.woff2",
        }
    }
}

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Default nonce source: unique per call within the process, not unpredictable. Fine for the
/// developer reference, which sets no CSP; production replaces it through `Config::nonce`.
pub fn process_unique_nonce() -> String {
    let n = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    // Scramble the counter (splitmix64) so consecutive values do not look sequential.
    let mut z = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    format!("{:016x}", z ^ (z >> 31))
}
