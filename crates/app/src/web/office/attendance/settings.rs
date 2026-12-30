//! Attendance settings & cover coordinator page (feature 004 US1 T050; web-routes.md "Office").

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveTime;
use db::attendance_settings::{self, NewDesignation, Refusal};
use domain::attendance::settings::{CHECK_IN_LEAD_MAX_MINUTES, GRACE_MAX_MINUTES, WINDOW_MAX_DAYS};
use domain::attendance::{AttendanceSettings, Mark, MarkLabels, ReleasePolicy};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::students::common::{chrome, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new().route(
        "/s/{slug}/{role}/admin/attendance-settings",
        get(show).post(save),
    )
}

struct SelectOption {
    id: String,
    label: String,
    selected: bool,
}

#[derive(Template)]
#[template(path = "attendance/office/settings.html")]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    mode: String,
    school_settings_href: String,
    progress_settings_href: String,
    action: String,
    release_policy: String,
    window_days: String,
    daily_cutoff: String,
    session_grace: String,
    self_check_in: bool,
    arrival_notifications: bool,
    check_in_lead: String,
    excuse_admin: bool,
    excuse_teacher: bool,
    label_present: String,
    label_absent: String,
    label_late: String,
    label_excused: String,
    coordinator_summary: String,
    coordinator_options: Vec<SelectOption>,
    coordinator_reason: String,
    errors: Errors,
}

/// The message of each refused field.
type Errors = BTreeMap<&'static str, String>;

const LABELS: [(&str, &str); 4] =
    [("label_present", "present"), ("label_absent", "absent"), ("label_late", "late"), ("label_excused", "excused")];

impl SettingsPage {
    fn error(&self, field: &str) -> &str {
        self.errors.get(field).map_or("", String::as_str)
    }

    /// What the person typed over the saved values, with the refusals (015 FR-042).
    fn with_typed(mut self, form: &Form, errors: Errors) -> SettingsPage {
        for (name, slot) in [
            ("release_policy", &mut self.release_policy),
            ("correction_window_teaching_days", &mut self.window_days),
            ("daily_cutoff_time", &mut self.daily_cutoff),
            ("session_grace_minutes", &mut self.session_grace),
            ("check_in_lead_minutes", &mut self.check_in_lead),
            ("label_present", &mut self.label_present),
            ("label_absent", &mut self.label_absent),
            ("label_late", &mut self.label_late),
            ("label_excused", &mut self.label_excused),
            ("coordinator_change_reason", &mut self.coordinator_reason),
        ] {
            if let Some(typed) = form.get(name) {
                *slot = typed.to_string();
            }
        }
        self.self_check_in = form.get("self_check_in").is_some();
        self.arrival_notifications = form.get("arrival_notifications").is_some();
        let roles = form.all("excuse_roles");
        self.excuse_admin = roles.contains(&"administrator");
        self.excuse_teacher = roles.contains(&"teacher");
        let coordinator = form.get("cover_coordinator_membership_id").unwrap_or_default();
        for option in &mut self.coordinator_options {
            option.selected = option.id == coordinator;
        }
        self.errors = errors;
        self
    }
}

/// A refusal with its limits as arguments, so the numbers follow the school's digits.
fn limited(tr: Translator, key: &str) -> String {
    let max = match key {
        "attendance-settings-error-window" => i64::from(WINDOW_MAX_DAYS),
        "attendance-settings-error-grace" => i64::from(GRACE_MAX_MINUTES),
        "attendance-settings-error-check-in-lead" => i64::from(CHECK_IN_LEAD_MAX_MINUTES),
        _ => return tr.t(key),
    };
    tr.t_args(key, &Args::new().num("min", 0).num("max", max))
}

