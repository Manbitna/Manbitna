//! School settings and logo, shared by the web pages and the JSON API (feature 001 T055, T056;
//! FR-003, FR-004). Both surfaces call these functions, so they refuse the same things, store the
//! same way and write the same audit trail (FR-025).
//!
//! - [`form_update`] and [`branding_form_update`] read the settings form and the branding picker.
//! - [`replace_logo`] and [`remove_logo`] check a file (`domain::logo`), store it through the
//!   [`LogoStore`] port and point the school at it, inside the request's transaction. The object is
//!   written first and the row second; the caller deletes the replaced object only after the commit,
//!   and the new one if the commit fails, so a failure leaves at worst an orphan object, never a
//!   row that points at nothing.
//! - [`logo_key`] and [`parse_logo_key`] are the one place that knows what a logo's object key
//!   looks like: `{school id}-{16 hex digits}.{png|svg|webp}`. The key carries the school id, so
//!   it never crosses schools, and a new random part for every upload, so a logo can be cached
//!   for a year without ever showing a stale one.

use db::context::Request;
use domain::logo::{self, LogoError, LogoKind};
use domain::settings::SettingsUpdate;
use uuid::Uuid;

use crate::forms::Form;
use crate::http::random_bytes;
use crate::services::LogoStore;

/// The weekday numbers (ISO, Monday = 1) in the order a weekend picker lists them.
pub const WEEKDAYS: [i16; 7] = [1, 2, 3, 4, 5, 6, 7];

/// The settings form (identity, contacts, calendar, languages, attendance). It carries a hidden
/// field `section=main`, so that a checkbox group with nothing ticked (no weekend days) is told apart
/// from a field that was not sent.
pub fn form_update(form: &Form) -> SettingsUpdate {
    let text = |name: &str| form.get(name).map(|v| v.trim().to_string());
    SettingsUpdate {
        name_ar: text("name_ar"),
        name_latin: text("name_latin").map(Some),
        timezone: text("timezone"),
        currency: text("currency").map(|c| c.to_uppercase()),
        weekend_days: Some(
            form.all("weekend_days")
                .iter()
                .filter_map(|d| arabic::digits::fold_digits(d).parse::<i16>().ok())
                .collect(),
        ),
        digit_system: text("digit_system"),
        month_names: text("month_names"),
        calendar_display: text("calendar_display"),
        default_language: text("default_language"),
        enabled_languages: Some(
            form.all("enabled_languages")
                .iter()
                .map(|l| l.trim().to_string())
                .collect(),
        ),
        attendance_mode: text("attendance_mode"),
        phone_region: text("phone_region").map(|r| r.to_uppercase()),
        palette_id: None,
        contact_phone: text("contact_phone").map(Some),
        contact_email: text("contact_email").map(Some),
        contact_address: text("contact_address").map(Some),
    }
}

/// The branding picker: only the palette (`name="palette"`). A posted `typeface` or `style` is
/// ignored: neither is a school choice while one style is offered (012 research R13, R14).
pub fn branding_form_update(form: &Form) -> SettingsUpdate {
    SettingsUpdate {
        palette_id: form.get("palette").map(|v| v.trim().to_string()),
        ..SettingsUpdate::default()
    }
}

/// The object key of a new logo of `school`.
pub fn logo_key(school: Uuid, kind: LogoKind) -> String {
    let random: String = random_bytes::<8>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{school}-{random}.{}", kind.extension())
}

/// The kind named by a key of the shape [`logo_key`] makes; `None` for any other string, so the
/// logo route serves nothing it did not make.
pub fn parse_logo_key(key: &str) -> Option<LogoKind> {
    let (stem, ext) = key.rsplit_once('.')?;
    let kind = LogoKind::from_extension(ext)?;
    let (school, random) = stem.split_at_checked(36)?;
    let random = random.strip_prefix('-')?;
    let school_ok = Uuid::parse_str(school).is_ok()
        && school.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    let random_ok = random.len() == 16
        && random
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (school_ok && random_ok).then_some(kind)
}

/// Why a logo was not accepted.
#[derive(Debug)]
pub enum LogoRefusal {
    /// Larger than 512 KB.
    TooLarge,
    /// Not a PNG, an SVG or a WebP.
    UnsupportedType,
    /// An SVG outside the allow-list (`domain::logo`).
    UnsafeSvg,
    /// The declared content type does not match the file.
    TypeMismatch,
    /// The object store or the database failed.
    Failed(String),
}

impl LogoRefusal {
    /// The Fluent message that tells the person why, for the cases that are theirs to fix.
    pub fn message_key(&self) -> Option<&'static str> {
        match self {
            LogoRefusal::TooLarge => Some("logo-size-error"),
            LogoRefusal::UnsupportedType | LogoRefusal::TypeMismatch => Some("logo-type-error"),
            LogoRefusal::UnsafeSvg => Some("logo-unsafe-svg"),
            LogoRefusal::Failed(_) => None,
        }
    }
}

/// A logo that is stored and set on the school row, waiting for the commit.
#[derive(Debug)]
pub struct LogoChange {
    /// The object just written.
    pub new_key: Option<String>,
    /// The object the school had before; delete it after the commit.
    pub old_key: Option<String>,
}

