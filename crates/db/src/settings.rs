//! School settings and campuses (feature 001 T055, T056; FR-002, FR-003; data-model.md School,
//! Campus).
//!
//! Every function runs in the request's transaction and writes its audit event in it (research R8),
//! so a change and its trail commit or roll back together. The school row is updated by the
//! application role directly: the column grants of migration 0002 and the policy
//! `schools_manage_only` (director, or administrator with `manage_roles`, through
//! `app.can_manage_school()`) decide, so even a bug here cannot let another role or another school
//! change a row. No SQL function is added for this.
//!
//! The validation lives in `domain::settings`; this module stores what it accepted and records what
//! changed.

use domain::settings::Settings;
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit, redact_email, redact_number};
use crate::context::{Request, SchoolContext};
use crate::{Error, Result};

/// The audit action of a settings or logo change.
pub const SETTINGS_UPDATED: &str = "settings.updated";
pub const CAMPUS_CREATED: &str = "campus.created";
pub const CAMPUS_ARCHIVED: &str = "campus.archived";

/// The settings of a school context, in the shape `domain::settings::apply` works on.
pub fn settings_of(school: &SchoolContext) -> Settings {
    Settings {
        name_ar: school.name_ar.clone(),
        name_latin: school.name_latin.clone(),
        timezone: school.timezone.clone(),
        currency: school.currency.clone(),
        currency_minor_units: school.currency_minor_units,
        weekend_days: school.weekend_days.clone(),
        digit_system: school.digit_system.clone(),
        month_names: school.month_names.clone(),
        calendar_display: school.calendar_display.clone(),
        default_language: school.default_language.clone(),
        enabled_languages: school.enabled_languages.clone(),
        attendance_mode: school.attendance_mode.clone(),
        phone_region: school.phone_region.clone(),
        palette_id: school.palette_id.clone(),
        typeface: school.typeface.clone(),
        contact_phone: school.contact_phone.clone(),
        contact_email: school.contact_email.clone(),
        contact_address: school.contact_address.clone(),
    }
}

/// The school row as it is now, inside the request's transaction. The actor's `school` is read when
/// the request starts; this is for an answer that must show what the request just saved.
pub async fn current(tx: &impl GenericClient) -> Result<SchoolContext> {
    let rows = tx
        .query_typed(
            "SELECT slug, status::text, name_ar, name_latin, timezone, currency::text, currency_minor_units, \
                    weekend_days, digit_system::text, month_names::text, calendar_display::text, \
                    default_language, enabled_languages, attendance_mode::text, phone_region::text, \
                    palette_id, typeface, logo_object_key, contact_phone, contact_email, contact_address, \
                    (now() AT TIME ZONE timezone)::date \
               FROM schools",
            &[],
        )
        .await?;
    let r = rows
        .first()
        .ok_or_else(|| Error::Data("the school is not visible to this request".into()))?;
    Ok(SchoolContext {
        slug: r.try_get(0)?,
        status: r.try_get(1)?,
        name_ar: r.try_get(2)?,
        name_latin: r.try_get(3)?,
        timezone: r.try_get(4)?,
        today: r.try_get(21)?,
        currency: r.try_get(5)?,
        currency_minor_units: r.try_get(6)?,
        weekend_days: r.try_get(7)?,
        digit_system: r.try_get(8)?,
        month_names: r.try_get(9)?,
        calendar_display: r.try_get(10)?,
        default_language: r.try_get(11)?,
        enabled_languages: r.try_get(12)?,
        attendance_mode: r.try_get(13)?,
        phone_region: r.try_get(14)?,
        palette_id: r.try_get(15)?,
        typeface: r.try_get(16)?,
        logo_object_key: r.try_get(17)?,
        contact_phone: r.try_get(18)?,
        contact_email: r.try_get(19)?,
        contact_address: r.try_get(20)?,
    })
}

