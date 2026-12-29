//! Variables of the base layout `templates/layouts/base.html` (feature 009 T025).


use crate::assets::SPRITE;

/// Enable each listing by review once it is publicly available (022 FR-012).
/// Only store identifiers belong here, never a school URL or an invitation.
pub const PUBLISHED_STORES: StoreListings = StoreListings { google_play: true, apple_id: None };

#[derive(Clone, Copy, Default)]
pub struct StoreListings {
    pub google_play: bool,
    pub apple_id: Option<std::num::NonZeroU64>,
}

impl StoreListings {
    pub fn android_package(&self) -> &'static str {
        crate::web::well_known::ANDROID_PACKAGE
    }

    pub fn invitation_message(&self) -> Option<&'static str> {
        match (self.google_play, self.apple_id.is_some()) {
            (true, true) => Some("email-invitation-both-stores"),
            (true, false) => Some("email-invitation-google-play"),
            (false, true) => Some("email-invitation-app-store"),
            (false, false) => None,
        }
    }
}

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
    /// Style id (`data-style`): always [`design::DEFAULT_STYLE`] until a school can choose (012
    /// research R14).
    pub style: &'static str,
    /// `light` or `dark`. `None` follows the device.
    pub theme: Option<&'static str>,
    /// Per-request CSP nonce for the inline `<style>` and speculation rules `<script>`.
    pub nonce: String,
    /// Accessible name of the skip link (from the translation layer).
    pub skip_label: String,
    /// What forms.js says under a field it refuses to send (009 FR-030): missing, unreadable date,
    /// wrong format. `None` leaves the browser's own bubble.
    pub form_messages: Option<[String; 3]>,
    /// Ask search engines not to index the page (`<meta name="robots" content="noindex">`). True
    /// in demo builds, which must never be indexed (feature 010 FR-015); false in the product.
    pub noindex: bool,
    /// HTML printed above the school header of a signed-in page, already escaped by whoever built it.
    /// Empty in the product; a demo build puts its demo bar here (feature 010), so the shell has one
    /// hook and no demo code of its own.
    pub banner: String,
}

impl Layout {
    pub fn stores(&self) -> StoreListings {
        PUBLISHED_STORES
    }

    pub fn school_install(&self) -> bool {
        !self.noindex && crate::school_host::on_school_host()
    }

    /// Arabic, right-to-left, the default style, outside a school, following the device.
    pub fn arabic(title: impl Into<String>, nonce: String, skip_label: impl Into<String>) -> Self {
        Layout {
            lang: "ar",
            dir: "rtl",
            title: title.into(),
            palette: None,
            style: design::DEFAULT_STYLE.id(),
            theme: None,
            nonce,
            skip_label: skip_label.into(),
            form_messages: None,
            noindex: cfg!(feature = "demo"),
            banner: String::new(),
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
        // The generated sprite carries class `sprite` (taken out of the flow by base.css), so no
        // inline style is needed under the CSP.
        SPRITE
    }

    /// URL of the one font file the page preloads: the style's UI face at its regular weight
    /// (012 research R2). The heading face and other weights load on use (`font-display: swap`).
    pub fn preload_font(&self) -> &'static str {
        design::Style::from_id(self.style).unwrap_or(design::DEFAULT_STYLE).preload()
    }
}
