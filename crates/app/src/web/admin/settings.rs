//! School settings and logo, web (feature 001 T055; FR-003 to FR-005; web-routes.md "School
//! administration").
//!
//! `GET /s/{slug}/{role}/admin/settings` shows the school's identity (name, logo, palette
//! from the curated catalog, contacts), its calendar basics (time zone, currency, weekend
//! days, digits, month names, calendar display, phone region), languages and attendance mode, and a
//! sample of how dates and times now appear. Three forms post to it:
//!
//! - the settings form (`section=main`) to `POST …/admin/settings`;
//! - the branding picker (`palette`; 009 #15) to the same route;
//! - the logo form (`multipart/form-data`) to `POST …/admin/settings/logo`, and a button to
//!   `POST …/admin/settings/logo/remove`.
//!
//! Every form answers with a redirect back to the page and a notice, or, when something is refused,
//! the page again (422, 413 for a file that is too large) with the message next to the field in the
//! person's language. Director, or administrator with `manage_roles` (`Action::ManageSettings`); the
//! database refuses anyone else too. The same rules run for the Android app through
//! `crate::api::admin::settings`; both call `domain::settings` and `crate::school`.

use std::collections::BTreeMap;

use askama::Template;
use axum::body::{Body, Bytes};
use axum::extract::{Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use db::context::{Actor, Request};
use design::PALETTES;
use domain::Action;
use domain::logo::MAX_LOGO_BYTES;
use domain::settings::{
    ATTENDANCE_MODES, CALENDAR_DISPLAYS, DIGIT_SYSTEMS, LANGUAGES, MONTH_NAMES,
    SUPPORTED_TIMEZONES, Settings, apply,
};
use i18n::{Args, Translator};

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::multipart;
use crate::page::{Shell, layout_for_actor, logo_path, may, translator_for_actor};
use crate::render::{SchoolFormat, filters};
use crate::school::{self, LogoChange, LogoRefusal, WEEKDAYS};
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::{HeaderAction, Tab};
use crate::ui_forms::{BrandingPicker, BrandingText, Choice};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/settings";
    Router::new()
        .route(base, get(show).post(save))
        .route(&format!("{base}/logo"), post(upload_logo))
        .route(&format!("{base}/logo/remove"), post(delete_logo))
}

// ---------------------------------------------------------------------------------------------
// Views

/// A checkbox of a group.
pub struct Tick {
    pub value: String,
    pub label: String,
    pub checked: bool,
}

/// The messages next to the fields, by field name.
#[derive(Default, Clone)]
pub struct Errors(BTreeMap<String, String>);

impl Errors {
    /// The message of a field, empty when it has none.
    pub fn of(&self, field: &str) -> &str {
        self.0.get(field).map_or("", String::as_str)
    }
}

/// The text of the settings form: the saved settings, or what the person typed when it was refused.
#[derive(Default, Clone)]
pub struct Values {
    pub name_ar: String,
    pub name_latin: String,
    pub contact_phone: String,
    pub contact_email: String,
    pub contact_address: String,
    pub timezone: String,
    pub currency: String,
    pub phone_region: String,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub default_language: String,
    pub attendance_mode: String,
    pub weekend_days: Vec<i16>,
    pub enabled_languages: Vec<String>,
}

impl Values {
    fn of(s: &Settings) -> Values {
        Values {
            name_ar: s.name_ar.clone(),
            name_latin: s.name_latin.clone().unwrap_or_default(),
            contact_phone: s.contact_phone.clone().unwrap_or_default(),
            contact_email: s.contact_email.clone().unwrap_or_default(),
            contact_address: s.contact_address.clone().unwrap_or_default(),
            timezone: s.timezone.clone(),
            currency: s.currency.clone(),
            phone_region: s.phone_region.clone(),
            digit_system: s.digit_system.clone(),
            month_names: s.month_names.clone(),
            calendar_display: s.calendar_display.clone(),
            default_language: s.default_language.clone(),
            attendance_mode: s.attendance_mode.clone(),
            weekend_days: s.weekend_days.clone(),
            enabled_languages: s.enabled_languages.clone(),
        }
    }