/// The fields that differ, as the audit trail records them: `{field: [old, new]}`. A phone number
/// and an email are kept out of the trail in clear text (see [`crate::audit`]): the last four digits
/// and the domain stand in for them.
pub fn diff(old: &Settings, new: &Settings) -> Vec<(&'static str, Value, Value)> {
    fn text(v: &Option<String>) -> Value {
        v.as_ref().map_or(Value::Null, |s| json!(s))
    }
    fn phone(v: &Option<String>) -> Value {
        v.as_ref().map_or(Value::Null, |s| {
            json!(redact_number(&arabic::digits::fold_digits(s)))
        })
    }
    fn email(v: &Option<String>) -> Value {
        v.as_ref().map_or(Value::Null, |s| json!(redact_email(s)))
    }
    let mut out = Vec::new();
    macro_rules! field {
        ($name:literal, $f:ident, $conv:expr) => {
            if old.$f != new.$f {
                out.push(($name, $conv(&old.$f), $conv(&new.$f)));
            }
        };
    }
    field!("name_ar", name_ar, |v: &String| json!(v));
    field!("name_latin", name_latin, text);
    field!("timezone", timezone, |v: &String| json!(v));
    field!("currency", currency, |v: &String| json!(v));
    field!(
        "currency_minor_units",
        currency_minor_units,
        |v: &i16| json!(v)
    );
    field!("weekend_days", weekend_days, |v: &Vec<i16>| json!(v));
    field!("digit_system", digit_system, |v: &String| json!(v));
    field!("month_names", month_names, |v: &String| json!(v));
    field!("calendar_display", calendar_display, |v: &String| json!(v));
    field!("default_language", default_language, |v: &String| json!(v));
    field!(
        "enabled_languages",
        enabled_languages,
        |v: &Vec<String>| json!(v)
    );
    field!("attendance_mode", attendance_mode, |v: &String| json!(v));
    field!("phone_region", phone_region, |v: &String| json!(v));
    field!("palette_id", palette_id, |v: &String| json!(v));
    // `typeface` is not compared: it is never changed (012 research R13).
    field!("contact_phone", contact_phone, phone);
    field!("contact_email", contact_email, email);
    field!("contact_address", contact_address, text);
    out
}