/// The settings of a posted form, or the message of every refused field.
fn parse(form: &Form, tr: Translator) -> Result<AttendanceSettings, Errors> {
    let mut errors = Errors::new();
    let number = |name: &str| form.get(name).and_then(|v| arabic::digits::fold_digits(v.trim()).parse::<u16>().ok());
    let mut bounded = |name: &'static str, key: &str, max: u16| {
        number(name).filter(|n| *n <= max).unwrap_or_else(|| {
            errors.insert(name, limited(tr, key));
            0
        })
    };
    let window = bounded("correction_window_teaching_days", "attendance-settings-error-window", WINDOW_MAX_DAYS.into());
    let grace = bounded("session_grace_minutes", "attendance-settings-error-grace", GRACE_MAX_MINUTES);
    let lead = bounded("check_in_lead_minutes", "attendance-settings-error-check-in-lead", CHECK_IN_LEAD_MAX_MINUTES.into());
    let release_policy = form.get("release_policy").and_then(ReleasePolicy::parse);
    if release_policy.is_none() {
        errors.insert("release_policy", tr.t("problem-validation-failed"));
    }
    let cutoff = form.get("daily_cutoff_time").and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok());
    if cutoff.is_none() {
        errors.insert("daily_cutoff_time", tr.t("attendance-settings-error-cutoff"));
    }
    let typed = |field| form.get(field).filter(|v| !v.trim().is_empty());
    for (field, key) in LABELS {
        if let Some(Err(refused)) = typed(field).map(|v| MarkLabels::from_pairs([(key, v)])) {
            errors.insert(field, tr.t(refused.message_key()));
        }
    }
    let labels = MarkLabels::from_pairs(LABELS.into_iter().filter_map(|(field, key)| Some((key, typed(field)?))));
    match (release_policy, cutoff, labels) {
        (Some(release_policy), Some(daily_cutoff_time), Ok(mark_labels)) if errors.is_empty() => Ok(AttendanceSettings {
            release_policy,
            correction_window_teaching_days: window as u8,
            daily_cutoff_time,
            session_grace_minutes: grace,
            excuse_conversion_roles: form.all("excuse_roles").into_iter().filter_map(Role::parse).collect(),
            mark_labels,
            self_check_in: form.get("self_check_in").is_some(),
            arrival_notifications: form.get("arrival_notifications").is_some(),
            check_in_lead_minutes: lead as u8,
        }),
        _ => Err(errors),
    }
}

fn progress_settings_href(actor: &db::context::Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office/progress-settings", actor.role.as_str()))
}

async fn load_staff_memberships(tx: &impl db::tokio_postgres::GenericClient) -> db::Result<Vec<(Uuid, String)>> {
    let rows = tx
        .query_typed(
            "SELECT m.id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, ''), m.role::text \
               FROM memberships m \
               JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
              WHERE m.school_id = (SELECT app.current_school_id()) \
                AND m.status = 'active' AND m.role NOT IN ('guardian', 'student') \
              ORDER BY 2, m.id",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let id: Uuid = r.get(0);
            let name: String = r.get(1);
            let role: String = r.get(2);
            (id, format!("{name} ({role})"))
        })
        .collect())
}