impl LogoChange {
    /// After the transaction committed: the replaced object is garbage. Best effort; an object that
    /// cannot be deleted is an orphan, not an error.
    pub async fn committed(self, store: &dyn LogoStore) {
        if let Some(old) = self.old_key {
            let _ = store.delete(&old).await;
        }
    }

    /// The transaction did not commit: the new object is garbage.
    pub async fn rolled_back(self, store: &dyn LogoStore) {
        if let Some(new) = self.new_key {
            let _ = store.delete(&new).await;
        }
    }
}

/// Checks `bytes` (and `declared`, the content type the client sent, when it sent one), stores them
/// and points the school at them.
pub async fn replace_logo(
    req: &Request<'_>,
    store: &dyn LogoStore,
    bytes: Vec<u8>,
    declared: Option<&str>,
) -> Result<LogoChange, LogoRefusal> {
    let kind = logo::check(&bytes).map_err(|e| match e {
        LogoError::TooLarge => LogoRefusal::TooLarge,
        LogoError::UnsupportedType => LogoRefusal::UnsupportedType,
        LogoError::UnsafeSvg(_) => LogoRefusal::UnsafeSvg,
    })?;
    // A client that names a type must name the right one. `application/octet-stream` and a missing
    // header are common from file inputs and mean "look at the bytes".
    if let Some(declared) = declared
        .map(str::trim)
        .filter(|d| !d.is_empty() && !d.starts_with("application/octet-stream"))
        && LogoKind::from_content_type(declared) != Some(kind)
    {
        return Err(LogoRefusal::TypeMismatch);
    }
    let key = logo_key(req.actor.school_id, kind);
    store
        .put(&key, bytes, kind.content_type())
        .await
        .map_err(|e| LogoRefusal::Failed(e.to_string()))?;
    match db::settings::set_logo(req, Some(&key)).await {
        Ok(old_key) => Ok(LogoChange {
            new_key: Some(key),
            old_key,
        }),
        Err(e) => {
            let _ = store.delete(&key).await;
            Err(LogoRefusal::Failed(e.to_string()))
        }
    }
}

/// Removes the school's logo: the Manbitna icon in the school's palette shows again.
pub async fn remove_logo(req: &Request<'_>) -> Result<LogoChange, LogoRefusal> {
    let old_key = db::settings::set_logo(req, None)
        .await
        .map_err(|e| LogoRefusal::Failed(e.to_string()))?;
    Ok(LogoChange {
        new_key: None,
        old_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logo_key_round_trips_and_nothing_else_parses() {
        let school = Uuid::from_u128(0x0190_1234_5678_7abc_8def_0123_4567_89ab);
        for kind in [LogoKind::Png, LogoKind::Svg, LogoKind::Webp] {
            let key = logo_key(school, kind);
            assert!(key.starts_with(&school.to_string()), "{key}");
            assert_eq!(parse_logo_key(&key), Some(kind), "{key}");
        }
        assert_ne!(
            logo_key(school, LogoKind::Png),
            logo_key(school, LogoKind::Png),
            "a fresh key per upload"
        );
        for bad in [
            "",
            "sidr.png",
            "../etc/passwd",
            "01901234-5678-7abc-8def-0123456789ab-0123456789abcdef.gif",
            "01901234-5678-7abc-8def-0123456789ab-0123456789abcdeg.png",
            "01901234-5678-7abc-8def-0123456789ab-0123456789abcde.png",
            "01901234-5678-7abc-8def-0123456789ab/0123456789abcdef.png",
            "01901234-5678-7abc-8def-0123456789ab-0123456789abcdef.png/x",
            "01901234-5678-7abc-8def-0123456789ab-0123456789abcdef",
        ] {
            assert_eq!(parse_logo_key(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_settings_form_sends_every_field_and_the_picker_only_its_own() {
        let form = Form::parse(
            "section=main&name_ar=%D9%85%D8%AF%D8%B1%D8%B3%D8%A9&name_latin=&timezone=Europe%2FParis&currency=eur\
             &weekend_days=6&weekend_days=7&enabled_languages=ar&phone_region=fr&digit_system=arab"
                .as_bytes(),
        );
        let u = form_update(&form);
        assert_eq!(u.name_ar.as_deref(), Some("مدرسة"));
        assert_eq!(
            u.name_latin,
            Some(Some(String::new())),
            "a blank Latin name clears it"
        );
        assert_eq!(u.currency.as_deref(), Some("EUR"));
        assert_eq!(u.phone_region.as_deref(), Some("FR"));
        assert_eq!(u.weekend_days, Some(vec![6, 7]));
        assert_eq!(u.palette_id, None);
        assert_eq!(
            u.month_names, None,
            "a field that was not sent is not changed"
        );
        let none = form_update(&Form::parse(b"section=main"));
        assert_eq!(
            none.weekend_days,
            Some(vec![]),
            "no weekend days ticked means none"
        );

        let picker =
            branding_form_update(&Form::parse(b"palette=nour&typeface=rubik&style=daftar"));
        assert_eq!(
            picker,
            SettingsUpdate {
                palette_id: Some("nour".into()),
                ..SettingsUpdate::default()
            }
        );
        assert_eq!(picker.name_ar, None);
        assert_eq!(picker.weekend_days, None);
    }
}