/// Saves `new` over the school's current settings (`req.actor.school`) and records one
/// `settings.updated` event with the fields that changed. Returns those field names; nothing is
/// written, and nothing audited, when nothing changed.
pub async fn update(req: &Request<'_>, new: &Settings) -> Result<Vec<&'static str>> {
    let changes = diff(&settings_of(&req.actor.school), new);
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    let rows = req
        .tx
        .query_typed(
            "UPDATE schools SET name_ar = $2, name_latin = $3, timezone = $4, currency = $5::text, \
                    currency_minor_units = $6, weekend_days = $7, digit_system = $8::text::digit_system, \
                    month_names = $9::text::month_names, calendar_display = $10::text::calendar_display, \
                    default_language = $11, enabled_languages = $12, \
                    attendance_mode = $13::text::attendance_mode, phone_region = $14::text, \
                    palette_id = $15, contact_phone = $16, contact_email = $17, \
                    contact_address = $18, updated_at = now() \
              WHERE id = $1 RETURNING id",
            &[
                (&req.actor.school_id, Type::UUID),
                (&new.name_ar, Type::TEXT),
                (&new.name_latin, Type::TEXT),
                (&new.timezone, Type::TEXT),
                (&new.currency, Type::TEXT),
                (&new.currency_minor_units, Type::INT2),
                (&new.weekend_days, Type::INT2_ARRAY),
                (&new.digit_system, Type::TEXT),
                (&new.month_names, Type::TEXT),
                (&new.calendar_display, Type::TEXT),
                (&new.default_language, Type::TEXT),
                (&new.enabled_languages, Type::TEXT_ARRAY),
                (&new.attendance_mode, Type::TEXT),
                (&new.phone_region, Type::TEXT),
                (&new.palette_id, Type::TEXT),
                (&new.contact_phone, Type::TEXT),
                (&new.contact_email, Type::TEXT),
                (&new.contact_address, Type::TEXT),
            ],
        )
        .await?;
    if rows.is_empty() {
        // Row-level security hid the row or refused the update: the role may not manage the school.
        return Err(Error::Data(
            "the school settings could not be updated by this role".into(),
        ));
    }
    let mut event = AuditEvent::new(SETTINGS_UPDATED, "school", req.actor.school_id);
    let fields = changes.iter().map(|(f, _, _)| *f).collect();
    for (field, old, new) in changes {
        event = event.change(field, old, new);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(fields)
}

/// Points the school at a new logo (`None` removes it) and records the change. Returns the key it
/// replaced, so the caller can delete that object once the transaction has committed.
pub async fn set_logo(req: &Request<'_>, key: Option<&str>) -> Result<Option<String>> {
    let current = req
        .tx
        .query_typed(
            "SELECT logo_object_key FROM schools WHERE id = $1",
            &[(&req.actor.school_id, Type::UUID)],
        )
        .await?;
    let old: Option<String> = current
        .first()
        .ok_or_else(|| Error::Data("the school is not visible to this request".into()))?
        .try_get(0)?;
    if old.as_deref() == key {
        return Ok(None);
    }
    let rows = req
        .tx
        .query_typed(
            "UPDATE schools SET logo_object_key = $2, updated_at = now() WHERE id = $1 RETURNING id",
            &[(&req.actor.school_id, Type::UUID), (&key, Type::TEXT)],
        )
        .await?;
    if rows.is_empty() {
        return Err(Error::Data(
            "the school logo could not be updated by this role".into(),
        ));
    }
    let event = AuditEvent::new(SETTINGS_UPDATED, "school", req.actor.school_id).change(
        "logo_object_key",
        old.as_deref().map_or(Value::Null, |k| json!(k)),
        key.map_or(Value::Null, |k| json!(k)),
    );
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(old)
}

// ---------------------------------------------------------------------------------------------
// Campuses

/// A campus of the school.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campus {
    pub id: Uuid,
    pub name: String,
    pub archived_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl Campus {
    fn from_row(row: &tokio_postgres::Row) -> Result<Campus> {
        Ok(Campus {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            archived_at: row.try_get("archived_at")?,
        })
    }
}

/// Why a campus change was refused.
#[derive(Debug)]
pub enum CampusError {
    /// Another active campus of the school has this name.
    NameTaken,
    /// No such active campus in this school.
    NotFound,
    InvalidReason(&'static str),
    Db(Error),
}

impl From<Error> for CampusError {
    fn from(e: Error) -> Self {
        CampusError::Db(e)
    }
}

impl From<tokio_postgres::Error> for CampusError {
    fn from(e: tokio_postgres::Error) -> Self {
        CampusError::Db(e.into())
    }
}

/// The school's campuses, active first and then archived ones, by name.
pub async fn list_campuses(tx: &impl GenericClient) -> Result<Vec<Campus>> {
    let rows = tx
        .query_typed(
            "SELECT id, name, archived_at FROM campuses ORDER BY archived_at IS NOT NULL, name, id",
            &[],
        )
        .await?;
    rows.iter().map(Campus::from_row).collect()
}

/// Adds a campus (`campus.created`). `id` is generated by the caller (UUIDv7). The name must be
/// unique among the school's active campuses.
pub async fn add_campus(
    req: &Request<'_>,
    id: Uuid,
    name: &str,
) -> std::result::Result<Campus, CampusError> {
    let taken = req
        .tx
        .query_typed(
            "SELECT 1 FROM campuses WHERE name = $1 AND archived_at IS NULL",
            &[(&name, Type::TEXT)],
        )
        .await?;
    if !taken.is_empty() {
        return Err(CampusError::NameTaken);
    }
    let rows = req
        .tx
        .query_typed(
            "INSERT INTO campuses (id, school_id, name) VALUES ($1, $2, $3) RETURNING id, name, archived_at",
            &[(&id, Type::UUID), (&req.actor.school_id, Type::UUID), (&name, Type::TEXT)],
        )
        .await?;
    let campus = Campus::from_row(&rows[0])?;
    let event =
        AuditEvent::new(CAMPUS_CREATED, "campus", id).change("name", Value::Null, json!(name));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(campus)
}

/// Archives an active campus (`campus.archived`). Its name becomes free again.
pub async fn archive_campus(
    req: &Request<'_>,
    id: Uuid,
    reason: &str,
) -> std::result::Result<Campus, CampusError> {
    let reason = domain::groups::reason(reason).map_err(CampusError::InvalidReason)?;
    let rows = req
        .tx
        .query_typed(
            "UPDATE campuses SET archived_at = now() WHERE id = $1 AND archived_at IS NULL \
             RETURNING id, name, archived_at",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(CampusError::NotFound);
    };
    let campus = Campus::from_row(row)?;
    let event = AuditEvent::new(CAMPUS_ARCHIVED, "campus", id)
        .reason(&reason)
        .change("name", json!(campus.name), Value::Null);
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(campus)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn school() -> Settings {
        Settings {
            name_ar: "مدرسة السدر".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "both".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    #[test]
    fn the_diff_lists_only_what_changed_and_never_a_clear_phone_or_email() {
        assert!(diff(&school(), &school()).is_empty());
        let mut new = school();
        new.palette_id = "nour".into();
        new.weekend_days = vec![6, 7];
        new.contact_phone = Some("+213 21 23 45 67".into());
        new.contact_email = Some("office@school.example".into());
        let d = diff(&school(), &new);
        let names: Vec<&str> = d.iter().map(|(f, _, _)| *f).collect();
        assert_eq!(
            names,
            [
                "weekend_days",
                "palette_id",
                "contact_phone",
                "contact_email"
            ]
        );
        let text = format!("{d:?}");
        assert!(
            !text.contains("+213") && !text.contains("office@"),
            "{text}"
        );
        assert!(text.contains("…@school.example"));
        // The audit validation accepts the redacted values.
        let mut event = AuditEvent::new(SETTINGS_UPDATED, "school", Uuid::nil());
        for (f, o, n) in d {
            event = event.change(f, o, n);
        }
        assert!(event.changes.is_object());
    }
}
