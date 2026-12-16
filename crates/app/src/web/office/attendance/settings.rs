//! Attendance settings & cover coordinator page (feature 004 US1 T050; web-routes.md "Office").

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveTime;
use db::attendance_settings::{self, NewDesignation, Refusal};
use domain::attendance::{AttendanceSettings, Mark, MarkLabels, ReleasePolicy};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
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
    tabs: Vec<Tab>,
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
}

fn progress_settings_href(actor: &db::context::Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/office/progress-settings", actor.role.as_str()),
    )
}

async fn load_staff_memberships(
    tx: &impl db::tokio_postgres::GenericClient,
) -> db::Result<Vec<(Uuid, String)>> {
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
    coordinator_reason: String,
) -> Result<SettingsPage, Problem> {
    let stored = attendance_settings::get(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let coord = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let staff = load_staff_memberships(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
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
            tr.t_args(
                "attendance-settings-coordinator-current",
                &Args::new().str("name", name),
            )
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
    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    Ok(SettingsPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "settings"),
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
        coordinator_reason,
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
    if !allow_action(
        &req,
        Action::ManageAttendanceSettings,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = query
        .get("saved")
        .map(|_| tr.t("attendance-settings-saved"));
    let page = build_page(&req, &auth, today, notice, None, String::new()).await?;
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
    if !allow_action(
        &req,
        Action::ManageAttendanceSettings,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let reason = form
        .get("coordinator_change_reason")
        .unwrap_or("")
        .to_string();

    let parse_result = (|| -> Result<AttendanceSettings, String> {
        let release_policy = form
            .get("release_policy")
            .and_then(ReleasePolicy::parse)
            .ok_or_else(|| tr.t("problem-validation-failed"))?;
        let window = form
            .get("correction_window_teaching_days")
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| tr.t("attendance-settings-error-window"))?;
        let cutoff = form
            .get("daily_cutoff_time")
            .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
            .ok_or_else(|| tr.t("problem-validation-failed"))?;
        let grace = form
            .get("session_grace_minutes")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| tr.t("attendance-settings-error-grace"))?;
        let lead = form
            .get("check_in_lead_minutes")
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| tr.t("attendance-settings-error-check-in-lead"))?;
        let excuse_roles: Vec<Role> = form
            .all("excuse_roles")
            .into_iter()
            .filter_map(Role::parse)
            .collect();
        let mut pairs = Vec::new();
        for (field, key) in [
            ("label_present", "present"),
            ("label_absent", "absent"),
            ("label_late", "late"),
            ("label_excused", "excused"),
        ] {
            if let Some(v) = form.get(field)
                && !v.trim().is_empty()
            {
                pairs.push((key, v));
            }
        }
        let mark_labels =
            MarkLabels::from_pairs(pairs).map_err(|_| tr.t("attendance-labels-error-length"))?;
        Ok(AttendanceSettings {
            release_policy,
            correction_window_teaching_days: window,
            daily_cutoff_time: cutoff,
            session_grace_minutes: grace,
            excuse_conversion_roles: excuse_roles,
            mark_labels,
            self_check_in: form.get("self_check_in").is_some(),
            arrival_notifications: form.get("arrival_notifications").is_some(),
            check_in_lead_minutes: lead,
        })
    })();

    let settings = match parse_result {
        Ok(s) => s,
        Err(msg) => {
            let page = build_page(&req, &auth, today, None, Some(msg), reason).await?;
            return Ok(private_no_store(render(
                StatusCode::UNPROCESSABLE_ENTITY,
                &page,
                &headers,
            )?));
        }
    };

    if let Err(err) = attendance_settings::update(&req, &settings).await {
        let msg = match err {
            Refusal::Invalid(_) => tr.t("problem-validation-failed"),
            _ => tr.t("problem-forbidden"),
        };
        let page = build_page(&req, &auth, today, None, Some(msg), reason).await?;
        return Ok(private_no_store(render(
            StatusCode::UNPROCESSABLE_ENTITY,
            &page,
            &headers,
        )?));
    }

    let coord_raw = form
        .get("cover_coordinator_membership_id")
        .unwrap_or("")
        .trim();
    let existing = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let coord_res = if coord_raw.is_empty() {
        if existing.is_some() {
            attendance_settings::end_coordinator(&req, today, &reason)
                .await
                .map(|_| ())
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
        let msg = match err {
            Refusal::ReasonRequired => tr.t("problem-reason-required"),
            _ => tr.t("problem-validation-failed"),
        };
        let page = build_page(&req, &auth, today, None, Some(msg), reason).await?;
        return Ok(private_no_store(render(
            StatusCode::UNPROCESSABLE_ENTITY,
            &page,
            &headers,
        )?));
    }

    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!(
        "{root}/admin/attendance-settings?saved=1"
    ))))
}