    /// What the person typed over the saved values.
    fn overlay(mut self, form: &Form) -> Values {
        let text = |name: &str, slot: &mut String| {
            if let Some(v) = form.get(name) {
                *slot = v.trim().to_string();
            }
        };
        text("name_ar", &mut self.name_ar);
        text("name_latin", &mut self.name_latin);
        text("contact_phone", &mut self.contact_phone);
        text("contact_email", &mut self.contact_email);
        text("contact_address", &mut self.contact_address);
        text("timezone", &mut self.timezone);
        text("currency", &mut self.currency);
        text("phone_region", &mut self.phone_region);
        text("digit_system", &mut self.digit_system);
        text("month_names", &mut self.month_names);
        text("calendar_display", &mut self.calendar_display);
        text("default_language", &mut self.default_language);
        text("attendance_mode", &mut self.attendance_mode);
        self.weekend_days = form
            .all("weekend_days")
            .iter()
            .filter_map(|d| d.trim().parse::<i16>().ok())
            .collect();
        self.enabled_languages = form
            .all("enabled_languages")
            .iter()
            .map(|l| l.trim().to_string())
            .collect();
        self
    }
}

#[derive(Template)]
#[template(path = "admin/settings.html")]
#[allow(dead_code)]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    tabs_label: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    settings_action: String,
    values: Values,
    errors: Errors,
    // Identity
    identity_title: String,
    contacts_title: String,
    name_ar_label: String,
    name_latin_label: String,
    phone_label: String,
    email_label: String,
    address_label: String,
    // Logo
    logo_title: String,
    logo_url: String,
    logo_alt: String,
    logo_none: String,
    logo_action: String,
    logo_remove_action: String,
    logo_remove_label: String,
    logo_label: String,
    logo_choose: String,
    logo_empty: String,
    logo_help: String,
    logo_type_error: String,
    logo_size_error: String,
    logo_error: String,
    logo_upload_label: String,
    logo_accept: &'static str,
    logo_max_bytes: usize,
    digits_style: &'static str,
    // Branding
    branding_title: String,
    branding: BrandingPicker,
    // Calendar and language settings
    calendar_title: String,
    timezone_label: String,
    timezones: Vec<Choice>,
    currency_label: String,
    currency_help: String,
    region_label: String,
    region_help: String,
    weekend_label: String,
    weekend_help: String,
    weekend: Vec<Tick>,
    digits_label: String,
    digit_options: Vec<Choice>,
    months_label: String,
    month_options: Vec<Choice>,
    calendar_label: String,
    calendar_options: Vec<Choice>,
    languages_title: String,
    default_language_label: String,
    language_options: Vec<Choice>,
    enabled_label: String,
    enabled: Vec<Tick>,
    attendance_title: String,
    attendance_label: String,
    attendance_options: Vec<Choice>,
    save_label: String,
    // How dates and times appear now
    fmt: SchoolFormat,
    today: NaiveDate,
    now: DateTime<Utc>,
    preview_title: String,
    preview_date: String,
    preview_time: String,
    preview_offset: String,
    preview_weekend: String,
    weekend_names: String,
    offset: String,
    first_month_label: String,
}

/// What a request brings to the page besides the saved settings.
#[derive(Default)]
struct View {
    notice: Option<&'static str>,
    problem: Option<String>,
    /// The form as the person left it, and the refusals.
    form: Option<Form>,
    errors: Errors,
    logo_error: String,
}

fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "settings-saved" => Some("settings-saved"),
        "logo-saved" => Some("logo-saved"),
        "logo-removed" => Some("logo-removed"),
        _ => None,
    }
}

fn base(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/admin", actor.role.as_str()),
    )
}

/// The tabs of the school administration, with `selected` current.
pub fn admin_tabs(actor: &Actor, tr: Translator, selected: &str) -> Vec<Tab> {
    let b = base(actor);
    // A finance officer reaches only the tuition tab; the others would answer 403 (006).
    let admin = if may(actor, Action::ManageSettings) {
        &[
            ("people", "admin-nav-people"),
            ("settings", "admin-nav-settings"),
            ("campuses", "admin-nav-campuses"),
        ][..]
    } else {
        &[]
    };
    let mut tabs: Vec<Tab> = admin
        .iter()
        .copied()
        .map(|(id, key)| Tab {
            label: tr.t(key),
            href: format!("{b}/{id}"),
            selected: id == selected,
            badge: String::new(),
        })
        .collect();
    // 006: the approval limit, for the director and the finance officer (ManageTuitionSettings).
    if may(actor, Action::ManageTuitionSettings) {
        tabs.push(Tab {
            label: tr.t("tuition-settings-title"),
            href: format!("{b}/settings/tuition"),
            selected: selected == "tuition",
            badge: String::new(),
        });
    }
    tabs
}