async fn build_page(
    req: &db::context::Request<'_>,
    auth: &Auth,
    today: chrono::NaiveDate,
    notice: Option<String>,
    problem: Option<String>,
) -> Result<SettingsPage, Problem> {
    let stored = attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let coord = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let staff = load_staff_memberships(&req.tx).await.map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("attendance-settings-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let s = &stored.settings;
    let custom = s.mark_labels.custom();
    let label_of = |m: Mark| {
        custom
            .iter()
            .find(|(k, _)| *k == m)
            .map(|(_, v)| (*v).to_string())
            .unwrap_or_default()
    };
    let current_coord_id = coord.as_ref().map(|c| c.membership_id);
    let coordinator_summary = match &coord {
        Some(c) => {
            let name = c
                .name_ar
                .as_deref()
                .filter(|x| !x.trim().is_empty())
                .or(c.name_latin.as_deref())
                .unwrap_or_default();
            tr.t_args("attendance-settings-coordinator-current", &Args::new().str("name", name))
        }
        None => tr.t("attendance-settings-coordinator-none"),
    };
    let coordinator_options = staff
        .into_iter()
        .map(|(id, label)| SelectOption {
            id: id.to_string(),
            label,
            selected: current_coord_id == Some(id),
        })
        .collect();
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    Ok(SettingsPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: home_path(&req.actor),
        notice,
        problem,
        mode: req.actor.school.attendance_mode.clone(),
        // The same permission as the rail and the page itself (015 FR-015): an administrator without
        // `manage_roles` is not sent to a page that would refuse them. The page still refuses a direct visit.
        progress_settings_href: progress_settings_href(&req.actor),
        school_settings_href: if crate::page::may(&req.actor, Action::ManageSettings) {
            format!("{root}/admin/settings")
        } else {
            String::new()
        },
        action: format!("{root}/admin/attendance-settings"),
        release_policy: s.release_policy.as_str().to_string(),
        window_days: s.correction_window_teaching_days.to_string(),
        daily_cutoff: s.daily_cutoff_time.format("%H:%M").to_string(),
        session_grace: s.session_grace_minutes.to_string(),
        self_check_in: s.self_check_in,
        arrival_notifications: s.arrival_notifications,
        check_in_lead: s.check_in_lead_minutes.to_string(),
        excuse_admin: s.excuse_conversion_roles.contains(&Role::Administrator),
        excuse_teacher: s.excuse_conversion_roles.contains(&Role::Teacher),
        label_present: label_of(Mark::Present),
        label_absent: label_of(Mark::Absent),
        label_late: label_of(Mark::Late),
        label_excused: label_of(Mark::Excused),
        coordinator_summary,
        coordinator_options,
        coordinator_reason: String::new(),
        errors: Errors::new(),
    })
}

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ManageAttendanceSettings, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = query.get("saved").map(|_| tr.t("attendance-settings-saved"));
    let page = build_page(&req, &auth, today, notice, None).await?;
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ManageAttendanceSettings, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let reason = form.get("coordinator_change_reason").unwrap_or("").to_string();

    let settings = match parse(&form, tr) {
        Ok(settings) => settings,
        Err(errors) => {
            let page = build_page(&req, &auth, today, None, Some(tr.t("problem-validation-failed"))).await?.with_typed(&form, errors);
            return Ok(private_no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &headers)?));
        }
    };

    if let Err(err) = attendance_settings::update(&req, &settings).await {
        let msg = match err {
            Refusal::Invalid(_) => tr.t("problem-validation-failed"),
            _ => tr.t("problem-forbidden"),
        };
        let page = build_page(&req, &auth, today, None, Some(msg)).await?.with_typed(&form, Errors::new());
        return Ok(private_no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &headers)?));
    }

    let coord_raw = form.get("cover_coordinator_membership_id").unwrap_or("").trim();
    let existing = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let coord_res = if coord_raw.is_empty() {
        if existing.is_some() {
            attendance_settings::end_coordinator(&req, today, &reason).await.map(|_| ())
        } else {
            Ok(())
        }
    } else if let Ok(mid) = Uuid::parse_str(coord_raw) {
        if existing.as_ref().map(|c| c.membership_id) != Some(mid) {
            attendance_settings::designate_coordinator(
                &req,
                &NewDesignation {
                    id: uuid_v7((config.now_ms)()),
                    membership_id: mid,
                    starts_on: today,
                    replace_reason: (!reason.trim().is_empty()).then_some(reason.as_str()),
                },
            )
            .await
            .map(|_| ())
        } else {
            Ok(())
        }
    } else {
        Err(Refusal::NotFound)
    };

    if let Err(err) = coord_res {
        let (field, msg) = match err {
            Refusal::ReasonRequired => ("coordinator_change_reason", tr.t("problem-reason-required")),
            _ => ("cover_coordinator_membership_id", tr.t("problem-validation-failed")),
        };
        let errors = Errors::from([(field, msg.clone())]);
        let page = build_page(&req, &auth, today, None, Some(msg)).await?.with_typed(&form, errors);
        return Ok(private_no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &headers)?));
    }

    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!("{root}/admin/attendance-settings?saved=1"))))
}
