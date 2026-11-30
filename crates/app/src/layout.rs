//! Variables of the base layout `templates/layouts/base.html` (feature 009 T025).

use std::sync::OnceLock;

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
    ///
    /// The generated sprite hides itself with a `style` attribute, which the page's CSP
    /// (`style-src 'self' 'nonce-…'`, no inline attributes) blocks. The same hiding is done with
    /// the SVG presentation attribute `display="none"`, which CSP does not govern. The proper fix
    /// is in `tools/tokens` (a class and a rule in base.css); until then this keeps the sprite
    /// hidden under the CSP.
    pub fn sprite(&self) -> &'static str {
        static SPRITE_FOR_CSP: OnceLock<String> = OnceLock::new();
        SPRITE_FOR_CSP
            .get_or_init(|| SPRITE.replacen(r#" style="position:absolute""#, r#" display="none""#, 1))
            .as_str()
    }

    /// URL of the current typeface's web font (preloaded; the other one is never fetched).
    pub fn font_url(&self) -> &'static str {
        match design::Typeface::from_id(self.typeface) {
            Some(design::Typeface::Rubik) => "/fonts/rubik.woff2",
            _ => "/fonts/readex-pro.woff2",
        }
    }
}