fn back(actor: &Actor, notice: &str) -> Response {
    see_other(&format!("{}/settings?notice={notice}", base(actor)))
}

fn ticks(values: &[&str], selected: &[String], label: impl Fn(&str) -> String) -> Vec<Tick> {
    values
        .iter()
        .map(|v| Tick {
            value: (*v).to_string(),
            label: label(v),
            checked: selected.iter().any(|s| s == v),
        })
        .collect()
}

fn build(
    req: &Request<'_>,
    memberships: &[db::context::MembershipChoice],
    auth: &Auth,
    now_ms: u64,
    view: &View,
) -> SettingsPage {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let school = &actor.school;
    let saved = db::settings::settings_of(school);
    let values = match &view.form {
        Some(form) => Values::of(&saved).overlay(form),
        None => Values::of(&saved),
    };
    let fmt = SchoolFormat::new(school, tr);
    let now =
        DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default();
    let today = fmt.local_date(now);
    let b = base(actor);
    let settings_action = format!("{b}/settings");

    // The time zones offered: the supported list, plus the school's own when it is not on it.
    let mut zones: Vec<&str> = SUPPORTED_TIMEZONES.to_vec();
    if !zones.contains(&school.timezone.as_str()) {
        zones.push(&school.timezone);
    }
    let timezones = zones.iter().map(|z| Choice::new(*z, *z)).collect();
    let weekday = |d: i16| tr.t(&format!("weekday-{d}"));
    let weekday_values: Vec<String> = WEEKDAYS.iter().map(i16::to_string).collect();
    let weekend: Vec<Tick> = weekday_values
        .iter()
        .map(|d| Tick {
            value: d.clone(),
            label: d.parse::<i16>().map(weekday).unwrap_or_default(),
            checked: values.weekend_days.iter().any(|w| w.to_string() == *d),
        })
        .collect();
    let weekend_names = if school.weekend_days.is_empty() {
        tr.t("settings-weekend-none")
    } else {
        school
            .weekend_days
            .iter()
            .map(|d| weekday(*d))
            .collect::<Vec<_>>()
            .join("، ")
    };
    let choices = |list: &[&str], key: &str| -> Vec<Choice> {
        list.iter()
            .map(|v| Choice::new(*v, tr.t(&format!("{key}-{}", v.replace('_', "-")))))
            .collect()
    };
    let language_options: Vec<Choice> = LANGUAGES
        .iter()
        .map(|l| Choice::new(*l, tr.t(&format!("language-{l}"))))
        .collect();
    let enabled = ticks(&LANGUAGES, &values.enabled_languages, |l| {
        tr.t(&format!("language-{l}"))
    });

    let palette = Some(school.palette_id.as_str());
    // Every school renders the default style until a second one is offered (012 research R14).
    let mut branding = BrandingPicker::new(
        settings_action.clone(),
        &PALETTES,
        palette,
        design::DEFAULT_STYLE,
        BrandingText {
            palette_legend: tr.t("setting-palette"),
            // The style choice is not shown while one style is offered; its label arrives with it (M3).
            style_legend: String::new(),
            preview_label: tr.t("branding-preview-label"),
            school_name: school.name_ar.clone(),
            school_role: shell_person_line(actor, tr),
            button: tr.t("branding-preview-button"),
            chip: tr.t("mark-present"),
            notice: tr.t("branding-preview-notice"),
            save: tr.t("settings-save-appearance"),
        },
    );
    branding.method = "post";

    SettingsPage {
        layout: layout_for_actor(actor, tr, tr.t("settings-title")),
        tr,
        shell: Shell::new(actor, tr, memberships, auth.school_host.as_ref()).at(&school_path(
            &actor.school.slug,
            format_args!("/{}/admin/settings", actor.role.as_str()),
        )),
        title: tr.t("settings-title"),
        no_actions: Vec::new(),
        tabs_label: tr.t("admin-title"),
        tabs: admin_tabs(actor, tr, "settings"),
        notice: view.notice.map(|k| tr.t(k)),
        problem: view.problem.clone(),
        close_label: tr.t("action-close"),
        settings_action,
        values,
        errors: view.errors.clone(),
        identity_title: tr.t("settings-section-identity"),
        contacts_title: tr.t("settings-section-contacts"),
        name_ar_label: tr.t("setting-name-ar"),
        name_latin_label: tr.t("setting-name-latin"),
        phone_label: tr.t("setting-contact-phone"),
        email_label: tr.t("setting-contact-email"),
        address_label: tr.t("setting-contact-address"),
        logo_title: tr.t("setting-logo"),
        logo_url: logo_path(school.logo_object_key.as_deref()),
        logo_alt: tr.t_args(
            "logo-alt",
            &Args::new().str("school", school.name_ar.clone()),
        ),
        logo_none: tr.t("logo-none"),
        logo_action: format!("{b}/settings/logo"),
        logo_remove_action: format!("{b}/settings/logo/remove"),
        logo_remove_label: tr.t("logo-remove"),
        logo_label: tr.t("setting-logo"),
        logo_choose: tr.t("logo-choose"),
        logo_empty: tr.t("logo-empty"),
        logo_help: tr.t("setting-logo-hint"),
        logo_type_error: tr.t("logo-type-error"),
        logo_size_error: tr.t("logo-size-error"),
        logo_error: view.logo_error.clone(),
        logo_upload_label: tr.t("action-upload"),
        logo_accept: "image/png,image/svg+xml,image/webp,.png,.svg,.webp",
        logo_max_bytes: MAX_LOGO_BYTES,
        digits_style: if school.digit_system == "arab" {
            "arab"
        } else {
            "latn"
        },
        branding_title: tr.t("settings-section-branding"),
        branding,
        calendar_title: tr.t("settings-section-calendar"),
        timezone_label: tr.t("setting-timezone"),
        timezones,
        currency_label: tr.t("setting-currency"),
        currency_help: tr.t("setting-currency-hint"),
        region_label: tr.t("setting-phone-region"),
        region_help: tr.t("setting-phone-region-hint"),
        weekend_label: tr.t("setting-weekend-days"),
        weekend_help: tr.t("setting-weekend-days-hint"),
        weekend,
        digits_label: tr.t("setting-digit-system"),
        digit_options: choices(&DIGIT_SYSTEMS, "digit"),
        months_label: tr.t("setting-month-names"),
        month_options: choices(&MONTH_NAMES, "month-names"),
        calendar_label: tr.t("setting-calendar-display"),
        calendar_options: choices(&CALENDAR_DISPLAYS, "calendar"),
        languages_title: tr.t("settings-section-languages"),
        default_language_label: tr.t("setting-default-language"),
        language_options,
        enabled_label: tr.t("setting-enabled-languages"),
        enabled,
        attendance_title: tr.t("settings-section-attendance"),
        attendance_label: tr.t("setting-attendance-mode"),
        attendance_options: choices(&ATTENDANCE_MODES, "attendance"),
        save_label: tr.t("settings-save-details"),
        fmt,
        today,
        now,
        preview_title: tr.t("settings-preview-title"),
        preview_date: tr.t("settings-preview-date"),
        preview_time: tr.t("settings-preview-time"),
        preview_offset: tr.t("settings-preview-offset"),
        preview_weekend: tr.t("settings-preview-weekend"),
        weekend_names,
        offset: fmt.utc_offset(now),
        first_month_label: String::new(),
    }
}

fn shell_person_line(actor: &Actor, tr: Translator) -> String {
    let person = crate::page::display_name(
        actor.person_name_ar.as_deref(),
        actor.person_name_latin.as_deref(),
    );
    format!("{} · {person}", tr.t(actor.role.message_key()))
}

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    now_ms: u64,
    view: &View,
    status: StatusCode,
) -> Result<Response, Problem> {
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    let page = build(req, &memberships, auth, now_ms, view);
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

fn allow(auth: &Auth, actor: &Actor) -> Result<(), Problem> {
    if may(actor, Action::ManageSettings) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

// ---------------------------------------------------------------------------------------------
// Handlers

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let view = View {
        notice: query.get("notice").and_then(|n| notice_key(n)),
        ..View::default()
    };
    respond(&req, &auth, (config.now_ms)(), &view, StatusCode::OK).await
}

/// Which message to show next to which field. The settings form's refusals sit by their fields and
/// the banner only says to check them. The branding picker has no place for a message, so its
/// refusal (a palette outside the catalog) is worded in the banner itself.
fn refusal_view(tr: Translator, form: Form, refused: &domain::settings::Refused) -> View {
    let mut errors = BTreeMap::new();
    for (field, key) in refused {
        errors.insert((*field).to_string(), tr.t(key));
    }
    let problem = if form.get("section") == Some("main") {
        Some(tr.t("problem-validation-failed"))
    } else {
        Some(
            refused
                .values()
                .map(|key| tr.t(key))
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    View {
        form: Some(form),
        errors: Errors(errors),
        problem,
        ..View::default()
    }
}

async fn save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let update = if form.get("section") == Some("main") {
        school::form_update(&form)
    } else {
        school::branding_form_update(&form)
    };
    let current = db::settings::settings_of(&req.actor.school);
    match apply(&current, &update) {
        Ok(new) => {
            db::settings::update(&req, &new)
                .await
                .map_err(|e| auth.internal(e))?;
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back(&actor, "settings-saved"))
        }
        Err(refused) => {
            let view = refusal_view(tr, form, &refused);
            respond(
                &req,
                &auth,
                (config.now_ms)(),
                &view,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
    }
}

/// Reads the body of a logo upload, at most a little over the logo limit.
async fn read_body(body: Body) -> Option<Bytes> {
    axum::body::to_bytes(body, MAX_LOGO_BYTES + 64 * 1024)
        .await
        .ok()
}

async fn finish_logo(
    req: Request<'_>,
    auth: &Auth,
    services: &Services,
    change: LogoChange,
    notice: &str,
) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    match req.commit().await {
        Ok(()) => {
            change.committed(&*services.logos).await;
            Ok(back(&actor, notice))
        }
        Err(e) => {
            change.rolled_back(&*services.logos).await;
            Err(auth.internal(e))
        }
    }
}

async fn upload_logo(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let refuse = |status: StatusCode, key: &str| {
        (
            status,
            View {
                logo_error: tr.t(key),
                ..View::default()
            },
        )
    };
    let outcome = async {
        let bytes = read_body(body)
            .await
            .ok_or_else(|| refuse(StatusCode::PAYLOAD_TOO_LARGE, "logo-size-error"))?;
        let boundary = headers
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(multipart::boundary)
            .ok_or_else(|| refuse(StatusCode::UNPROCESSABLE_ENTITY, "logo-required"))?;
        let parts = multipart::parse(&boundary, &bytes)
            .ok_or_else(|| refuse(StatusCode::UNPROCESSABLE_ENTITY, "logo-required"))?;
        let file = parts
            .into_iter()
            .find(|p| p.name == "logo" && !p.data.is_empty())
            .ok_or_else(|| refuse(StatusCode::UNPROCESSABLE_ENTITY, "logo-required"))?;
        match school::replace_logo(
            &req,
            &*services.logos,
            file.data,
            file.content_type.as_deref(),
        )
        .await
        {
            Ok(change) => Ok(change),
            Err(LogoRefusal::TooLarge) => {
                Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "logo-size-error"))
            }
            Err(other) => match other.message_key() {
                Some(key) => Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, key)),
                None => Err((StatusCode::INTERNAL_SERVER_ERROR, View::default())),
            },
        }
    }
    .await;
    match outcome {
        Ok(change) => finish_logo(req, &auth, &services, change, "logo-saved").await,
        Err((StatusCode::INTERNAL_SERVER_ERROR, _)) => Err(auth.problem(ProblemCode::Internal)),
        Err((status, view)) => respond(&req, &auth, (config.now_ms)(), &view, status).await,
    }
}

async fn delete_logo(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let change = school::remove_logo(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    finish_logo(req, &auth, &services, change, "logo-removed").await
}
